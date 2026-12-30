//! `Weight.count(LeafReaderContext)`
//! (`lucene/core/src/java/org/apache/lucene/search/Weight.java`)
//! and the two reader-level shortcuts built on it.
//!
//! ## What Java does with this
//!
//! `Weight.count` answers "how many documents in this leaf match" **without
//! producing them**, or `-1` for "no shortcut, go and iterate".
//! `TotalHitCountCollector.getLeafCollector` asks first and throws
//! `CollectionTerminatedException` when the answer is not `-1`, so
//! `IndexSearcher.count(query)` never opens a postings list for a query that
//! can answer from metadata. Three queries override it:
//!
//! | query | shortcut |
//! |---|---|
//! | `TermQuery` | `termsEnum.docFreq()`, but **only** when the leaf has no deletions |
//! | `MatchAllDocsQuery` | `reader.numDocs()` |
//! | `FieldExistsQuery` | a per-source doc count, reconciled against `maxDoc`/`numDocs` |
//!
//! This port has no `Weight`, so each override is a free function taking the
//! same inputs its query's search function already takes. `Option<i64>` stands
//! in for Java's `-1` sentinel.
//!
//! ## The `Option` is the whole feature
//!
//! `Some(n)` is an exact answer derived from the terms dictionary's own
//! `docFreq`/`docCount` -- no `.doc` file is opened, no block is decoded.
//! `None` is Java's `-1`: the caller must iterate. [`count_term_query`] does
//! both halves, so a caller that only wants a number never has to know which
//! branch it got.

use lucene_codecs::blocktree::BlockTreeFields;
use lucene_codecs::postings::DocInput;
use lucene_util::fixed_bit_set::FixedBitSet;

use crate::collector::CountCollector;
use crate::doc_value_query::{field_exists_leaf_is_complete, FieldExistsSource};
use crate::query::TermQuery;
use crate::Result;

/// `TermQuery.TermWeight.count(LeafReaderContext)`:
///
/// ```java
/// if (context.reader().hasDeletions() == false) {
///   TermsEnum termsEnum = getTermsEnum(context);
///   return termsEnum != null ? termsEnum.docFreq() : 0;
/// }
/// return super.count(context);
/// ```
///
/// `live_docs` **is** this port's `hasDeletions()`: every search function in
/// this crate takes the leaf's live-document bitset as `Option<&FixedBitSet>`,
/// and `None` means "no document is deleted". A caller that has deletions and
/// passes `None` is already wrong everywhere else in this crate, so the same
/// contract is used rather than a second, redundant flag.
///
/// A field that is not in this segment, or a term that is not in its
/// dictionary, is `Ok(Some(0))` -- Java's "the term cannot be found in the
/// dictionary so the count is 0", not `Ok(None)`. Nothing has to be iterated
/// to know that nothing matches. `Ok(None)` means only "no shortcut applies".
///
/// A corrupt `.tim` block is an `Err`, not a count of zero: `getTermsEnum`
/// throws `IOException` in Java and `count` propagates it, and "this term is
/// absent" is a legitimate answer here, so degrading corruption to it would
/// hand back a plausible wrong number.
pub fn count_term_query_shortcut(
    fields: &BlockTreeFields,
    live_docs: Option<&FixedBitSet>,
    query: &TermQuery,
) -> Result<Option<i64>> {
    if live_docs.is_some() {
        // `super.count(context)` -- the docFreq counts deleted documents, so it
        // is not the answer, and there is no cheaper one.
        return Ok(None);
    }
    let Some(field_terms) = fields.field(&query.field) else {
        return Ok(Some(0));
    };
    Ok(Some(
        field_terms
            .try_seek_exact(&query.term)?
            .map_or(0, |stats| i64::from(stats.doc_freq)),
    ))
}

/// `IndexSearcher.count(new TermQuery(...))` for one leaf: the
/// [`count_term_query_shortcut`] when there is one, and
/// `TotalHitCountCollector`'s own per-document count otherwise.
///
/// `doc_in` is only touched on the iterating branch, so a caller with no
/// deletions may pass `None` and never open `.doc` at all.
pub fn count_term_query(
    fields: &BlockTreeFields,
    doc_in: Option<&DocInput<'_>>,
    live_docs: Option<&FixedBitSet>,
    query: &TermQuery,
) -> Result<i64> {
    if let Some(n) = count_term_query_shortcut(fields, live_docs, query)? {
        return Ok(n);
    }
    let mut counter = CountCollector::default();
    crate::search_term_query(fields, doc_in, live_docs, query, &mut counter)?;
    Ok(i64::from(counter.count))
}

/// `MatchAllDocsQuery`'s `count`: `context.reader().numDocs()`, which is
/// `maxDoc()` minus the deleted documents.
///
/// Note that Java's `MatchAllDocsQuery` weight is one of only two places in
/// `lucene-core` where `count` needs no `-1` branch at all -- there is nothing
/// a scan could discover that `numDocs()` does not already say.
pub fn count_match_all_docs(max_doc: i32, live_docs: Option<&FixedBitSet>) -> i64 {
    match live_docs {
        None => i64::from(max_doc.max(0)),
        // `FixedBitSet.cardinality()`, exactly as `SegmentReader.numDocs()`
        // derives its answer from `maxDoc - delCount`.
        Some(bits) => bits.cardinality() as i64,
    }
}

