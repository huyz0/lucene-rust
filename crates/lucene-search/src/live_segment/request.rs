//! From a query to what it reads from the writer's buffers, and from what
//! the buffers gave back to segments the query runs on.

use std::collections::{BTreeMap, BTreeSet};

use lucene_codecs::postings_writer::TermPostings;
use lucene_index::concurrent_writer::{
    FieldTotals, LiveBuffer, LiveBufferField, LiveFieldRequest, LivePattern, LiveRequest,
    LiveSnapshot,
};

use super::{LiveField, LiveSegment};
use crate::query::Clause;
use crate::Result;

/// The terms `clause` reads, by field, with whether it reads their
/// positions; `None` when it has a clause the buffers cannot answer yet
/// (multi-term, points, doc values, spans and other extended queries).
pub fn live_request(clause: &Clause) -> Option<LiveRequest> {
    let mut fields = Fields::new();
    collect(clause, &mut fields, false)?;
    Some(request_of(fields))
}

/// The terms `clauses` read, as [`live_request`], for searching segments
/// that hold the documents' doc values and points but none of their terms
/// ([`crate::directory_reader::SegmentReader::with_postings`]): a points
/// or doc values clause (ranges, geo) reads nothing from the buffers then,
/// and a prefix, wildcard or regexp clause reads the buffered terms it
/// matches.
pub fn whole_request(clauses: &[&Clause]) -> Option<LiveRequest> {
    let mut fields = Fields::new();
    for c in clauses {
        collect(c, &mut fields, true)?;
    }
    Some(request_of(fields))
}

/// Whether any of `clauses` may read points: `false` only when each is
/// one [`whole_request`] answers from terms or doc values alone.
pub fn reads_points(clauses: &[&Clause]) -> bool {
    clauses.iter().any(|c| clause_reads_points(c))
}

fn clause_reads_points(clause: &Clause) -> bool {
    match clause {
        Clause::Term(_)
        | Clause::TermInSet(_)
        | Clause::Phrase(_)
        | Clause::MultiPhrase(_)
        | Clause::MatchAllDocs(_)
        | Clause::MatchNoDocs(_)
        | Clause::Prefix(_)
        | Clause::Wildcard(_)
        | Clause::Regexp(_) => false,
        Clause::Boolean(b) => b
            .must
            .iter()
            .chain(&b.filter)
            .chain(&b.should)
            .chain(&b.must_not)
            .any(clause_reads_points),
        Clause::DisjunctionMax(d) => d.disjuncts.iter().any(clause_reads_points),
        Clause::ConstantScore(c) => clause_reads_points(&c.inner),
        Clause::Boost(b) => clause_reads_points(&b.inner),
        Clause::Extended(e) => !matches!(
            &**e,
            crate::extended_query::ExtendedQuery::NumericDocValuesRange(_)
                | crate::extended_query::ExtendedQuery::DocAndScore(_)
        ),
        _ => true,
    }
}

fn request_of(fields: Fields<'_>) -> LiveRequest {
    LiveRequest {
        fields: fields
            .into_iter()
            .map(|(field, f)| LiveFieldRequest {
                field: field.to_string(),
                terms: f.terms.into_iter().map(<[u8]>::to_vec).collect(),
                positions: f.positions,
                patterns: f.patterns,
            })
            .collect(),
    }
}

/// What a request reads of one field.
#[derive(Default)]
struct Field<'a> {
    terms: BTreeSet<&'a [u8]>,
    positions: bool,
    patterns: Vec<LivePattern>,
}

type Fields<'a> = BTreeMap<&'a str, Field<'a>>;

fn add<'a>(fields: &mut Fields<'a>, field: &'a str, term: &'a [u8], positions: bool) {
    let e = fields.entry(field).or_default();
    e.terms.insert(term);
    e.positions |= positions;
}

fn add_pattern<'a>(fields: &mut Fields<'a>, field: &'a str, pattern: LivePattern) {
    fields.entry(field).or_default().patterns.push(pattern);
}

