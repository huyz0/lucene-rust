//! `SpanWeight`/`SpanScorer` (`org.apache.lucene.queries.spans`, Lucene
//! 10.5.0): a [`SpanQuery`] as a scorer in the tree, scored through the
//! searcher's similarity.
//!
//! `SpanScorer.setFreqCurrentDoc` walks the document's spans and sums
//! `1 / (1 + width)` over them -- in `double`, into a `float`, one span at a
//! time (`freq += (1.0 / (1.0 + spans.width()))`) -- and scores
//! `simScorer.score(freq, norm)`, the norm of the query's field as stored
//! (`1` without one). `SpanWeight.buildSimWeight` builds that scorer once,
//! from `searcher.collectionStatistics(query.getField())` and the
//! `termStatistics` of every distinct leaf term with a document, in `Term`
//! order (`SpanQuery.getTermStates` fills a `TreeMap`); with none, nothing
//! matches.
//!
//! `width()` is each `Spans`' own: `0` for a `TermSpans`, the summed gaps
//! between adjacent sub-spans (`matchWidth`) for `NearSpansOrdered`,
//! `maxEndPosition - top().startPosition()` for `NearSpansUnordered`, and the
//! current sub-span's for a `SpanOrQuery`.
//!
//! # What differs from Java
//!
//! The documents come from the leaves' cursors, but each document's spans are
//! not a lazy `Spans` iterator: its decoded positions are walked
//! ([`crate::span_leaf_positions`]) with the same `NearSpans*` walks
//! ([`crate::near_spans`]) the matching path uses. Like [`super::extended`]'s
//! phrase queries, [`span`] resolves every match when the scorer is built (a
//! [`DocList`]); [`span_walked`], for a query that is the whole search, finds
//! them as the collector asks unless the segment is split into slices. A
//! span's sequence here keeps every span the Java iterator
//! emits, repeats included (the matching path's extents drop consecutive
//! repeats, which `freq` must count). Two spans of a `SpanOrQuery` with the
//! same start and end come out in clause order; Java's `SpanPositionQueue`
//! leaves that tie unspecified.

use std::collections::HashMap;

use super::build::LeafContext;
use super::extended::{collection_of, norms_cursor, sim_scorer, term_entry};
use super::leaf::DocList;
use super::{BoxScorer, Mode, NO_MORE_DOCS};
use crate::query::SpanQuery;
use crate::Result;

/// One leaf `(field, term)`'s positions in one document (the tests'
/// input shape).
#[cfg(test)]
type DocPositions = HashMap<crate::SpanLeafKey, Vec<i32>>;

/// `SpanQuery.getField()`: a term's field, else that of the first clause
/// that has one.
pub(crate) fn span_field(q: &SpanQuery) -> Option<&str> {
    match q {
        SpanQuery::SpanTerm { field, .. } => Some(field),
        SpanQuery::SpanNear { clauses, .. } | SpanQuery::SpanOr { clauses } => {
            clauses.iter().find_map(span_field)
        }
    }
}

/// A [`SpanQuery`] with each `SpanTerm` replaced by the index of its cursor:
/// its place among the query's sorted, distinct leaves, or past them where
/// [`own_cursors`] gave it another.
enum Compiled {
    Term(usize),
    Or(Vec<Compiled>),
    Near {
        clauses: Vec<Compiled>,
        slop: i64,
        in_order: bool,
    },
}

/// `(startPosition(), endPosition(), width())` of one emitted span.
type Emission = (i32, i32, i64);

/// Where a leaf's positions come from, document by document.
pub(crate) enum LeafPositions<'a> {
    /// The term is not in this segment.
    Absent,
    /// `TermsEnum.postings(POSITIONS)`: decoded only for the documents asked.
    Lazy(Box<lucene_codecs::postings::PositionsCursor<'a>>),
    /// The live postings, decoded up front, and the entry the leaf is on: for
    /// a segment without a `.doc` file (every term in one document).
    Flat(crate::TermDocPositions, usize),
}

impl<'a> LeafPositions<'a> {
    /// `field:term`'s positions in this segment: a lazy cursor when the
    /// segment has a `.doc` file, else its one (live) posting decoded.
    pub(crate) fn open(
        ctx: &LeafContext<'a>,
        pos_in: &lucene_codecs::postings::PosInput<'a>,
        field: &str,
        term: &[u8],
    ) -> Result<Self> {
        Ok(match (ctx.fields.field(field), ctx.doc_in) {
            (Some(field_terms), Some(doc_in))
                if field_terms.index_options().subsumes_positions() =>
            {
                field_terms
                    .lazy_positions(term, doc_in, pos_in)?
                    .map_or(LeafPositions::Absent, |c| LeafPositions::Lazy(Box::new(c)))
            }
            _ => crate::term_doc_positions(
                ctx.fields,
                ctx.doc_in,
                pos_in,
                ctx.pay_in,
                ctx.live_docs,
                field,
                term,
            )?
            .map_or(LeafPositions::Absent, |flat| LeafPositions::Flat(flat, 0)),
        })
    }

    /// `DocIdSetIterator.advance(target)` unless already there:
    /// the leaf's first document at or after `target`.
    #[inline]
    pub(crate) fn advance(&mut self, target: i32) -> Result<i32> {
        Ok(match self {
            LeafPositions::Absent => NO_MORE_DOCS,
            LeafPositions::Lazy(cursor) => {
                if cursor.doc_id() < target {
                    cursor.advance(target)?
                } else {
                    cursor.doc_id()
                }
            }
            LeafPositions::Flat((docs, _, _), at) => {
                while *at < docs.len() && docs[*at] < target {
                    *at = at.saturating_add(1);
                }
                docs.get(*at).copied().unwrap_or(NO_MORE_DOCS)
            }
        })
    }

    /// `DocIdSetIterator.nextDoc()` from `current`, the document the leaf
    /// is on: a cursor's one-slot step rather than an `advance`.
    #[inline]
    pub(crate) fn next_doc(&mut self, current: i32) -> Result<i32> {
        match self {
            LeafPositions::Lazy(cursor) => Ok(cursor.next_doc()?),
            _ => self.advance(current.saturating_add(1)),
        }
    }

