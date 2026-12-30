//! A span near over terms (`SpanNearQuery`), or a disjunction of them
//! (`SpanOrQuery`), as one scorer, each distinct term read once.
//!
//! Lucene gives every mention of a term its own `TermSpans`, so a term two
//! nears share is decoded twice. Here every mention reads the same cursor. No
//! near leaps ahead with it: a cursor only moves to the document the whole
//! disjunction is trying, and a near that has a term past that document
//! reports how far (its *bound*). The next document tried is the smallest
//! bound, before which no near can match.
//!
//! When the union walks its own documents one after another (it leads), its
//! frequent terms are not stepped a document at a time at all: a second,
//! documents-only cursor of each marks a window of documents in a bit set, and
//! ANDing and ORing those gives the documents to read positions in, without a
//! hard-to-predict branch per document and term. A window is read whole, so a
//! long jump past the loaded one (a much rarer clause leads) goes to the
//! cursors, which skip as Lucene's `TermSpans` do. A jump that the densest
//! term's skip data could not skip (within one of its postings blocks) still
//! reads a window: the cursors would decode the same documents.
//!
//! The documents, the frequency and the order its terms are added in are
//! `SpanOrQuery`'s: the matches of the nears on the document, merged by
//! `(startPosition, endPosition)`.

use lucene_codecs::blocktree::{FieldTerms, SeekedTerm};
use lucene_codecs::postings::{DocInput, LazyDocsCursor, PostingsFlags, BLOCK_SIZE};
use lucene_util::fixed_bit_set::next_set_bit_in_words;

use super::span::{near, ordered_terms_freq, ordered_terms_walk, LeafPositions};
use super::{LeafContext, NO_MORE_DOCS};
use crate::spans::{terms_positions_cost, SpanNode, Spans};
use crate::Result;

/// One near over terms.
struct Near {
    /// Its terms' cursors, in clause order.
    clauses: Vec<usize>,
    /// The same, the rarest first.
    by_cost: Vec<usize>,
    slop: i64,
    in_order: bool,
    /// No document from the one last tried up to `bound` holds every term.
    bound: i32,
    /// Whether every term is on `bound`.
    on: bool,
}

impl Near {
    /// The matches of an unordered near in the document the leaves were read
    /// for, appended to `out`.
    fn unordered(
        &self,
        leaves: &[Leaf<'_>],
        pairs: &mut Vec<Vec<(i32, i32)>>,
        out: &mut Vec<(i32, i32, i64)>,
    ) {
        pairs.resize_with(pairs.len().max(self.clauses.len()), Vec::new);
        for (&i, spans) in self.clauses.iter().zip(pairs.iter_mut()) {
            spans.clear();
            spans.extend(leaves[i].pos.iter().map(|&p| (p, p.saturating_add(1))));
        }
        near(&pairs[..self.clauses.len()], self.slop, false, out);
    }
}

/// One distinct term.
struct Leaf<'a> {
    positions: LeafPositions<'a>,
    doc: i32,
    /// Its positions in the document `pos_doc`.
    pos: Vec<i32>,
    pos_doc: i32,
}

impl Leaf<'_> {
    /// Reads the positions in `doc`, once however many nears ask.
    fn read(&mut self, doc: i32) -> Result<()> {
        if self.pos_doc != doc {
            self.pos_doc = doc;
            self.pos.clear();
            if self.doc < doc {
                self.doc = self.positions.advance(doc)?;
            }
            self.positions.positions_at(doc, &mut self.pos)?;
        }
        Ok(())
    }
}

impl AsRef<[i32]> for Leaf<'_> {
    fn as_ref(&self) -> &[i32] {
        &self.pos
    }
}

/// 64-bit words in a window.
const WORDS: usize = 64;
/// Documents in a window, as `BooleanScorer`'s.
const WINDOW: i32 = 4096;
/// Windows read every document of every term; cursors skip in the frequent
/// ones. Windows are used unless some term is this many times as frequent as
/// the nears' rarest terms together.
const SKEW: i64 = 32;

type Bits = [u64; WORDS];

#[cfg(test)]
crate::work_budget::counter!(WINDOW_LOADS);
#[cfg(test)]
crate::work_budget::counter!(CURSOR_SEEKS);

