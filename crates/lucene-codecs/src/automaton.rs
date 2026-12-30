//! Byte-level finite automata for term-dictionary intersection: the part of
//! Lucene's `o.a.l.util.automaton` (`Automaton`, `Operations.determinize`,
//! `UTF32ToUTF8`, `ByteRunAutomaton`) that `CompiledAutomaton` hands to
//! `IntersectTermsEnum`.
//!
//! # What this is for
//!
//! A wildcard, regexp or fuzzy query has to find the terms it matches among
//! hundreds of thousands. A dictionary is walked in step with the automaton:
//! terms sharing a prefix share the states along it, and a prefix that leads
//! to a state no accepting state follows rules out every term below it.
//!
//! Patterns are parsed and turned into automata by Lucene's own classes,
//! ported in [`lucene_util::automaton`]; what is here is the run-time side:
//! determinizing a byte automaton ([`Nfa`]), the dense table it runs as
//! ([`ByteDfa`], `ByteRunAutomaton`'s role) and what a walk over a term
//! dictionary asks of it ([`TermAutomaton`]).
//!
//! Construction is bounded ([`MAX_NFA_STATES`], [`MAX_DFA_STATES`]); past
//! the second a pattern is determinized as the dictionary needs it
//! ([`LazyDfa`]), where Lucene throws `TooComplexToDeterminizeException`.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use lucene_util::automaton::{Transition, TransitionAccessor};

/// The subset construction's state-set hasher: an FxHash-style multiply per
/// word. The keys are short sorted lists of small integers built by this
/// module, so the default SipHash buys nothing -- it was most of what
/// determinizing `t1[0-9]` cost, once per query.
#[derive(Default)]
pub(crate) struct SetHasher(u64);

impl Hasher for SetHasher {
    // `[u32]` hashes as one `write` of its bytes: eight at a time.
    fn write(&mut self, bytes: &[u8]) {
        #[expect(
            clippy::chunks_exact_to_as_chunks,
            reason = "Keep the iterator and its remainder together."
        )]
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            self.write_u64(u64::from_le_bytes(c.try_into().expect("eight bytes")));
        }
        for &b in chunks.remainder() {
            self.write_u64(u64::from(b));
        }
    }

    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }

    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type SetMap = HashMap<Vec<u32>, u32, BuildHasherDefault<SetHasher>>;

/// The dead state: no accepting state is reachable from it.
pub const DEAD: u32 = u32::MAX;

/// Cap on NFA states a single pattern may build (Thompson construction plus
/// bounded-repetition expansion).
pub const MAX_NFA_STATES: usize = 20_000;

/// Cap on determinized states -- `Operations.DEFAULT_DETERMINIZE_WORK_LIMIT`'s
/// role. Each DFA state is a 256-entry row of `u32`, so this bounds a DFA at
/// 10 MiB.
pub const MAX_DFA_STATES: usize = 10_000;

/// NFAs up to this many states determinize over bitset subsets
/// ([`Nfa::determinize_bitsets`]): 16 words a subset, and a closure table of
/// at most 128 KiB.
const BITSET_NFA_STATES: usize = 1024;

/// NFA states summed over the subsets an eager construction keeps, past
/// which it is given up and left to [`LazyDfa`]: about 32 MB of subsets.
/// Ten thousand subsets of a pattern of ten thousand states would otherwise
/// hold hundreds of megabytes.
const MAX_EAGER_SET_ENTRIES: usize = 4_000_000;

/// A deterministic automaton over bytes with a dense transition table.
#[derive(Debug, Clone)]
pub struct ByteDfa {
    /// `table[state * stride + classes[byte]]`, [`DEAD`] where no live state
    /// follows.
    table: Vec<u32>,
    /// Each byte's equivalence class: bytes no state tells apart share one
    /// column (the `regex-automata` crate's byte classes). A pattern over
    /// a few characters has a few classes, so its table is that much
    /// smaller than 256 columns -- and a walk's working set that much more
    /// likely to stay in cache.
    classes: Box<[u8; 256]>,
    /// Columns per state: the number of classes, `1..=256`.
    stride: usize,
    accept: Vec<bool>,
    start: u32,
    /// Each state's live bytes as maximal ascending `(lo, hi)` runs:
    /// state `s`'s are `live_ranges[live_offsets[s]..live_offsets[s + 1]]`.
    /// What [`DfaWalker::next_live_after`] searches instead of stepping
    /// every byte above the dead one -- a dictionary walk asks that once per
    /// dead branch, at every depth.
    live_ranges: Vec<(u8, u8)>,
    live_offsets: Vec<u32>,
}

impl ByteDfa {
    /// The heap bytes the automaton holds, what a cache of automata bounds.
    pub fn ram_bytes(&self) -> usize {
        [
            self.table.len().saturating_mul(size_of::<u32>()),
            self.accept.len(),
            self.live_ranges.len().saturating_mul(size_of::<(u8, u8)>()),
            self.live_offsets.len().saturating_mul(size_of::<u32>()),
            self.classes.len(),
        ]
        .iter()
        .fold(0usize, |total, &n| total.saturating_add(n))
    }

    /// The start state, or [`DEAD`] when the automaton accepts nothing.
    #[inline]
    pub fn start(&self) -> u32 {
        self.start
    }

    /// The state after `byte` from `state`. `state` must not be [`DEAD`].
    // ARITH: `state < num_states` and a class `< stride`, so the index is
    // below `num_states * stride`, the table's length.
    #[allow(clippy::arithmetic_side_effects)]
    #[inline]
    pub fn step(&self, state: u32, byte: u8) -> u32 {
        // `state < accept.len()` for every state this automaton hands out,
        // and the table has exactly `stride` entries per state, one per class.
        self.table[(state as usize) * self.stride + usize::from(self.classes[usize::from(byte)])]
    }

    #[inline]
    pub fn is_accept(&self, state: u32) -> bool {
        state != DEAD && self.accept[state as usize]
    }

    /// Whether the whole of `bytes` is accepted.
    pub fn run(&self, bytes: &[u8]) -> bool {
        let mut s = self.start;
        for &b in bytes {
            if s == DEAD {
                return false;
            }
            s = self.step(s, b);
        }
        self.is_accept(s)
    }