    /// The leaf's frequency in `doc`: `0` when it is not on `doc`.
    #[inline]
    pub(crate) fn freq_at(&self, doc: i32) -> u64 {
        match self {
            LeafPositions::Absent => 0,
            LeafPositions::Lazy(cursor) => {
                if cursor.doc_id() == doc {
                    u64::try_from(cursor.freq()).unwrap_or(0)
                } else {
                    0
                }
            }
            LeafPositions::Flat((docs, _, ranges), at) => {
                if docs.get(*at) == Some(&doc) {
                    let (from, to) = ranges[*at];
                    u64::from(to.saturating_sub(from))
                } else {
                    0
                }
            }
        }
    }

    /// The leaf's positions in `doc`, appended to `out`; nothing when the
    /// leaf is not on `doc`.
    pub(crate) fn positions_at(&mut self, doc: i32, out: &mut Vec<i32>) -> Result<()> {
        match self {
            LeafPositions::Absent => {}
            LeafPositions::Lazy(cursor) => {
                if cursor.doc_id() == doc {
                    cursor.positions_until(out, i32::MAX)?;
                }
            }
            LeafPositions::Flat((docs, positions, ranges), at) => {
                if docs.get(*at) == Some(&doc) {
                    let (from, to) = ranges[*at];
                    out.extend_from_slice(&positions[from as usize..to as usize]);
                }
            }
        }
        Ok(())
    }

    /// Asks a lazy cursor to read each position's payload as it reads the
    /// position (`PostingsEnum.PAYLOADS`), for
    /// [`Self::next_position_with_payload`]; `false` where it will not (a
    /// pulsed singleton, a retired format, no `.pay`), and the leaf's
    /// occurrences are then read per document by [`Self::occurrences_at`].
    pub(crate) fn stream_payloads(&mut self, ctx: &LeafContext<'a>) -> bool {
        match (self, ctx.pay_in) {
            (LeafPositions::Lazy(cursor), Some(pay)) => cursor.read_payloads(pay).is_ok(),
            _ => false,
        }
    }

    /// Whether this is a lazy cursor, whose positions
    /// [`Self::next_position`] reads one at a time.
    pub(crate) fn is_lazy(&self) -> bool {
        matches!(self, LeafPositions::Lazy(_))
    }

    /// [`Self::next_position`]'s infallible common step
    /// (`PositionsCursor::try_next_position`): `None` where the full call is
    /// needed, and always for a leaf that is not a lazy cursor.
    #[inline]
    pub(crate) fn try_next_position(&mut self) -> Option<i32> {
        match self {
            LeafPositions::Lazy(cursor) => cursor.try_next_position(),
            _ => None,
        }
    }

    /// `nextPosition()` of the document a lazy cursor is on.
    #[inline]
    pub(crate) fn next_position(&mut self) -> Result<i32> {
        match self {
            LeafPositions::Lazy(cursor) => Ok(cursor.next_position()?),
            _ => Err(crate::Error::IllegalState(
                "positions are streamed from a lazy cursor only".into(),
            )),
        }
    }

    /// `getPayload()` after [`Self::next_position`] on a cursor streaming
    /// payloads: `None` where the position has none, and always for a leaf
    /// that is not a lazy cursor.
    pub(crate) fn payload(&self) -> Result<Option<&[u8]>> {
        match self {
            LeafPositions::Lazy(cursor) => Ok(cursor.payload()?),
            _ => Ok(None),
        }
    }

    /// `nextPosition()` and `getPayload()` of the document the cursor is on,
    /// once [`Self::stream_payloads`] said yes. Always inlined: a payload
    /// stream's per-position step, which a separate call measurably slowed.
    #[inline(always)]
    pub(crate) fn next_position_with_payload(&mut self) -> Result<(i32, Option<&[u8]>)> {
        match self {
            LeafPositions::Lazy(cursor) => {
                let position = cursor.next_position()?;
                Ok((position, cursor.payload()?))
            }
            _ => Err(crate::Error::IllegalState(
                "payloads are streamed from a lazy cursor only".into(),
            )),
        }
    }

    /// The leaf's occurrences in `doc` -- positions with their offsets and
    /// payloads -- replacing `out`'s contents; nothing when the leaf is not
    /// on `doc`. A lazy cursor reads them where it stands
    /// (`PositionsCursor::occurrences_into`); a pulsed singleton, or a
    /// retired format's postings, through `field_terms`' one-document read.
    pub(crate) fn occurrences_at(
        &mut self,
        ctx: &LeafContext<'a>,
        field_terms: &lucene_codecs::blocktree::FieldTerms,
        term: &[u8],
        doc: i32,
        out: &mut Vec<lucene_codecs::postings::Position>,
    ) -> Result<()> {
        out.clear();
        let Some(pos_in) = ctx.pos_in else {
            return Err(crate::Error::MissingPosInput);
        };
        if let LeafPositions::Lazy(cursor) = self {
            if cursor.doc_id() != doc {
                return Ok(());
            }
            match cursor.occurrences_into(pos_in, ctx.pay_in, out) {
                Err(lucene_codecs::postings::Error::Unsupported(_)) => {}
                other => return other.map_err(Into::into),
            }
        }
        if self.freq_at(doc) == 0 {
            return Ok(());
        }
        if let Some(found) =
            field_terms.occurrences_for_doc(term, ctx.doc_in, pos_in, ctx.pay_in, doc)?
        {
            *out = found;
        }
        Ok(())
    }
}

/// How many times `c` names each leaf, when it is only terms and ors of
/// terms (every span `width() == 0`); `None` when it has a near.
fn term_counts(c: &Compiled, leaves: usize) -> Option<Vec<u64>> {
    fn walk(c: &Compiled, counts: &mut [u64]) -> bool {
        match c {
            Compiled::Term(i) => {
                counts[*i] = counts[*i].saturating_add(1);
                true
            }
            Compiled::Or(clauses) => clauses.iter().all(|cl| walk(cl, counts)),
            Compiled::Near { .. } => false,
        }
    }
    let mut counts = vec![0u64; leaves];
    walk(c, &mut counts).then_some(counts)
}

