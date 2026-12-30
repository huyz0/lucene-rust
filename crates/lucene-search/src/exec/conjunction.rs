//! `ConjunctionScorer` (over `ConjunctionDISI` and its
//! `ConjunctionTwoPhaseIterator`) and `BlockMaxConjunctionScorer`.

use lucene_util::fixed_bit_set::FixedBitSet;

use super::{BoxScorer, Scorer, NO_MORE_DOCS};
use crate::bulk_scorer::TermLeg;
use crate::Result;

/// `ConjunctionScorer(required, scorers)`: every required scorer must match;
/// the score is the `double` sum of the scoring ones.
pub(crate) struct ConjunctionScorer<'a> {
    /// Every required scorer, cheapest first: `scorers[0]` leads.
    scorers: Vec<BoxScorer<'a>>,
    /// Indices into `scorers` of the scoring ones.
    scoring: Vec<usize>,
    /// Indices into `scorers` of the two-phase ones, cheapest match first.
    two_phase: Vec<usize>,
    match_cost: f32,
    /// Indices past the lead that are advanced to agree with it.
    leap: Vec<usize>,
    /// Indices past the lead checked by membership (see [`Scorer::contains`]).
    bits: Vec<usize>,
}

impl<'a> ConjunctionScorer<'a> {
    /// `required` do not score; `scoring` do. Together at least two.
    pub(crate) fn new(required: Vec<BoxScorer<'a>>, scoring: Vec<BoxScorer<'a>>) -> Self {
        debug_assert!(required.len() + scoring.len() >= 2);
        let mut all: Vec<(BoxScorer<'a>, bool)> = required
            .into_iter()
            .map(|s| (s, false))
            .chain(scoring.into_iter().map(|s| (s, true)))
            .collect();
        // `CollectionUtil.timSort(iterators, by cost)`: stable.
        all.sort_by_key(|(s, _)| s.cost());
        let mut scorers = Vec::with_capacity(all.len());
        let mut scoring_idx = Vec::new();
        for (i, (s, is_scoring)) in all.into_iter().enumerate() {
            if is_scoring {
                scoring_idx.push(i);
            }
            scorers.push(s);
        }
        let mut two_phase: Vec<usize> = (0..scorers.len())
            .filter(|&i| scorers[i].two_phase())
            .collect();
        two_phase.sort_by(|&a, &b| scorers[a].match_cost().total_cmp(&scorers[b].match_cost()));
        let match_cost = two_phase.iter().map(|&i| scorers[i].match_cost()).sum();
        // `BitSetConjunctionDISI`: a non-lead, non-scoring iterator with random
        // access is checked by membership rather than advanced.
        let (bits, leap): (Vec<usize>, Vec<usize>) = (1..scorers.len()).partition(|&i| {
            !scoring_idx.contains(&i) && !scorers[i].two_phase() && scorers[i].contains(0).is_some()
        });
        Self {
            scorers,
            scoring: scoring_idx,
            two_phase,
            match_cost,
            leap,
            bits,
        }
    }

    /// `ConjunctionDISI.doNext`: leapfrog until every iterator agrees.
    fn do_next(&mut self, mut doc: i32) -> Result<i32> {
        'head: loop {
            if doc == NO_MORE_DOCS {
                return Ok(doc);
            }
            for k in 0..self.leap.len() {
                let other = &mut self.scorers[self.leap[k]];
                if other.doc_id() < doc {
                    let next = other.advance(doc)?;
                    if next > doc {
                        doc = self.scorers[0].advance(next)?;
                        continue 'head;
                    }
                }
            }
            for k in 0..self.bits.len() {
                let other = &mut self.scorers[self.bits[k]];
                match other.contains(doc) {
                    Some(true) => {}
                    Some(false) => {
                        doc = self.scorers[0].next_doc()?;
                        continue 'head;
                    }
                    // No longer random-access: leapfrog as any other.
                    None => {
                        if other.doc_id() < doc {
                            let next = other.advance(doc)?;
                            if next > doc {
                                doc = self.scorers[0].advance(next)?;
                                continue 'head;
                            }
                        }
                    }
                }
            }
            return Ok(doc);
        }
    }
}