/// The window mode's state.
struct Windows<'a> {
    /// Each leaf's term, its documents opened from it on the first window.
    terms: Vec<(&'a FieldTerms, SeekedTerm)>,
    doc_in: &'a DocInput<'a>,
    /// Each leaf's documents, and the one its cursor is on.
    docs: Vec<(LazyDocsCursor<'a>, i32)>,
    leaf_bits: Vec<Bits>,
    /// The documents of the window that hold every term of each near.
    near_bits: Vec<Bits>,
    any: Bits,
    /// The window is `[base, end)`.
    base: i32,
    end: i32,
    /// The longest jump that stays within one postings block of the densest
    /// term: no skip data passes over it.
    short_jump: i32,
}

impl Windows<'_> {
    /// Marks the first window at or after `target` that is not empty of
    /// every term; `false` when there is none.
    fn load(&mut self, target: i32, nears: &[Near]) -> Result<bool> {
        #[cfg(test)]
        WINDOW_LOADS.add(1);
        if self.docs.is_empty() {
            for (terms, state) in &self.terms {
                let cursor =
                    terms.lazy_postings_for(state, self.doc_in, PostingsFlags::DocsOnly)?;
                self.docs.push((cursor, -1));
            }
        }
        let mut base = NO_MORE_DOCS;
        for (cursor, doc) in &mut self.docs {
            if *doc < target {
                *doc = cursor.advance(target)?;
            }
            base = base.min(*doc);
        }
        if base == NO_MORE_DOCS {
            return Ok(false);
        }
        self.base = base;
        self.end = base.saturating_add(WINDOW);
        for ((cursor, doc), bits) in self.docs.iter_mut().zip(&mut self.leaf_bits) {
            *bits = [0; WORDS];
            if *doc < self.end {
                *doc = cursor.into_window(base, self.end, bits)?;
            }
        }
        self.any = [0; WORDS];
        for (n, bits) in nears.iter().zip(&mut self.near_bits) {
            *bits = [u64::MAX; WORDS];
            for &i in &n.clauses {
                for (b, l) in bits.iter_mut().zip(&self.leaf_bits[i]) {
                    *b &= l;
                }
            }
            for (a, b) in self.any.iter_mut().zip(bits.iter()) {
                *a |= b;
            }
        }
        Ok(true)
    }

    /// Whether near `at` has every term in `doc`, a document of the window.
    fn on(&self, at: usize, doc: i32) -> bool {
        let bit = doc.wrapping_sub(self.base) as u32 as usize;
        (self.near_bits[at][(bit >> 6) & (WORDS - 1)] >> (bit & 63)) & 1 == 1
    }

    /// [`NearUnion::seek`].
    fn seek(&mut self, mut target: i32, nears: &[Near]) -> Result<i32> {
        loop {
            if target < self.end {
                let from = target.saturating_sub(self.base).max(0) as usize;
                if let Some(bit) = next_set_bit_in_words(&self.any, from) {
                    return Ok(self.base.saturating_add(bit as i32));
                }
                target = self.end;
            }
            if target == NO_MORE_DOCS || !self.load(target, nears)? {
                return Ok(NO_MORE_DOCS);
            }
            target = self.base;
        }
    }
}

/// Documents a postings block of a term in `most` of `max_doc` documents
/// spans, on average.
fn short_jump(max_doc: Option<i32>, most: Option<i64>) -> i32 {
    let (Some(max_doc), Some(most)) = (max_doc, most) else {
        return 0;
    };
    let span = i64::from(BLOCK_SIZE).saturating_mul(i64::from(max_doc)) / most.max(1);
    i32::try_from(span).unwrap_or(i32::MAX)
}

/// See the module documentation.
pub(crate) struct NearUnion<'a> {
    leaves: Vec<Leaf<'a>>,
    nears: Vec<Near>,
    windows: Option<Windows<'a>>,
    /// Whether `doc` was found in the loaded window, so the window's bits say
    /// which nears have every term on it.
    in_window: bool,
    /// Whether the frequency is asked for, or only whether a near matches.
    scored: bool,
    doc: i32,
    freq: f32,
    /// `(start, end, width)` of each match, where nears are merged.
    matches: Vec<(i32, i32, i64)>,
    pairs: Vec<Vec<(i32, i32)>>,
    cost: i64,
    match_cost: f32,
}

