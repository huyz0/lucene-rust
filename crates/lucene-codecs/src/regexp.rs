//! Regular expressions over term bytes: the term side of `RegexpQuery`.
//!
//! Parsing and compiling are Lucene's own, from
//! [`lucene_util::automaton`]: a [`RegExp`] with `RegexpQuery`'s flags,
//! `toAutomaton`, `UTF32ToUTF8`, and the subset construction of
//! [`crate::automaton`]. The supported syntax and every error message are
//! therefore those of [`RegExp`]; `~` is an ordinary character
//! (`DEPRECATED_COMPLEMENT` is not in `RegExp.ALL`), and `<name>` fails with
//! `'name' not found`, as `RegexpQuery`'s default provider knows no names.
//!
//! A pattern matches a term's whole length, one `.` or class per code point.
//! A term that is not UTF-8 matches only a pattern that accepts every string
//! (`.*`, `@`), which Lucene answers without running it.
//!
//! ## Beside the automaton
//!
//! [`RegexpPattern`] also keeps the pattern as a small tree ([`Node`]) for
//! what the automaton does not say cheaply: the literal prefix to seek to,
//! the text every match must contain (for the term n-gram index,
//! [`crate::term_ngram`], and substring prefilters), and a matcher for
//! patterns too large for an automaton, over doc values.
//!
//! ## How a pattern runs over a term dictionary
//!
//! `crate::blocktree::FieldTerms::regexp_intersect_states` walks the blocks
//! in step with the automaton, as `IntersectTermsEnum` does, or takes the
//! candidates of the n-gram index when the pattern has no literal prefix but
//! forces some text. A pattern whose full automaton is too large -- one
//! Lucene refuses with `TooComplexToDeterminizeException` -- is determinized
//! as the dictionary needs it ([`crate::automaton::LazyDfa`]), and refused
//! only when it is too large even for that.

use std::cell::Cell;

/// Why a pattern was refused, in Lucene's words.
pub use lucene_util::automaton::AutomatonError as RegexpError;
use lucene_util::automaton::{case_folding_expand, Kind, RegExp};

use crate::automaton::Nfa;

/// The most steps the tree matcher spends on one term. It answers only for
/// patterns too large to determinize, where nested repeats can backtrack
/// without end; a term that exhausts the budget does not match.
const MATCH_STEP_BUDGET: u64 = 1_000_000;

/// `RegExp.INTERSECTION`: the `&` operator.
pub const INTERSECTION: u32 = 0x1;
/// `RegExp.EMPTY`: `#`, the empty language.
pub const EMPTY: u32 = 0x4;
/// `RegExp.ANYSTRING`: `@`, any string.
pub const ANYSTRING: u32 = 0x8;
/// `RegExp.AUTOMATON`: `<name>`, a named automaton.
pub const AUTOMATON: u32 = 0x10;
/// `RegExp.INTERVAL`: `<n-m>`, a numeric interval.
pub const INTERVAL: u32 = 0x20;
/// `RegExp.ALL`: every optional operator, what `RegexpQuery` defaults to.
pub const ALL: u32 = 0xff;

/// The most states and transitions a pattern's code-point automaton may
/// have. An automaton has few transitions per state unless parts that accept
/// the empty string follow each other (`(a?){900}`), where they grow with
/// the square.
const MAX_AUTOMATON_SIZE: usize = 400_000;

/// One node of a pattern's tree: [`RegExp`]'s, with chains of one operator
/// flattened, adjacent literals joined and the four repeat kinds folded into
/// one. Case insensitivity is already applied, as classes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    /// `#`: matches nothing.
    Empty,
    /// `.`
    AnyChar,
    /// One literal character.
    Char(char),
    /// A literal string.
    Str(String),
    /// `[...]`: inclusive code point ranges, sorted and disjoint.
    Class {
        ranges: Vec<(u32, u32)>,
        negated: bool,
    },
    /// `ab`
    Concat(Vec<Node>),
    /// `a|b`
    Alt(Vec<Node>),
    /// `a&b`
    Intersect(Box<Node>, Box<Node>),
    /// `?`/`*`/`+`/`{n}`/`{n,}`/`{n,m}` and `@` (as `AnyChar{0,}`).
    /// `max == None` means unbounded.
    Repeat {
        inner: Box<Node>,
        min: u32,
        max: Option<u32>,
    },
    /// `<n-m>`: exactly `digits` digits wide when `digits > 0`, any width,
    /// leading zeros included, when it is 0 (`Automata.makeDecimalInterval`).
    Interval { min: u32, max: u32, digits: usize },
}

/// A regular expression over whole terms (see the module doc).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexpPattern {
    root: Node,
    compiled: CompileCache,
}

/// The pattern's compiled automaton, built on first use and shared by every
/// segment's walk -- and, through a small process-wide cache keyed by the
/// pattern text, syntax flags and case mode, by later queries for the same
/// pattern. Determinizing once per segment was the fuzzy
/// query's mistake before `cached_dfa`; a regexp repeated across queries
/// need not pay even once. Invisible to equality: two patterns are equal
/// when they parse to the same tree.
#[derive(Debug, Clone)]
struct CompileCache {
    key: CompileKey,
    cell: std::sync::OnceLock<Option<std::sync::Arc<crate::automaton::CompiledDfa>>>,
}

// No string prefix can distinguish an option from arbitrary literal text.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CompileKey {
    source: String,
    flags: u32,
    case_insensitive: bool,
    // The dictionary walk has its own subset budget and range normalization.
    // Cache warmth must not change whether a query fits those limits.
    dictionary: bool,
}

impl CompileKey {
    fn expression(&self) -> Result<RegExp, RegexpError> {
        let insensitive = if self.case_insensitive {
            RegExp::ASCII_CASE_INSENSITIVE
        } else {
            0
        };
        RegExp::with_flags(&self.source, (self.flags & ALL) as i32, insensitive)
    }
}

impl PartialEq for CompileCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for CompileCache {}

/// Entries the process-wide compiled-pattern cache keeps (least recently
/// used out first). Each is one automaton, typically a few kilobytes.
const COMPILED_CACHE_ENTRIES: usize = 64;

/// Bytes the compiled-pattern cache holds at most ([`CompiledDfa::ram_bytes`]):
/// a determinized pattern can reach megabytes, and 64 of them would be
/// memory no request accounts for. An automaton over a quarter of this is
/// used and not kept.
///
/// [`CompiledDfa::ram_bytes`]: crate::automaton::CompiledDfa::ram_bytes
const COMPILED_CACHE_BYTES: usize = if cfg!(test) { 256 << 10 } else { 16 << 20 };

/// What an entry of the compiled-pattern cache holds.
fn entry_bytes(entry: &CompiledEntry) -> usize {
    entry
        .0
        .source
        .len()
        .saturating_add(entry.1.as_ref().map_or(0, |d| d.ram_bytes()))
}

type CompiledEntry = (
    CompileKey,
    Option<std::sync::Arc<crate::automaton::CompiledDfa>>,
);

fn compiled_cache() -> &'static std::sync::Mutex<Vec<CompiledEntry>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<Vec<CompiledEntry>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// A fallible dictionary predicate, reused for all terms in one walk.
pub type TermMatcher = Box<dyn FnMut(&[u8]) -> crate::blocktree::Result<bool>>;