    /// Number of states, for tests and diagnostics.
    pub fn num_states(&self) -> usize {
        self.accept.len()
    }
}

/// Walks a [`ByteDfa`] over terms in ascending order, reusing the states of
/// the prefix each term shares with the one before it.
#[derive(Debug, Clone)]
pub struct DfaWalker {
    /// `states[i]` is the state after the first `i` bytes of `prev`;
    /// `states.len() == prev.len() + 1` unless the walk died, in which case
    /// it stops at the dead byte.
    states: Vec<u32>,
    prev: Vec<u8>,
}

/// What [`DfaWalker::feed`] learned about one term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The automaton accepts the whole term.
    Accept,
    /// Not accepted, but some extension of the term might be.
    Reject,
    /// No term starting with the first `k` bytes can be accepted.
    DeadAt(usize),
}

impl DfaWalker {
    pub fn new(dfa: &ByteDfa) -> Self {
        DfaWalker {
            states: vec![dfa.start()],
            prev: Vec::new(),
        }
    }

    /// Runs `term` through `dfa`, starting from the state of the longest
    /// prefix it shares with the previously fed term.
    pub fn feed(&mut self, dfa: &ByteDfa, term: &[u8]) -> Verdict {
        let common = self
            .prev
            .iter()
            .zip(term)
            .take_while(|(a, b)| a == b)
            .count();
        // States are valid only as far as the previous walk got.
        let reuse = common.min(self.states.len().saturating_sub(1));
        self.states.truncate(reuse.saturating_add(1));
        self.prev.truncate(reuse);
        let mut s = self.states[reuse];
        if s == DEAD {
            return Verdict::DeadAt(reuse);
        }
        for (i, &b) in term.iter().enumerate().skip(reuse) {
            s = dfa.step(s, b);
            self.prev.push(b);
            self.states.push(s);
            if s == DEAD {
                return Verdict::DeadAt(i.saturating_add(1));
            }
        }
        if dfa.is_accept(s) {
            Verdict::Accept
        } else {
            Verdict::Reject
        }
    }

    /// `AutomatonTermsEnum.nextString`: after the term last fed died at byte
    /// `dead_at`, the smallest byte string that sorts after every term
    /// sharing its dead prefix and that the automaton can still extend to an
    /// accepted term -- `None` when there is no such string, i.e. no later
    /// term can match at all.
    ///
    /// Walks back from the dead byte: at each depth `d` it looks for the
    /// smallest byte greater than the term's own byte there that leads to a
    /// live state, and the answer is the term's first `d - 1` bytes plus that
    /// byte. `prefix_upper_bound(term[..dead_at])` would skip only the one
    /// dead prefix; this skips every dead sibling after it as well, which is
    /// the difference between one seek per matching term and one per
    /// dictionary branch.
    pub fn next_live_after(&self, dfa: &ByteDfa, term: &[u8], dead_at: usize) -> Option<Vec<u8>> {
        let deepest = dead_at
            .min(term.len())
            .min(self.states.len().saturating_sub(1));
        // `p` is the depth `d - 1` of the prose above: the state before, and
        // the byte at, position `p`.
        for p in (0..deepest).rev() {
            let from = self.states[p];
            if from == DEAD {
                continue;
            }
            let b = term[p];
            if let Some(next) = dfa.next_live_byte(from, b) {
                let mut target = term[..p].to_vec();
                target.push(next);
                return Some(target);
            }
        }
        None
    }
}

impl ByteDfa {
    /// The largest byte with a live transition out of `state`, or `None` --
    /// past it, every entry of a sorted term block is dead.
    #[inline]
    pub fn last_live_byte(&self, state: u32) -> Option<u8> {
        let s = state as usize;
        let hi = *self.live_offsets.get(s.checked_add(1)?)? as usize;
        let lo = self.live_offsets[s] as usize;
        self.live_ranges[lo..hi].last().map(|&(_, run_hi)| run_hi)
    }
}

impl ByteDfa {
    /// The smallest byte at or after `from` (`0..=256`) with a live transition
    /// out of `state` -- which floor blocks of a term-dictionary node can hold
    /// anything the automaton still wants.
    // ARITH: the `1..=256` arm has `from >= 1`, and `from - 1 <= 255`.
    #[allow(clippy::arithmetic_side_effects)]
    #[inline]
    pub fn first_live_from(&self, state: u32, from: u32) -> Option<u8> {
        match from {
            0 => {
                if self.step(state, 0) != DEAD {
                    Some(0)
                } else {
                    self.next_live_byte(state, 0)
                }
            }
            1..=256 => self.next_live_byte(state, (from - 1) as u8),
            _ => None,
        }
    }
}

impl ByteDfa {
    /// The smallest byte above `after` with a live transition out of
    /// `state`, from the state's precomputed live runs.
    #[inline]
    fn next_live_byte(&self, state: u32, after: u8) -> Option<u8> {
        let s = state as usize;
        let (lo, hi) = (
            self.live_offsets[s] as usize,
            *self.live_offsets.get(s.checked_add(1)?)? as usize,
        );
        self.live_ranges[lo..hi]
            .iter()
            .find(|&&(_, run_hi)| run_hi > after)
            .map(|&(run_lo, _)| run_lo.max(after.saturating_add(1)))
    }
}

impl ByteDfa {
    /// The bytes with a transition into an accepting state.
    fn last_bytes(&self) -> Box<[bool; 256]> {
        let mut by_class = [false; 256];
        for row in self.table.chunks_exact(self.stride) {
            for (end, &target) in by_class.iter_mut().zip(row) {
                *end |= self.is_accept(target);
            }
        }
        Box::new(self.classes.map(|class| by_class[usize::from(class)]))
    }

    /// The one-state automaton that accepts every byte string -- what
    /// `CompiledAutomaton`'s `AUTOMATON_TYPE.ALL` enumerates: the whole term
    /// dictionary, ill-formed UTF-8 included.
    pub fn total_bytes() -> ByteDfa {
        ByteDfa {
            table: vec![0],
            classes: Box::new([0; 256]),
            stride: 1,
            accept: vec![true],
            start: 0,
            live_ranges: vec![(0, 255)],
            live_offsets: vec![0, 1],
        }
    }