impl<'a> NearUnion<'a> {
    /// `q`'s scorer when `q` is a near over terms, or a disjunction of them,
    /// that this segment has terms for, none of whose equal spans can differ in width
    /// (the order Lucene adds those in is its heap's). `None` for any other
    /// query, whatever it matches.
    pub(crate) fn of(ctx: &LeafContext<'a>, q: &SpanNode, scored: bool) -> Result<Option<Self>> {
        let clauses = match q {
            SpanNode::Or { clauses } => clauses.as_slice(),
            // One ordered near of more terms reads less through its own spans,
            // which stop a document at the first term that runs out.
            SpanNode::Near {
                clauses, in_order, ..
            } if !in_order || clauses.len() == 2 => std::slice::from_ref(q),
            _ => return Ok(None),
        };
        let Some(pos_in) = ctx.pos_in else {
            return Ok(None);
        };
        let mut keys: Vec<(&str, &[u8])> = Vec::new();
        let mut shape = None;
        let mut nears = Vec::with_capacity(clauses.len());
        for c in clauses {
            let SpanNode::Near {
                clauses: terms,
                slop,
                in_order,
            } = c
            else {
                return Ok(None);
            };
            // An ordered near's width is its span's less one position a term.
            let this = (*in_order, if *in_order { terms.len() } else { 0 });
            if terms.len() < 2 || *shape.get_or_insert(this) != this {
                return Ok(None);
            }
            let mut ids = Vec::with_capacity(terms.len());
            for t in terms {
                let SpanNode::Term { field, term } = t else {
                    return Ok(None);
                };
                let key = (field.as_str(), term.as_slice());
                let id = keys.iter().position(|k| *k == key).unwrap_or_else(|| {
                    keys.push(key);
                    keys.len().saturating_sub(1)
                });
                ids.push(id);
            }
            nears.push(Near {
                by_cost: ids.clone(),
                clauses: ids,
                slop: i64::from(*slop),
                in_order: *in_order,
                bound: -1,
                on: false,
            });
        }

        // Each term is sought once, as `TermStates` does; its positions and
        // documents are opened from what the seek found.
        let mut found = Vec::with_capacity(keys.len());
        for (field, term) in &keys {
            let Some(terms) = ctx.fields.field(field) else {
                return Ok(None);
            };
            if !terms.index_options().subsumes_positions() {
                return Ok(None);
            }
            found.push((terms, terms.seek_term_state(term)?));
        }
        let stats: Vec<_> = found.iter().map(|(_, s)| s.map(|s| s.stats)).collect();
        // A near without one of its terms here has no spans.
        nears.retain(|n| n.clauses.iter().all(|&i| stats[i].is_some()));
        if nears.is_empty() {
            return Ok(None);
        }

        let mut named = vec![false; keys.len()];
        // `SpanOrQuery`'s cost and `asTwoPhaseIterator().matchCost()`.
        let (mut cost, mut sum_match, mut sum_cost) = (0i64, 0f32, 0i64);
        for n in &mut nears {
            let doc_freq = |i: &usize| stats[*i].as_ref().map_or(0, |s| i64::from(s.doc_freq));
            n.by_cost.sort_by_key(doc_freq);
            let near_cost = n.by_cost.first().map_or(0, doc_freq);
            let near_match = n
                .clauses
                .iter()
                .filter_map(|&i| stats[i].as_ref())
                .fold(0f32, |acc, s| acc + terms_positions_cost(s));
            cost = cost.wrapping_add(near_cost);
            sum_match += near_match * near_cost.max(1) as f32;
            sum_cost = sum_cost.wrapping_add(near_cost.max(1));
            for &i in &n.clauses {
                named[i] = true;
            }
        }
        let mut leaves = Vec::with_capacity(keys.len());
        for (((field, term), &named), (terms, state)) in keys.iter().zip(&named).zip(&found) {
            leaves.push(Leaf {
                positions: match (named, state, ctx.doc_in) {
                    (false, _, _) | (_, None, _) => LeafPositions::Absent,
                    (true, Some(state), Some(doc_in)) => LeafPositions::Lazy(Box::new(
                        terms.lazy_positions_for(state, doc_in, pos_in)?,
                    )),
                    // No `.doc` file: every term is in one document.
                    (true, Some(_), None) => LeafPositions::open(ctx, pos_in, field, term)?,
                },
                doc: -1,
                pos: Vec::new(),
                pos_doc: -1,
            });
        }
        let most = stats
            .iter()
            .zip(&named)
            .filter(|(_, &named)| named)
            .filter_map(|(s, _)| s.as_ref())
            .map(|s| i64::from(s.doc_freq))
            .max();
        // Every term of the nears kept, and a `.doc` file to read windows of.
        let terms: Option<Vec<_>> = found
            .iter()
            .zip(&named)
            .map(|((terms, state), &named)| state.filter(|_| named).map(|s| (*terms, s)))
            .collect();
        let windows = match (terms, ctx.doc_in) {
            (Some(terms), Some(doc_in)) if most.is_some_and(|m| m <= cost.saturating_mul(SKEW)) => {
                Some(Windows {
                    leaf_bits: vec![[0; WORDS]; terms.len()],
                    docs: Vec::with_capacity(terms.len()),
                    terms,
                    doc_in,
                    near_bits: vec![[0; WORDS]; nears.len()],
                    any: [0; WORDS],
                    base: 0,
                    end: 0,
                    short_jump: short_jump(ctx.max_doc, most),
                })
            }
            _ => None,
        };
        Ok(Some(NearUnion {
            windows,
            in_window: false,
            scored,
            leaves,
            nears,
            doc: -1,
            freq: 0.0,
            matches: Vec::new(),
            pairs: Vec::new(),
            cost,
            match_cost: sum_match / sum_cost as f32,
        }))
    }