/// `Operations.determinize` charges ten times the configured work limit
/// against the sum of subset sizes. Bound the variable-width subsets before
/// retaining them, including when building either side of an intersection.
const DICTIONARY_SUBSET_LIMIT: usize =
    lucene_util::automaton::DEFAULT_DETERMINIZE_WORK_LIMIT as usize * 10;

enum DictionaryMatcher {
    Eager(std::sync::Arc<crate::automaton::CompiledDfa>),
    Lazy(Box<crate::automaton::LazyDfa>),
    Tree,
    Mixed(Vec<usize>, Box<crate::automaton::LazyDfa>),
}

impl RegexpPattern {
    /// Parses `pattern` as `RegexpQuery(Term)` does, with every optional
    /// operator on. Bytes that are not UTF-8 are read as replacement
    /// characters; Lucene has a `String` here.
    pub fn new(pattern: &[u8]) -> Result<Self, RegexpError> {
        Self::parse(&String::from_utf8_lossy(pattern))
    }

    /// [`Self::new`] for a string.
    pub fn parse(pattern: &str) -> Result<Self, RegexpError> {
        Self::parse_with_flags(pattern, ALL, false)
    }

    /// [`Self::new`] with an explicit set of `RegExp` syntax flags
    /// ([`INTERSECTION`], [`EMPTY`], [`ANYSTRING`], [`AUTOMATON`],
    /// [`INTERVAL`], or [`ALL`]): an operator whose flag is off is an
    /// ordinary character. `~` (the deprecated complement flag) is not
    /// supported and reads as a literal here, so a caller refuses that flag
    /// itself.
    pub fn with_flags(pattern: &[u8], flags: u32) -> Result<Self, RegexpError> {
        Self::parse_with_flags(&String::from_utf8_lossy(pattern), flags, false)
    }

    fn parse_with_flags(
        pattern: &str,
        flags: u32,
        case_insensitive: bool,
    ) -> Result<Self, RegexpError> {
        let key = CompileKey {
            source: pattern.to_owned(),
            flags,
            case_insensitive,
            dictionary: false,
        };
        Ok(Self {
            root: lower(&key.expression()?, case_insensitive)?,
            compiled: CompileCache {
                key,
                cell: std::sync::OnceLock::new(),
            },
        })
    }

    /// Whether the whole of `term` matches.
    pub fn matches(&self, term: &[u8]) -> bool {
        self.dfa_matches(term)
            .unwrap_or_else(|| self.tree_matches(term))
    }

    /// [`Self::matches`] by backtracking over the tree, within
    /// [`MATCH_STEP_BUDGET`].
    pub(crate) fn tree_matches(&self, term: &[u8]) -> bool {
        let budget = Cell::new(MATCH_STEP_BUDGET);
        node_match(&self.root, term, &budget, &|rest| rest.is_empty())
    }

    /// A byte DFA accepting exactly this pattern's language, or `None` when
    /// it is too large to determinize.
    pub fn to_dfa(&self) -> Option<crate::automaton::ByteDfa> {
        let (nfa, start, accept) = self.to_nfa()?;
        nfa.determinize(start, accept)
    }

    /// The pattern's byte automaton before determinizing, with its start and
    /// accept states, or `None` when even that is too large.
    pub(crate) fn to_nfa(&self) -> Option<(Nfa, u32, u32)> {
        let mut nfa = Nfa::new();
        let (start, accept) = (nfa.state()?, nfa.state()?);
        add_expression(
            &mut nfa,
            &self.compiled.key.expression().ok()?,
            start,
            accept,
        )?;
        Some((nfa, start, accept))
    }

    /// Whether `term` matches, by the compiled automaton a term dictionary
    /// expands this pattern with ([`crate::blocktree::FieldTerms::regexp_intersect_states`]);
    /// `None` when the pattern is too large to compile, which a dictionary
    /// then expands otherwise.
    pub fn dfa_matches(&self, term: &[u8]) -> Option<bool> {
        self.compiled().map(|c| c.dfa.run(term))
    }

    /// A whole-term predicate for a doc-values dictionary. Only prepare the
    /// automaton once the seek has found a candidate in the prefix range.
    pub fn term_matcher(mut self) -> TermMatcher {
        let mut matcher = None;
        let mut scratch = RunScratch::default();
        Box::new(move |term| {
            let matcher = matcher.get_or_insert_with(|| self.dictionary_matcher());
            matcher.accepts(&self.root, term, &mut scratch)
        })
    }

    fn dictionary_matcher(&mut self) -> DictionaryMatcher {
        self.compiled.key.dictionary = true;
        self.compiled.cell = std::sync::OnceLock::new();
        if matches!(self.root, Node::Str(_)) {
            return DictionaryMatcher::Tree;
        }
        let mut fallback = None;
        let eager = self.cached_dfa(false, || {
            let nfa = self.to_nfa();
            let dfa = nfa.as_ref().and_then(|(nfa, start, end)| {
                nfa.determinize_with_limit(*start, *end, DICTIONARY_SUBSET_LIMIT)
            });
            fallback = nfa;
            dfa
        });
        if let Some(compiled) = eager {
            return DictionaryMatcher::Eager(compiled);
        }
        match fallback {
            Some((nfa, start, end)) => {
                DictionaryMatcher::Lazy(Box::new(crate::automaton::LazyDfa::new(nfa, start, end)))
            }
            None => self
                .compiled
                .key
                .expression()
                .ok()
                .and_then(|e| DictionaryMatcher::mixed(&self.root, &e))
                .unwrap_or(DictionaryMatcher::Tree),
        }
    }

    /// [`Self::to_dfa`] ready for a term-dictionary walk, cached: on this
    /// pattern for every segment, and process-wide for the same text and
    /// options.
    pub(crate) fn compiled(&self) -> Option<std::sync::Arc<crate::automaton::CompiledDfa>> {
        self.cached_dfa(true, || self.to_dfa())
    }

    fn cached_dfa(
        &self,
        cache_failure: bool,
        build: impl FnOnce() -> Option<crate::automaton::ByteDfa>,
    ) -> Option<std::sync::Arc<crate::automaton::CompiledDfa>> {
        self.compiled
            .cell
            .get_or_init(|| {
                let key = &self.compiled.key;
                if let Ok(mut cache) = compiled_cache().lock() {
                    if let Some(i) = cache.iter().position(|(s, _)| s == key) {
                        let entry = cache.remove(i);
                        let hit = entry.1.clone();
                        cache.push(entry);
                        return hit;
                    }
                }
                let built =
                    build().map(|d| std::sync::Arc::new(crate::automaton::CompiledDfa::new(d)));
                // A doc-values work limit must never poison indexed lookup.
                if built.is_none() && !cache_failure {
                    return None;
                }
                if let Ok(mut cache) = compiled_cache().lock() {
                    // Another thread may have compiled the same pattern since
                    // the lookup above; keep one entry per pattern.
                    let entry = (key.clone(), built.clone());
                    let bytes = entry_bytes(&entry);
                    if !cache.iter().any(|(s, _)| s == key) && bytes <= COMPILED_CACHE_BYTES / 4 {
                        let mut held: usize = cache.iter().map(entry_bytes).sum();
                        while !cache.is_empty()
                            && (cache.len() >= COMPILED_CACHE_ENTRIES
                                || held.saturating_add(bytes) > COMPILED_CACHE_BYTES)
                        {
                            held = held.saturating_sub(entry_bytes(&cache.remove(0)));
                        }
                        cache.push(entry);
                    }
                }
                built
            })
            .clone()
    }