impl Scorer for ConjunctionScorer<'_> {
    fn doc_id(&self) -> i32 {
        self.scorers[0].doc_id()
    }

    fn next_doc(&mut self) -> Result<i32> {
        let doc = self.scorers[0].next_doc()?;
        self.do_next(doc)
    }

    fn advance(&mut self, target: i32) -> Result<i32> {
        let doc = self.scorers[0].advance(target)?;
        self.do_next(doc)
    }

    fn cost(&self) -> i64 {
        self.scorers[0].cost()
    }

    fn two_phase(&self) -> bool {
        !self.two_phase.is_empty()
    }

    fn matches(&mut self) -> Result<bool> {
        for &i in &self.two_phase {
            if !self.scorers[i].matches()? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn match_cost(&self) -> f32 {
        self.match_cost
    }

    fn score(&mut self) -> Result<f32> {
        let mut sum = 0.0f64;
        for &i in &self.scoring {
            sum += f64::from(self.scorers[i].score()?);
        }
        Ok(sum as f32)
    }

    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        if let [only] = self.scoring[..] {
            return self.scorers[only].advance_shallow(target);
        }
        for &i in &self.scoring {
            self.scorers[i].advance_shallow(target)?;
        }
        Ok(NO_MORE_DOCS)
    }

    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        let mut sum = 0.0f64;
        for &i in &self.scoring {
            let s = &mut self.scorers[i];
            if s.doc_id() <= up_to {
                sum += f64::from(s.max_score(up_to)?);
            }
        }
        Ok(sum as f32)
    }

    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        if let [only] = self.scoring[..] {
            self.scorers[only].set_min_competitive_score(min)?;
        }
        Ok(())
    }
}

/// `BlockMaxConjunctionScorer`: a conjunction of scoring clauses whose
/// approximation skips every block where the clauses' summed maxima cannot
/// reach the minimum competitive score.
pub(crate) struct BlockMaxConjunctionScorer<'a> {
    /// Cheapest first; `scorers[0]` leads.
    scorers: Vec<BoxScorer<'a>>,
    /// Indices of the two-phase scorers, cheapest match first.
    two_phase: Vec<usize>,
    min_score: f32,
    /// The approximation's current block: its last document and bound.
    up_to: i32,
    block_max: f32,
}

impl<'a> BlockMaxConjunctionScorer<'a> {
    pub(crate) fn new(mut scorers: Vec<BoxScorer<'a>>) -> Result<Self> {
        scorers.sort_by_key(|s| s.cost());
        for s in &mut scorers {
            s.advance_shallow(0)?;
        }
        let mut two_phase: Vec<usize> = (0..scorers.len())
            .filter(|&i| scorers[i].two_phase())
            .collect();
        two_phase.sort_by(|&a, &b| scorers[a].match_cost().total_cmp(&scorers[b].match_cost()));
        Ok(Self {
            scorers,
            two_phase,
            min_score: 0.0,
            up_to: -1,
            block_max: 0.0,
        })
    }

    fn move_to_next_block(&mut self, target: i32) -> Result<()> {
        if self.min_score == 0.0 {
            self.up_to = target;
            self.block_max = f32::INFINITY;
        } else {
            self.up_to = self.advance_shallow(target)?;
            self.block_max = self.max_score(self.up_to)?;
        }
        Ok(())
    }

    fn advance_target(&mut self, mut target: i32) -> Result<i32> {
        if target > self.up_to {
            self.move_to_next_block(target)?;
        }
        loop {
            if self.block_max >= self.min_score {
                return Ok(target);
            }
            if self.up_to == NO_MORE_DOCS {
                return Ok(NO_MORE_DOCS);
            }
            target = self.up_to.saturating_add(1);
            self.move_to_next_block(target)?;
        }
    }

    fn do_next(&mut self, mut doc: i32) -> Result<i32> {
        'head: loop {
            if doc == NO_MORE_DOCS {
                return Ok(NO_MORE_DOCS);
            }
            if doc > self.up_to {
                let next_target = self.advance_target(doc)?;
                if next_target != doc {
                    doc = self.scorers[0].advance(next_target)?;
                    continue;
                }
            }
            for i in 1..self.scorers.len() {
                let other = &mut self.scorers[i];
                if other.doc_id() < doc {
                    let next = other.advance(doc)?;
                    if next > doc {
                        let target = self.advance_target(next)?;
                        doc = self.scorers[0].advance(target)?;
                        continue 'head;
                    }
                }
            }
            return Ok(doc);
        }
    }
}