    /// Per state: whether the language from it is exactly "every well-formed
    /// UTF-8 string" -- `Operations.isTotal` on the code-point automaton this
    /// byte automaton was converted from. From such a state a term's
    /// remaining bytes match exactly when they are well-formed UTF-8, which a
    /// validator answers without stepping the table byte by byte.
    ///
    /// Decided in one exploration of the product with the canonical all-UTF-8
    /// automaton, started from every `(state, canonical start)` pair at once:
    /// a pair is bad when it disagrees on acceptance or on which bytes lead
    /// anywhere, badness propagates back along the product's edges, and a
    /// state is total when its starting pair stayed good -- linear in the
    /// product, as `Operations.isTotal` is in the automaton.
    // ARITH: pair ids count distinct `(state, canonical state)` pairs, at most
    // `num_states * canon.num_states()`, well inside `u32`.
    #[allow(clippy::arithmetic_side_effects)]
    pub fn utf8_total_states(&self) -> Vec<bool> {
        let canon = utf8_total_dfa();
        let n = self.num_states();
        let mut ids: HashMap<(u32, u32), u32, BuildHasherDefault<SetHasher>> = HashMap::default();
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        let mut bad: Vec<bool> = Vec::new();
        let mut rev: Vec<Vec<u32>> = Vec::new();
        let mut intern = |p: (u32, u32),
                          pairs: &mut Vec<(u32, u32)>,
                          bad: &mut Vec<bool>,
                          rev: &mut Vec<Vec<u32>>| {
            *ids.entry(p).or_insert_with(|| {
                pairs.push(p);
                bad.push(false);
                rev.push(Vec::new());
                (pairs.len() - 1) as u32
            })
        };
        let roots: Vec<u32> = (0..n as u32)
            .map(|s| intern((s, canon.start), &mut pairs, &mut bad, &mut rev))
            .collect();
        // One exploration of the product for every starting state at once;
        // a pair is bad when it disagrees on acceptance or on which bytes
        // lead anywhere.
        let mut next = 0usize;
        while next < pairs.len() {
            let (a, b) = pairs[next];
            if self.is_accept(a) != canon.is_accept(b) {
                bad[next] = true;
            }
            for byte in 0..=255u8 {
                let (na, nb) = (self.step(a, byte), canon.step(b, byte));
                match (na == DEAD, nb == DEAD) {
                    (true, true) => {}
                    (false, false) => {
                        let t = intern((na, nb), &mut pairs, &mut bad, &mut rev);
                        rev[t as usize].push(next as u32);
                    }
                    _ => bad[next] = true,
                }
            }
            next += 1;
        }
        // Badness flows backwards: a pair that can reach a bad one is bad.
        let mut stack: Vec<u32> = (0..pairs.len() as u32)
            .filter(|&p| bad[p as usize])
            .collect();
        while let Some(p) = stack.pop() {
            // Each pair turns bad once, so its predecessor list is needed once.
            for q in std::mem::take(&mut rev[p as usize]) {
                if !bad[q as usize] {
                    bad[q as usize] = true;
                    stack.push(q);
                }
            }
        }
        roots.iter().map(|&r| !bad[r as usize]).collect()
    }
}

/// A [`ByteDfa`] ready for a term-dictionary walk -- `CompiledAutomaton`'s
/// role: the automaton to run (swapped for [`ByteDfa::total_bytes`] when it
/// accepts every code-point string, Lucene's `AUTOMATON_TYPE.ALL`) and which
/// of its states accept exactly the well-formed UTF-8 suffixes. Built once
/// per pattern and shared, read-only, by every segment's walk.
#[derive(Debug)]
pub struct CompiledDfa {
    pub dfa: ByteDfa,
    pub utf8_total: Vec<bool>,
    /// `AUTOMATON_TYPE.ALL`: every term matches, so a dictionary walk lists
    /// the field's terms (`terms.iterator()`) instead of stepping `dfa`.
    pub all: bool,
    /// `ends[b]`: whether an accepted term can end in byte `b`. Tested before
    /// a term is run, as `IntersectTermsEnum` tests its common suffix; this
    /// also covers patterns whose endings only share their last byte.
    ends: Box<[bool; 256]>,
}

impl CompiledDfa {
    /// [`ByteDfa::ram_bytes`] with the per-state totality flags.
    pub fn ram_bytes(&self) -> usize {
        self.dfa
            .ram_bytes()
            .saturating_add(self.utf8_total.len())
            .saturating_add(self.ends.len())
    }

    /// A DFA whose language is finite -- a Levenshtein automaton's, every
    /// string within a fixed number of edits of one term -- has no state
    /// accepting every suffix, so [`ByteDfa::utf8_total_states`]' product
    /// walk (most of the cost of building a fuzzy query's automaton) is
    /// skipped and every state is marked not total, which is its answer.
    pub fn finite(dfa: ByteDfa) -> Self {
        let utf8_total = vec![false; dfa.num_states()];
        Self::with_totals(dfa, utf8_total)
    }

    pub fn new(dfa: ByteDfa) -> Self {
        let utf8_total = dfa.utf8_total_states();
        if dfa.start() != DEAD && utf8_total[dfa.start() as usize] {
            let mut all = Self::with_totals(ByteDfa::total_bytes(), vec![false]);
            all.all = true;
            return all;
        }
        Self::with_totals(dfa, utf8_total)
    }

    fn with_totals(dfa: ByteDfa, utf8_total: Vec<bool>) -> Self {
        let ends = dfa.last_bytes();
        CompiledDfa {
            dfa,
            utf8_total,
            all: false,
            ends,
        }
    }
}

/// What a term-dictionary walk needs from an automaton, eager or lazy.
pub trait TermAutomaton {
    fn start(&self) -> u32;
    /// The state after `byte`, or `None` when a lazy automaton has reached
    /// its state budget and cannot answer -- the walk then fails the query,
    /// as Lucene's `TooComplexToDeterminizeException` does.
    fn step(&mut self, state: u32, byte: u8) -> Option<u32>;
    fn is_accept(&self, state: u32) -> bool;
    /// The largest byte leading anywhere from `state`.
    fn last_live_byte(&mut self, state: u32) -> Option<Option<u8>>;
    /// The smallest byte at or after `from` leading anywhere from `state`.
    fn first_live_from(&mut self, state: u32, from: u32) -> Option<Option<u8>>;
    /// Whether exactly the well-formed UTF-8 suffixes are accepted from
    /// `state` (see [`ByteDfa::utf8_total_states`]); `false` when unknown.
    fn utf8_total(&self, state: u32) -> bool;
    /// Whether an accepted term can end in `byte`; `true` when unknown.
    fn can_end_with(&self, byte: u8) -> bool {
        let _ = byte;
        true
    }
}