    /// Grams ([`crate::term_ngram`]) every matching term contains: the
    /// literal runs the pattern forces, with the term's start and end as
    /// boundary symbols where a run is anchored to them. `.*zz.*` needs `zz`;
    /// `.*a0` needs `a0` then the end; `abc.*` needs the start then `abc`.
    /// Empty when nothing is forced (`.*`, `(a|b)x`), in which case the index
    /// cannot help. A superset filter: a term containing every gram still has
    /// to match the automaton.
    pub(crate) fn required_grams(&self) -> Vec<u32> {
        let mut keys = Vec::new();
        let items: Vec<&Node> = match &self.root {
            Node::Concat(items) => items.iter().collect(),
            other => vec![other],
        };
        required_in_sequence(&items, true, &mut keys);
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// The longest byte run every matching term contains, empty when
    /// nothing is forced: a substring a scan can look for before running
    /// the automaton.
    pub fn required_literal(&self) -> Vec<u8> {
        let mut runs = Vec::new();
        literal_runs_in_node(&self.root, &mut runs);
        runs.into_iter().max_by_key(Vec::len).unwrap_or_default()
    }

    /// This pattern under `RegExp.ASCII_CASE_INSENSITIVE`, which Lucene
    /// treats as `CASE_INSENSITIVE`: a literal character matches its whole
    /// case-equivalence class, a class range stays as written.
    pub fn ascii_case_insensitive(&self) -> Self {
        let key = &self.compiled.key;
        if key.case_insensitive {
            return self.clone();
        }
        Self::parse_with_flags(&key.source, key.flags, true)
            .expect("case insensitivity adds no way to fail")
    }

    /// The literal ending of every matching term, when it has two bytes or
    /// more.
    pub(crate) fn literal_tail(&self) -> Option<crate::wildcard::LiteralTail> {
        let (before, last) = match &self.root {
            Node::Concat(parts) => {
                let (last, before) = parts.split_last()?;
                (before, last)
            }
            other => (&[][..], other),
        };
        let Node::Str(tail) = last else {
            return None;
        };
        let [head @ .., a, b] = tail.as_bytes() else {
            return None;
        };
        let offset = before
            .iter()
            .fold(head.len(), |n, part| n.saturating_add(minimum_length(part)));
        Some(crate::wildcard::LiteralTail {
            offset: u16::try_from(offset).unwrap_or(u16::MAX),
            pair: [*a, *b],
            earlier: head.last_chunk().copied(),
        })
    }

    /// The longest byte run every matching term is guaranteed to start with,
    /// e.g. `cat.*` -> `cat`, `(cat|dog)` -> `` (no single common leading
    /// byte run across an alternation, so this conservatively returns empty
    /// rather than computing alternation's common prefix), `c*at` -> `` (a
    /// `{0,n}` atom may match zero times, so nothing after it is guaranteed
    /// either). Used by
    /// [`crate::blocktree::FieldTerms::regexp_intersect`] to narrow its scan
    /// to a contiguous sorted range via binary search first, the same trick
    /// `wildcard.rs`'s `literal_prefix`/`fuzzy.rs`'s
    /// `FuzzyMatch::literal_prefix` already use. This is real Lucene's
    /// `CompiledAutomaton.commonPrefix`, computed from the parse tree here
    /// rather than from a determinized automaton, so it is allowed to be
    /// *shorter* than Lucene's (never longer): returning an empty `Vec` and
    /// falling back to a full-field scan is always correct, just not
    /// optimized.
    pub fn literal_prefix(&self) -> Vec<u8> {
        let mut prefix = Vec::new();
        node_prefix(&self.root, &mut prefix);
        prefix
    }
}

/// `e` as a [`Node`], or the error `toAutomaton` ends in for it.
fn lower(e: &RegExp, insensitive: bool) -> Result<Node, RegexpError> {
    let child = || lower(e.exp1.as_deref().expect("an operand"), insensitive);
    let repeat = |min: i32, max: Option<i32>| {
        Ok(Node::Repeat {
            inner: Box::new(child()?),
            min: min.unsigned_abs(),
            max: max.map(i32::unsigned_abs),
        })
    };
    match e.kind {
        Kind::REGEXP_UNION => Ok(Node::Alt(
            e.leaves(Kind::REGEXP_UNION)
                .into_iter()
                .map(|leaf| lower(leaf, insensitive))
                .collect::<Result<_, _>>()?,
        )),
        Kind::REGEXP_CONCATENATION => {
            let mut parts = Vec::new();
            for leaf in e.leaves(Kind::REGEXP_CONCATENATION) {
                push_part(&mut parts, lower(leaf, insensitive)?);
            }
            Ok(sequence(parts))
        }
        Kind::REGEXP_INTERSECTION => {
            let right = e.exp2.as_deref().expect("a second operand");
            if right.kind == Kind::REGEXP_COMPLEMENT {
                // `[^...]`: any character, and not the class.
                let class = right.exp1.as_deref().expect("a class");
                return Ok(Node::Class {
                    ranges: class_ranges(class, insensitive),
                    negated: true,
                });
            }
            // A chain `a&b&c` nests to the left, one level per operator.
            let mut operands = vec![right];
            let mut left = e.exp1.as_deref().expect("a first operand");
            while left.kind == Kind::REGEXP_INTERSECTION
                && left
                    .exp2
                    .as_deref()
                    .is_some_and(|r| r.kind != Kind::REGEXP_COMPLEMENT)
            {
                operands.push(left.exp2.as_deref().expect("a second operand"));
                left = left.exp1.as_deref().expect("a first operand");
            }
            operands.push(left);
            let mut nodes = operands
                .into_iter()
                .rev()
                .map(|o| lower(o, insensitive))
                .collect::<Result<Vec<_>, _>>()?;
            // Paired up as a balanced tree: intersection is associative, and
            // a chain of thousands must not nest as deep.
            while nodes.len() > 1 {
                let mut paired = Vec::with_capacity(nodes.len().div_ceil(2));
                let mut rest = nodes.into_iter();
                while let Some(a) = rest.next() {
                    paired.push(match rest.next() {
                        Some(b) => Node::Intersect(Box::new(a), Box::new(b)),
                        None => a,
                    });
                }
                nodes = paired;
            }
            Ok(nodes.pop().expect("at least two operands"))
        }
        Kind::REGEXP_OPTIONAL => repeat(0, Some(1)),
        Kind::REGEXP_REPEAT => repeat(0, None),
        Kind::REGEXP_REPEAT_MIN => repeat(e.min, None),
        Kind::REGEXP_REPEAT_MINMAX => repeat(e.min, Some(e.max)),
        Kind::REGEXP_CHAR => Ok(literal(e.c, insensitive)),
        Kind::REGEXP_CHAR_RANGE | Kind::REGEXP_CHAR_CLASS => Ok(Node::Class {
            ranges: class_ranges(e, insensitive),
            negated: false,
        }),
        Kind::REGEXP_ANYCHAR => Ok(Node::AnyChar),
        Kind::REGEXP_EMPTY => Ok(Node::Empty),
        Kind::REGEXP_STRING => {
            let s = e.s.as_deref().unwrap_or("");
            if !insensitive {
                return Ok(Node::Str(s.to_owned()));
            }
            let mut parts = Vec::new();
            for c in s.chars() {
                push_part(&mut parts, literal(c as i32, true));
            }
            Ok(sequence(parts))
        }
        Kind::REGEXP_ANYSTRING => Ok(Node::Repeat {
            inner: Box::new(Node::AnyChar),
            min: 0,
            max: None,
        }),
        // `RegexpQuery`'s default provider knows no names.
        Kind::REGEXP_AUTOMATON => Err(RegexpError::IllegalArgument(format!(
            "'{}' not found",
            e.s.as_deref().unwrap_or("")
        ))),
        Kind::REGEXP_INTERVAL => Ok(Node::Interval {
            min: e.min.unsigned_abs(),
            max: e.max.unsigned_abs(),
            digits: e.digits.unsigned_abs() as usize,
        }),
        Kind::REGEXP_COMPLEMENT | Kind::REGEXP_DEPRECATED_COMPLEMENT => Err(
            RegexpError::IllegalState("a complement outside a class".into()),
        ),
    }
}

/// Appends `node` to a concatenation, joining neighbouring literals and
/// opening up nested concatenations.
fn push_part(parts: &mut Vec<Node>, node: Node) {
    let text = match node {
        Node::Concat(inner) => {
            for n in inner {
                push_part(parts, n);
            }
            return;
        }
        Node::Char(c) => String::from(c),
        Node::Str(s) => s,
        other => {
            parts.push(other);
            return;
        }
    };
    match parts.last_mut() {
        Some(Node::Str(s)) => s.push_str(&text),
        _ => parts.push(Node::Str(text)),
    }
}

fn sequence(mut parts: Vec<Node>) -> Node {
    match parts.len() {
        0 => Node::Str(String::new()),
        1 => parts.pop().expect("one part"),
        _ => Node::Concat(parts),
    }
}

/// `makeChar`, or `makeCaseInsensitiveChar`'s class of case equivalents.
fn literal(c: i32, insensitive: bool) -> Node {
    if insensitive {
        let mut ranges = Vec::new();
        case_folding_expand(c, &mut |x| ranges.push((x as u32, x as u32)));
        if ranges.len() > 1 {
            return Node::Class {
                ranges: merge_ranges(ranges),
                negated: false,
            };
        }
    }
    Node::Char(char::from_u32(c as u32).unwrap_or(char::REPLACEMENT_CHARACTER))
}

/// The code points a class node accepts. The parser has already added the
/// case equivalents of a class's own members.
fn class_ranges(e: &RegExp, insensitive: bool) -> Vec<(u32, u32)> {
    if let (Some(from), Some(to)) = (&e.from, &e.to) {
        return merge_ranges(
            from.iter()
                .zip(to)
                .map(|(&a, &b)| (a as u32, b as u32))
                .collect(),
        );
    }
    match literal(e.c, insensitive) {
        Node::Class { ranges, .. } => ranges,
        _ => vec![(e.c as u32, e.c as u32)],
    }
}

fn merge_ranges(mut ranges: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    ranges.sort_unstable();
    ranges.dedup_by(|next, prev| {
        let joined = next.0 <= prev.1.saturating_add(1);
        if joined {
            prev.1 = prev.1.max(next.1);
        }
        joined
    });
    ranges
}

/// Adds `e`'s language to `nfa` as paths from `start` to `accept`:
/// `toAutomaton`, then `UTF32ToUTF8`. On `None`, nothing added is reachable
/// from `start`.
fn add_expression(nfa: &mut Nfa, e: &RegExp, start: u32, accept: u32) -> Option<()> {
    let automaton = e.to_automaton_within(MAX_AUTOMATON_SIZE).ok()?;
    let bytes = lucene_util::automaton::Utf32ToUtf8::new().convert(&automaton);
    nfa.add_byte_automaton(&bytes, start, accept)
}

impl DictionaryMatcher {
    // A large literal alternative must not force unrelated branches
    // through recursive matching. Share one bounded NFA across the rest.
    fn mixed(root: &Node, expression: &RegExp) -> Option<Self> {
        let Node::Alt(branches) = root else {
            return None;
        };
        let expressions = expression.leaves(Kind::REGEXP_UNION);
        // Allocate shared states to small branches first. Source order
        // must not decide which expressions get the bounded automaton.
        // Structural ordering breaks ties without comparing formatted text.
        let mut candidates = Vec::new();
        let mut fallback = Vec::new();
        for (index, branch) in branches.iter().enumerate() {
            if flat_parts(branch).all(|(part, last)| flat_atom(part, last).is_some()) {
                fallback.push(index);
            } else {
                let mut uncertain = false;
                let minimum = minimum_states(branch, &mut uncertain);
                candidates.push((uncertain, minimum, branch, index));
            }
        }
        if candidates.is_empty() {
            return None;
        }
        candidates.sort_unstable();
        let mut nfa = crate::automaton::Nfa::new();
        let start = nfa.state()?;
        let accept = nfa.state()?;
        // The minimum excludes UTF-8 intermediate states and intersection
        // products. Bound speculative work even for repeated underestimates.
        let mut failures = 0usize;
        for (_, minimum, _, index) in candidates {
            if failures >= 2 || minimum >= nfa.remaining_states() {
                fallback.push(index);
                continue;
            }
            if add_expression(&mut nfa, expressions.get(index)?, start, accept).is_none() {
                failures = failures.saturating_add(1);
                fallback.push(index);
            }
        }
        Some(Self::Mixed(
            fallback,
            Box::new(crate::automaton::LazyDfa::new(nfa, start, accept)),
        ))
    }