/// The span query's approximation advanced to `target`: the first document
/// at or after it every clause of each near and some clause of each or is
/// on (`ConjunctionDISI`/`DisjunctionDISIApproximation` over the term
/// spans), leaving every leaf cursor at or after `target`.
fn approximate(c: &Compiled, target: i32, sources: &mut [LeafPositions<'_>]) -> Result<i32> {
    match c {
        Compiled::Term(i) => sources[*i].advance(target),
        Compiled::Or(clauses) => {
            let mut min = NO_MORE_DOCS;
            for cl in clauses {
                min = min.min(approximate(cl, target, sources)?);
            }
            Ok(min)
        }
        Compiled::Near { clauses, .. } => {
            if clauses.is_empty() {
                return Ok(NO_MORE_DOCS);
            }
            let mut target = target;
            loop {
                let mut max = target;
                for cl in clauses {
                    let doc = approximate(cl, target, sources)?;
                    if doc == NO_MORE_DOCS {
                        return Ok(NO_MORE_DOCS);
                    }
                    max = max.max(doc);
                }
                if max == target {
                    return Ok(target);
                }
                target = max;
            }
        }
    }
}

fn compile(q: &SpanQuery, leaves: &[crate::SpanLeafKey]) -> Compiled {
    match q {
        SpanQuery::SpanTerm { field, term } => Compiled::Term(
            leaves
                .binary_search_by(|(f, t)| {
                    (f.as_str(), t.as_slice()).cmp(&(field.as_str(), term.as_slice()))
                })
                .expect("every leaf was collected"),
        ),
        SpanQuery::SpanOr { clauses } => {
            Compiled::Or(clauses.iter().map(|c| compile(c, leaves)).collect())
        }
        SpanQuery::SpanNear {
            clauses,
            slop,
            in_order,
        } => Compiled::Near {
            clauses: clauses.iter().map(|c| compile(c, leaves)).collect(),
            slop: i64::from(*slop),
            in_order: *in_order,
        },
    }
}

/// Whether a near of `c` is under a disjunction, `under` being whether `c` is.
fn near_under_or(c: &Compiled, under: bool) -> bool {
    match c {
        Compiled::Term(_) => false,
        Compiled::Or(clauses) => clauses.iter().any(|c| near_under_or(c, true)),
        Compiled::Near { clauses, .. } => under || clauses.iter().any(|c| near_under_or(c, under)),
    }
}

/// The clauses of a disjunction with nears among them, each on its own
/// document (`DisiPriorityQueue`): one already past the document asked for
/// is not moved, and only those on a document are read there. No two share
/// a cursor ([`own_cursors`]).
struct Branches {
    clauses: Vec<Branch>,
}

struct Branch {
    /// Its place among the disjunction's clauses.
    clause: usize,
    /// Its cursors.
    cursors: Vec<usize>,
    /// [`ordered_term_leaves`] of it.
    ordered: Option<(Vec<usize>, i64)>,
    doc: i32,
}

impl Branches {
    /// `None` for a query that is not such a disjunction.
    fn of(c: &Compiled) -> Option<Self> {
        fn cursors(c: &Compiled, out: &mut Vec<usize>) {
            match c {
                Compiled::Term(i) => out.push(*i),
                Compiled::Or(clauses) | Compiled::Near { clauses, .. } => {
                    clauses.iter().for_each(|c| cursors(c, out));
                }
            }
        }
        let Compiled::Or(clauses) = c else {
            return None;
        };
        near_under_or(c, false).then(|| Branches {
            clauses: clauses
                .iter()
                .enumerate()
                .map(|(at, clause)| {
                    let mut own = Vec::new();
                    cursors(clause, &mut own);
                    Branch {
                        clause: at,
                        cursors: own,
                        ordered: ordered_term_leaves(clause),
                        doc: -1,
                    }
                })
                .collect(),
        })
    }

    /// [`approximate`] of the disjunction `c` (the query [`Self::of`] was
    /// built from).
    fn advance(
        &mut self,
        c: &Compiled,
        target: i32,
        sources: &mut [LeafPositions<'_>],
    ) -> Result<i32> {
        let Compiled::Or(clauses) = c else {
            return Ok(NO_MORE_DOCS);
        };
        let mut min = NO_MORE_DOCS;
        for b in &mut self.clauses {
            if b.doc < target {
                b.doc = approximate(&clauses[b.clause], target, sources)?;
            }
            min = min.min(b.doc);
        }
        Ok(min)
    }

    /// [`freq_of`] the disjunction `c`'s spans in `doc`, which it is on.
    fn freq(
        &self,
        c: &Compiled,
        doc: i32,
        sources: &mut [LeafPositions<'_>],
        pos: &mut [Vec<i32>],
        spans: &mut Vec<Emission>,
        scratch: &mut Scratch,
    ) -> Result<f32> {
        let here = || self.clauses.iter().filter(|b| b.doc == doc);
        for &i in here().flat_map(|b| &b.cursors) {
            pos[i].clear();
            sources[i].positions_at(doc, &mut pos[i])?;
        }
        let mut on = here();
        if let (Some(b), None) = (on.next(), on.next()) {
            if let Some((clauses, slop)) = &b.ordered {
                return Ok(ordered_terms_freq(clauses, *slop, pos));
            }
        }
        let Compiled::Or(clauses) = c else {
            return Ok(0.0);
        };
        spans.clear();
        for b in here() {
            emit(&clauses[b.clause], pos, spans, scratch);
        }
        spans.sort_by_key(|&(s, e, _)| (s, e));
        Ok(freq_of(spans))
    }
}

/// The leaf each cursor of `c` reads, after giving a repeated term its own
/// cursor where one shared by every mention is not enough.
///
/// A near moves its clauses past the target it was asked for, to the first
/// document they could agree on. That is safe while the whole query waits
/// for it; under a disjunction another branch may still need a document in
/// between, so no other mention of the near's terms may share their cursors.
fn own_cursors(c: &mut Compiled, leaves: usize) -> Vec<usize> {
    fn split(c: &mut Compiled, named: &mut [bool], sources: &mut Vec<usize>) {
        match c {
            Compiled::Term(i) => {
                if std::mem::replace(&mut named[*i], true) {
                    sources.push(*i);
                    *i = sources.len().saturating_sub(1);
                }
            }
            Compiled::Or(clauses) | Compiled::Near { clauses, .. } => {
                for c in clauses {
                    split(c, named, sources);
                }
            }
        }
    }
    let mut sources: Vec<usize> = (0..leaves).collect();
    if near_under_or(c, false) {
        split(c, &mut vec![false; leaves], &mut sources);
    }
    sources
}

/// Buffers [`emit`] reuses from one document to the next.
#[derive(Default)]
struct Scratch {
    emissions: Vec<Vec<Emission>>,
    pairs: Vec<Vec<Vec<(i32, i32)>>>,
}

/// The `Spans` of `c` over one document (`pos[i]`: leaf `i`'s positions in
/// it, empty when the leaf is not in it), walked to `NO_MORE_POSITIONS`,
/// appended to `out` in emission order.
fn emit(c: &Compiled, pos: &[Vec<i32>], out: &mut Vec<Emission>, scratch: &mut Scratch) {
    match c {
        // `TermSpans`: one span per position, `width() == 0`.
        Compiled::Term(i) => {
            out.extend(pos[*i].iter().map(|&p| (p, p.saturating_add(1), 0)));
        }
        // `SpanOrQuery`'s spans: every clause matching in the document, merged
        // by `(start, end)` (`SpanPositionQueue`), repeats kept.
        Compiled::Or(clauses) => {
            let from = out.len();
            for cl in clauses {
                emit(cl, pos, out, scratch);
            }
            out[from..].sort_by_key(|&(s, e, _)| (s, e));
        }
        Compiled::Near {
            clauses,
            slop,
            in_order,
        } => {
            if clauses.is_empty() {
                return;
            }
            let mut per = scratch.pairs.pop().unwrap_or_default();
            per.resize_with(clauses.len(), Vec::new);
            let mut tmp = scratch.emissions.pop().unwrap_or_default();
            let mut all_match = true;
            for (cl, spans) in clauses.iter().zip(per.iter_mut()) {
                spans.clear();
                if all_match {
                    if let Compiled::Term(i) = cl {
                        spans.extend(pos[*i].iter().map(|&p| (p, p.saturating_add(1))));
                    } else {
                        tmp.clear();
                        emit(cl, pos, &mut tmp, scratch);
                        spans.extend(tmp.iter().map(|&(s, e, _)| (s, e)));
                    }
                    all_match = !spans.is_empty();
                }
            }
            scratch.emissions.push(tmp);
            if all_match {
                near(&per[..clauses.len()], *slop, *in_order, out);
            }
            scratch.pairs.push(per);
        }
    }
}

/// `NearSpansOrdered`/`NearSpansUnordered` over the clauses' spans in one
/// document, each match appended to `out` with its `width()`.
pub(super) fn near(per: &[Vec<(i32, i32)>], slop: i64, in_order: bool, out: &mut Vec<Emission>) {
    const STACK: usize = 8;
    let mut on_stack: [&[(i32, i32)]; STACK] = [&[]; STACK];
    let on_heap: Vec<&[(i32, i32)]>;
    let slices: &[&[(i32, i32)]] = if per.len() <= STACK {
        for (slot, spans) in on_stack.iter_mut().zip(per) {
            *slot = spans.as_slice();
        }
        &on_stack[..per.len()]
    } else {
        on_heap = per.iter().map(Vec::as_slice).collect();
        &on_heap
    };
    if in_order {
        // `NearSpansOrdered.width()`: `matchWidth`, the gaps
        // `stretchToOrder` summed.
        crate::near_spans::ordered_walk(slices, slop, |_, start, end, width| {
            out.push((start, end, width));
        });
    } else {
        // `NearSpansUnordered.width()`:
        // `maxEndPosition - top().startPosition()`.
        crate::near_spans::for_each_unordered_match(slices, slop, |_, start, end| {
            out.push((start, end, i64::from(end) - i64::from(start)));
        });
    }
}

/// Two unit-width span streams. Each stream can itself be the ordered
/// merge of two posting lists. Repeated positions and repeated clauses
/// remain distinct, as in SpanOrQuery.
#[derive(Clone, Copy)]
struct UnitSpans(usize, Option<usize>);

impl UnitSpans {
    fn from_clause(q: &Compiled) -> Option<Self> {
        match q {
            Compiled::Term(i) => Some(Self(*i, None)),
            Compiled::Or(v) => match v.as_slice() {
                [Compiled::Term(i), Compiled::Term(j)] => Some(Self(*i, Some(*j))),
                _ => None,
            },
            _ => None,
        }
    }
    fn positions(self, pos: &[Vec<i32>]) -> impl Iterator<Item = i32> + '_ {
        let mut a = pos[self.0].iter().copied().peekable();
        let mut b = self
            .1
            .map_or(&[][..], |i| pos[i].as_slice())
            .iter()
            .copied()
            .peekable();
        std::iter::from_fn(move || match (a.peek(), b.peek()) {
            (Some(x), Some(y)) if y < x => b.next(),
            (Some(_), _) => a.next(),
            _ => b.next(),
        })
    }
}

fn unordered_pair(q: &Compiled) -> Option<(UnitSpans, UnitSpans, i64)> {
    let Compiled::Near {
        clauses,
        slop,
        in_order: false,
    } = q
    else {
        return None;
    };
    let [a, b] = clauses.as_slice() else {
        return None;
    };
    Some((
        UnitSpans::from_clause(a)?,
        UnitSpans::from_clause(b)?,
        *slop,
    ))
}

fn pair_freq((a, b, slop): (UnitSpans, UnitSpans, i64), pos: &[Vec<i32>]) -> f32 {
    match (a, b) {
        // Two terms: their position lists need no merge.
        (UnitSpans(a, None), UnitSpans(b, None)) => {
            pair_walk(pos[a].iter().copied(), pos[b].iter().copied(), slop)
        }
        _ => pair_walk(a.positions(pos), b.positions(pos), slop),
    }
}

// The earlier-starting stream advances, on a tie the one that advanced last
// (`NearSpansUnordered`'s heap keeps its top), at first the left one. With
// both spans one position long their gap is the distance minus one.
fn pair_walk(mut a: impl Iterator<Item = i32>, mut b: impl Iterator<Item = i32>, slop: i64) -> f32 {
    let (mut x, mut y) = (a.next(), b.next());
    let mut freq = 0f32;
    let mut left = true;
    while let (Some(l), Some(r)) = (x, y) {
        let distance = l.abs_diff(r);
        if i64::from(distance).saturating_sub(1) <= slop {
            let end = l.max(r).saturating_add(1);
            let width = i64::from(end).saturating_sub(i64::from(l.min(r)));
            freq = (f64::from(freq) + 1.0 / (1.0 + width as f64)) as f32;
        }
        left = l < r || (l == r && left);
        if left {
            x = a.next()
        } else {
            y = b.next()
        }
    }
    freq
}

/// The leaves of an in-order `SpanNearQuery` of terms alone (two or more):
/// the shape [`ordered_terms_freq`] scores without materializing spans.
fn ordered_term_leaves(c: &Compiled) -> Option<(Vec<usize>, i64)> {
    let Compiled::Near {
        clauses,
        slop,
        in_order: true,
    } = c
    else {
        return None;
    };
    if clauses.len() < 2 {
        return None;
    }
    let leaves = clauses
        .iter()
        .map(|cl| match cl {
            Compiled::Term(i) => Some(*i),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some((leaves, *slop))
}

/// [`freq_of`] of [`emit`] for an in-order near of terms -- `clauses[i]` is
/// clause `i`'s leaf in `pos` -- fused: [`crate::near_spans::ordered_walk`]
/// over the positions themselves (a term's span is `[p, p + 1)`), each
/// match's `1 / (1 + width)` added as it is found, in the order `emit`
/// lists the matches. The same float sum, without the per-document span
/// lists.
///
/// With a slop of 0 every match has width 0 (the walk never moves a clause
/// before the previous one's end, so no gap is negative) and adds exactly
/// 1: the float sum is the number of matches, up to 2^24, where adding 1
/// to a `float` no longer changes it.
pub(super) fn ordered_terms_freq<P: AsRef<[i32]>>(clauses: &[usize], slop: i64, pos: &[P]) -> f32 {
    if slop == 0 {
        let mut n = 0u32;
        ordered_terms_walk(clauses, slop, pos, |_, _| {
            n = n.saturating_add(1);
            true
        });
        return n.min(1 << 24) as f32;
    }
    let mut freq = 0.0f32;
    ordered_terms_walk(clauses, slop, pos, |_, width| {
        freq = (f64::from(freq) + 1.0 / (1.0 + width as f64)) as f32;
        true
    });
    freq
}

/// [`crate::near_spans::ordered_walk`] over the clauses' term positions,
/// `on_match` called with each match's start and width until it says `false`.
#[inline]
pub(super) fn ordered_terms_walk<P: AsRef<[i32]>>(
    clauses: &[usize],
    slop: i64,
    pos: &[P],
    mut on_match: impl FnMut(i32, i64) -> bool,
) {
    if let [a, b] = clauses {
        let (first, second) = (pos[*a].as_ref(), pos[*b].as_ref());
        let mut at = 0usize;
        for &start in first {
            let first_end = start.saturating_add(1);
            while at < second.len() && second[at] < first_end {
                at += 1;
            }
            let Some(&next) = second.get(at) else {
                return;
            };
            let width = i64::from(next) - i64::from(first_end);
            if width <= slop && !on_match(start, width) {
                return;
            }
        }
        return;
    }
    if clauses.iter().any(|&i| pos[i].as_ref().is_empty()) {
        return;
    }
    const STACK: usize = 8;
    let mut on_stack = [0usize; STACK];
    let mut on_heap = Vec::new();
    let cursor: &mut [usize] = if clauses.len() <= STACK {
        &mut on_stack[..clauses.len()]
    } else {
        on_heap.resize(clauses.len(), 0);
        &mut on_heap
    };
    for &start in pos[clauses[0]].as_ref() {
        let mut prev_end = start.saturating_add(1);
        let mut width: i64 = 0;
        for (k, &leaf) in clauses.iter().enumerate().skip(1) {
            let spans = pos[leaf].as_ref();
            let mut at = cursor[k];
            while at < spans.len() && spans[at] < prev_end {
                at += 1;
            }
            let Some(&next) = spans.get(at) else {
                return;
            };
            cursor[k] = at;
            width = width.saturating_add(i64::from(next) - i64::from(prev_end));
            prev_end = next.saturating_add(1);
        }
        if width <= slop && !on_match(start, width) {
            return;
        }
    }
}

/// `SpanScorer.setFreqCurrentDoc`: `sum(1 / (1 + width))` over the
/// document's spans, each step rounded to `float` as Java's compound
/// assignment rounds it; `0` when it has none.
pub(super) fn freq_of(spans: &[Emission]) -> f32 {
    let mut freq = 0.0f32;
    for &(_, _, width) in spans {
        freq = (f64::from(freq) + 1.0 / (1.0 + width as f64)) as f32;
    }
    freq
}

/// [`emit`] over a test's per-leaf positions.
#[cfg(test)]
fn emissions(q: &SpanQuery, doc: &DocPositions) -> Vec<Emission> {
    let mut leaves = Vec::new();
    crate::collect_span_leaves(q, &mut leaves);
    leaves.sort_unstable();
    leaves.dedup();
    let compiled = compile(q, &leaves);
    let pos: Vec<Vec<i32>> = leaves
        .iter()
        .map(|k| doc.get(k).cloned().unwrap_or_default())
        .collect();
    let mut out = Vec::new();
    emit(&compiled, &pos, &mut out, &mut Scratch::default());
    out
}

#[cfg(test)]
fn sloppy_freq(q: &SpanQuery, doc: &DocPositions) -> f32 {
    freq_of(&emissions(q, doc))
}

/// `SpanWeight.scorerSupplier(context)`: the documents of this segment `q`
/// matches, with their scores when `mode` needs them, times `boost`
/// (`createWeight`'s, which `buildSimWeight` hands the similarity).
///
/// The scorer is a [`DocList`] of every match, resolved up front.
pub(crate) fn span<'a>(
    ctx: &LeafContext<'a>,
    q: &SpanQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    span_scorer(ctx, q, boost, mode, false)
}

/// [`span`] for a query that is the whole search: a near the segment is
/// split for ([`slices_of`]) is still resolved up front, its slices on the
/// pool, but any other query is walked a document at a time as the collector
/// asks, as Java's `SpanScorer` is, holding no list of matches.
pub(crate) fn span_walked<'a>(
    ctx: &LeafContext<'a>,
    q: &SpanQuery,
    boost: f32,
    mode: Mode,
) -> Result<Option<BoxScorer<'a>>> {
    span_scorer(ctx, q, boost, mode, true)
}

fn span_scorer<'a>(
    ctx: &LeafContext<'a>,
    q: &SpanQuery,
    boost: f32,
    mode: Mode,
    walked: bool,
) -> Result<Option<BoxScorer<'a>>> {
    if let SpanQuery::SpanOr { .. } = q {
        crate::require_span_positions(ctx.fields, q)?;
        let node = crate::spans::SpanNode::from(q);
        if let Some(scorer) = super::spans::near_union(ctx, &node, boost, mode)? {
            return Ok(Some(scorer));
        }
    }
    let Some(prepared) = prepare(ctx, q, boost, mode.needs_scores())? else {
        return Ok(None);
    };
    if !walked || slices_of(ctx, q, &prepared).is_some() {
        return Ok(collect_all(ctx, q, &prepared)?
            .map(|(docs, scores)| -> BoxScorer<'a> { Box::new(DocList::new(docs, scores)) }));
    }
    let walk = DocWalk::open(ctx, q, &prepared)?;
    let cost = walk.cost(ctx, &prepared)?;
    Ok(Some(Box::new(SpanDocs {
        walk,
        scorer: prepared.scorer,
        doc: -1,
        freq: 0.0,
        cost,
    })))
}

/// [`span`]'s matches as ascending live documents and, when `needs_scores`,
/// their scores; `None` when nothing in this segment matches.
pub(crate) fn span_doc_scores(
    ctx: &LeafContext<'_>,
    q: &SpanQuery,
    boost: f32,
    needs_scores: bool,
) -> Result<Option<(Vec<i32>, Vec<f32>)>> {
    match prepare(ctx, q, boost, needs_scores)? {
        Some(prepared) => collect_all(ctx, q, &prepared),
        None => Ok(None),
    }
}

/// What a span query's scorer works out once per segment: its distinct
/// leaves, their statistics and the similarity's scorer.
struct Prepared<'a> {
    leaves: Vec<crate::SpanLeafKey>,
    term_stats: Vec<crate::similarities::TermStatistics>,
    /// `None` when scores are not needed.
    scorer: Option<std::sync::Arc<dyn crate::similarities::SimScorer>>,
    field: String,
    pos_in: &'a lucene_codecs::postings::PosInput<'a>,
}