impl Scorer for BlockMaxConjunctionScorer<'_> {
    fn doc_id(&self) -> i32 {
        self.scorers[0].doc_id()
    }

    fn next_doc(&mut self) -> Result<i32> {
        self.advance(self.doc_id().saturating_add(1))
    }

    fn advance(&mut self, target: i32) -> Result<i32> {
        let target = self.advance_target(target)?;
        let doc = self.scorers[0].advance(target)?;
        self.do_next(doc)
    }

    fn cost(&self) -> i64 {
        self.scorers[0].cost()
    }

    fn two_phase(&self) -> bool {
        !self.two_phase.is_empty()
    }

    fn matches(&mut self) -> Result<bool> {
        for &i in &self.two_phase {
            if !self.scorers[i].matches()? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn match_cost(&self) -> f32 {
        self.two_phase
            .iter()
            .map(|&i| f64::from(self.scorers[i].match_cost()))
            .sum::<f64>() as f32
    }

    fn score(&mut self) -> Result<f32> {
        let mut sum = 0.0f64;
        for s in &mut self.scorers {
            sum += f64::from(s.score()?);
        }
        Ok(sum as f32)
    }

    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        let result = self.scorers[0].advance_shallow(target)?;
        for s in &mut self.scorers[1..] {
            s.advance_shallow(target)?;
        }
        Ok(result)
    }

    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        let mut sum = 0.0f64;
        for s in &mut self.scorers {
            sum += f64::from(s.max_score(up_to)?);
        }
        Ok(sum as f32)
    }

    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        self.min_score = min;
        Ok(())
    }
}

/// [`ConjunctionScorer`] over term legs only: the same leapfrog and the same
/// `double` sum, with every clause call dispatched statically. Built when
/// every required clause is a term, a boosted term or a constant-scored term,
/// which is most conjunctions nested in a scorer tree.
pub(crate) struct LegConjunctionScorer<'a> {
    /// Cheapest first; `legs[0]` leads.
    legs: Vec<TermLeg<'a>>,
    sequential_pair: bool,
    /// Indices into `legs` of the scoring ones.
    scoring: Vec<usize>,
    /// `TOP_SCORES`: a lone scoring leg may be handed a threshold, after
    /// which it iterates through its impacts (`ImpactsDISI`).
    top_scores: bool,
    impacts: bool,
    /// `is_scoring[i]`: whether `legs[i]` is one of [`Self::scoring`].
    is_scoring: Vec<bool>,
    /// The lead's batch, in [`Scorer::next_docs_and_scores`].
    buf: crate::bulk_scorer::DocScores,
}

impl<'a> LegConjunctionScorer<'a> {
    /// `required` do not score; `scoring` do. Together at least two.
    pub(crate) fn new(
        required: Vec<TermLeg<'a>>,
        scoring: Vec<TermLeg<'a>>,
        top_scores: bool,
    ) -> Self {
        let mut all: Vec<(TermLeg<'a>, bool)> = required
            .into_iter()
            .map(|l| (l, false))
            .chain(scoring.into_iter().map(|l| (l, true)))
            .collect();
        all.sort_by_key(|(l, _)| l.cost);
        let mut legs = Vec::with_capacity(all.len());
        let mut scoring_idx = Vec::new();
        for (i, (l, is_scoring)) in all.into_iter().enumerate() {
            if is_scoring {
                scoring_idx.push(i);
            }
            legs.push(l);
        }
        let mut is_scoring = vec![false; legs.len()];
        for &i in &scoring_idx {
            is_scoring[i] = true;
        }
        Self {
            legs,
            sequential_pair: false,
            scoring: scoring_idx,
            top_scores,
            impacts: false,
            is_scoring,
            buf: crate::bulk_scorer::DocScores::default(),
        }
    }

    /// The lead and follower are both dense scoring terms. A lone scoring
    /// leg can receive a competitive threshold and must use its impacts.
    pub(super) fn prefer_sequential_pair(mut self) -> Self {
        self.sequential_pair = self.scoring.len() == 2 && self.legs.len() == 2;
        self
    }

    #[inline]
    fn advance_leg(&mut self, i: usize, target: i32) -> Result<i32> {
        if self.impacts && self.scoring[0] == i {
            self.legs[i].impacts_advance(target)
        } else {
            self.legs[i].advance(target)
        }
    }

    fn do_next(&mut self, mut doc: i32) -> Result<i32> {
        'head: loop {
            if doc == NO_MORE_DOCS {
                return Ok(doc);
            }
            for i in 1..self.legs.len() {
                // A leg may be ahead of `doc`: the batch loop advances the
                // other legs to candidates it then rejects, past where the
                // lead stops.
                let mut at = self.legs[i].doc_id();
                if at < doc {
                    // A bit-set block answers whether the leg holds `doc`
                    // with one bit test; on a miss the lead steps on and the
                    // leg stays behind, to be asked again -- the same
                    // matches as leap-frogging to the leg's next document.
                    let cheap = if self.impacts && self.scoring[0] == i {
                        None
                    } else {
                        crate::bulk_scorer::BulkLeg::advance_exact_cheap(&mut self.legs[i], doc)
                    };
                    at = match cheap {
                        Some(true) => doc,
                        Some(false) => {
                            doc = self.advance_leg(0, doc.saturating_add(1))?;
                            continue 'head;
                        }
                        None => self.advance_leg(i, doc)?,
                    };
                }
                if at > doc {
                    doc = self.advance_leg(0, at)?;
                    continue 'head;
                }
            }
            return Ok(doc);
        }
    }
}