    fn accepts(
        &mut self,
        root: &Node,
        term: &[u8],
        scratch: &mut RunScratch,
    ) -> crate::blocktree::Result<bool> {
        use crate::automaton::{TermAutomaton, DEAD, MAX_LAZY_SET_ENTRIES};
        use crate::blocktree::Error::TooComplexToDeterminize;

        scratch.remaining = MATCH_STEP_BUDGET;
        let budget = Cell::new(128);
        let mut matches = |branch: &Node| {
            flat_matches(branch, term, &budget, scratch)
                .unwrap_or_else(|| node_match(branch, term, &budget, &|rest| rest.is_empty()))
        };
        let finish = |hit: bool| {
            if !hit && budget.get() == 0 {
                Err(TooComplexToDeterminize(crate::automaton::MAX_NFA_STATES))
            } else {
                Ok(hit)
            }
        };
        if let (Self::Mixed(fallback, _), Node::Alt(branches)) = (&*self, root) {
            if fallback.iter().any(|&i| matches(&branches[i])) {
                return Ok(true);
            }
        }
        match self {
            Self::Eager(compiled) => Ok(compiled.dfa.run(term)),
            Self::Lazy(dfa) | Self::Mixed(_, dfa) => {
                let mut state = dfa.start();
                for &byte in term {
                    state = dfa
                        .step(state, byte)
                        .ok_or(TooComplexToDeterminize(MAX_LAZY_SET_ENTRIES))?;
                    if state == DEAD {
                        return finish(false);
                    }
                }
                finish(dfa.is_accept(state))
            }
            Self::Tree => match root {
                Node::Alt(nodes) => finish(nodes.iter().any(matches)),
                _ => finish(matches(root)),
            },
        }
    }
}

/// A lower bound on the bytes a match of `node` has.
fn minimum_length(node: &Node) -> usize {
    match node {
        Node::Empty => 0,
        Node::Char(c) => c.len_utf8(),
        Node::Str(s) => s.len(),
        Node::AnyChar | Node::Class { .. } | Node::Interval { .. } => 1,
        Node::Concat(parts) => parts
            .iter()
            .map(minimum_length)
            .fold(0, usize::saturating_add),
        Node::Alt(parts) => parts.iter().map(minimum_length).min().unwrap_or(0),
        Node::Intersect(a, b) => minimum_length(a).max(minimum_length(b)),
        Node::Repeat { inner, min, .. } => minimum_length(inner).saturating_mul(*min as usize),
    }
}

// Lower bound on fresh Thompson states, excluding the incoming state.
// A repeat allocates one entry per copy and an exit or loop hub.
// Saturate rather than expanding nested repetition counts.
fn minimum_states(node: &Node, uncertain: &mut bool) -> usize {
    match node {
        Node::Str(s) => s.len(),
        Node::Char(c) => c.len_utf8(),
        Node::Class {
            ranges,
            negated: false,
        } if ranges.len() == 1 && ranges[0].0 == ranges[0].1 => {
            char::from_u32(ranges[0].0).map_or(1, char::len_utf8)
        }
        Node::Concat(parts) => parts
            .iter()
            .map(|part| minimum_states(part, uncertain))
            .fold(0, usize::saturating_add),
        Node::Alt(parts) => parts.iter().fold(1usize, |sum, part| {
            sum.saturating_add(1)
                .saturating_add(minimum_states(part, uncertain))
        }),
        Node::Repeat { inner, min, max } => {
            let copies = max.map_or_else(|| (*min as usize).saturating_add(1), |n| n as usize);
            minimum_states(inner, uncertain)
                .saturating_add(1)
                .saturating_mul(copies)
                .saturating_add(1)
        }
        Node::Intersect(..) | Node::Interval { .. } => {
            // Their products or digit paths may be large despite a small
            // lower bound. Schedule them after predictable branches.
            *uncertain = true;
            0
        }
        _ => 1,
    }
}

fn flat_parts(node: &Node) -> impl Iterator<Item = (&Node, bool)> {
    let parts = match node {
        Node::Concat(nodes) => nodes.as_slice(),
        _ => std::slice::from_ref(node),
    };
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| (part, i.saturating_add(1) == parts.len()))
}