/// `None` when nothing in this segment can match.
fn prepare<'a>(
    ctx: &LeafContext<'a>,
    q: &SpanQuery,
    boost: f32,
    needs_scores: bool,
) -> Result<Option<Prepared<'a>>> {
    let Some(field) = span_field(q) else {
        return Ok(None);
    };
    crate::require_span_positions(ctx.fields, q)?;
    // `buildSimWeight`: the distinct leaf terms, in `Term` order, that have a
    // document somewhere in the reader.
    let mut leaves = Vec::new();
    crate::collect_span_leaves(q, &mut leaves);
    leaves.sort_unstable();
    leaves.dedup();
    let mut term_stats = Vec::with_capacity(leaves.len());
    for (f, t) in &leaves {
        if let Some(entry) = term_entry(ctx, f, t)? {
            if entry.doc_freq > 0 {
                term_stats.push(entry.term_statistics(t));
            }
        }
    }
    if term_stats.is_empty() {
        // "no terms at all exist": no leaf has a document, so none matches.
        return Ok(None);
    }
    let scorer = if needs_scores {
        let first = leaves
            .iter()
            .find(|(f, _)| f == field)
            .map(|(_, t)| t.as_slice())
            .unwrap_or_default();
        // `searcher.collectionStatistics(field)` is `null` only when no
        // document has the field, and then no leaf of it has a document.
        let Some(collection) = term_entry(ctx, field, first)?
            .as_ref()
            .and_then(collection_of)
        else {
            return Ok(None);
        };
        Some(sim_scorer(ctx, field, boost, &collection, &term_stats))
    } else {
        None
    };
    // `SpanTermQuery`'s `TermSpans`: each distinct leaf's positions read per
    // document from a lazy cursor (a pulsed singleton, with no `.doc` stream
    // to walk, from its one decoded posting). The cursors themselves are the
    // approximation (`SpanNearQuery`'s conjunction, `SpanOrQuery`'s
    // disjunction), so only the documents the query can match are visited
    // and only their positions are decoded.
    //
    // `SpanTermQuery.SpanTermWeight.getSpans`: a segment without a leaf's
    // field has no spans for it, so one without any leaf's field (an
    // OpenSearch tombstone segment, say, which has no `.pos` at all) matches
    // nothing -- however many documents the reader-wide statistics count.
    if !leaves.iter().any(|(f, _)| ctx.fields.field(f).is_some()) {
        return Ok(None);
    }
    let Some(pos_in) = ctx.pos_in else {
        return Err(crate::Error::MissingPosInput);
    };
    Ok(Some(Prepared {
        leaves,
        term_stats,
        scorer,
        field: field.to_owned(),
        pos_in,
    }))
}