/// With `lean`, for segments holding doc values and points but no terms:
/// points and doc values clauses read nothing and multi-term clauses read
/// patterns.
fn collect<'a>(clause: &'a Clause, fields: &mut Fields<'a>, lean: bool) -> Option<()> {
    match clause {
        Clause::Term(t) => add(fields, &t.field, &t.term, false),
        Clause::TermInSet(q) => {
            for t in &q.terms {
                add(fields, &q.field, t, false);
            }
        }
        Clause::Phrase(p) => {
            for t in &p.terms {
                add(fields, &p.field, t, true);
            }
        }
        Clause::MultiPhrase(p) => {
            for t in p.term_arrays.iter().flatten() {
                add(fields, &p.field, t, true);
            }
        }
        Clause::Boolean(b) => {
            for c in b
                .must
                .iter()
                .chain(&b.filter)
                .chain(&b.should)
                .chain(&b.must_not)
            {
                collect(c, fields, lean)?;
            }
        }
        Clause::DisjunctionMax(d) => {
            for c in &d.disjuncts {
                collect(c, fields, lean)?;
            }
        }
        Clause::ConstantScore(c) => collect(&c.inner, fields, lean)?,
        Clause::Boost(b) => collect(&b.inner, fields, lean)?,
        Clause::MatchAllDocs(_) | Clause::MatchNoDocs(_) => {}
        Clause::PointsRange(_) if lean => {}
        Clause::Extended(e) if lean => match &**e {
            crate::extended_query::ExtendedQuery::PointRange(_)
            | crate::extended_query::ExtendedQuery::PointInSet(_)
            | crate::extended_query::ExtendedQuery::NumericDocValuesRange(_)
            // Hits already found (a rewritten k-NN query): doc ids and
            // scores, no terms.
            | crate::extended_query::ExtendedQuery::DocAndScore(_) => {}
            crate::extended_query::ExtendedQuery::IndexSortRange(q) => {
                collect(&q.fallback, fields, lean)?;
            }
            crate::extended_query::ExtendedQuery::IndexOrDocValues(q) => {
                collect(&q.index_query, fields, lean)?;
                collect(&q.dv_query, fields, lean)?;
            }
            crate::extended_query::ExtendedQuery::Document(d) if d.query.reads_no_terms() => {
                for c in d.filter.iter().chain(&d.fallback) {
                    collect(c, fields, lean)?;
                }
            }
            _ => return None,
        },
        Clause::Prefix(q) if lean => add_pattern(
            fields,
            &q.field,
            LivePattern::Wildcard(lucene_codecs::wildcard::WildcardPattern::prefix(&q.prefix)),
        ),
        Clause::Wildcard(q) if lean => add_pattern(
            fields,
            &q.field,
            LivePattern::Wildcard(lucene_codecs::wildcard::WildcardPattern::new(&q.pattern)),
        ),
        Clause::Regexp(q) if lean => {
            // Only one the dictionaries expand with a compiled automaton:
            // the buffers' terms are picked by the same one.
            let p = q.compile().ok()?;
            p.dfa_matches(b"")?;
            add_pattern(fields, &q.field, LivePattern::Regexp(p));
        }
        _ => return None,
    }
    Some(())
}

impl From<LiveBufferField> for LiveField {
    fn from(f: LiveBufferField) -> Self {
        LiveField {
            info: f.info,
            terms: f.terms,
            norms: f.norms.map(|mut n| {
                // Documents before `norms_from` were not read: 0, as for a
                // document without the field.
                let skip = usize::try_from(f.norms_from).unwrap_or(0);
                if skip > 0 {
                    n.splice(0..0, std::iter::repeat_n(0, skip));
                }
                n
            }),
            num_terms: f.num_terms,
            sum_total_term_freq: f.sum_total_term_freq,
            sum_doc_freq: f.sum_doc_freq,
            doc_count: f.doc_count,
        }
    }
}

/// One [`LiveSegment`] per buffer of `snapshot`, in its order.
pub fn live_segments(snapshot: LiveSnapshot) -> Result<Vec<LiveSegment>> {
    snapshot
        .buffers
        .into_iter()
        .map(|b| {
            let fields: Vec<LiveField> = b.fields.into_iter().map(LiveField::from).collect();
            LiveSegment::build(&fields, b.max_doc, &b.deleted)
        })
        .collect()
}