impl Scorer for LegConjunctionScorer<'_> {
    fn doc_id(&self) -> i32 {
        self.legs[0].doc_id()
    }

    fn next_doc(&mut self) -> Result<i32> {
        let doc = if self.impacts && self.scoring[0] == 0 {
            self.legs[0].impacts_next_doc()?
        } else {
            self.legs[0].next_doc()?
        };
        self.do_next(doc)
    }

    fn advance(&mut self, target: i32) -> Result<i32> {
        // The two scoring terms of a nested conjunction never receive a
        // competitive score individually. Step the lead directly on adjacent
        // targets, keeping its decoded documents in sequential order.
        if self.sequential_pair {
            if let [lead, other] = self.legs.as_mut_slice() {
                let mut doc = if target == lead.doc_id().saturating_add(1) {
                    lead.next_doc()?
                } else {
                    lead.advance(target)?
                };
                while doc != NO_MORE_DOCS {
                    let mut at = other.doc_id();
                    if at < doc {
                        match crate::bulk_scorer::BulkLeg::advance_exact_cheap(other, doc) {
                            Some(true) => break,
                            Some(false) => {
                                doc = lead.next_doc()?;
                                continue;
                            }
                            None => at = other.advance(doc)?,
                        }
                    }
                    if at == doc {
                        break;
                    }
                    doc = lead.advance(at)?;
                }
                return Ok(doc);
            }
        }
        let doc = self.advance_leg(0, target)?;
        self.do_next(doc)
    }

    fn cost(&self) -> i64 {
        self.legs[0].cost
    }

    fn score(&mut self) -> Result<f32> {
        let mut sum = 0.0f64;
        for &i in &self.scoring {
            sum += f64::from(self.legs[i].score()?);
        }
        Ok(sum as f32)
    }

    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        if let [only] = self.scoring[..] {
            return self.legs[only].shallow_advance(target);
        }
        for &i in &self.scoring {
            self.legs[i].shallow_advance(target)?;
        }
        Ok(NO_MORE_DOCS)
    }

    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        let mut sum = 0.0f64;
        for &i in &self.scoring {
            let leg = &mut self.legs[i];
            if leg.doc_id() <= up_to {
                sum += f64::from(leg.max_score(up_to));
            }
        }
        Ok(sum as f32)
    }

    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        if let [only] = self.scoring[..] {
            if self.top_scores && min > 0.0 {
                self.legs[only].set_min_competitive_score(min);
                self.impacts = true;
            }
        }
        Ok(())
    }

    /// The default, with the leapfrog and the scoring inlined: a nested
    /// conjunction a disjunction iterates as an essential clause spends its
    /// time here.
    fn next_docs_and_scores(
        &mut self,
        up_to: i32,
        live_docs: Option<&FixedBitSet>,
        out: &mut crate::bulk_scorer::DocScores,
    ) -> Result<()> {
        out.docs.clear();
        out.scores.clear();
        if self.impacts {
            // A lone scoring leg iterating through its impacts: a document
            // at a time, as `next_doc` moves.
            let mut doc = self.legs[0].doc_id();
            while doc < up_to && out.docs.len() < super::NEXT_DOCS_BATCH {
                if live_docs.is_none_or(|l| l.get_doc(doc)) {
                    out.docs.push(doc);
                    out.scores.push(Scorer::score(self)?);
                }
                doc = Scorer::next_doc(self)?;
            }
            return Ok(());
        }
        // The lead's postings a decoded block at a time (scored, live ones
        // only), each candidate then checked against the other legs in
        // order -- the documents `next_doc` would stop on, each scored as
        // `score` sums it: the scoring legs' `f64` sum in leg order.
        let lead_scores = self.is_scoring[0];
        while self.legs[0].doc_id() < up_to && out.docs.len() < super::NEXT_DOCS_BATCH {
            // No more candidates than the batch has room for matches, so the
            // batch ends on its 64th match as `Scorer.nextDocsAndScores`'
            // does, with every later candidate still ahead of the lead.
            let room = super::NEXT_DOCS_BATCH - out.docs.len();
            self.legs[0].next_docs_and_scores_at_most(up_to, room, live_docs, &mut self.buf)?;
            if self.buf.docs.is_empty() {
                // Nothing below `up_to`: back on a match past it.
                let next = self.legs[0].doc_id();
                self.do_next(next)?;
                break;
            }
            'candidate: for (&d, &lead) in self.buf.docs.iter().zip(&self.buf.scores) {
                let mut sum = if lead_scores { f64::from(lead) } else { 0.0 };
                for i in 1..self.legs.len() {
                    let leg = &mut self.legs[i];
                    let mut at = leg.doc_id();
                    if at < d {
                        match crate::bulk_scorer::BulkLeg::advance_exact_cheap(leg, d) {
                            Some(false) => continue 'candidate,
                            Some(true) => at = d,
                            None => at = leg.advance(d)?,
                        }
                    }
                    if at != d {
                        continue 'candidate;
                    }
                    if self.is_scoring[i] {
                        sum += f64::from(leg.score()?);
                    }
                }
                out.docs.push(d);
                out.scores.push(sum as f32);
            }
            // Back on a match of every leg (or past the end).
            let next = self.legs[0].doc_id();
            self.do_next(next)?;
        }
        Ok(())
    }
}