/// A `CompiledAutomaton`'s byte automaton (`getByteRunnable()`: the
/// determinized `ByteRunAutomaton`, or the `NFARunAutomaton`) as a
/// [`TermAutomaton`], for `Terms.intersect(compiled, null)` --
/// `IntersectTermsEnum` stepping `compiled.runAutomaton`. `-1` (a byte that
/// leads nowhere) is [`DEAD`].
pub struct RunnableTermAutomaton<'a>(pub lucene_util::automaton::ByteRunnableRef<'a>);

impl RunnableTermAutomaton<'_> {
    #[inline]
    fn step_byte(&self, state: u32, byte: u32) -> u32 {
        if state == DEAD {
            return DEAD;
        }
        let next = self.0.step_byte(state as i32, byte as u8);
        u32::try_from(next).unwrap_or(DEAD)
    }
}

impl TermAutomaton for RunnableTermAutomaton<'_> {
    fn start(&self) -> u32 {
        0
    }
    fn step(&mut self, state: u32, byte: u8) -> Option<u32> {
        Some(self.step_byte(state, u32::from(byte)))
    }
    fn is_accept(&self, state: u32) -> bool {
        state != DEAD && self.0.is_accept(state as i32)
    }
    fn last_live_byte(&mut self, state: u32) -> Option<Option<u8>> {
        if state == DEAD {
            return Some(None);
        }
        Some(self.0.last_live_byte(state as i32))
    }
    fn first_live_from(&mut self, state: u32, from: u32) -> Option<Option<u8>> {
        if state == DEAD {
            return Some(None);
        }
        Some(self.0.first_live_byte_from(state as i32, from))
    }
    fn utf8_total(&self, _state: u32) -> bool {
        false
    }
}

impl TermAutomaton for std::sync::Arc<CompiledDfa> {
    #[inline]
    fn start(&self) -> u32 {
        self.dfa.start()
    }
    #[inline]
    fn step(&mut self, state: u32, byte: u8) -> Option<u32> {
        Some(self.dfa.step(state, byte))
    }
    #[inline]
    fn is_accept(&self, state: u32) -> bool {
        self.dfa.is_accept(state)
    }
    #[inline]
    fn last_live_byte(&mut self, state: u32) -> Option<Option<u8>> {
        Some(self.dfa.last_live_byte(state))
    }
    #[inline]
    fn first_live_from(&mut self, state: u32, from: u32) -> Option<Option<u8>> {
        Some(self.dfa.first_live_from(state, from))
    }
    #[inline]
    fn utf8_total(&self, state: u32) -> bool {
        self.utf8_total[state as usize]
    }
    #[inline]
    fn can_end_with(&self, byte: u8) -> bool {
        self.ends[usize::from(byte)]
    }
}

/// NFA-state entries, summed over every state set a [`LazyDfa`] builds, before
/// it gives up: its memory is those sets (each held once, shared by the
/// lookup map and the state list) plus a few byte ranges per state, so this
/// bounds one query to about 64 MB. A walk reaches it only for a pattern
/// whose automaton is exponential *and* whose dictionary exercises it.
pub const MAX_LAZY_SET_ENTRIES: usize = 16_000_000;

/// The subset construction run on demand: a state's transitions are worked
/// out the first time the walk steps out of it (`NFARunAutomaton`, and the
/// `regex-automata` crate's hybrid DFA). For a pattern whose full DFA is too
/// large to build ([`MAX_DFA_STATES`]) -- the ones Lucene rejects with
/// `TooComplexToDeterminizeException` by default -- only the states the
/// dictionary actually leads to are ever built, and the walk keeps its
/// block skipping instead of testing every term with a backtracker.
///
/// No pruning: a state is dead only when its set is empty, so a state that
/// can never reach acceptance still looks live and its sub-blocks are
/// visited. That costs work, never answers.
#[derive(Debug)]
pub struct LazyDfa {
    nfa: Nfa,
    accept_nfa: u32,
    x: Expander,
    sets: Vec<std::sync::Arc<[u32]>>,
    ids: HashMap<std::sync::Arc<[u32]>, u32, BuildHasherDefault<SetHasher>>,
    /// Set entries spent so far, against `limit`.
    entries: usize,
    /// [`MAX_LAZY_SET_ENTRIES`], or a test's smaller budget.
    limit: usize,
    /// `rows[s]`: `s`'s transitions as ascending `(lo, hi, target)` runs,
    /// once built.
    rows: Vec<Option<Vec<(u8, u8, u32)>>>,
    accept: Vec<bool>,
}

impl LazyDfa {
    /// [`Self::new`] with a smaller entry budget than
    /// [`MAX_LAZY_SET_ENTRIES`] -- for testing what happens when it runs out.
    pub fn with_limit(nfa: Nfa, start: u32, accept: u32, limit: usize) -> Self {
        let mut d = Self::new(nfa, start, accept);
        d.limit = limit;
        d
    }

    pub fn new(nfa: Nfa, start: u32, accept: u32) -> Self {
        let mut x = Expander::new(&nfa);
        let first: std::sync::Arc<[u32]> = x.start_set(&nfa, start).into();
        let mut ids = HashMap::default();
        ids.insert(first.clone(), 0);
        let accepting = first.binary_search(&accept).is_ok();
        LazyDfa {
            nfa,
            accept_nfa: accept,
            x,
            entries: first.len(),
            limit: MAX_LAZY_SET_ENTRIES,
            sets: vec![first],
            ids,
            rows: vec![None],
            accept: vec![accepting],
        }
    }