/// Documents `start..` of `buffer` as a segment of their own, numbered
/// from `start`, with their norms and deletes. Each field's statistics
/// are those of the documents: `at_start(field_number)` gives the
/// buffer's at `start`. From 0 it is [`live_segments`]' segment of the
/// buffer.
///
/// # Errors
/// What [`LiveSegment::build`] reports.
pub fn tail_segment(
    buffer: LiveBuffer,
    start: i32,
    at_start: &dyn Fn(i32) -> FieldTotals,
) -> Result<LiveSegment> {
    if start <= 0 {
        let fields: Vec<LiveField> = buffer.fields.into_iter().map(LiveField::from).collect();
        return LiveSegment::build(&fields, buffer.max_doc, &buffer.deleted);
    }
    let skip = usize::try_from(start).unwrap_or(usize::MAX);
    let fields: Vec<LiveField> = buffer
        .fields
        .iter()
        .map(|f| {
            let at = at_start(f.info.number);
            let freqs = !matches!(
                f.info.index_options,
                lucene_codecs::field_infos::IndexOptions::Docs
                    | lucene_codecs::field_infos::IndexOptions::None
            );
            let terms: Vec<TermPostings> = f
                .terms
                .iter()
                .filter_map(|t| range_of(t, start, buffer.max_doc))
                .collect();
            LiveField {
                info: f.info.clone(),
                num_terms: terms.len() as i64,
                terms,
                norms: f.norms.as_ref().map(|n| {
                    let held = usize::try_from(f.norms_from).unwrap_or(0);
                    let kept = n.get(skip.saturating_sub(held)..).unwrap_or_default();
                    // Documents before `norms_from` were not read: 0.
                    let mut out = vec![0; held.saturating_sub(skip)];
                    out.extend_from_slice(kept);
                    out
                }),
                sum_total_term_freq: f.sum_total_term_freq.saturating_sub(if freqs {
                    at.sum_total_term_freq
                } else {
                    at.sum_doc_freq
                }),
                sum_doc_freq: f.sum_doc_freq.saturating_sub(at.sum_doc_freq),
                doc_count: f.doc_count.saturating_sub(at.doc_count),
            }
        })
        .collect();
    let deleted: Vec<i32> = buffer
        .deleted
        .iter()
        .filter(|&&d| d >= start)
        .map(|&d| d.saturating_sub(start))
        .collect();
    LiveSegment::build(&fields, buffer.max_doc.saturating_sub(start), &deleted)
}

/// Documents `start..end` of `buffer`'s requested terms as a segment of
/// their own, numbered from `start`, for
/// [`crate::directory_reader::SegmentReader::with_postings`] over the
/// segment those documents were written to. Each field's statistics are
/// those of the documents: `totals(field_number)` gives the buffer's at
/// `start` and at `end`. No norms and no deletes: the segment has its own.
///
/// # Errors
/// What [`LiveSegment::build`] reports.
pub fn range_segment(
    buffer: &LiveBuffer,
    start: i32,
    end: i32,
    totals: &dyn Fn(i32) -> (FieldTotals, FieldTotals),
) -> Result<LiveSegment> {
    let fields: Vec<LiveField> = buffer
        .fields
        .iter()
        .map(|f| {
            let (from, to) = totals(f.info.number);
            let terms: Vec<TermPostings> = f
                .terms
                .iter()
                .filter_map(|t| range_of(t, start, end))
                .collect();
            LiveField {
                info: f.info.clone(),
                // The terms held, not the chunk's: a reader that takes a
                // dictionary as complete when its size is the field's
                // ordinal count must not take this one so.
                num_terms: terms.len() as i64,
                terms,
                norms: None,
                sum_total_term_freq: to
                    .sum_total_term_freq
                    .saturating_sub(from.sum_total_term_freq),
                sum_doc_freq: to.sum_doc_freq.saturating_sub(from.sum_doc_freq),
                doc_count: to.doc_count.saturating_sub(from.doc_count),
            }
        })
        .collect();
    LiveSegment::build(&fields, end.saturating_sub(start), &[])
}