/// Dense positional conjunctions spend most of their time decoding
/// independent blocks: a top near whose every term is in at least
/// [`SLICED_DOC_FREQ`] documents, in a segment whose `maxDoc` is in
/// [`SLICED_MAX_DOC`], is resolved as [`SLICES`] ranges of documents at once,
/// each with its own cursors and the same reader-wide statistics. `Some`
/// with the segment's `maxDoc` then. The matches are held until the slices
/// are joined, so a larger segment is walked on the caller's thread alone.
fn slices_of(ctx: &LeafContext<'_>, q: &SpanQuery, p: &Prepared<'_>) -> Option<i32> {
    ctx.max_doc.filter(|&m| {
        SLICED_MAX_DOC.contains(&m)
            && matches!(q, SpanQuery::SpanNear { .. })
            && p.term_stats.iter().all(|t| t.doc_freq >= SLICED_DOC_FREQ)
            && !super::profile::active()
    })
}

/// See [`slices_of`].
pub(super) const SLICED_MAX_DOC: std::ops::RangeInclusive<i32> = 150_000..=2_000_000;
/// See [`slices_of`].
const SLICED_DOC_FREQ: i64 = 50_000;
/// See [`slices_of`].
const SLICES: i32 = 3;

/// Every match of the segment, in [`SLICES`] parts when [`slices_of`] says
/// so; `None` when there is none.
fn collect_all(
    ctx: &LeafContext<'_>,
    q: &SpanQuery,
    p: &Prepared<'_>,
) -> Result<Option<(Vec<i32>, Vec<f32>)>> {
    let collect = |start: i32, end: i32| -> Result<(Vec<i32>, Vec<f32>)> {
        DocWalk::open(ctx, q, p)?.collect(start, end, p.scorer.as_deref())
    };
    let (docs, scores) = if let Some(max) = slices_of(ctx, q, p) {
        let step = max / SLICES;
        let parts: Vec<Vec<usize>> = (0..SLICES as usize).map(|i| vec![i]).collect();
        let parts = crate::slices::run_slices(&parts, |part| {
            let i = i32::try_from(part[0]).unwrap_or(0);
            collect(
                i.saturating_mul(step),
                if i == SLICES - 1 {
                    max
                } else {
                    i.saturating_add(1).saturating_mul(step)
                },
            )
        });
        let mut docs = Vec::new();
        let mut scores = Vec::new();
        for part in parts {
            let (d, s) = part?;
            docs.extend(d);
            scores.extend(s);
        }
        (docs, scores)
    } else {
        collect(0, NO_MORE_DOCS)?
    };
    if docs.is_empty() {
        return Ok(None);
    }
    Ok(Some((docs, scores)))
}