    // ARITH: every set has at least one entry, so `sets.len() <= entries <=
    // MAX_LAZY_SET_ENTRIES` (16 000 000), checked before each new state: ids
    // and the entry count fit a `u32` and a `usize`.
    #[allow(clippy::arithmetic_side_effects)]
    fn row(&mut self, state: u32) -> Option<&[(u8, u8, u32)]> {
        let s = state as usize;
        if self.rows[s].is_none() {
            let set = self.sets[s].clone();
            let mut row = Vec::new();
            let LazyDfa {
                nfa,
                accept_nfa,
                x,
                sets,
                ids,
                entries,
                limit,
                rows,
                accept,
            } = self;
            let ok = nfa.expand(&set, x, |a, b, target| {
                let id = match ids.get(target) {
                    Some(&id) => id,
                    None => {
                        if *entries + target.len() > *limit {
                            return None;
                        }
                        *entries += target.len();
                        let id = sets.len() as u32;
                        let shared: std::sync::Arc<[u32]> = target.into();
                        ids.insert(shared.clone(), id);
                        sets.push(shared);
                        rows.push(None);
                        accept.push(target.binary_search(accept_nfa).is_ok());
                        id
                    }
                };
                row.push((a, b, id));
                Some(())
            });
            ok?;
            self.rows[s] = Some(row);
        }
        self.rows[s].as_deref()
    }
}

impl TermAutomaton for LazyDfa {
    fn start(&self) -> u32 {
        0
    }

    fn step(&mut self, state: u32, byte: u8) -> Option<u32> {
        let row = self.row(state)?;
        Some(
            match row.binary_search_by(|&(lo, hi, _)| {
                if hi < byte {
                    std::cmp::Ordering::Less
                } else if lo > byte {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            }) {
                Ok(i) => row[i].2,
                Err(_) => DEAD,
            },
        )
    }

    fn is_accept(&self, state: u32) -> bool {
        state != DEAD && self.accept[state as usize]
    }

    fn last_live_byte(&mut self, state: u32) -> Option<Option<u8>> {
        Some(self.row(state)?.last().map(|&(_, hi, _)| hi))
    }

    fn first_live_from(&mut self, state: u32, from: u32) -> Option<Option<u8>> {
        Some(
            self.row(state)?
                .iter()
                .find(|&&(_, hi, _)| u32::from(hi) >= from)
                .map(|&(lo, _, _)| lo.max(from.min(255) as u8)),
        )
    }

    fn utf8_total(&self, _state: u32) -> bool {
        false
    }
}

/// `Automata.makeAnyString()` as a byte automaton, built once.
fn utf8_total_dfa() -> &'static ByteDfa {
    static DFA: std::sync::LazyLock<ByteDfa> = std::sync::LazyLock::new(|| {
        let any = lucene_util::automaton::automata::make_any_string();
        from_byte_automaton(&lucene_util::automaton::Utf32ToUtf8::new().convert(&any))
            .expect("a small automaton")
    });
    &DFA
}

/// Whether `bytes` encode code points only: UTF-8, with a surrogate allowed
/// as a code point of its own. These are the strings a `.*` over code points
/// accepts once it runs over bytes.
#[inline]
pub(crate) fn is_code_points(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok()
        // Only a surrogate's bytes start with 0xED and are refused above.
        || (bytes.contains(&0xED) && utf8_total_dfa().run(bytes))
}

/// A nondeterministic automaton over bytes: byte-range transitions and
/// epsilon moves, built by Thompson construction.
#[derive(Debug, Default)]
pub struct Nfa {
    ranges: Vec<Vec<(u8, u8, u32)>>,
    eps: Vec<Vec<u32>>,
}

impl Nfa {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn remaining_states(&self) -> usize {
        MAX_NFA_STATES.saturating_sub(self.ranges.len())
    }

    /// A fresh state, or `None` past [`MAX_NFA_STATES`].
    //
    // ARITH: `len() - 1` follows a `push`, so `len() >= 1`; and `len() <=
    // MAX_NFA_STATES` (20 000) makes the `as u32` exact.
    #[allow(clippy::arithmetic_side_effects)]
    pub fn state(&mut self) -> Option<u32> {
        if self.ranges.len() >= MAX_NFA_STATES {
            return None;
        }
        self.ranges.push(Vec::new());
        self.eps.push(Vec::new());
        Some((self.ranges.len() - 1) as u32)
    }

    pub fn range(&mut self, from: u32, lo: u8, hi: u8, to: u32) {
        self.ranges[from as usize].push((lo, hi, to));
    }

    pub fn epsilon(&mut self, from: u32, to: u32) {
        self.eps[from as usize].push(to);
    }

    /// Adds a byte automaton of `lucene_util` (labels at most `0xff`) as
    /// paths from `start` to `accept`. `None` when it does not fit, and then
    /// `start` leads nowhere new and the states added are gone again.
    pub(crate) fn add_byte_automaton(
        &mut self,
        a: &lucene_util::automaton::Automaton,
        start: u32,
        accept: u32,
    ) -> Option<()> {
        let n = usize::try_from(a.get_num_states()).ok()?;
        if n > self.remaining_states() {
            return None;
        }
        if n == 0 {
            return Some(());
        }
        let first = self.ranges.len();
        let added = self.add_states_of(a, first, accept);
        match added {
            Some(()) => self.epsilon(start, u32::try_from(first).ok()?),
            None => {
                self.ranges.truncate(first);
                self.eps.truncate(first);
            }
        }
        added
    }

    fn add_states_of(
        &mut self,
        a: &lucene_util::automaton::Automaton,
        first: usize,
        accept: u32,
    ) -> Option<()> {
        for _ in 0..a.get_num_states() {
            self.state()?;
        }
        let mut t = Transition::new();
        for s in 0..a.get_num_states() {
            let from = u32::try_from(first.checked_add(usize::try_from(s).ok()?)?).ok()?;
            for _ in 0..a.init_transition(s, &mut t) {
                a.get_next_transition(&mut t);
                let to = first.checked_add(usize::try_from(t.dest).ok()?)?;
                self.range(
                    from,
                    u8::try_from(t.min).ok()?,
                    u8::try_from(t.max).ok()?,
                    u32::try_from(to).ok()?,
                );
            }
            if a.is_accept(s) {
                self.epsilon(from, accept);
            }
        }
        Some(())
    }