/// Everything one leaf contributes to `FieldExistsQuery`'s `count` and
/// `rewrite` decisions -- the counts Java reads off the `LeafReader` inside
/// both loops, gathered once so the two rules can be written as pure
/// functions.
///
/// `source: None` is Java's `fieldInfos.fieldInfo(field) == null`: the field is
/// not in this leaf at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldExistsLeaf {
    /// Which of the three sources this leaf's `FieldInfo` selects --
    /// [`crate::doc_value_query::field_exists_source`].
    pub source: Option<FieldExistsSource>,
    /// `reader.maxDoc()`.
    pub max_doc: i32,
    /// `reader.numDocs()`; `max_doc` when the leaf has no deletions.
    pub num_docs: i32,
    /// `fieldInfo.docValuesSkipIndexType() != DocValuesSkipIndexType.NONE`.
    ///
    /// The three flags below are `FieldInfo` bits, not "did the lookup
    /// succeed": Java's `count` selects its doc-count proxy by the *declared*
    /// structure and then treats a missing reader as a count of `0`, which is a
    /// different answer from "try the next proxy". Carrying the flags is what
    /// lets this reproduce that.
    pub has_doc_values_skip_index: bool,
    /// `fieldInfo.getPointDimensionCount() > 0`.
    pub has_points: bool,
    /// `fieldInfo.getIndexOptions() != IndexOptions.NONE`.
    pub is_indexed: bool,
    /// `reader.terms(field).getDocCount()`, `None` when the field has no terms.
    pub terms_doc_count: Option<i32>,
    /// `reader.getFloatVectorValues(field).size()` / the byte equivalent.
    pub vector_size: Option<i32>,
    /// `reader.getPointValues(field).getDocCount()`.
    pub points_doc_count: Option<i32>,
    /// `reader.getDocValuesSkipper(field).docCount()`.
    pub skipper_doc_count: Option<i32>,
}

impl FieldExistsLeaf {
    /// `reader.hasDeletions()`.
    fn has_deletions(&self) -> bool {
        self.num_docs != self.max_doc
    }

    /// Java's `int count = -1; ...` block, verbatim, before the reconciliation
    /// against `maxDoc`/`numDocs` below. `-1` is "nothing to count from".
    ///
    /// ```java
    /// if (fieldInfo.hasVectorValues())        count = getVectorValuesSize(fieldInfo, reader);
    /// else if (dvType != NONE) {
    ///   if (skipIndexType != NONE)            count = skipper == null ? 0 : skipper.docCount();
    ///   else if (reader.hasDeletions() == false) {
    ///     if (pointDimensionCount > 0)        count = pv == null ? 0 : pv.getDocCount();
    ///     else if (indexOptions != NONE)      count = terms == null ? 0 : terms.getDocCount();
    ///   }
    /// } else throw new IllegalStateException(...);
    /// ```
    ///
    /// Two details that are easy to lose and both change an answer. The arms
    /// are chosen by **`FieldInfo` flags**, not by which structure happens to
    /// resolve, so a field that declares a skip index but whose skipper cannot
    /// be read counts `0` rather than falling through to points or terms. And
    /// the points/terms proxies are gated on `hasDeletions() == false`: a
    /// *doc*-count says nothing about which of those documents are live, so
    /// with deletions there is nothing to shortcut from and the query has to be
    /// run.
    ///
    /// The one place this cannot follow Java is a binary vector field whose
    /// `vector_size` the caller did not supply (see
    /// [`crate::directory_reader::SegmentReader::field_exists_leaf`], where it
    /// is a parameter). Java asserts the values are non-null and so never has
    /// the case; this answers `-1`, "go and scan", because the alternative --
    /// reading it as `0` -- would turn a caller's omission into "no document
    /// has this field", a wrong count with no signal.
    //
    // SENTINEL: `-1` = Java's "no shortcut, run the query", outside the domain
    // of a document count.
    fn raw_count(&self) -> i32 {
        match self.source {
            Some(FieldExistsSource::Vectors) => self.vector_size.unwrap_or(-1),
            Some(FieldExistsSource::DocValues) => {
                if self.has_doc_values_skip_index {
                    self.skipper_doc_count.unwrap_or(0)
                } else if self.has_deletions() {
                    -1
                } else if self.has_points {
                    self.points_doc_count.unwrap_or(0)
                } else if self.is_indexed {
                    self.terms_doc_count.unwrap_or(0)
                } else {
                    -1
                }
            }
            // Norms is handled before this is reached, and a field with no
            // source at all is Java's `fieldInfo == null`.
            None | Some(FieldExistsSource::Norms) => -1,
        }
    }
}