/// A span query's documents one at a time: `SpanWeight`'s approximation over
/// the leaves' cursors (`SpanTermQuery`'s `TermSpans`, each distinct leaf's
/// positions read per document from a lazy cursor -- a pulsed singleton,
/// with no `.doc` stream to walk, from its one decoded posting), confirmed
/// by the document's spans. The cursors themselves are the approximation
/// (`SpanNearQuery`'s conjunction, `SpanOrQuery`'s disjunction), so only the
/// documents the query can match are visited and only their positions are
/// decoded.
struct DocWalk<'a> {
    compiled: Compiled,
    sources: Vec<LeafPositions<'a>>,
    norms: Option<crate::field_norms::FieldNormsCursor<'a, 'a>>,
    live_docs: Option<&'a lucene_util::fixed_bit_set::FixedBitSet>,
    pos: Vec<Vec<i32>>,
    spans: Vec<Emission>,
    scratch: Scratch,
    /// A query of terms and ors of terms emits only width-0 spans.
    term_counts: Option<Vec<u64>>,
    /// An in-order near of terms is scored straight from the positions.
    ordered_terms: Option<(Vec<usize>, i64)>,
    pair: Option<(UnitSpans, UnitSpans, i64)>,
    branches: Option<Branches>,
    /// BM25's two parts, read once: `Bm25Scorer.score` inline, the same
    /// expression, without a dynamic call per document.
    bm25: Option<(f32, Box<[f32; 256]>)>,
    /// Documents left before the next memory checkpoint.
    remaining: usize,
    /// The leaf each cursor reads ([`own_cursors`]).
    cursor_leaves: Vec<usize>,
}