    // ARITH: every state id is below `ranges.len() <= MAX_NFA_STATES`, and
    // `seen` has `ranges.len().div_ceil(64)` words, so `id >> 6` indexes it;
    // `1 << (id & 63)` shifts a `u64` by at most 63.
    #[allow(clippy::arithmetic_side_effects)]
    fn closure(&self, set: &mut Vec<u32>, stack: &mut Vec<u32>, seen: &mut [u64]) {
        stack.clear();
        for &s in set.iter() {
            seen[s as usize >> 6] |= 1 << (s & 63);
            stack.push(s);
        }
        while let Some(s) = stack.pop() {
            for &t in &self.eps[s as usize] {
                let (w, bit) = (t as usize >> 6, 1u64 << (t & 63));
                if seen[w] & bit == 0 {
                    seen[w] |= bit;
                    set.push(t);
                    stack.push(t);
                }
            }
        }
        for &s in set.iter() {
            seen[s as usize >> 6] &= !(1 << (s & 63));
        }
        set.sort_unstable();
        set.dedup();
    }

    /// Subset construction, then removal of every state that cannot reach
    /// `accept`. `None` past [`MAX_DFA_STATES`] or [`MAX_EAGER_SET_ENTRIES`].
    pub fn determinize(&self, start: u32, accept: u32) -> Option<ByteDfa> {
        self.determinize_with_limit(start, accept, MAX_EAGER_SET_ENTRIES)
    }

    /// Limit the cumulative number of NFA states retained in variable-width
    /// subsets. The small-NFA path already stores fixed-size bitsets.
    // ARITH: byte bounds are `u8`s widened to `u16`, so `hi + 1 <= 256`;
    // `cuts` is sorted, deduplicated and holds 0 and 256, so every window has
    // `w[1] > w[0] >= 0` and `w[1] - 1` is in `0..=255`, so `a`/`b` fit a `u8`.
    // `next < sets.len() <= MAX_DFA_STATES` (10 000) fits a `u32`, and
    // `next += 1` stops at `sets.len()`.
    #[allow(clippy::arithmetic_side_effects)]
    pub(crate) fn determinize_with_limit(
        &self,
        start: u32,
        accept: u32,
        mut remaining: usize,
    ) -> Option<ByteDfa> {
        if self.ranges.len() <= BITSET_NFA_STATES {
            return self.determinize_bitsets(start, accept);
        }
        let mut x = Expander::new(self);
        let mut sets: Vec<Vec<u32>> = Vec::new();
        let mut ids = SetMap::default();
        // `(state, lo, hi, target)`, per state in ascending byte order: the
        // transitions as ranges, a handful per state, rather than a 256-entry
        // row that every later pass would have to scan.
        let mut trans: Vec<(u32, u8, u8, u32)> = Vec::new();

        let first = x.start_set(self, start);
        remaining = remaining.checked_sub(first.len())?;
        ids.insert(first.clone(), 0);
        sets.push(first);

        let mut next = 0usize;
        while next < sets.len() {
            let set = std::mem::take(&mut sets[next]);
            let ok = self.expand(&set, &mut x, |a, b, target| {
                let id = match ids.get(target) {
                    Some(&id) => id,
                    None => {
                        if sets.len() >= MAX_DFA_STATES {
                            return None;
                        }
                        // Charge before both copies, only on a new subset.
                        remaining = remaining.checked_sub(target.len())?;
                        let id = sets.len() as u32;
                        ids.insert(target.to_vec(), id);
                        sets.push(target.to_vec());
                        id
                    }
                };
                trans.push((next as u32, a, b, id));
                Some(())
            });
            sets[next] = set;
            ok?;
            next += 1;
        }

        let accepting: Vec<bool> = sets
            .iter()
            .map(|s| s.binary_search(&accept).is_ok())
            .collect();
        Some(prune(&trans, accepting))
    }

    /// [`Self::determinize`] for an NFA of at most [`BITSET_NFA_STATES`]
    /// states: the same subset construction -- the same subsets, discovered
    /// and numbered in the same order, so the same DFA -- with each subset a
    /// fixed-width bitset and every NFA state's epsilon closure computed once
    /// up front. A target subset is then the union of its edges' closures (a
    /// few word ORs) rather than a closure walk, a sort and a dedup per byte
    /// range, and looking it up hashes a few words. A Levenshtein automaton
    /// at two edits, built per fuzzy query, spends most of its construction
    /// there.
    // ARITH: every state id is below `n = ranges.len() <= BITSET_NFA_STATES`,
    // so `s * w + (t >> 6)` is below `n * w`, the closure table's length, and
    // `next * w + w <= sets.len()`; byte bounds are `u8`s widened to `u16`
    // (`hi + 1 <= 256`), and `cuts` holds 0 and 256, so `w[1] - 1` fits a
    // `u8`; `count < MAX_DFA_STATES` fits a `u32`.
    #[allow(clippy::arithmetic_side_effects)]
    fn determinize_bitsets(&self, start: u32, accept: u32) -> Option<ByteDfa> {
        let n = self.ranges.len();
        let w = n.div_ceil(64).max(1);
        let mut x = Expander::new(self);
        let mut closures = vec![0u64; n * w];
        let mut set = Vec::new();
        for s in 0..n {
            set.clear();
            set.push(s as u32);
            self.closure(&mut set, &mut x.stack, &mut x.seen);
            for &t in &set {
                closures[s * w + (t as usize >> 6)] |= 1 << (t & 63);
            }
        }
        let closure = |s: u32| &closures[s as usize * w..][..w];

        // `sets[id * w..][..w]`: DFA state `id`'s subset.
        let mut sets: Vec<u64> = closure(start).to_vec();
        let mut ids: HashMap<Vec<u64>, u32, BuildHasherDefault<SetHasher>> = HashMap::default();
        ids.insert(sets.clone(), 0);
        let mut trans: Vec<(u32, u8, u8, u32)> = Vec::new();
        let mut target = vec![0u64; w];
        let mut next = 0usize;
        while next * w < sets.len() {
            x.edges.clear();
            for (word_index, &word) in sets[next * w..][..w].iter().enumerate() {
                let mut bits = word;
                while bits != 0 {
                    let s = word_index * 64 + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    x.edges.extend_from_slice(&self.ranges[s]);
                }
            }
            // The cuts as a 257-bit set, read back in order: no sort.
            let mut cut_bits = [0u64; 5];
            cut_bits[0] |= 1;
            cut_bits[4] |= 1;
            for &(lo, hi, _) in &x.edges {
                cut_bits[lo as usize >> 6] |= 1 << (lo & 63);
                let end = hi as usize + 1;
                cut_bits[end >> 6] |= 1 << (end & 63);
            }
            x.cuts.clear();
            for (word_index, &word) in cut_bits.iter().enumerate() {
                let mut bits = word;
                while bits != 0 {
                    x.cuts
                        .push((word_index * 64) as u16 + bits.trailing_zeros() as u16);
                    bits &= bits - 1;
                }
            }
            for i in 1..x.cuts.len() {
                let (a, b) = (x.cuts[i - 1], x.cuts[i] - 1);
                target.fill(0);
                let mut any = false;
                for &(lo, hi, t) in &x.edges {
                    if lo as u16 <= a && b <= hi as u16 {
                        any = true;
                        for (d, &c) in target.iter_mut().zip(closure(t)) {
                            *d |= c;
                        }
                    }
                }
                if !any {
                    continue;
                }
                let id = match ids.get(target.as_slice()) {
                    Some(&id) => id,
                    None => {
                        let id = sets.len() / w;
                        if id >= MAX_DFA_STATES {
                            return None;
                        }
                        ids.insert(target.clone(), id as u32);
                        sets.extend_from_slice(&target);
                        id as u32
                    }
                };
                trans.push((next as u32, a as u8, b as u8, id));
            }
            next += 1;
        }
        let (aw, abit) = (accept as usize >> 6, 1u64 << (accept & 63));
        let accepting: Vec<bool> = sets.chunks_exact(w).map(|s| s[aw] & abit != 0).collect();
        Some(prune(&trans, accepting))
    }