    /// The first document at or after `target` that holds every term of some
    /// near. `walk` is set when the caller asks for the next document
    /// (`nextDoc`, as a lead does), not a target: only then may a new window
    /// be read.
    fn seek(&mut self, target: i32, walk: bool) -> Result<i32> {
        if let Some(w) = &mut self.windows {
            if walk || target < w.end || target.saturating_sub(self.doc) <= w.short_jump {
                self.in_window = true;
                self.doc = w.seek(target, &self.nears)?;
                return Ok(self.doc);
            }
        }
        self.in_window = false;
        self.seek_cursors(target)
    }

    /// [`Self::seek`] with each term's own cursor, as `SpanOrQuery` over
    /// `SpanNearQuery`s does.
    fn seek_cursors(&mut self, mut target: i32) -> Result<i32> {
        #[cfg(test)]
        CURSOR_SEEKS.add(1);
        loop {
            let mut min = NO_MORE_DOCS;
            for n in &mut self.nears {
                if n.bound < target || !n.on {
                    n.bound = target;
                    n.on = true;
                    for &i in &n.by_cost {
                        let leaf = &mut self.leaves[i];
                        if leaf.doc < target {
                            leaf.doc = if leaf.doc.saturating_add(1) == target {
                                leaf.positions.next_doc(leaf.doc)?
                            } else {
                                leaf.positions.advance(target)?
                            };
                        }
                        if leaf.doc != target {
                            n.bound = leaf.doc;
                            n.on = false;
                            break;
                        }
                    }
                }
                min = min.min(n.bound);
            }
            if min == target || min == NO_MORE_DOCS {
                self.doc = min;
                return Ok(min);
            }
            target = min;
        }
    }