/// Lucene's `ConjunctionUtils` lets a bit set lead only when no other
/// iterator is cheaper. Swept on 1M and 10M documents (1 to 32 segments, with
/// and without deletions), that is the best rule once the term holds a
/// quarter of the segment or more. Below that, stepping the term's decoded
/// blocks and testing bits beat an `advance` per bit until the set is four
/// times rarer than the term: Java's rule took up to 1.7x longer there.
const SET_LEAD_RATIO: i64 = 4;

/// Whether a cached bit set of `set_cost` documents leads a term of
/// `term_cost` documents in a segment of `max_doc` documents.
pub(crate) fn set_leads_term(set_cost: i64, term_cost: i64, max_doc: i64) -> bool {
    if term_cost.saturating_mul(SET_LEAD_RATIO) >= max_doc {
        set_cost <= term_cost
    } else {
        set_cost.saturating_mul(SET_LEAD_RATIO) < term_cost
    }
}

/// `ConjunctionScorer` over one scoring `TermScorer` and one non-scoring
/// cached bit set (a filter the query cache or a points query answered),
/// every call monomorphic: the term leads and the set is checked by
/// membership, as `BitSetConjunctionDISI` checks it. A set much rarer than
/// the term leads instead, and the term jumps from bit to bit.
pub(crate) struct TermBitsConjunction<'a> {
    term: super::leaf::TermScorer<'a>,
    set: std::sync::Arc<super::cache::CachedSet>,
    set_leads: bool,
    cost: i64,
}

impl<'a> TermBitsConjunction<'a> {
    /// `set` must be [`super::cache::CachedSet::Bits`]; `set_cost` is the
    /// filter scorer's own cost.
    pub(crate) fn new(
        term: super::leaf::TermScorer<'a>,
        set: std::sync::Arc<super::cache::CachedSet>,
        set_cost: i64,
    ) -> Self {
        debug_assert!(matches!(&*set, super::cache::CachedSet::Bits { .. }));
        let max_doc = match &*set {
            super::cache::CachedSet::Bits { bits, .. } => {
                i64::try_from(bits.len()).unwrap_or(i64::MAX)
            }
            super::cache::CachedSet::Docs(_) => i64::MAX,
        };
        let set_leads = set_leads_term(set_cost, term.cost(), max_doc);
        let cost = term.cost().min(set_cost);
        Self {
            term,
            set,
            set_leads,
            cost,
        }
    }