    /// One subset-construction step: calls `f(lo, hi, target_set)` for each
    /// maximal byte range out of the state set `set` that leads somewhere,
    /// ascending, with `target_set` epsilon-closed, sorted and deduplicated.
    /// Stops early, returning `None`, when `f` does.
    // ARITH: byte bounds are `u8`s widened to `u16`, so `hi + 1 <= 256`;
    // `cuts` is sorted, deduplicated and holds 0 and 256, so every window has
    // `w[1] > w[0] >= 0` and `w[1] - 1` is in `0..=255`, fitting a `u8`.
    #[allow(clippy::arithmetic_side_effects)]
    fn expand(
        &self,
        set: &[u32],
        x: &mut Expander,
        mut f: impl FnMut(u8, u8, &[u32]) -> Option<()>,
    ) -> Option<()> {
        x.edges.clear();
        for &s in set {
            x.edges.extend_from_slice(&self.ranges[s as usize]);
        }
        // The byte axis cut at every range boundary: within one piece,
        // every edge either covers all of it or none of it.
        x.cuts.clear();
        x.cuts.push(0);
        x.cuts.push(256);
        for &(lo, hi, _) in &x.edges {
            x.cuts.push(lo as u16);
            x.cuts.push(hi as u16 + 1);
        }
        x.cuts.sort_unstable();
        x.cuts.dedup();
        for i in 1..x.cuts.len() {
            let (a, b) = (x.cuts[i - 1], x.cuts[i] - 1);
            // One buffer for every piece, and a lookup by slice: a set is
            // copied out only when it turns out to be new.
            x.target.clear();
            let Expander { edges, target, .. } = &mut *x;
            target.extend(
                edges
                    .iter()
                    .filter(|&&(lo, hi, _)| lo as u16 <= a && b <= hi as u16)
                    .map(|&(_, _, t)| t),
            );
            if x.target.is_empty() {
                continue;
            }
            let Expander {
                target,
                stack,
                seen,
                ..
            } = &mut *x;
            self.closure(target, stack, seen);
            f(a as u8, b as u8, &x.target)?;
        }
        Some(())
    }
}

/// Scratch for [`Nfa::expand`], reused across every state of one
/// construction (eager or lazy).
#[derive(Debug)]
struct Expander {
    seen: Vec<u64>,
    stack: Vec<u32>,
    edges: Vec<(u8, u8, u32)>,
    cuts: Vec<u16>,
    target: Vec<u32>,
}

impl Expander {
    fn new(nfa: &Nfa) -> Self {
        Expander {
            seen: vec![0u64; nfa.ranges.len().div_ceil(64)],
            stack: Vec::new(),
            edges: Vec::new(),
            cuts: Vec::new(),
            target: Vec::new(),
        }
    }

    /// `start`'s epsilon closure: the construction's first state set.
    fn start_set(&mut self, nfa: &Nfa, start: u32) -> Vec<u32> {
        let mut first = vec![start];
        nfa.closure(&mut first, &mut self.stack, &mut self.seen);
        first
    }
}

/// Rewrites every transition into a state that cannot reach an accepting
/// state as [`DEAD`], and renumbers the survivors densely.
///
/// Works from the range transitions `determinize` produced (`(state, lo, hi,
/// target)`, each state's in ascending byte order) and only builds the dense
/// table at the end. Scanning a 256-entry row per state in each of three
/// passes was most of what compiling a small pattern such as `t1[0-9]` cost
/// -- once per query.
/// A [`ByteDfa`] of a `lucene_util` byte automaton (every label a byte,
/// state 0 the start) -- `CompiledAutomaton`'s `Operations.determinize(binary)`
/// after `UTF32ToUTF8`. A deterministic automaton is taken as it is, with no
/// subset construction (`determinize` returns it unchanged in Java too);
/// `UTF32ToUTF8` keeps most deterministic automata deterministic, but not
/// one whose edges share a UTF-8 lead byte, which goes through
/// [`Nfa::determinize`]. `None` for a label above `0xff` or past the state
/// limits.
pub(crate) fn from_byte_automaton(a: &lucene_util::automaton::Automaton) -> Option<ByteDfa> {
    let n = usize::try_from(a.get_num_states()).ok()?;
    if n > MAX_DFA_STATES {
        return None;
    }
    if n == 0 {
        return Some(prune(&[], vec![false]));
    }
    if !a.is_deterministic() {
        let mut nfa = Nfa::new();
        let (start, accept) = (nfa.state()?, nfa.state()?);
        nfa.add_byte_automaton(a, start, accept)?;
        return nfa.determinize(start, accept);
    }
    let mut trans = Vec::new();
    for (s, out) in a.get_sorted_transitions().iter().enumerate() {
        let s = u32::try_from(s).ok()?;
        for t in out {
            trans.push((
                s,
                u8::try_from(t.min).ok()?,
                u8::try_from(t.max).ok()?,
                u32::try_from(t.dest).ok()?,
            ));
        }
    }
    let accept = (0..a.get_num_states()).map(|s| a.is_accept(s)).collect();
    Some(prune(&trans, accept))
}