fn flat_atom(part: &Node, last: bool) -> Option<(&Node, usize, Option<usize>)> {
    let (atom, min, max) = match part {
        Node::Repeat { inner, min, max } if last || Some(*min) == *max => {
            (inner.as_ref(), *min as usize, max.map(|n| n as usize))
        }
        _ => (part, 1, Some(1)),
    };
    matches!(
        atom,
        Node::Char(_) | Node::Str(_) | Node::Class { .. } | Node::AnyChar
    )
    .then_some((atom, min, max))
}

// Number of code points consumed by a deterministic suffix. A single
// variable run before this suffix has exactly one possible end.
fn fixed_suffix(parts: &[Node]) -> Option<usize> {
    let mut width = 0usize;
    for part in parts {
        let (atom, count, _) = flat_atom(part, false)?;
        let size = match atom {
            Node::Str(s) => s.chars().count(),
            _ => 1,
        };
        width = width.saturating_add(size.saturating_mul(count));
    }
    Some(width)
}

#[derive(Default)]
struct RunScratch {
    rows: Vec<u8>,
    current: Vec<usize>,
    next: Vec<usize>,
    ends: Vec<usize>,
    // Reset once per dictionary term, shared by all alternatives.
    remaining: u64,
}

// For consecutive variable runs there is no unique split. Keep two
// rows of reachable code-point offsets, reused across dictionary terms.
// The latest reachable start satisfying the minimum count dominates
// earlier starts: it consumes fewer characters and cannot cross a
// mismatch that a longer run would avoid. A quoted string of k scalars
// has k independent sets of starts, one per offset modulo k.
fn run_matches(parts: &[Node], term: &[u8], scratch: &mut RunScratch) -> Option<bool> {
    if scratch.remaining == 0 {
        return None;
    }
    let Ok(text) = std::str::from_utf8(term) else {
        return Some(false);
    };
    let len = text.chars().count();
    let width = len.checked_add(1)?;
    for part in parts {
        let (atom, _, _) = flat_atom(part, true)?;
        let cost = match atom {
            Node::Class { ranges, .. } => ranges.len().max(1),
            Node::Str(s) => s.len().max(1),
            _ => 1,
        };
        let cost = width.saturating_mul(cost) as u64;
        if cost > scratch.remaining {
            scratch.remaining = 0;
            return None;
        }
        scratch.remaining = scratch.remaining.saturating_sub(cost);
    }
    scratch.rows.resize(width.checked_mul(2)?, 0);
    let (mut prev, mut next) = scratch.rows.split_at_mut(width);
    prev.fill(0);
    prev[0] = 1;
    for part in parts {
        let (atom, min, max) = flat_atom(part, true)?;
        let step = match atom {
            Node::Str(s) if s.is_empty() => continue,
            Node::Str(s) => s.chars().count(),
            _ => 1,
        };
        let required = min.saturating_mul(step);
        let allowed = max.map_or(usize::MAX, |n| n.saturating_mul(step));
        for offset in 0..step.min(width) {
            let mut chars = text.chars().skip(offset);
            let mut latest = (min == 0 && prev[offset] != 0).then_some(offset);
            let mut floor = offset;
            next[offset] = u8::from(latest.is_some());
            for end in (offset..width).step_by(step).skip(1) {
                let accepts = match atom {
                    Node::Char(want) => chars.next()? == *want,
                    Node::Class { ranges, negated } => {
                        let cp = chars.next()? as u32;
                        ranges.iter().any(|&(lo, hi)| (lo..=hi).contains(&cp)) != *negated
                    }
                    Node::Str(s) => {
                        // Consume the full run even on a mismatch.
                        let mut same = true;
                        for want in s.chars() {
                            same &= chars.next()? == want;
                        }
                        same
                    }
                    _ => chars.next().is_some(),
                };
                if !accepts {
                    floor = end;
                }
                if let Some(start) = end.checked_sub(required) {
                    if prev[start] != 0 {
                        latest = Some(start);
                    }
                }
                next[end] =
                    u8::from(latest.is_some_and(|start| {
                        start >= floor && start >= end.saturating_sub(allowed)
                    }));
            }
        }
        std::mem::swap(&mut prev, &mut next);
    }
    Some(prev[len] != 0)
}

