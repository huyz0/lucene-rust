//! What a query reads of a buffer.

use lucene_index::concurrent_writer::LiveRequest;
use lucene_search::extended_query::ExtendedQuery;
use lucene_search::live_segment::whole_request;
use lucene_search::query::Clause;

use crate::document::{Schema, RESERVED};
use crate::{Error, Result};

/// The longest regexp, in bytes: parsing one nests as deep as its
/// parentheses. OpenSearch's `index.max_regex_length`.
const MAX_REGEXP: usize = 1000;

/// The terms, patterns and points a query reads: runs encoded for one query
/// serve every other that reads the same.
#[derive(Debug, Clone)]
pub(crate) struct Request {
    pub(crate) live: LiveRequest,
    /// The clauses `live`'s patterns stand for, which can be compared.
    patterns: Vec<Clause>,
    /// For a query with a points clause, the points fields' numbers,
    /// ascending: none when its fields have no points, which it is not
    /// refused for. Which values it wants is not kept: a run has them all.
    pub(crate) points: Option<Vec<i32>>,
}

impl Request {
    /// # Errors
    /// [`Error::UnsupportedQuery`] for a query with a clause that buffers
    /// cannot answer, a range of another shape than the field's points, a
    /// regexp of more than [`MAX_REGEXP`] bytes, and a field that only a
    /// sealed segment has.
    pub(crate) fn new(schema: &Schema, query: &Clause) -> Result<Self> {
        let mut patterns = Vec::new();
        let mut points = None;
        let live = collect(schema, query, &mut patterns, &mut points)
            .and_then(|()| whole_request(&[query]))
            .filter(|r| !r.fields.iter().any(|f| f.field.starts_with(RESERVED)))
            .ok_or(Error::UnsupportedQuery)?;
        if let Some(points) = &mut points {
            points.sort_unstable();
            points.dedup();
        }
        Ok(Request {
            live,
            patterns,
            points,
        })
    }

    /// Whether two requests read the same.
    pub(crate) fn same(&self, other: &Self) -> bool {
        let fields = |r: &Self| r.live.fields.len();
        self.points == other.points
            && self.patterns == other.patterns
            && fields(self) == fields(other)
            && self
                .live
                .fields
                .iter()
                .zip(&other.live.fields)
                .all(|(a, b)| {
                    a.field == b.field && a.positions == b.positions && a.terms == b.terms
                })
    }
}

/// `None` for what [`whole_request`] takes and a buffer lacks: it expects
/// doc values and a reader beside the terms.
fn collect(
    schema: &Schema,
    clause: &Clause,
    patterns: &mut Vec<Clause>,
    points: &mut Option<Vec<i32>>,
) -> Option<()> {
    let mut point = |field: &str, dims: usize, bytes: usize| {
        let points = points.get_or_insert_with(Vec::new);
        let Some(info) = schema.field(field) else {
            return Some(()); // matches nothing
        };
        if info.point_dimension_count > 0 {
            let shape = (info.point_dimension_count, info.point_num_bytes);
            if shape != (i32::try_from(dims).ok()?, i32::try_from(bytes).ok()?) {
                return None;
            }
            points.push(info.number);
        }
        Some(())
    };
    match clause {
        Clause::Regexp(q) if q.pattern.len() > MAX_REGEXP => return None,
        Clause::Prefix(_) | Clause::Wildcard(_) | Clause::Regexp(_) => {
            patterns.push(clause.clone());
        }
        Clause::PointsRange(q) => point(&q.field, 1, 8)?,
        Clause::Extended(e) => match &**e {
            ExtendedQuery::PointRange(q) => point(&q.field, q.num_dims, q.bytes_per_dim)?,
            ExtendedQuery::PointInSet(q) => point(&q.field, q.num_dims, q.bytes_per_dim)?,
            _ => return None,
        },
        Clause::Boolean(b) => {
            let clauses = b.must.iter().chain(&b.filter).chain(&b.should);
            for c in clauses.chain(&b.must_not) {
                collect(schema, c, patterns, points)?;
            }
        }
        Clause::DisjunctionMax(d) => {
            for c in &d.disjuncts {
                collect(schema, c, patterns, points)?;
            }
        }
        Clause::ConstantScore(c) => collect(schema, &c.inner, patterns, points)?,
        Clause::Boost(b) => collect(schema, &b.inner, patterns, points)?,
        _ => {} // `whole_request` decides
    }
    Some(())
}