/// `t`'s documents in `start..end`, renumbered from `start`; `None` when it
/// has none there.
fn range_of(t: &TermPostings, start: i32, end: i32) -> Option<TermPostings> {
    let lo = t.docs.partition_point(|&(d, _)| d < start);
    let hi = t.docs.partition_point(|&(d, _)| d < end);
    if lo == hi {
        return None;
    }
    // Payloads are one length per occurrence, the occurrences of every
    // document in turn.
    let occurrences = |docs: &[Vec<i32>]| docs.iter().map(Vec::len).sum::<usize>();
    let (occ_lo, occ_hi) = if t.payload_lengths.is_empty() {
        (0, 0)
    } else {
        let before = occurrences(t.positions.get(..lo).unwrap_or_default());
        (
            before,
            before + occurrences(t.positions.get(lo..hi).unwrap_or_default()),
        )
    };
    let byte = |occ: usize| -> usize {
        t.payload_lengths
            .get(..occ)
            .unwrap_or_default()
            .iter()
            .map(|&l| l as usize)
            .sum()
    };
    Some(TermPostings {
        term: t.term.clone(),
        docs: t.docs[lo..hi]
            .iter()
            .map(|&(d, f)| (d.saturating_sub(start), f))
            .collect(),
        positions: t.positions.get(lo..hi).unwrap_or_default().to_vec(),
        offsets: t.offsets.get(lo..hi).unwrap_or_default().to_vec(),
        payload_bytes: if t.payload_lengths.is_empty() {
            Vec::new()
        } else {
            t.payload_bytes
                .get(byte(occ_lo)..byte(occ_hi))
                .unwrap_or_default()
                .to_vec()
        },
        payload_lengths: t
            .payload_lengths
            .get(occ_lo..occ_hi)
            .unwrap_or_default()
            .to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extended_query::{
        ExtendedQuery, IndexSortSortedNumericDocValuesRangeQuery, NumericDocValuesRangeQuery,
    };
    use crate::query::{
        BoostQuery, ConstantScoreQuery, DisjunctionMaxQuery, MatchNoDocsQuery, MultiPhraseQuery,
        PointsRangeQuery, RegexpQuery, TermInSetQuery, TermQuery, WildcardQuery,
    };

    #[test]
    fn wrapped_phrase_alternatives_require_positions_and_deduplicate_terms() {
        let alternatives =
            Clause::MultiPhrase(MultiPhraseQuery::new("body", [vec!["b", "a"], vec!["c"]]));
        let set = Clause::TermInSet(TermInSetQuery::new("body", ["d", "a"]));
        let disjunction = DisjunctionMaxQuery::new(
            [
                alternatives,
                set,
                Clause::MatchNoDocs(MatchNoDocsQuery::new()),
            ],
            0.2,
        );
        let query = Clause::from(BoostQuery::new(
            ConstantScoreQuery::new(disjunction, 1.0),
            2.0,
        ));
        assert!(!reads_points(&[&query]));
        let request = live_request(&query).unwrap();
        assert_eq!(request.fields.len(), 1);
        let field = &request.fields[0];
        assert_eq!(field.field, "body");
        assert!(field.positions);
        assert_eq!(
            field.terms,
            ["a", "b", "c", "d"].map(|t| t.as_bytes().to_vec())
        );
    }

    #[test]
    fn whole_requests_expand_patterns_and_keep_the_index_sort_fallback() {
        let wildcard = Clause::Wildcard(WildcardQuery::new("name", "ab?"));
        let regex = Clause::Regexp(RegexpQuery::new("name", "ab[0-9]+"));
        let points = Clause::PointsRange(PointsRangeQuery::new("age", 18, 65));
        let numeric = Clause::Extended(Box::new(ExtendedQuery::NumericDocValuesRange(
            NumericDocValuesRangeQuery::new("age", 18, 65),
        )));
        let sorted = Clause::Extended(Box::new(ExtendedQuery::IndexSortRange(
            IndexSortSortedNumericDocValuesRangeQuery::new(
                "age",
                18,
                65,
                TermQuery::new("tag", "adult"),
            ),
        )));
        assert!(!reads_points(&[&wildcard, &regex, &numeric]));
        assert!(reads_points(&[&points]));
        assert!(reads_points(&[&sorted]));
        for clause in [&wildcard, &regex, &points, &numeric, &sorted] {
            assert!(live_request(clause).is_none());
        }
        let request = whole_request(&[&wildcard, &regex, &points, &numeric, &sorted]).unwrap();
        assert_eq!(request.fields.len(), 2);
        let patterns = &request.fields[0].patterns;
        let [LivePattern::Wildcard(wildcard), LivePattern::Regexp(regex)] = &patterns[..] else {
            panic!("expected one wildcard followed by one regexp");
        };
        assert!(wildcard.matches(b"abx"));
        assert!(!wildcard.matches(b"ab15"));
        assert_eq!(regex.dfa_matches(b"ab15"), Some(true));
        assert_eq!(regex.dfa_matches(b"abx"), Some(false));
        assert_eq!(request.fields[1].field, "tag");
        assert_eq!(request.fields[1].terms, [b"adult".to_vec()]);
    }

    #[test]
    fn range_and_tail_statistics_exclude_the_preceding_chunk() {
        use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
        let buffer = LiveBuffer {
            max_doc: 5,
            deleted: vec![0, 3],
            fields: vec![LiveBufferField {
                info: FieldInfo::new("body", 7).with_index_options(IndexOptions::DocsAndFreqs),
                terms: vec![TermPostings {
                    term: b"alpha".to_vec(),
                    docs: vec![(0, 1), (2, 2), (3, 1), (4, 3)],
                    ..TermPostings::default()
                }],
                norms: Some(vec![2, 1, 3]),
                norms_from: 2,
                num_terms: 1,
                sum_total_term_freq: 7,
                sum_doc_freq: 4,
                doc_count: 4,
            }],
        };
        let prefix = |number| {
            assert_eq!(number, 7);
            FieldTotals {
                num_terms: 1,
                sum_total_term_freq: 1,
                sum_doc_freq: 1,
                doc_count: 1,
            }
        };
        let middle = range_segment(&buffer, 2, 4, &|number| {
            (
                prefix(number),
                FieldTotals {
                    num_terms: 1,
                    sum_total_term_freq: 4,
                    sum_doc_freq: 3,
                    doc_count: 3,
                },
            )
        })
        .unwrap();
        assert_eq!(middle.max_doc(), 2);
        assert_eq!(middle.field_stats("body"), Some([1, 3, 2, 2]));
        // Deletes are applied separately to a cached chunk. The tail owns its mask.
        assert!(middle.live_docs().is_none());
        let tail = tail_segment(buffer, 2, &prefix).unwrap();
        assert_eq!(tail.max_doc(), 3);
        assert_eq!(tail.field_stats("body"), Some([1, 6, 3, 3]));
        let live = tail.live_docs().unwrap();
        assert!(live.get(0));
        assert!(!live.get(1));
        assert!(live.get(2));
    }

    #[test]
    fn sliced_postings_rebase_doc_ids_and_slice_payloads_by_occurrence() {
        let postings = TermPostings {
            term: b"a".to_vec(),
            docs: vec![(0, 2), (3, 2), (5, 1), (7, 1)],
            positions: vec![vec![1, 4], vec![2, 3], vec![4], vec![0]],
            offsets: vec![
                vec![(0, 1), (3, 4)],
                vec![(2, 3), (4, 5)],
                vec![(7, 9)],
                vec![(0, 2)],
            ],
            payload_lengths: vec![1, 2, 0, 3, 1, 1],
            payload_bytes: b"abcdefgh".to_vec(),
        };
        let slice = range_of(&postings, 2, 7).unwrap();
        assert_eq!(slice.docs, [(1, 2), (3, 1)]);
        assert_eq!(slice.positions, postings.positions[1..3]);
        assert_eq!(slice.offsets, postings.offsets[1..3]);
        assert_eq!(slice.payload_lengths, [0, 3, 1]);
        assert_eq!(slice.payload_bytes, b"defg");
        assert!(range_of(&postings, 1, 3).is_none());
    }
}