/// `FieldExistsQuery`'s `ConstantScoreWeight.count(LeafReaderContext)`, whole.
///
/// ```java
/// if (fieldInfo == null) return 0;
/// if (fieldInfo.hasNorms()) {
///   if (reader.getDocCount(field) == reader.maxDoc()) return reader.numDocs();
///   return super.count(context);
/// }
/// int count = ...;                       // vectors / skipper / points / terms
/// if (count == 0) return 0;
/// else if (count == reader.maxDoc()) return reader.numDocs();
/// else if (count >= 0 && reader.hasDeletions() == false) return count;
/// return super.count(context);
/// ```
///
/// In the last three lines, a leaf where every
/// document has the field answers `numDocs()` (deletions and all), a leaf with
/// no deletions answers the raw count directly, and only the "some documents
/// lack the field *and* some are deleted" case has to intersect the two sets by
/// scanning. `None` is Java's `-1` for that case.
///
/// The **norms** branch has no `count` of its own: Java only shortcuts it when
/// the field is complete, because `getDocCount(field)` there is the *terms*
/// dictionary's count and Java does not treat it as a norms count.
pub fn count_field_exists_leaf(leaf: &FieldExistsLeaf) -> Option<i64> {
    let Some(source) = leaf.source else {
        return Some(0);
    };
    if source == FieldExistsSource::Norms {
        if leaf.terms_doc_count == Some(leaf.max_doc) {
            return Some(i64::from(leaf.num_docs));
        }
        return None;
    }
    let count = leaf.raw_count();
    if count == 0 {
        // One of the sources says the field is not present on this leaf at all.
        Some(0)
    } else if count == leaf.max_doc {
        // Every document (live or deleted) has the field.
        Some(i64::from(leaf.num_docs))
    } else if count >= 0 && !leaf.has_deletions() {
        Some(i64::from(count))
    } else {
        None
    }
}

/// `FieldExistsQuery.rewrite(IndexSearcher)`'s whole-reader decision: `true`
/// when every leaf has the field on every one of its documents, in which case
/// Java returns `MatchAllDocsQuery.INSTANCE`.
///
/// **Two asymmetries of Java's that are reproduced here rather than tidied.**
///
/// 1. The norms branch reads `reader.getDocCount(field)` and `reader.maxDoc()`
///    off the **top-level** `IndexReader` while the vector and doc-values
///    branches read the *leaf*'s -- inside the same per-leaf loop. So a
///    norms-sourced field is decided once, reader-wide, and the per-leaf
///    numbers are never consulted; hence `reader_terms_doc_count`/
///    `reader_max_doc`, which are the only two values a caller has to gather
///    beyond the leaves themselves. (For a single-leaf reader the two
///    coincide, which is presumably why it has survived.)
/// 2. A leaf whose `FieldInfo` is missing breaks the loop with
///    `allReadersRewritable = false`, so a field absent from one segment blocks
///    the rewrite even if every other segment is complete -- correct, since
///    those documents genuinely do not match.
///
/// An **empty** `leaves` rewrites to `MatchAllDocsQuery`, which is Java's own
/// answer (`allReadersRewritable` starts `true` and the loop never runs). A
/// reader with no leaves has no documents, so both queries match nothing.
pub fn field_exists_rewrites_to_match_all_docs(
    leaves: &[FieldExistsLeaf],
    reader_terms_doc_count: Option<i32>,
    reader_max_doc: i32,
) -> bool {
    leaves.iter().all(|leaf| match leaf.source {
        None => false,
        Some(FieldExistsSource::Norms) => field_exists_leaf_is_complete(
            FieldExistsSource::Norms,
            reader_max_doc,
            reader_terms_doc_count,
            None,
            None,
            None,
        ),
        Some(source) => field_exists_leaf_is_complete(
            source,
            leaf.max_doc,
            leaf.terms_doc_count,
            leaf.vector_size,
            leaf.points_doc_count,
            leaf.skipper_doc_count,
        ),
    })
}

// A count ignores boosts. IndexOrDocValues guarantees equivalent matches.
pub(crate) fn unscored_operand(mut c: &crate::query::Clause) -> &crate::query::Clause {
    use crate::query::Clause;
    loop {
        c = match c {
            Clause::ConstantScore(q) => &q.inner,
            Clause::Boost(q) => &q.inner,
            Clause::Extended(e) => match &**e {
                crate::extended_query::ExtendedQuery::IndexOrDocValues(q) => &q.index_query,
                _ => return c,
            },
            _ => return c,
        };
    }
}

/// Whether [`unscored_operand`] of `c` is the index side of an
/// `IndexOrDocValuesQuery`.
fn is_index_or_doc_values(mut c: &crate::query::Clause) -> bool {
    use crate::query::Clause;
    loop {
        c = match c {
            Clause::ConstantScore(q) => &q.inner,
            Clause::Boost(q) => &q.inner,
            Clause::Extended(e) => {
                return matches!(
                    **e,
                    crate::extended_query::ExtendedQuery::IndexOrDocValues(_)
                )
            }
            _ => return false,
        };
    }
}