// An oversized group may have several possible ends after each copy.
// Advance one copy at a time, merging equal suffix lengths. Only the
// group's own expression uses recursion, never the repetition count.
fn group_matches(parts: &[Node], term: &[u8], scratch: &mut RunScratch) -> Option<bool> {
    let RunScratch {
        rows,
        current,
        next,
        ends,
        remaining,
    } = scratch;
    let width = term.len().checked_add(1)?;
    *remaining = remaining.checked_sub(u64::try_from(width).ok()?)?;
    rows.resize(width, 0);
    rows.fill(0);
    current.clear();
    current.push(term.len());
    for (i, part) in parts.iter().enumerate() {
        let (inner, min, max) = match part {
            Node::Repeat { inner, min, max } => (inner.as_ref(), *min, *max),
            _ => (part, 1, Some(1)),
        };
        if max == Some(0) {
            continue;
        }
        let last = i.saturating_add(1) == parts.len();
        ends.clear();
        let mut count = 0u32;
        loop {
            next.clear();
            for &len in current.iter() {
                let suffix = &term[term.len().checked_sub(len)?..];
                // Bit 1 marks outputs of this copy. Bit 2 collects all
                // legal ends for the next part across repetition counts.
                if count >= min {
                    if last && len == 0 {
                        return Some(true);
                    }
                    // The earlier legal visit had at least as many
                    // copies left and identical continuation choices.
                    if rows[len] & 2 != 0 {
                        continue;
                    }
                    rows[len] |= 2;
                    if !last {
                        ends.push(len);
                    }
                }
                if max == Some(count) {
                    continue;
                }
                let allowance = (*remaining).min(128);
                let budget = Cell::new(allowance);
                let output = std::cell::RefCell::new((&mut *rows, &mut *next));
                node_match(inner, suffix, &budget, &|rest| {
                    // Empty copies can satisfy a minimum, but once optional
                    // they add no new suffix and must not perpetuate a loop.
                    if rest.len() != len || count < min {
                        let mut out = output.borrow_mut();
                        if out.0[rest.len()] & 1 == 0 {
                            out.0[rest.len()] |= 1;
                            out.1.push(rest.len());
                        }
                    }
                    false
                });
                *remaining = remaining.saturating_sub(allowance.saturating_sub(budget.get()));
                if budget.get() == 0 {
                    return None;
                }
            }
            if next.is_empty() {
                break;
            }
            for &len in next.iter() {
                rows[len] &= !1;
            }
            count = if count < min && current == next {
                min
            } else {
                count.checked_add(1)?
            };
            std::mem::swap(current, next);
        }
        if ends.is_empty() {
            return Some(false);
        }
        for &len in ends.iter() {
            rows[len] = 0;
        }
        std::mem::swap(current, ends);
    }
    Some(current.contains(&0))
}

/// Simple atoms and exact repetitions, with a variable final run whose
/// count is determined by the remaining bytes. Compare each run
/// in place. Empty atoms consume nothing even for a very large count.
/// `None` leaves a non-literal suffix to the general matcher.
fn flat_matches(
    node: &Node,
    mut term: &[u8],
    budget: &Cell<u64>,
    scratch: &mut RunScratch,
) -> Option<bool> {
    // Both sides of a whole-term intersection see the same complete
    // input. No split-point search or recursive repeat expansion is needed.
    if let Node::Intersect(left, right) = node {
        budget.set(budget.get().checked_sub(1)?);
        let a = flat_matches(left, term, budget, scratch)?;
        return if a {
            flat_matches(right, term, budget, scratch)
        } else {
            Some(false)
        };
    }
    for (i, (part, last)) in flat_parts(node).enumerate() {
        let Some((atom, min, max)) = flat_atom(part, last) else {
            if !matches!(node, Node::Concat(_)) && matches!(part, Node::Repeat { .. }) {
                return group_matches(std::slice::from_ref(part), term, scratch);
            }
            // A fixed prefix has only one possible end. Continue from
            // there without replaying its repetitions on the stack.
            if let Node::Concat(parts) = node {
                if !last && flat_atom(part, true).is_some() {
                    if let Some(width) = fixed_suffix(&parts[i.saturating_add(1)..]) {
                        let Ok(text) = std::str::from_utf8(term) else {
                            return Some(false);
                        };
                        let mut end = term.len();
                        let mut chars = text.char_indices().rev();
                        for _ in 0..width {
                            let Some((index, _)) = chars.next() else {
                                return Some(false);
                            };
                            end = index;
                        }
                        if !flat_matches(part, &term[..end], budget, scratch)? {
                            return Some(false);
                        }
                        term = &term[end..];
                        continue;
                    }
                    if let Some(answer) = run_matches(&parts[i..], term, scratch) {
                        return Some(answer);
                    }
                }
                if let Some(hit) = group_matches(&parts[i..], term, scratch) {
                    return Some(hit);
                }
                return Some(concat_match(&parts[i..], term, budget, &|rest| {
                    rest.is_empty()
                }));
            }
            return None;
        };
        // Classes and wildcards consume code points, not bytes. Advance
        // each scalar once, stopping at the count or the end of the term.
        if matches!(atom, Node::Class { .. } | Node::AnyChar) {
            let mut count = 0usize;
            while !term.is_empty() && max.is_none_or(|n| count < n) {
                let Some((cp, width)) = next_char(term) else {
                    return Some(false);
                };
                if let Node::Class { ranges, negated } = atom {
                    if ranges.iter().any(|&(lo, hi)| cp >= lo && cp <= hi) == *negated {
                        return Some(false);
                    }
                }
                term = &term[width..];
                count = count.saturating_add(1);
            }
            if count < min {
                return Some(false);
            }
            continue;
        }
        let mut buf = [0; 4];
        let bytes = match atom {
            Node::Char(c) => c.encode_utf8(&mut buf).as_bytes(),
            Node::Str(s) => s.as_bytes(),
            _ => return None,
        };
        if bytes.is_empty() {
            continue;
        }
        let count = if last {
            let count = term.len().checked_div(bytes.len())?;
            if count < min
                || max.is_some_and(|n| count > n)
                || !term.len().is_multiple_of(bytes.len())
            {
                return Some(false);
            }
            count
        } else {
            min
        };
        let Some((run, rest)) = term.split_at_checked(bytes.len().saturating_mul(count)) else {
            return Some(false);
        };
        if !run.chunks_exact(bytes.len()).all(|chunk| chunk == bytes) {
            return Some(false);
        }
        term = rest;
    }
    Some(term.is_empty())
}

impl std::str::FromStr for RegexpPattern {
    type Err = RegexpError;

    fn from_str(pattern: &str) -> Result<Self, Self::Err> {
        Self::parse(pattern)
    }
}

/// The most bytes a repeat of a fixed string is written out to: a filter's
/// grams and prefilter need no more of it, and nested exact repeats multiply.
const MAX_REPEATED_LITERAL: usize = 4096;

/// How many of a repeat's `min` forced copies of a `len`-byte string its
/// forced run writes out.
fn forced_copies(len: usize, min: u32) -> usize {
    let fit = MAX_REPEATED_LITERAL.checked_div(len).unwrap_or(1).max(1);
    fit.min(min as usize)
}