// ARITH: `n = accept.len() <= MAX_DFA_STATES` (10 000), so state numbers fit
// a `u32` and `ns << 8 | b` (`b < 256`) stays under 2^22, inside `out`, which
// holds 256 entries per live state; `count` counts live states, at most `n`,
// so `count += 1` and `count << 8` cannot overflow. `hi + 1` is on a `u8`
// widened to `usize`.
#[allow(clippy::arithmetic_side_effects)]
fn prune(trans: &[(u32, u8, u8, u32)], accept: Vec<bool>) -> ByteDfa {
    let n = accept.len();
    // Reverse edges, then a search back from the accepting states.
    let mut rev: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &(s, _, _, t) in trans {
        if rev[t as usize].last() != Some(&s) {
            rev[t as usize].push(s);
        }
    }
    let mut live = accept.clone();
    let mut stack: Vec<u32> = (0..n as u32).filter(|&s| accept[s as usize]).collect();
    while let Some(t) = stack.pop() {
        for &s in &rev[t as usize] {
            if !live[s as usize] {
                live[s as usize] = true;
                stack.push(s);
            }
        }
    }
    let mut remap = vec![DEAD; n];
    let mut count = 0u32;
    for s in 0..n {
        if live[s] {
            remap[s] = count;
            count += 1;
        }
    }
    let mut out_accept = vec![false; count as usize];
    for s in 0..n {
        if remap[s] != DEAD {
            out_accept[remap[s] as usize] = accept[s];
        }
    }
    // Each live state's transitions into live states, filled into its row
    // and merged into maximal runs of live bytes as they go (adjacent ranges
    // join whatever their targets, exactly as a scan of the row would).
    let mut live_ranges: Vec<(u8, u8)> = Vec::new();
    let mut live_offsets = vec![0u32; count as usize + 1];
    let mut current = DEAD;
    for &(s, lo, hi, t) in trans {
        let (ns, nt) = (remap[s as usize], remap[t as usize]);
        if ns == DEAD || nt == DEAD {
            continue;
        }
        if ns != current {
            // Offsets are filled for every state up to this one: states
            // with no live transition get an empty run list.
            for o in &mut live_offsets[(current.wrapping_add(1)) as usize..=ns as usize] {
                *o = live_ranges.len() as u32;
            }
            current = ns;
            live_ranges.push((lo, hi));
        } else {
            match live_ranges.last_mut() {
                Some(last) if last.1 as usize + 1 == lo as usize => last.1 = hi,
                _ => live_ranges.push((lo, hi)),
            }
        }
    }
    for o in &mut live_offsets[(current.wrapping_add(1)) as usize..] {
        *o = live_ranges.len() as u32;
    }
    let (table, classes, stride) = byte_classes_of_ranges(trans, &remap, count as usize);
    ByteDfa {
        table,
        classes,
        stride,
        accept: out_accept,
        start: remap[0],
        live_ranges,
        live_offsets,
    }
}

/// Compresses the dense `states x 256` table `prune`'s range transitions
/// describe into byte classes -- two bytes share a class when every state
/// sends them to the same place -- without building it: the table is 256
/// entries per state, most of it one fill per range that the compression
/// then reads back. Returns the compressed table, the byte-to-class map and
/// the class count. A byte starts a run
/// where some live range begins or ends, each run's column is filled from the
/// ranges covering it, and runs with equal columns share a class -- the
/// classes, in the same order, that scanning the dense table would find.
// ARITH: `states <= MAX_DFA_STATES`, `runs <= 256` and a class id is below
// `runs`, so `run * states + s` stays inside `runs * states` entries and a
// class id fits a `u8`; `hi + 1` is guarded by `hi < 255`.
#[allow(clippy::arithmetic_side_effects)]
fn byte_classes_of_ranges(
    trans: &[(u32, u8, u8, u32)],
    remap: &[u32],
    states: usize,
) -> (Vec<u32>, Box<[u8; 256]>, usize) {
    let live = |&&(s, _, _, t): &&(u32, u8, u8, u32)| {
        remap[s as usize] != DEAD && remap[t as usize] != DEAD
    };
    let mut starts = [false; 256];
    starts[0] = true;
    for &(_, lo, hi, _) in trans.iter().filter(live) {
        starts[lo as usize] = true;
        if hi < 255 {
            starts[hi as usize + 1] = true;
        }
    }
    let mut run_of = [0u16; 256];
    let mut run_start: Vec<u8> = Vec::new();
    for b in 0..256usize {
        if starts[b] {
            run_start.push(b as u8);
        }
        run_of[b] = (run_start.len() - 1) as u16;
    }
    let runs = run_start.len();
    // `columns[run * states + state]`: where `state` sends the run's bytes.
    let mut columns = vec![DEAD; runs * states];
    for &(s, lo, hi, t) in trans.iter().filter(live) {
        let (ns, nt) = (remap[s as usize] as usize, remap[t as usize]);
        let mut run = run_of[lo as usize] as usize;
        while run < runs && run_start[run] <= hi {
            columns[run * states + ns] = nt;
            run += 1;
        }
    }
    let mut classes = Box::new([0u8; 256]);
    let mut run_class = vec![0u8; runs];
    let mut reps: Vec<usize> = Vec::new();
    let mut ids: HashMap<&[u32], u8, BuildHasherDefault<SetHasher>> = HashMap::default();
    for run in 0..runs {
        let next = reps.len();
        run_class[run] = *ids
            .entry(&columns[run * states..(run + 1) * states])
            .or_insert_with(|| {
                reps.push(run);
                next as u8
            });
    }
    for b in 0..256usize {
        classes[b] = run_class[run_of[b] as usize];
    }
    let stride = reps.len().max(1);
    let mut table = Vec::with_capacity(states * stride);
    for s in 0..states {
        for &run in &reps {
            table.push(columns[run * states + s]);
        }
    }
    (table, classes, stride)
}

#[cfg(test)]
mod tests;