impl<'a> DocWalk<'a> {
    fn open(ctx: &LeafContext<'a>, q: &SpanQuery, p: &Prepared<'a>) -> Result<Self> {
        let mut compiled = compile(q, &p.leaves);
        let mut sources = Vec::with_capacity(p.leaves.len());
        let cursor_leaves = own_cursors(&mut compiled, p.leaves.len());
        for &leaf in &cursor_leaves {
            let (f, t) = &p.leaves[leaf];
            sources.push(LeafPositions::open(ctx, p.pos_in, f, t)?);
        }
        Ok(Self {
            norms: if p.scorer.is_some() {
                norms_cursor(ctx, &p.field)
            } else {
                None
            },
            live_docs: ctx.live_docs,
            pos: vec![Vec::new(); sources.len()],
            spans: Vec::new(),
            scratch: Scratch::default(),
            term_counts: term_counts(&compiled, sources.len()),
            ordered_terms: ordered_term_leaves(&compiled),
            pair: unordered_pair(&compiled),
            branches: Branches::of(&compiled),
            bm25: p
                .scorer
                .as_ref()
                .and_then(|s| s.bm25_parts())
                .map(|(w, cache)| (w, Box::new(*cache))),
            remaining: 0,
            cursor_leaves,
            sources,
            compiled,
        })
    }

    /// `DocIdSetIterator.cost()` of the approximation in this segment: a
    /// conjunction's cheapest clause, a disjunction's clauses summed, each
    /// term by its `docFreq` here.
    fn cost(&self, ctx: &LeafContext<'_>, p: &Prepared<'_>) -> Result<i64> {
        let mut doc_freqs = Vec::with_capacity(p.leaves.len());
        for (f, t) in &p.leaves {
            doc_freqs.push(match ctx.fields.field(f) {
                Some(terms) => terms
                    .try_seek_exact(t)?
                    .map_or(0, |s| i64::from(s.doc_freq)),
                None => 0,
            });
        }
        Ok(cost_of(&self.compiled, &|i| {
            self.cursor_leaves
                .get(i)
                .and_then(|&leaf| doc_freqs.get(leaf))
                .copied()
                .unwrap_or(0)
        }))
    }

    /// The approximation's first document at or after `target`.
    #[inline]
    fn advance(&mut self, target: i32) -> Result<i32> {
        match &mut self.branches {
            Some(b) => b.advance(&self.compiled, target, &mut self.sources),
            None => approximate(&self.compiled, target, &mut self.sources),
        }
    }

    /// The first live document at or after `target`, and before `end`, that
    /// the query matches, with its frequency; a document at or past `end`
    /// when there is none.
    #[inline]
    fn next_match(&mut self, target: i32, end: i32) -> Result<(i32, f32)> {
        let mut doc = self.advance(target)?;
        while doc < end {
            if self.remaining == 0 {
                // Only the collector may truncate on timeout. A cached scorer must be complete.
                lucene_util::memory::checkpoint()?;
                self.remaining = 1024;
            }
            self.remaining = self.remaining.saturating_sub(1);
            if self.live_docs.is_none_or(|live| live.get_doc(doc)) {
                let freq = self.freq(doc)?;
                if freq != 0.0 {
                    return Ok((doc, freq));
                }
            }
            doc = self.advance(doc.saturating_add(1))?;
        }
        Ok((doc, 0.0))
    }

    /// Every match in `[start, end)` and, with a `scorer`, its score: the
    /// loop of [`Self::next_match`] with the matches kept as they are found.
    fn collect(
        &mut self,
        start: i32,
        end: i32,
        scorer: Option<&dyn crate::similarities::SimScorer>,
    ) -> Result<(Vec<i32>, Vec<f32>)> {
        let (mut docs, mut scores) = (Vec::new(), Vec::new());
        let live_docs = self.live_docs;
        let mut remaining = 0usize;
        let mut doc = self.advance(start)?;
        while doc < end {
            if remaining == 0 {
                // Only the collector may truncate on timeout. A cached scorer must be complete.
                lucene_util::memory::checkpoint()?;
                remaining = 1024;
            }
            remaining = remaining.saturating_sub(1);
            if live_docs.is_none_or(|live| live.get_doc(doc)) {
                let freq = self.freq(doc)?;
                if freq != 0.0 {
                    docs.push(doc);
                    if let Some(scorer) = scorer {
                        scores.push(self.score(scorer, doc, freq)?);
                    }
                }
            }
            doc = self.advance(doc.saturating_add(1))?;
        }
        Ok((docs, scores))
    }