/// Each plane holds one binary digit of every document's match count.
/// Reuse the operand for carries. A new digit is needed only at powers
/// of two, so N operands need floor(log2(N)) + 1 planes and one scratch.
#[derive(Default)]
struct MatchCounts {
    planes: smallvec::SmallVec<[Vec<u64>; 4]>,
}

impl MatchCounts {
    fn add(&mut self, bits: FixedBitSet, ordinal: usize) {
        let len = bits.len();
        let mut carry = bits.into_words();
        for plane in &mut self.planes {
            for (digit, incoming) in plane.iter_mut().zip(&mut carry) {
                let next = *digit & *incoming;
                *digit ^= *incoming;
                *incoming = next;
            }
        }
        if ordinal.is_power_of_two() {
            self.planes.push(carry);
        } else {
            crate::bit_set_pool::give(FixedBitSet::from_words(carry, len));
        }
    }

    /// Compare from low to high. Below the lowest set bit of K all
    /// counts qualify. That bit must be set, then each higher digit
    /// either requires both (K bit 1) or accepts either (K bit 0).
    fn at_least(self, len: usize, mut k: usize) -> Option<FixedBitSet> {
        let mut result: Option<FixedBitSet> = None;
        for words in self.planes {
            let plane = FixedBitSet::from_words(words, len);
            if let Some(ref mut bits) = result {
                if k & 1 == 1 {
                    bits.and(&plane);
                } else {
                    bits.or(&plane);
                }
            } else if k & 1 == 1 {
                result = Some(plane);
                k >>= 1;
                continue;
            }
            crate::bit_set_pool::give(plane);
            k >>= 1;
        }
        result
    }
}

/// The most a count may hold in segment-sized bit sets at once. Lucene builds
/// one `FixedBitSet(maxDoc)` per dense range operand; this bounds the whole
/// plan instead, so a segment of tens of millions of documents still counts
/// by bit sets and only one far larger falls back to the scorer.
const COUNT_BITMAP_BYTES: usize = 16 << 20;

/// A two-term count walks its lead with `advance` only while the lead holds
/// fewer than one document in this many of the segment; past that, windows
/// over both lists are cheaper, whatever the other list's length. Lucene
/// leap-frogs any lead under one in 32 (`DenseConjunctionBulkScorer`'s
/// threshold); swept on 1M and 10M documents, 1 to 32 segments, with and
/// without deletions, 256 was within 3% of the best cut-off on average and
/// 32 took up to 4x longer than windows for leads of 1% to 3%.
const WALK_LEAD_SHARE: i64 = 256;

/// Whether a two-term count walks a lead of `lead` documents in a segment
/// of `max` documents instead of counting windows over both lists.
fn walks_lead(lead: i32, max: i32) -> bool {
    i64::from(lead) * WALK_LEAD_SHARE < i64::from(max)
}

/// Whether `bitmaps` bit sets over `max` documents fit [`COUNT_BITMAP_BYTES`].
fn bitmaps_fit(max: i32, bitmaps: usize) -> bool {
    usize::try_from(max)
        .map(|m| m.div_ceil(8).saturating_mul(bitmaps))
        .is_ok_and(|bytes| bytes <= COUNT_BITMAP_BYTES)
}

/// A lone prefix, wildcard, regexp or term-set clause whose postings
/// outnumber the segment's bit-set words: every expanded term's documents
/// ORed into one bit set (`DocIdSetBuilder`) and counted by popcount, instead
/// of a document-at-a-time union of up to 16 iterators.
fn multi_term_union(
    seg: &crate::multi_segment::OpenSegment<'_>,
    max: i32,
    query: &crate::query::BooleanQuery,
) -> Result<Option<u64>> {
    use crate::collector::ScoringCollector;
    let clause = match (
        query.must.as_slice(),
        query.filter.as_slice(),
        query.should.as_slice(),
        query.must_not.as_slice(),
    ) {
        ([c], [], [], []) | ([], [c], [], []) => c,
        ([], [], [c], []) if query.minimum_should_match <= 1 => c,
        _ => return Ok(None),
    };
    let clause = unscored_operand(clause);
    if !is_multi_term(clause) || !bitmaps_fit(max, 1) {
        return Ok(None);
    }
    let Some(doc_in) = seg.doc_in else {
        return Ok(None);
    };
    let Some((field, terms, total_doc_freq)) = crate::expanded_terms(seg.fields, clause, true)?
    else {
        return Ok(None);
    };
    // A term on every document runs alone (`collect_expansion`): it matches
    // every live document.
    if terms.len() == 1 && total_doc_freq == i64::from(max) {
        return Ok(u64::try_from(count_match_all_docs(max, seg.live_docs)).ok());
    }
    if terms.len() < 2 || total_doc_freq < i64::from(max / 64) {
        return Ok(None);
    }
    let Some(field_terms) = seg.fields.field(&field) else {
        return Ok(None);
    };
    struct Count(u64);
    impl ScoringCollector for Count {
        fn collect(&mut self, _doc: i32, _score: f32) {
            self.0 = self.0.saturating_add(1);
        }
        fn score_mode(&self) -> crate::collector::ScoreMode {
            crate::collector::ScoreMode::CompleteNoScores
        }
        fn add_hits(&mut self, n: u64) -> bool {
            self.0 = self.0.saturating_add(n);
            true
        }
    }
    let mut count = Count(0);
    crate::exec::multi_term::bitset_constant_score_union(
        field_terms,
        &terms,
        total_doc_freq,
        doc_in,
        seg.live_docs,
        max,
        &mut count,
    )?;
    Ok(Some(count.0))
}