    /// The next match at or after `target`, the set leading.
    #[inline(never)]
    fn advance_by_set(&mut self, mut target: i32) -> Result<i32> {
        loop {
            let Some(next) = self.bits().next_set_bit(target as usize) else {
                return self.term.advance(NO_MORE_DOCS);
            };
            target = self.term.advance(next as i32)?;
            if target == next as i32 || target == NO_MORE_DOCS {
                return Ok(target);
            }
        }
    }

    #[inline]
    fn bits(&self) -> &FixedBitSet {
        match &*self.set {
            super::cache::CachedSet::Bits { bits, .. } => bits,
            super::cache::CachedSet::Docs(_) => unreachable!("a bit set filter"),
        }
    }

    #[inline]
    fn do_next(&mut self, mut doc: i32) -> Result<i32> {
        while doc != NO_MORE_DOCS {
            let bits = self.bits();
            if (doc as usize) < bits.len() && bits.get(doc as usize) {
                return Ok(doc);
            }
            doc = self.term.next_doc()?;
        }
        Ok(doc)
    }
}

impl Scorer for TermBitsConjunction<'_> {
    fn doc_id(&self) -> i32 {
        self.term.doc_id()
    }

    fn next_doc(&mut self) -> Result<i32> {
        if self.set_leads {
            return self.advance_by_set(self.term.doc_id().saturating_add(1));
        }
        let doc = self.term.next_doc()?;
        self.do_next(doc)
    }

    fn advance(&mut self, target: i32) -> Result<i32> {
        if self.set_leads {
            return self.advance_by_set(target);
        }
        let doc = self.term.advance(target)?;
        self.do_next(doc)
    }

    fn cost(&self) -> i64 {
        self.cost
    }

    fn score(&mut self) -> Result<f32> {
        Ok(f64::from(self.term.score()?) as f32)
    }

    fn advance_shallow(&mut self, target: i32) -> Result<i32> {
        self.term.advance_shallow(target)
    }

    fn max_score(&mut self, up_to: i32) -> Result<f32> {
        if self.term.doc_id() <= up_to {
            Ok(f64::from(self.term.max_score(up_to)?) as f32)
        } else {
            Ok(0.0)
        }
    }

    fn set_min_competitive_score(&mut self, min: f32) -> Result<()> {
        self.term.set_min_competitive_score(min)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_bit_set_leads_a_dense_term_when_cheaper_and_a_sparse_one_when_four_times_rarer() {
        use super::set_leads_term;
        // A term in a quarter of the segment or more: Lucene's rule.
        assert!(set_leads_term(250, 250, 1_000));
        assert!(!set_leads_term(251, 250, 1_000));
        assert!(set_leads_term(900, 900, 1_000));
        // A sparser term keeps the lead until the set is four times rarer.
        assert!(!set_leads_term(100, 249, 1_000));
        assert!(set_leads_term(62, 249, 1_000));
        assert!(!set_leads_term(63, 249, 1_000));
        assert!(!set_leads_term(i64::MAX, i64::MAX / 2, i64::MAX));
    }

    use super::*;
    use crate::exec::Mode;
    use crate::query::{BooleanQuery, Clause, TermQuery};

    /// **Batches of a conjunction are its document-at-a-time matches**, and
    /// each batch leaves it on its next match. Narrow windows end batches
    /// between a candidate the lead offers and the other legs' next match,
    /// where a leg advanced to a rejected candidate sits ahead of the lead
    /// (once left there unaligned: a block join over the conjunction then
    /// took the lead's document for a match).
    #[test]
    fn batches_are_the_document_at_a_time_matches_and_end_on_a_match() {
        let dir = lucene_store::FsDirectory::open(std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/data/terms_aggs_index"
        )));
        let reader = crate::directory_reader::DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let term = |t: &str| Clause::Term(TermQuery::new("body", t.as_bytes().to_vec()));
        let mut batches = 0;
        for seg in opened.as_open_segments() {
            let ctx = super::super::LeafContext {
                fields: seg.fields,
                doc_in: seg.doc_in,
                pos_in: seg.pos_in,
                pay_in: seg.pay_in,
                live_docs: seg.live_docs,
                points: seg.points,
                norms: None,
                global: None,
                max_doc: seg.max_doc,
                cache: seg.cache,
                reader: seg.reader,
                similarity: seg.similarity,
            };
            for (a, b) in [("w0", "w1"), ("w2", "w0"), ("w1", "w3")] {
                let q = Clause::Boolean(Box::new(BooleanQuery {
                    must: vec![term(a)],
                    filter: vec![term(b)],
                    ..Default::default()
                }));
                let build = || {
                    super::super::build::build(&ctx, &q, 1.0, Mode::Complete, false)
                        .unwrap()
                        .unwrap()
                };
                let mut one = build();
                let mut want = Vec::new();
                let mut doc = one.next_doc().unwrap();
                while doc != NO_MORE_DOCS {
                    want.push((doc, one.score().unwrap().to_bits()));
                    doc = one.next_doc().unwrap();
                }
                for window in [1, 3, 7] {
                    let mut s = build();
                    s.next_doc().unwrap();
                    let mut got = Vec::new();
                    let mut out = crate::bulk_scorer::DocScores::default();
                    let mut up_to = 0;
                    while s.doc_id() != NO_MORE_DOCS {
                        up_to += window;
                        s.next_docs_and_scores(up_to, None, &mut out).unwrap();
                        batches += 1;
                        got.extend(
                            out.docs
                                .iter()
                                .zip(&out.scores)
                                .map(|(&d, s)| (d, s.to_bits())),
                        );
                        // On a match: the next one document at a time.
                        let next = want.iter().map(|w| w.0).find(|&d| d >= up_to);
                        if s.doc_id() >= up_to {
                            assert_eq!(Some(s.doc_id()).filter(|&d| d != NO_MORE_DOCS), next);
                        }
                    }
                    assert_eq!(got, want, "{a} {b}, windows of {window}");
                }
            }
        }
        assert!(batches > 0);
    }

    /// Whichever side leads, the matches are the term's documents in the
    /// set, from any start and up to the end.
    #[test]
    fn a_term_and_a_set_match_alike_whichever_leads() {
        use crate::exec::cache::CachedSet;
        let dir = lucene_store::FsDirectory::open(std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/data/terms_aggs_index"
        )));
        let reader = crate::directory_reader::DirectoryReader::open(&dir).unwrap();
        let opened = reader.open_segments().unwrap();
        let mut matched = 0;
        for seg in opened.as_open_segments() {
            let max_doc = seg.max_doc.unwrap();
            let Some(field) = seg.fields.field("body") else {
                continue;
            };
            let Some(found) = field.seek_term_state(b"w0").unwrap() else {
                continue;
            };
            let freq = i64::from(found.stats.doc_freq);
            let term = || {
                let flags = lucene_codecs::postings::PostingsFlags::DocsOnly;
                let cursor = field.lazy_postings_for(&found, seg.doc_in.unwrap(), flags);
                let leg = crate::bulk_scorer::TermLeg::filter(cursor.unwrap(), freq);
                super::super::leaf::TermScorer::new(leg, false)
            };
            let mut docs = Vec::new();
            let mut t = term();
            while t.next_doc().unwrap() != NO_MORE_DOCS {
                docs.push(t.doc_id());
            }
            for step in [1, 3, 50, 1 << 20] {
                let mut bits = FixedBitSet::new(max_doc as usize);
                let members = (0..max_doc).skip(1).step_by(step);
                members.clone().for_each(|d| bits.set(d as usize));
                let cardinality = members.count() as i64;
                let want: Vec<i32> = docs
                    .iter()
                    .copied()
                    .filter(|&d| bits.get(d as usize))
                    .collect();
                matched += want.len();
                let set = std::sync::Arc::new(CachedSet::Bits { bits, cardinality });
                for cost in [0, i64::MAX] {
                    let new = || TermBitsConjunction::new(term(), set.clone(), cost);
                    let (mut s, mut got) = (new(), Vec::new());
                    while s.next_doc().unwrap() != NO_MORE_DOCS {
                        got.push(s.doc_id());
                    }
                    assert_eq!(got, want, "every {step}, cost {cost}");
                    for target in (0..max_doc).step_by(7) {
                        let next = want.iter().copied().find(|&d| d >= target);
                        assert_eq!(new().advance(target).unwrap(), next.unwrap_or(NO_MORE_DOCS));
                    }
                }
            }
        }
        assert!(matched > 0);
    }
}