/// `node`'s bytes when its whole language is one fixed string, of at most
/// [`MAX_REPEATED_LITERAL`] bytes where a repeat makes it.
fn literal_bytes(node: &Node) -> Option<Vec<u8>> {
    match node {
        Node::Char(c) => {
            let mut buf = [0u8; 4];
            Some(c.encode_utf8(&mut buf).as_bytes().to_vec())
        }
        Node::Str(s) => Some(s.as_bytes().to_vec()),
        Node::Concat(items) => {
            let mut out = Vec::new();
            for n in items {
                out.extend(literal_bytes(n)?);
            }
            Some(out)
        }
        Node::Repeat {
            inner,
            min,
            max: Some(max),
        } if min == max => {
            let one = literal_bytes(inner)?;
            let copies = *min as usize;
            (one.len().saturating_mul(copies) <= MAX_REPEATED_LITERAL).then(|| one.repeat(copies))
        }
        _ => None,
    }
}

/// [`RegexpPattern::required_grams`] over a concatenation: literal runs are
/// extended through consecutive fixed-string items and cut by anything else;
/// `anchored` says the sequence spans the whole term, so a run touching
/// either end takes the boundary symbol there.
fn required_in_sequence(items: &[&Node], anchored: bool, keys: &mut Vec<u32>) {
    use crate::term_ngram::BOUNDARY;
    let mut run: Vec<u32> = Vec::new();
    if anchored {
        run.push(BOUNDARY);
    }
    let flush = |run: &mut Vec<u32>, keys: &mut Vec<u32>| {
        if run.len() >= 3 {
            for w in run.windows(3) {
                keys.push(crate::term_ngram::gram_key(w));
            }
        } else if run.len() == 2 {
            keys.push(crate::term_ngram::gram_key(run));
        }
        run.clear();
    };
    for item in items {
        if let Some(bytes) = literal_bytes(item) {
            run.extend(bytes.iter().map(|&b| u32::from(b)));
            continue;
        }
        match item {
            // Its forced copies continue the run, and whatever repeats after
            // them cuts it.
            Node::Repeat { inner, min, .. } if *min >= 1 => {
                if let Some(bytes) = literal_bytes(inner) {
                    for _ in 0..forced_copies(bytes.len(), *min) {
                        run.extend(bytes.iter().map(|&b| u32::from(b)));
                    }
                    flush(&mut run, keys);
                } else {
                    flush(&mut run, keys);
                    required_in_node(inner, keys);
                }
            }
            Node::Concat(inner) => {
                flush(&mut run, keys);
                let inner: Vec<&Node> = inner.iter().collect();
                required_in_sequence(&inner, false, keys);
            }
            Node::Intersect(a, b) => {
                flush(&mut run, keys);
                required_in_node(a, keys);
                required_in_node(b, keys);
            }
            _ => flush(&mut run, keys),
        }
    }
    if anchored {
        run.push(BOUNDARY);
    }
    flush(&mut run, keys);
}

/// The byte runs every match of the sequence `items` holds, as
/// [`required_in_sequence`] finds them, appended to `runs`.
fn literal_runs(items: &[&Node], runs: &mut Vec<Vec<u8>>) {
    let mut run: Vec<u8> = Vec::new();
    for item in items {
        if let Some(bytes) = literal_bytes(item) {
            run.extend_from_slice(&bytes);
            continue;
        }
        if let Node::Repeat { inner, min, .. } = item {
            if *min >= 1 {
                if let Some(bytes) = literal_bytes(inner) {
                    // Its forced copies end the run.
                    for _ in 0..forced_copies(bytes.len(), *min) {
                        run.extend_from_slice(&bytes);
                    }
                }
            }
        }
        runs.push(std::mem::take(&mut run));
        match item {
            Node::Repeat { inner, min, .. } if *min >= 1 && literal_bytes(inner).is_none() => {
                literal_runs_in_node(inner, runs);
            }
            Node::Concat(inner) => {
                let inner: Vec<&Node> = inner.iter().collect();
                literal_runs(&inner, runs);
            }
            Node::Intersect(a, b) => {
                literal_runs_in_node(a, runs);
                literal_runs_in_node(b, runs);
            }
            _ => {}
        }
    }
    runs.push(run);
}

fn literal_runs_in_node(node: &Node, runs: &mut Vec<Vec<u8>>) {
    let items: Vec<&Node> = match node {
        Node::Concat(items) => items.iter().collect(),
        other => vec![other],
    };
    literal_runs(&items, runs);
}

/// A sub-pattern's own forced runs, taken as unanchored -- conservative
/// (an anchored run would also need its boundary gram), never wrong.
fn required_in_node(node: &Node, keys: &mut Vec<u32>) {
    let items: Vec<&Node> = match node {
        Node::Concat(items) => items.iter().collect(),
        other => vec![other],
    };
    required_in_sequence(&items, false, keys);
}

/// Appends to `out` the literal byte run `node` guarantees at its start,
/// returning `true` when `node`'s *entire* language is that fixed run (so a
/// concatenation may keep going into the next node) and `false` when the
/// contribution stops here.
fn node_prefix(node: &Node, out: &mut Vec<u8>) -> bool {
    match node {
        Node::Char(c) => {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            true
        }
        Node::Str(s) => {
            out.extend_from_slice(s.as_bytes());
            true
        }
        Node::Concat(nodes) => {
            for n in nodes {
                if !node_prefix(n, out) {
                    return false;
                }
            }
            true
        }
        // `e{min,..}` with `min >= 1` forces `min` copies of whatever `e`
        // itself forces; anything past that is optional, so the run stops.
        Node::Repeat { inner, min, .. } if *min >= 1 => {
            let mut once = Vec::new();
            let exact = node_prefix(inner, &mut once);
            if once.is_empty() {
                return false;
            }
            // A seek prefix can be shortened without losing matches.
            // Never materialize a repetition beyond Lucene's maximum
            // term length, even for a very large numeric bound.
            for _ in 0..*min {
                if out.len().saturating_add(once.len()) > 32_766 {
                    break;
                }
                out.extend_from_slice(&once);
                if !exact {
                    break;
                }
            }
            false
        }
        // `L(a & b)` is a subset of `L(a)` and of `L(b)`, so either side's
        // guaranteed prefix is guaranteed for the intersection; take the
        // longer of the two.
        Node::Intersect(a, b) => {
            let mut pa = Vec::new();
            node_prefix(a, &mut pa);
            let mut pb = Vec::new();
            node_prefix(b, &mut pb);
            out.extend_from_slice(if pb.len() > pa.len() { &pb } else { &pa });
            false
        }
        _ => false,
    }
}

/// The code point at the start of `term` and its width in bytes, or `None`
/// when there is none. A surrogate is one, as in Lucene's automata.
fn next_char(term: &[u8]) -> Option<(u32, usize)> {
    let first = *term.first()?;
    let width = match first {
        0x00..=0x7F => return Some((u32::from(first), 1)),
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return None,
    };
    let bytes = term.get(..width)?;
    if let [0xED, second @ 0xA0..=0xBF, third @ 0x80..=0xBF] = *bytes {
        let low = (u32::from(second & 0x3F) << 6) | u32::from(third & 0x3F);
        return Some((0xD000 | low, width));
    }
    let c = std::str::from_utf8(bytes).ok()?.chars().next()?;
    Some((c as u32, width))
}