    /// Whether some near matches in `doc`, the near's terms read only until
    /// one does.
    fn any_match(&mut self, doc: i32) -> Result<bool> {
        for (at, n) in self.nears.iter_mut().enumerate() {
            if let Some(w) = self.windows.as_ref().filter(|_| self.in_window) {
                n.bound = doc;
                n.on = w.on(at, doc);
            }
            if !n.on || n.bound != doc {
                continue;
            }
            for &i in &n.clauses {
                self.leaves[i].read(doc)?;
            }
            let mut found = false;
            if n.in_order {
                ordered_terms_walk(&n.clauses, n.slop, &self.leaves, |_, _| {
                    found = true;
                    false
                });
            } else {
                self.matches.clear();
                n.unordered(&self.leaves, &mut self.pairs, &mut self.matches);
                found = !self.matches.is_empty();
            }
            if found {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The document's sloppy frequency, `0` when no near matches in it.
    fn sloppy_freq_here(&mut self) -> Result<f32> {
        let doc = self.doc;
        if !self.scored {
            return self.any_match(doc).map(|m| if m { 1.0 } else { 0.0 });
        }
        let mut on = 0usize;
        let mut last = 0usize;
        for (at, n) in self.nears.iter_mut().enumerate() {
            if let Some(w) = self.windows.as_ref().filter(|_| self.in_window) {
                n.bound = doc;
                n.on = w.on(at, doc);
            }
            if !n.on || n.bound != doc {
                continue;
            }
            on = on.saturating_add(1);
            last = at;
            for &i in &n.clauses {
                self.leaves[i].read(doc)?;
            }
        }
        if on == 1 && self.nears[last].in_order {
            let n = &self.nears[last];
            return Ok(ordered_terms_freq(&n.clauses, n.slop, &self.leaves));
        }
        self.matches.clear();
        for n in self.nears.iter().filter(|n| n.on && n.bound == doc) {
            let out = &mut self.matches;
            if n.in_order {
                let terms = i64::try_from(n.clauses.len()).unwrap_or(i64::MAX);
                ordered_terms_walk(&n.clauses, n.slop, &self.leaves, |start, width| {
                    let end = i64::from(start).saturating_add(terms).saturating_add(width);
                    out.push((start, i32::try_from(end).unwrap_or(i32::MAX), width));
                    true
                });
            } else {
                n.unordered(&self.leaves, &mut self.pairs, out);
            }
        }
        if on > 1 {
            self.matches.sort_by_key(|&(start, end, _)| (start, end));
        }
        Ok(super::span::freq_of(&self.matches))
    }
}

/// What [`super::spans::SpanScorer`] asks of the spans it scores.
pub(crate) trait ScoredSpans {
    fn doc_id(&self) -> i32;
    fn next_doc(&mut self) -> Result<i32>;
    fn advance(&mut self, target: i32) -> Result<i32>;
    fn cost(&self) -> i64;
    fn two_phase(&self) -> bool;
    fn matches(&mut self) -> Result<bool>;
    fn match_cost(&self) -> f32;
    fn sloppy_freq(&mut self) -> Result<f32>;
}

impl<S: Spans> ScoredSpans for S {
    #[inline]
    fn doc_id(&self) -> i32 {
        Spans::doc_id(self)
    }
    #[inline]
    fn next_doc(&mut self) -> Result<i32> {
        Spans::next_doc(self)
    }
    #[inline]
    fn advance(&mut self, target: i32) -> Result<i32> {
        Spans::advance(self, target)
    }
    #[inline]
    fn cost(&self) -> i64 {
        Spans::cost(self)
    }
    #[inline]
    fn two_phase(&self) -> bool {
        Spans::two_phase(self)
    }
    #[inline]
    fn matches(&mut self) -> Result<bool> {
        Spans::matches(self)
    }
    #[inline]
    fn match_cost(&self) -> f32 {
        Spans::match_cost(self)
    }
    #[inline]
    fn sloppy_freq(&mut self) -> Result<f32> {
        Spans::sloppy_freq(self)
    }
}

impl ScoredSpans for NearUnion<'_> {
    fn doc_id(&self) -> i32 {
        self.doc
    }
    fn next_doc(&mut self) -> Result<i32> {
        self.seek(self.doc.saturating_add(1), true)
    }
    fn advance(&mut self, target: i32) -> Result<i32> {
        self.seek(target, false)
    }
    fn cost(&self) -> i64 {
        self.cost
    }
    fn matches(&mut self) -> Result<bool> {
        self.freq = self.sloppy_freq_here()?;
        Ok(self.freq != 0.0)
    }
    fn match_cost(&self) -> f32 {
        self.match_cost
    }
    fn two_phase(&self) -> bool {
        true
    }
    fn sloppy_freq(&mut self) -> Result<f32> {
        Ok(self.freq)
    }
}

#[cfg(test)]
mod tests;