#[cfg(test)]
thread_local! {
    /// Segments [`count_boolean`] answered for a segment count on this
    /// thread, for tests.
    pub(crate) static PLANNED_COUNTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Two-term counts that walked their lead instead of counting windows.
    pub(crate) static WALKED_PAIRS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn is_multi_term(clause: &crate::query::Clause) -> bool {
    matches!(
        clause,
        crate::query::Clause::Prefix(_)
            | crate::query::Clause::Wildcard(_)
            | crate::query::Clause::Regexp(_)
            | crate::query::Clause::TermInSet(_)
    )
}

/// Plan before materializing so a sparse last clause can still lead the
/// normal scorer. AND and OR keep their two-set path.
fn dense_boolean(
    seg: &crate::multi_segment::OpenSegment<'_>,
    max: i32,
    query: &crate::query::BooleanQuery,
) -> Result<Option<u64>> {
    use crate::points_query::pack_i64;
    use crate::query::Clause;
    use lucene_codecs::blocktree::{FieldTerms, SeekedTerm};
    use lucene_codecs::postings::PostingsFlags;

    let optional = query.must.is_empty() && query.filter.is_empty();
    // Required clauses form the positive set. Subtract prohibited
    // clauses only after that set exists. Pure negatives and disjunctions
    // with exclusions keep their usual scorer semantics.
    if optional && !query.must_not.is_empty() {
        return Ok(None);
    }
    let required = query.must.len() + query.filter.len();
    let k = query.minimum_should_match;
    if k > query.should.len() || (!optional && (!query.should.is_empty() || k != 0)) {
        return Ok(None);
    }
    let union = optional && k <= 1;
    let threshold = k > 1 && k < query.should.len();
    // The accumulator and the operand being folded in, plus the counter
    // planes and their scratch set for an intermediate minimum.
    let clause_count = required + query.should.len() + query.must_not.len();
    let bitmaps = if threshold {
        (usize::BITS - clause_count.leading_zeros()) as usize + 2
    } else {
        2
    };
    if !bitmaps_fit(max, bitmaps) {
        return Ok(None);
    }
    let clauses = query
        .must
        .iter()
        .chain(&query.filter)
        .chain(&query.should)
        .chain(&query.must_not);
    let mut check = clauses.clone();
    let (Some(a), Some(b)) = (check.next(), check.next()) else {
        return Ok(None);
    };
    // Keep the existing sparse cursor and windowed two-term shortcuts.
    let pair = check.next().is_none();
    if pair && k <= 1 {
        match (unscored_operand(a), unscored_operand(b)) {
            (Clause::PointsRange(_), Clause::PointsRange(_)) => {}
            (Clause::PointsRange(_), Clause::Term(_))
            | (Clause::Term(_), Clause::PointsRange(_))
                if union => {}
            // A multi-term operand is otherwise a doc-at-a-time union of
            // its terms under the conjunction or disjunction.
            (a, b) if is_multi_term(a) || is_multi_term(b) => {}
            _ => return Ok(None),
        }
    }
    enum Leg<'a> {
        Range(
            &'a crate::points_query::PointsInput<'a>,
            i32,
            &'a lucene_codecs::points::PointsField,
            [u8; 8],
            [u8; 8],
            i64,
        ),
        Term(&'a FieldTerms, SeekedTerm, &'a DocInput<'a>),
        MultiTerm(&'a FieldTerms, Vec<(Vec<u8>, SeekedTerm)>, &'a DocInput<'a>),
    }
    let mut plan = smallvec::SmallVec::<[Leg<'_>; 3]>::new();
    for clause in clauses {
        lucene_util::memory::checkpoint()?;
        let leg = match unscored_operand(clause) {
            Clause::PointsRange(q) => {
                let Some(points) = seg.points else {
                    return Ok(None);
                };
                let Some(number) = points.field_number(&q.field) else {
                    return Ok(None);
                };
                let Some(info) = points.reader.field(number) else {
                    return Ok(None);
                };
                if info.num_dims != 1 || info.bytes_per_dim != 8 || q.min > q.max {
                    return Ok(None);
                }
                let lo = pack_i64(q.min);
                let hi = pack_i64(q.max);
                let estimate = points.reader.estimate_range_point_count(number, &lo, &hi)?;
                if estimate <= i64::from(max >> 7) {
                    // A negative cannot supply candidates. Either required
                    // operand can lead an AND, regardless of clause order.
                    if pair && !optional && plan.len() < required {
                        let other = if plan.is_empty() { b } else { a };
                        return crate::exec::ranges::probe_range(
                            seg,
                            number,
                            &lo,
                            &hi,
                            other,
                            !query.must_not.is_empty(),
                        );
                    }
                    return Ok(None);
                }
                Leg::Range(points, number, info, lo, hi, estimate)
            }
            Clause::Term(t) => {
                let (Some(field), Some(input)) = (seg.fields.field(&t.field), seg.doc_in) else {
                    return Ok(None);
                };
                let Some(state) = field.seek_term_state(&t.term)? else {
                    return Ok(None);
                };
                if state.stats.doc_freq <= max >> 7 {
                    return Ok(None);
                }
                Leg::Term(field, state, input)
            }
            c if is_multi_term(c) => {
                let Some(input) = seg.doc_in else {
                    return Ok(None);
                };
                let Some((name, terms, total_doc_freq)) =
                    crate::expanded_terms(seg.fields, c, true)?
                else {
                    return Ok(None);
                };
                let Some(field) = seg.fields.field(&name) else {
                    return Ok(None);
                };
                // Bounded like a term leg: a sparse union leads the scorer.
                if total_doc_freq <= i64::from(max >> 7) {
                    return Ok(None);
                }
                Leg::MultiTerm(field, terms, input)
            }
            _ => return Ok(None),
        };
        plan.push(leg);
    }
    let len = max as usize;
    let mut acc: Option<FixedBitSet> = None;
    let mut counts = MatchCounts::default();
    for (ordinal, leg) in (1..).zip(plan) {
        lucene_util::memory::checkpoint()?;
        let bits = match leg {
            Leg::Range(points, number, info, lo, hi, estimate) => {
                let words = crate::exec::ranges::materialize_range(
                    points, number, info, max, &lo, &hi, estimate, seg.cache,
                )?;
                FixedBitSet::from_words(words, len)
            }
            Leg::Term(field, state, input) => {
                let pe = |e| crate::Error::from(lucene_codecs::blocktree::Error::Postings(e));
                let mut docs = field.lazy_postings_for(&state, input, PostingsFlags::DocsOnly)?;
                let mut words = crate::bit_set_pool::take(len)
                    .unwrap_or_else(|| FixedBitSet::new(len))
                    .into_words();
                docs.next_doc().map_err(pe)?;
                let mut base = 0i32;
                for window in words.chunks_mut(64) {
                    lucene_util::memory::checkpoint()?;
                    let end = base.saturating_add(4096).min(max);
                    docs.into_window(base, end, window).map_err(pe)?;
                    base = end;
                }
                FixedBitSet::from_words(words, len)
            }
            Leg::MultiTerm(field, terms, input) => FixedBitSet::from_words(
                crate::exec::multi_term::union_words(field, &terms, input, max)?,
                len,
            ),
        };
        if threshold {
            counts.add(bits, ordinal);
        } else if let Some(set) = &mut acc {
            if union {
                set.or(&bits);
            } else if !optional && ordinal > required {
                set.and_not(&bits);
            } else {
                set.and(&bits);
            }
            crate::bit_set_pool::give(bits);
        } else {
            acc = Some(bits);
        }
    }
    if threshold {
        acc = counts.at_least(len, k);
    }
    let Some(set) = acc else { return Ok(None) };
    let count = seg.live_docs.map_or_else(
        || set.cardinality(),
        |live| FixedBitSet::intersection_count(&set, live),
    );
    crate::bit_set_pool::give(set);
    Ok(Some(count as u64))
}

/// Exact Boolean counts, with sparse cursors and bit windows for term pairs.
pub(crate) fn count_boolean(
    seg: &crate::multi_segment::OpenSegment<'_>,
    query: &crate::query::BooleanQuery,
) -> Result<Option<u64>> {
    use crate::doc_value_query::{plan_index_or_doc_values, IndexOrDocValuesPlan};
    use crate::exec::ranges::{dense_range_words, forward_range_words};
    use crate::points_query::pack_i64;
    use crate::query::Clause;
    use lucene_codecs::postings::PostingsFlags;

    let Some(max) = seg.max_doc else {
        return Ok(None);
    };
    if seg
        .live_docs
        .is_some_and(|live| Some(live.len()) != usize::try_from(max).ok())
    {
        return Ok(None);
    }
    if max < 1024 || seg.reader.is_some_and(|r| r.simpletext.is_some()) {
        return Ok(None);
    }
    if let Some(count) = multi_term_union(seg, max, query)? {
        return Ok(Some(count));
    }
    if let Some(count) = dense_boolean(seg, max, query)? {
        return Ok(Some(count));
    }
    enum Op {
        And,
        Or,
        Exclude,
    }
    let (left, right, op) = match (
        query.must.as_slice(),
        query.filter.as_slice(),
        query.should.as_slice(),
        query.must_not.as_slice(),
        query.minimum_should_match,
    ) {
        ([a, b], [], [], [], 0) | ([], [a, b], [], [], 0) | ([a], [b], [], [], 0) => {
            (a, b, Op::And)
        }
        ([], [], [a, b], [], 0 | 1) => (a, b, Op::Or),
        ([a], [], [], [b], 0) | ([], [a], [], [b], 0) => (a, b, Op::Exclude),
        _ => return Ok(None),
    };
    let has_doc_values = is_index_or_doc_values(left) || is_index_or_doc_values(right);
    let (left, right) = (unscored_operand(left), unscored_operand(right));
    let Some(input) = seg.doc_in else {
        return Ok(None);
    };
    let (term, other) = match (left, right) {
        (Clause::Term(t), b) => (t, b),
        (a, Clause::Term(t)) if matches!(op, Op::And) => (t, a),
        _ => return Ok(None),
    };
    let seek = |t: &TermQuery| -> Result<_> {
        let Some(field) = seg.fields.field(&t.field) else {
            return Ok(None);
        };
        let Some(state) = field.seek_term_state(&t.term)? else {
            return Ok(None);
        };
        Ok(Some((field, state)))
    };
    let Some((field, state)) = seek(term)? else {
        return Ok(None);
    };
    let pe = |e| crate::Error::from(lucene_codecs::blocktree::Error::Postings(e));
    let mut a = field.lazy_postings_for(&state, input, PostingsFlags::DocsOnly)?;
    // Borrow the second cursor in place. Each cursor owns several KiB
    // of block scratch, so avoid moving it through an Option.
    let mut second_cursor;
    let mut range = None;
    enum Right<'a, 'b> {
        Term(&'a mut lucene_codecs::postings::LazyDocsCursor<'b>),
        Range(&'a [u64]),
    }
    let mut rhs = match other {
        Clause::Term(t) => {
            let Some((other_field, other_state)) = seek(t)? else {
                return Ok(None);
            };
            second_cursor =
                other_field.lazy_postings_for(&other_state, input, PostingsFlags::DocsOnly)?;
            let left_df = state.stats.doc_freq;
            let right_df = other_state.stats.doc_freq;
            // With a live mask, docFreq cannot supply either operand. A rare
            // list that bounds the matches leads; two rare ones are merged
            // for their union. Past a rare lead, windows are cheaper.
            if let Some(live) = seg.live_docs {
                let lead = match op {
                    Op::And => left_df.min(right_df),
                    Op::Or => left_df.max(right_df),
                    Op::Exclude => left_df,
                };
                if walks_lead(lead, max) {
                    #[cfg(test)]
                    WALKED_PAIRS.with(|n| n.set(n.get() + 1));
                    let mut x = a.next_doc().map_err(pe)?;
                    let mut y = second_cursor.next_doc().map_err(pe)?;
                    let mut total = 0u64;
                    let mut steps = 0u32;
                    loop {
                        let doc = match op {
                            Op::And => x.max(y),
                            Op::Or => x.min(y),
                            Op::Exclude => x,
                        };
                        if doc >= max {
                            break;
                        }
                        if steps & 1023 == 0 {
                            lucene_util::memory::checkpoint()?;
                        }
                        steps = steps.wrapping_add(1);
                        if x < doc {
                            x = a.advance(doc).map_err(pe)?;
                        }
                        if y < doc {
                            y = second_cursor.advance(doc).map_err(pe)?;
                        }
                        let matched = match op {
                            Op::And => x == y,
                            Op::Or => true,
                            Op::Exclude => y != doc,
                        };
                        if matched && live.get_doc(doc) {
                            total = total.saturating_add(1);
                        }
                        if x == doc {
                            x = a.next_doc().map_err(pe)?;
                        }
                        if y == doc {
                            y = second_cursor.next_doc().map_err(pe)?;
                        }
                    }
                    return Ok(Some(total));
                }
            } else if walks_lead(left_df.min(right_df), max) {
                // Without deletions docFreq is exact. One intersection suffices
                // even for union and difference. Always advance the lagging list.
                #[cfg(test)]
                WALKED_PAIRS.with(|n| n.set(n.get() + 1));
                let mut x = a.next_doc().map_err(pe)?;
                let mut y = second_cursor.next_doc().map_err(pe)?;
                let mut common = 0u64;
                let mut steps = 0u32;
                while x < max && y < max {
                    if steps & 1023 == 0 {
                        lucene_util::memory::checkpoint()?;
                    }
                    steps = steps.wrapping_add(1);
                    match x.cmp(&y) {
                        std::cmp::Ordering::Less => x = a.advance(y).map_err(pe)?,
                        std::cmp::Ordering::Greater => y = second_cursor.advance(x).map_err(pe)?,
                        std::cmp::Ordering::Equal => {
                            common = common.saturating_add(1);
                            x = a.next_doc().map_err(pe)?;
                            y = second_cursor.next_doc().map_err(pe)?;
                        }
                    }
                }
                let left = u64::try_from(left_df).unwrap_or_default();
                let right = u64::try_from(right_df).unwrap_or_default();
                return Ok(Some(match op {
                    Op::And => common,
                    Op::Or => left.saturating_add(right).saturating_sub(common),
                    Op::Exclude => left.saturating_sub(common),
                }));
            }
            second_cursor.next_doc().map_err(pe)?;
            Right::Term(&mut second_cursor)
        }
        // One temporary range set. A sparse range on a large segment leads
        // the regular scorer instead (checked below).
        Clause::PointsRange(q) if matches!(op, Op::And) && bitmaps_fit(max, 1) => {
            let Some(points) = seg.points else {
                return Ok(None);
            };
            let Some(number) = points.field_number(&q.field) else {
                return Ok(None);
            };
            let Some(info) = points.reader.field(number) else {
                return Ok(None);
            };
            if info.num_dims != 1 || info.bytes_per_dim != 8 || q.min > q.max {
                return Ok(None);
            }
            let lo = pack_i64(q.min);
            let hi = pack_i64(q.max);
            // `IndexOrDocValuesQuery`'s choice: a term far rarer than the
            // range reads the range's doc values at its own documents.
            if has_doc_values && state.stats.doc_freq < max / 32 {
                let points = points.reader.estimate_range_point_count(number, &lo, &hi)?;
                let cost = crate::points_query::estimate_doc_count(
                    points,
                    info.point_count,
                    info.doc_count,
                );
                if plan_index_or_doc_values(Some(cost), i64::from(state.stats.doc_freq))
                    == IndexOrDocValuesPlan::DocValues
                {
                    return Ok(None);
                }
            }
            // Up to 32 KiB of bits costs little whatever the range matches.
            // Past that, a range matching a few documents leads the scorer,
            // which advances the term to each of them, instead of a bit per
            // document and a pass over the term's postings.
            if max > 262_144
                && points.reader.estimate_range_point_count(number, &lo, &hi)?
                    <= i64::from(max >> 7)
            {
                return Ok(None);
            }
            if state.stats.doc_freq < max / 32 {
                // Probe only the term's documents. Duplicate point values
                // collapse to one bit before the intersection.
                let bits = forward_range_words(points, number, info, max as usize, &lo, &hi)?;
                let mut total = 0u64;
                let mut doc = a.next_doc().map_err(pe)?;
                let mut visited = 0u32;
                while doc < max {
                    visited = visited.wrapping_add(1);
                    if visited & 1023 == 1 {
                        lucene_util::memory::checkpoint()?;
                    }
                    let id = doc as usize;
                    if seg.live_docs.is_none_or(|live| live.get_doc(doc)) {
                        total = total.saturating_add((bits[id >> 6] >> (id & 63)) & 1);
                    }
                    doc = a.next_doc().map_err(pe)?;
                }
                crate::bit_set_pool::give(FixedBitSet::from_words(bits, max as usize));
                return Ok(Some(total));
            }
            let Some(bits) = dense_range_words(points, number, info, max, &lo, &hi)? else {
                return Ok(None);
            };
            Right::Range(range.insert(bits))
        }
        _ => return Ok(None),
    };
    a.next_doc().map_err(pe)?;
    let mut total = 0u64;
    let mut base = 0i32;
    while base < max {
        lucene_util::memory::checkpoint()?;
        let end = base.saturating_add(4096).min(max);
        let mut first = [0u64; 64];
        let mut second = [0u64; 64];
        a.into_window(base, end, &mut first).map_err(pe)?;
        let words = match &mut rhs {
            Right::Term(c) => {
                c.into_window(base, end, &mut second).map_err(pe)?;
                &second[..]
            }
            Right::Range(bits) => &bits[(base as usize >> 6)..],
        };
        // At most 64 words per window and one bit per matching document.
        let pairs = first.iter().zip(words);
        let count: u32 = if let Some(live) = seg.live_docs {
            let mask = &live.words()[base as usize >> 6..];
            pairs
                .zip(mask)
                .map(|((&x, &y), &visible)| {
                    let matched = match op {
                        Op::And => x & y,
                        Op::Or => x | y,
                        Op::Exclude => x & !y,
                    };
                    (matched & visible).count_ones()
                })
                .sum()
        } else {
            match op {
                Op::And => pairs.map(|(x, y)| (x & y).count_ones()).sum(),
                Op::Or => pairs.map(|(x, y)| (x | y).count_ones()).sum(),
                Op::Exclude => pairs.map(|(x, y)| (x & !y).count_ones()).sum(),
            }
        };
        total = total.saturating_add(u64::from(count));
        base = end;
    }
    if let Some(bits) = range {
        crate::bit_set_pool::give(FixedBitSet::from_words(bits, max as usize));
    }
    Ok(Some(total))
}

#[cfg(test)]
mod tests;