/// Backtracking matcher: does `node` match some prefix of `term`, such that
/// `cont` (given the unconsumed remainder) also succeeds? Continuation-
/// passing lets `Concat`/`Alt`/`Intersect`/quantifiers compose correctly
/// across arbitrary nesting (a group's internal choice of how much to consume
/// must be allowed to depend on what comes *after* the group).
// ARITH: `remaining == 0` returns before the decrement, so `remaining - 1`
// cannot underflow. `term.len() - rest.len()` is safe because every `rest`
// handed to a continuation is a *suffix* of the `term` that produced it --
// the matcher only ever passes `&term[k..]` downward -- so its length is at
// most `term.len()`.
#[allow(clippy::arithmetic_side_effects)]
fn node_match(node: &Node, term: &[u8], budget: &Cell<u64>, cont: &dyn Fn(&[u8]) -> bool) -> bool {
    // Charge every node visited, not just quantifier iterations: nested
    // bounded repetition (`{n,m}`) can combine multiplicatively (see
    // `RegexpPattern::matches`'s doc comment), so the budget must cap total
    // backtracking work regardless of which node shape drives it.
    let remaining = budget.get();
    if remaining == 0 {
        return false;
    }
    budget.set(remaining - 1);
    match node {
        Node::Empty => false,
        Node::AnyChar => match next_char(term) {
            Some((_, w)) => cont(&term[w..]),
            None => false,
        },
        Node::Char(c) => match next_char(term) {
            Some((cp, w)) if cp == *c as u32 => cont(&term[w..]),
            _ => false,
        },
        Node::Str(s) => match term.strip_prefix(s.as_bytes()) {
            Some(rest) => cont(rest),
            None => false,
        },
        Node::Class { ranges, negated } => match next_char(term) {
            Some((cp, w)) => {
                let in_class = ranges.iter().any(|&(lo, hi)| cp >= lo && cp <= hi);
                if in_class != *negated {
                    cont(&term[w..])
                } else {
                    false
                }
            }
            None => false,
        },
        Node::Concat(nodes) => concat_match(nodes, term, budget, cont),
        Node::Alt(alts) => alts.iter().any(|n| node_match(n, term, budget, cont)),
        Node::Intersect(a, b) => node_match(a, term, budget, &|rest| {
            // Both sides must accept exactly the same consumed span; only
            // then may the continuation run on what is left.
            let consumed = &term[..term.len() - rest.len()];
            node_match(b, consumed, budget, &|r| r.is_empty()) && cont(rest)
        }),
        Node::Repeat { inner, min, max } => repeat_match(inner, term, *min, *max, budget, cont),
        Node::Interval { min, max, digits } => {
            interval_match(term, *min, *max, *digits, budget, cont)
        }
    }
}

/// `inner{min,max}` against `term` (`max == None` means unbounded). Consumes
/// the mandatory `min` repetitions first (recursion terminates because `min`
/// strictly decreases each step, regardless of whether `inner` makes byte
/// progress), then tries the shortest match first and grows, refusing to
/// recurse when a repetition made no progress (which would otherwise loop
/// forever on a zero-width `inner`, e.g. `(a?)*`).
// ARITH: `min - 1` runs only under `min > 0`. `max.map(|m| m - 1)` needs
// `m > 0`: on the first call site that is `max >= min > 0`. `Node` is a
// private enum, and every one of the five places a `Node::Repeat` is built
// establishes `max.is_none() || max >= min` -- `?` (0,1), `*` (0,None), `+`
// (1,None), `@` (0,None), and `parse_repeat_bounds`, which rejects
// `min > max` with `InvalidRepetitionRange`. The recursion decrements both
// together, so the relation is preserved. On the second call site
// `max == Some(0)` has already returned, so `m >= 1`.
#[allow(clippy::arithmetic_side_effects)]
fn repeat_match(
    inner: &Node,
    term: &[u8],
    min: u32,
    max: Option<u32>,
    budget: &Cell<u64>,
    cont: &dyn Fn(&[u8]) -> bool,
) -> bool {
    if min > 0 {
        return node_match(inner, term, budget, &|rest| {
            repeat_match(inner, rest, min - 1, max.map(|m| m - 1), budget, cont)
        });
    }
    if max == Some(0) {
        return cont(term);
    }
    if cont(term) {
        return true;
    }
    node_match(inner, term, budget, &|rest| {
        if rest.len() == term.len() {
            false
        } else {
            repeat_match(inner, rest, 0, max.map(|m| m - 1), budget, cont)
        }
    })
}

/// `<min-max>` against `term` -- `Automata.makeDecimalInterval`'s language.
///
/// With `digits > 0` the match is exactly `digits` decimal digits wide,
/// zero-padded (Lucene's `between(..., zeros = false)` with no `0*` prefix
/// loop). With `digits == 0` any width is accepted, leading zeros included
/// (Lucene's extra initial state with a `'0'` self-loop and epsilons into
/// every all-zeros-so-far state); in both cases the decimal value the digits
/// spell must lie in `min..=max`.
// ARITH: `budget.get() == 0` returns before the decrement.
#[allow(clippy::arithmetic_side_effects)]
fn interval_match(
    term: &[u8],
    min: u32,
    max: u32,
    digits: usize,
    budget: &Cell<u64>,
    cont: &dyn Fn(&[u8]) -> bool,
) -> bool {
    if digits > 0 {
        return term
            .get(..digits)
            .is_some_and(|bytes| bytes.iter().all(u8::is_ascii_digit))
            && decimal_value_in_range(&term[..digits], min, max)
            && cont(&term[digits..]);
    }
    for (index, byte) in term.iter().enumerate() {
        if !byte.is_ascii_digit() {
            break;
        }
        let len = index.saturating_add(1);
        if budget.get() == 0 {
            return false;
        }
        budget.set(budget.get() - 1);
        if decimal_value_in_range(&term[..len], min, max) && cont(&term[len..]) {
            return true;
        }
    }
    false
}

/// Whether the ASCII decimal digits in `digits` spell a value in `min..=max`.
/// Leading zeros are insignificant; a value too large for the `u32` bounds is
/// simply out of range rather than an overflow.
// ARITH: the `significant.len() > 10` early return caps the accumulator at
// 10 decimal digits, so `value` stays below `10^10` and `value * 10 + d`
// below `10^11` -- three orders of magnitude inside `u64`. Every byte in
// `significant` is an ASCII digit (the callers slice a run
// `take_while(is_ascii_digit)` proved), so `b - b'0'` cannot underflow.
#[allow(clippy::arithmetic_side_effects)]
fn decimal_value_in_range(digits: &[u8], min: u32, max: u32) -> bool {
    let significant = digits
        .iter()
        .position(|b| *b != b'0')
        .map_or(&digits[digits.len()..], |i| &digits[i..]);
    // `u32::MAX` is 10 digits, so 11 significant digits cannot be in range.
    if significant.len() > 10 {
        return false;
    }
    let mut value: u64 = 0;
    for b in significant {
        value = value * 10 + u64::from(b - b'0');
    }
    value >= u64::from(min) && value <= u64::from(max)
}

fn concat_match(
    nodes: &[Node],
    term: &[u8],
    budget: &Cell<u64>,
    cont: &dyn Fn(&[u8]) -> bool,
) -> bool {
    match nodes.split_first() {
        None => cont(term),
        Some((first, rest)) => node_match(first, term, budget, &|r| {
            concat_match(rest, r, budget, cont)
        }),
    }
}

#[cfg(test)]
mod tests;