    /// `SpanScorer.setFreqCurrentDoc` on `doc`, which the approximation is on.
    #[inline]
    fn freq(&mut self, doc: i32) -> Result<f32> {
        Ok(match (&self.term_counts, &self.branches) {
            // Every span is a term's, `width() == 0`: each adds exactly
            // 1 to the float sum, which is then the number of spans --
            // each leaf's frequency, times how often the query names it.
            (Some(counts), _) => {
                let mut n = 0u64;
                for (source, &times) in self.sources.iter().zip(counts) {
                    n = n.saturating_add(source.freq_at(doc).saturating_mul(times));
                }
                n as f32
            }
            (None, Some(b)) => b.freq(
                &self.compiled,
                doc,
                &mut self.sources,
                &mut self.pos,
                &mut self.spans,
                &mut self.scratch,
            )?,
            (None, None) => {
                for (buf, source) in self.pos.iter_mut().zip(&mut self.sources) {
                    buf.clear();
                    source.positions_at(doc, buf)?;
                }
                match (&self.ordered_terms, self.pair) {
                    (Some((clauses, slop)), _) => ordered_terms_freq(clauses, *slop, &self.pos),
                    (_, Some(pair)) => pair_freq(pair, &self.pos),
                    _ => {
                        self.spans.clear();
                        emit(
                            &self.compiled,
                            &self.pos,
                            &mut self.spans,
                            &mut self.scratch,
                        );
                        freq_of(&self.spans)
                    }
                }
            }
        })
    }

    /// `SpanScorer.scoreCurrentDoc()` of `doc` at `freq`.
    #[inline]
    fn score(
        &mut self,
        scorer: &dyn crate::similarities::SimScorer,
        doc: i32,
        freq: f32,
    ) -> Result<f32> {
        let norm = match self.norms.as_mut() {
            Some(n) => n.norm_long(doc)?.unwrap_or(1),
            None => 1,
        };
        Ok(match &self.bm25 {
            Some((w, cache)) => w - w / (1.0 + freq * cache[norm as u8 as usize]),
            None => scorer.score(freq, norm),
        })
    }
}

/// [`DocWalk::cost`] of `c`, `doc_freq(i)` being cursor `i`'s.
fn cost_of(c: &Compiled, doc_freq: &dyn Fn(usize) -> i64) -> i64 {
    match c {
        Compiled::Term(i) => doc_freq(*i),
        Compiled::Or(clauses) => clauses
            .iter()
            .map(|c| cost_of(c, doc_freq))
            .fold(0, i64::saturating_add),
        Compiled::Near { clauses, .. } => clauses
            .iter()
            .map(|c| cost_of(c, doc_freq))
            .min()
            .unwrap_or(0),
    }
}

/// [`span`]'s scorer of a query walked a document at a time ([`DocWalk`]).
struct SpanDocs<'a> {
    walk: DocWalk<'a>,
    scorer: Option<std::sync::Arc<dyn crate::similarities::SimScorer>>,
    doc: i32,
    freq: f32,
    cost: i64,
}

impl SpanDocs<'_> {
    fn to(&mut self, target: i32) -> Result<i32> {
        let (doc, freq) = self.walk.next_match(target, NO_MORE_DOCS)?;
        self.doc = doc;
        self.freq = freq;
        Ok(doc)
    }
}

impl super::Scorer for SpanDocs<'_> {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.to(self.doc.saturating_add(1))
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.to(target)
    }
    fn cost(&self) -> i64 {
        self.cost
    }
    fn score(&mut self) -> Result<f32> {
        match &self.scorer {
            Some(s) => self.walk.score(s.as_ref(), self.doc, self.freq),
            None => Ok(0.0),
        }
    }
    /// `getMaxScore`: unbounded, as Java's `SpanScorer`.
    fn max_score(&mut self, _up_to: i32) -> Result<f32> {
        Ok(f32::INFINITY)
    }
}

/// [`span_doc_scores`] under the default BM25 over one segment's inputs,
/// for the materializing and explain paths: `(doc, score)`, ascending.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_span(
    fields: &lucene_codecs::blocktree::BlockTreeFields,
    doc_in: Option<&lucene_codecs::postings::DocInput<'_>>,
    pos_in: Option<&lucene_codecs::postings::PosInput<'_>>,
    pay_in: Option<&lucene_codecs::postings::PayInput<'_>>,
    live_docs: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
    norms: Option<&HashMap<String, crate::FieldNorms<'_>>>,
    global: Option<&crate::GlobalStats>,
    q: &SpanQuery,
) -> Result<Vec<(i32, f32)>> {
    let ctx = LeafContext {
        fields,
        doc_in,
        pos_in,
        pay_in,
        live_docs,
        points: None,
        norms,
        global,
        max_doc: None,
        cache: None,
        reader: None,
        similarity: None,
    };
    Ok(match span_doc_scores(&ctx, q, 1.0, true)? {
        Some((docs, scores)) => docs.into_iter().zip(scores).collect(),
        None => Vec::new(),
    })
}

#[cfg(test)]
mod tests;

#[test]
fn unordered_term_merges_keep_generic_frequency_bits() {
    let cases = [vec![], vec![0], vec![1, 1, 4], vec![0, 1, 2, 7, 15]];
    for slop in [-1, 0, 2, 20] {
        for (i, j) in [(0, 1), (0, 0)] {
            let q = Compiled::Near {
                clauses: vec![
                    Compiled::Or(vec![Compiled::Term(i), Compiled::Term(j)]),
                    Compiled::Term(2),
                ],
                slop,
                in_order: false,
            };
            let pair = unordered_pair(&q).unwrap();
            for a in &cases {
                for b in &cases {
                    for c in &cases {
                        let pos = vec![a.clone(), b.clone(), c.clone()];
                        let mut spans = Vec::new();
                        emit(&q, &pos, &mut spans, &mut Scratch::default());
                        assert_eq!(pair_freq(pair, &pos).to_bits(), freq_of(&spans).to_bits());
                    }
                }
            }
        }
    }
}

#[test]
fn unordered_heap_keeps_right_clause_on_tie() {
    let pair = (UnitSpans(0, None), UnitSpans(1, None), 0);
    let pos = [vec![2, 3], vec![1, 2]];
    let expected = (1f32 / 3.) + 0.5;
    assert_eq!(pair_freq(pair, &pos), expected);
}
