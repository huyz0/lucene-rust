//! Regular-expression matching over already-decoded term bytes -- the term
//! side of what real Lucene's `org.apache.lucene.search.RegexpQuery` does
//! when it parses a pattern into an `o.a.l.util.automaton.RegExp` and
//! compiles that into a `CompiledAutomaton`/`ByteRunAutomaton` driving
//! `IntersectTermsEnum`'s trie walk. Structurally this module is the same
//! "match predicate + prefix-narrowed `FieldTerms` scan" shape
//! `fuzzy.rs`/`wildcard.rs` already established (see [`RegexpPattern::
//! literal_prefix`] and `crate::blocktree::FieldTerms::regexp_intersect`).
//!
//! ## Grammar: Lucene's `RegExp`, not PCRE
//!
//! The parser below implements `o.a.l.util.automaton.RegExp`'s **whole**
//! grammar as `RegexpQuery(Term)` enables it -- `RegExp.ALL` (`0xff`) syntax
//! flags, zero match flags -- production by production. `RegExp.ALL` turns on
//! `INTERSECTION | EMPTY | ANYSTRING | AUTOMATON | INTERVAL`; the
//! `DEPRECATED_COMPLEMENT` flag (`0x10000`) is **not** part of `ALL`, so `~`
//! is an ordinary literal character, exactly as it is in real Lucene when a
//! caller uses the default constructor.
//!
//! | Syntax | Meaning | Lucene flag |
//! |---|---|---|
//! | `a` | the literal codepoint `a` | always |
//! | `\a` | escaped literal (`\` before a non-alphabetic codepoint) | always |
//! | `.` | any single codepoint (`Automata.makeAnyChar`) | always |
//! | `"..."` | literal string, no escapes honoured inside | always |
//! | `()` | the empty string | always |
//! | `(e)` | grouping | always |
//! | `e1\|e2` | union | always |
//! | `e1&e2` | intersection | `INTERSECTION` |
//! | `e?` `e*` `e+` | optional / repeat / repeat-at-least-once | always |
//! | `e{n}` `e{n,}` `e{n,m}` | bounded repetition | always |
//! | `[abc]` `[a-z]` `[^a-z]` | character class over codepoints | always |
//! | `\d \D \s \S \w \W \\` | predefined classes, inside or outside `[...]` | always |
//! | `#` | the empty language (matches nothing) | `EMPTY` |
//! | `@` | any string | `ANYSTRING` |
//! | `<n-m>` | numeric interval | `INTERVAL` |
//! | `<identifier>` | named automaton | `AUTOMATON` |
//!
//! Named automata (`<identifier>`) parse, then fail at compile time with
//! [`RegexpError::NamedAutomatonNotFound`] -- real Lucene behaves identically
//! for `RegexpQuery`, whose `DEFAULT_PROVIDER` returns `null` for every name
//! and whose `RegExp.toAutomaton` then throws
//! `IllegalArgumentException("'" + s + "' not found")`.
//!
//! Deliberately **not** supported, and the only two gaps left:
//!
//! - `RegExp.CASE_INSENSITIVE` / `CASE_INSENSITIVE_RANGE` **match** flags.
//!   `RegexpQuery(Term)` passes match flags `0`, so this only affects a
//!   caller who would have constructed `RegexpQuery(term, syntaxFlags,
//!   matchFlags, ...)` explicitly -- and this port has no such API surface.
//! - `RegExp.DEPRECATED_COMPLEMENT` (`~`). Not in `RegExp.ALL`, removed
//!   outright in Lucene 11, and `[^...]` covers what it was used for.
//!
//! ## Codepoints, not bytes
//!
//! Real Lucene builds a **UTF-32 codepoint** automaton and then converts it
//! to a UTF-8 byte automaton with `UTF32ToUTF8` before running it over term
//! bytes. This module skips the conversion and decodes the candidate term's
//! UTF-8 on the fly instead, which gives the same answer: `.`, `[...]` and a
//! literal all consume exactly one **codepoint**, so `.` against `"€"` (3
//! UTF-8 bytes) matches, and `[^a]` against `"€"` matches.
//!
//! A term byte sequence that is **not** valid UTF-8 matches nothing, which is
//! also what real Lucene does: `UTF32ToUTF8` can only ever emit well-formed
//! UTF-8 byte sequences, so no compiled `RegExp` automaton accepts an
//! ill-formed one. The pattern itself is decoded leniently
//! (`String::from_utf8_lossy`), since it reaches this module from a `String`
//! in every caller.
//!
//! ## Whole-term-match convention
//!
//! Real `RegexpQuery` always matches a term's **entire** length -- there is
//! no partial/substring-match mode, unlike some general-purpose regex
//! engines' default behavior. [`RegexpPattern::matches`] enforces this
//! directly (the backtracking search only succeeds when it consumes the
//! candidate term exactly to its end), so e.g. pattern `ca` does **not**
//! match term `cat` (see this module's `whole_term_match_*` tests).
//!
//! ## How a pattern runs over a term dictionary
//!
//! The parsed tree compiles to an **exact** byte DFA ([`RegexpPattern::to_dfa`]:
//! Thompson construction over UTF-8 byte paths, `&` as a product automaton,
//! `<n-m>` as a digit automaton, subset construction, pruning, byte classes),
//! built once per pattern and cached ([`RegexpPattern::compiled`]).
//! `crate::blocktree::FieldTerms::regexp_intersect_states` then picks the
//! cheapest of three ways to enumerate the matching terms. Wherever Lucene
//! runs a pattern at all, all three return exactly what its
//! `IntersectTermsEnum` does (pinned by `tests/regexp_intersect_fixtures.rs`
//! against a Lucene-written dictionary, the lazy automaton forced on every
//! fixture pattern); the lazy path also runs patterns Lucene rejects, where
//! the backtracking matcher is the reference instead:
//!
//! - the **lockstep walk** -- the dictionary's blocks walked with the
//!   automaton, a sub-block descended only while its prefix is live, floor
//!   blocks skipped by their lead bytes, the rest of a block dropped once an
//!   entry sorts past every live byte, and a state that accepts exactly the
//!   well-formed UTF-8 suffixes answered by a UTF-8 validator;
//! - the **term n-gram index** (`crate::term_ngram`) for a pattern with no
//!   literal prefix that still forces literal text ([`RegexpPattern::
//!   required_grams`]: `.*zz.*`, `.*a0`), once the field has been asked
//!   such queries often enough to build it;
//! - a **lazily determinized** automaton (`crate::automaton::LazyDfa`) for a
//!   pattern whose full DFA is too large to build -- the ones Lucene rejects
//!   by default with `TooComplexToDeterminizeException`.
//!
//! The backtracking matcher below ([`RegexpPattern::matches`]) remains the
//! specification the automata are tested against. A pattern too large even
//! as an NFA is refused by the term-dictionary walk, as Lucene refuses one it
//! cannot determinize.

use std::cell::Cell;
use std::fmt;

/// Hard ceiling on total backtracking steps `RegexpPattern::matches` will
/// spend on a single term, regardless of pattern shape -- see that method's
/// doc comment for why bounded repetition (`{n,m}`) makes this necessary.
/// Chosen generously above any realistic legitimate match (worst-case
/// legitimate patterns in this module's test suite spend well under 10_000
/// steps) while still bounding a pathological nested-repeat pattern to a
/// bounded, sub-second amount of work. Real Lucene's equivalent guard is
/// `Operations.DEFAULT_DETERMINIZE_WORK_LIMIT`, which caps the *construction*
/// of the DFA rather than the matching, and throws
/// `TooComplexToDeterminizeException` instead of reporting "no match".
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

/// The largest legal Unicode codepoint -- `Character.MAX_CODE_POINT`, the
/// upper bound of `Automata.makeAnyChar()`'s single transition.
const MAX_CODE_POINT: u32 = 0x10_FFFF;

/// A parse (or compile) error for a malformed pattern. Each variant mirrors
/// one `IllegalArgumentException` real Lucene's `RegExp` parser throws, with
/// the same triggering condition; `pos` is the codepoint index into the
/// pattern at which Lucene reports the same failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegexpError {
    /// Java: `"unexpected end-of-string"` -- `RegExp.next()` ran off the end,
    /// e.g. a pattern ending in a lone `\`.
    UnexpectedEndOfString,
    /// Java: `"expected '<c>' at position <pos>"` -- a `)`, `]`, `"`, `>` or
    /// `}` the grammar required was missing.
    ExpectedChar { expected: char, pos: usize },
    /// Java: `"integer expected at position <pos>"` -- a `{` repetition with
    /// no digits after it.
    IntegerExpected { pos: usize },
    /// Java: `"invalid repetition range(out of order): n..m"`.
    InvalidRepetitionRange { min: u32, max: u32 },
    /// Java: `"invalid character class \\<c>"` -- a `\` before an alphabetic
    /// codepoint that is not one of `d D s S w W`.
    InvalidCharacterClass(char),
    /// Java: `"interval syntax error at position <pos>"` -- a `<n-m>` whose
    /// bounds are not two non-negative decimal integers separated by exactly
    /// one `-`.
    IntervalSyntax { pos: usize },
    /// Java: `"illegal identifier at position <pos>"` -- reserved for
    /// `<n-m>` when the `INTERVAL` flag is off. Unreachable through
    /// [`RegexpPattern::new`] (which is always `RegExp.ALL`), kept so the
    /// error surface matches Lucene's one-for-one.
    IllegalIdentifier { pos: usize },
    /// Java: `"'<name>' not found"` -- `<identifier>` with no
    /// `AutomatonProvider` that knows the name, which is every case for
    /// `RegexpQuery`, whose `DEFAULT_PROVIDER` always returns `null`.
    NamedAutomatonNotFound(String),
    /// Java: `"end-of-string expected at position <pos>"` -- trailing input
    /// the grammar could not consume, i.e. an unmatched `)`.
    EndOfStringExpected { pos: usize },
    /// Java: `"invalid range: from (<from>) cannot be > to (<to>)"` --
    /// `makeCharRange` on a class range written high-to-low, like `[z-a]`.
    InvalidRange { from: u32, to: u32 },
}

impl fmt::Display for RegexpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegexpError::UnexpectedEndOfString => write!(f, "unexpected end-of-string"),
            RegexpError::ExpectedChar { expected, pos } => {
                write!(f, "expected '{expected}' at position {pos}")
            }
            RegexpError::InvalidRange { from, to } => {
                write!(f, "invalid range: from ({from}) cannot be > to ({to})")
            }
            RegexpError::IntegerExpected { pos } => {
                write!(f, "integer expected at position {pos}")
            }
            RegexpError::InvalidRepetitionRange { min, max } => {
                write!(f, "invalid repetition range(out of order): {min}..{max}")
            }
            RegexpError::InvalidCharacterClass(c) => {
                write!(f, "invalid character class \\{c}")
            }
            RegexpError::IntervalSyntax { pos } => {
                write!(f, "interval syntax error at position {pos}")
            }
            RegexpError::IllegalIdentifier { pos } => {
                write!(f, "illegal identifier at position {pos}")
            }
            RegexpError::NamedAutomatonNotFound(name) => write!(f, "'{name}' not found"),
            RegexpError::EndOfStringExpected { pos } => {
                write!(f, "end-of-string expected at position {pos}")
            }
        }
    }
}

impl std::error::Error for RegexpError {}

/// One node of a parsed pattern's tree. Kinds correspond one-to-one to
/// `RegExp.Kind`, minus the deprecated complement and with `REGEXP_OPTIONAL`/
/// `REGEXP_REPEAT`/`REGEXP_REPEAT_MIN`/`REGEXP_REPEAT_MINMAX` folded into one
/// [`Node::Repeat`] (they differ only in their `min`/`max` bounds) and
/// `REGEXP_CHAR_RANGE` folded into [`Node::Class`] (a one-range class).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Node {
    /// `#` -- `REGEXP_EMPTY`, the empty language: matches nothing at all.
    Empty,
    /// `.` -- `REGEXP_ANYCHAR`.
    AnyChar,
    /// A single literal codepoint -- `REGEXP_CHAR`.
    Char(char),
    /// `"..."`, `()` and the string form of a group -- `REGEXP_STRING`.
    Str(String),
    /// `[...]` -- `REGEXP_CHAR_CLASS`/`REGEXP_CHAR_RANGE`, inclusive
    /// codepoint ranges. `negated` is Lucene's `[^...]`, built there as
    /// `anyChar & complement(class)`, i.e. still exactly one codepoint wide.
    Class {
        ranges: Vec<(u32, u32)>,
        negated: bool,
    },
    /// `REGEXP_CONCATENATION`.
    Concat(Vec<Node>),
    /// `|` -- `REGEXP_UNION`.
    Alt(Vec<Node>),
    /// `&` -- `REGEXP_INTERSECTION`.
    Intersect(Box<Node>, Box<Node>),
    /// `?`/`*`/`+`/`{n}`/`{n,}`/`{n,m}` and `@` (as `AnyChar{0,}`).
    /// `max == None` means unbounded.
    Repeat {
        inner: Box<Node>,
        min: u32,
        max: Option<u32>,
    },
    /// `<n-m>` -- `REGEXP_INTERVAL`. `digits > 0` forces a fixed, zero-padded
    /// width (Lucene sets it when both bounds were written with the same
    /// number of digits); `digits == 0` accepts any width, leading zeros
    /// included. See `Automata.makeDecimalInterval`.
    Interval { min: u32, max: u32, digits: usize },
}

/// A compiled Lucene `RegExp` pattern (see the module doc for the grammar)
/// over raw term bytes. Mirrors `wildcard.rs`'s `WildcardPattern`: a small,
/// cheap-to-build value that [`crate::blocktree::FieldTerms`]'s scanning
/// logic tests every candidate term against.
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
    /// Parses `pattern` into a compiled pattern, or a [`RegexpError`] for
    /// exactly the inputs real Lucene's
    /// `new RegExp(text, RegExp.ALL).toAutomaton(RegexpQuery.DEFAULT_PROVIDER)`
    /// rejects.
    ///
    /// `pattern` is taken as bytes because every term-side API in this crate
    /// is byte-oriented, but it is a *string* in Lucene and in every caller
    /// here, so it is decoded as UTF-8 with the usual lossy replacement of
    /// ill-formed sequences before parsing.
    pub fn new(pattern: &[u8]) -> Result<Self, RegexpError> {
        Self::parse(&String::from_utf8_lossy(pattern))
    }

    /// [`Self::new`] for a pattern already known to be a string. This is the
    /// shape `RegExp`'s own constructor has; [`std::str::FromStr`] is
    /// implemented in terms of it, so `"cat.*".parse::<RegexpPattern>()`
    /// works too.
    pub fn parse(pattern: &str) -> Result<Self, RegexpError> {
        Self::parse_with_flags(pattern, ALL)
    }

    /// [`Self::new`] with an explicit set of `RegExp` syntax flags
    /// ([`INTERSECTION`], [`EMPTY`], [`ANYSTRING`], [`AUTOMATON`],
    /// [`INTERVAL`], or [`ALL`]): an operator whose flag is off is an
    /// ordinary codepoint, and `<...>` fails as Lucene does with its flag
    /// off. `~` (the deprecated complement flag) is not supported and reads
    /// as a literal here, so a caller refuses that flag itself.
    pub fn with_flags(pattern: &[u8], flags: u32) -> Result<Self, RegexpError> {
        Self::parse_with_flags(&String::from_utf8_lossy(pattern), flags)
    }

    fn parse_with_flags(pattern: &str, flags: u32) -> Result<Self, RegexpError> {
        let compiled = CompileCache {
            key: CompileKey {
                source: pattern.to_owned(),
                flags,
                case_insensitive: false,
                dictionary: false,
            },
            cell: std::sync::OnceLock::new(),
        };
        // `RegExp` short-circuits the empty pattern to `makeString("")`.
        if pattern.is_empty() {
            return Ok(Self {
                root: Node::Str(String::new()),
                compiled,
            });
        }
        let chars: Vec<char> = pattern.chars().collect();
        let mut p = Parser {
            chars: &chars,
            pos: 0,
            flags,
        };
        let root = p.parse_union()?;
        if p.pos < p.chars.len() {
            // Only reachable via a stray, unmatched ')' at the top level.
            return Err(RegexpError::EndOfStringExpected { pos: p.pos });
        }
        Ok(Self { root, compiled })
    }

    /// Tests whether `term` matches this pattern **in full** -- real
    /// `RegexpQuery`'s whole-term-match convention (see the module doc):
    /// e.g. pattern `ca` does not match term `cat`, only term `ca` exactly.
    pub fn matches(&self, term: &[u8]) -> bool {
        // A step budget, not just a nesting-depth cap: bounded repetition
        // (`{n,m}`) lets small, innocent-looking numbers combine
        // multiplicatively when nested (e.g. `(a{1,15}){1,15}` against a
        // long run of `a`s with no trailing match), and `RegexpQuery`
        // patterns can come from an untrusted query string, so this
        // backtracking matcher needs a hard ceiling on total work rather
        // than trusting every pattern to terminate promptly. Exceeding the
        // budget is treated as "no match" (never a panic or a hang) -- the
        // same fail-safe direction real Lucene's automaton construction
        // takes when a pattern would blow up (it rejects it up front
        // instead of exploring it at query time).
        let budget = Cell::new(MATCH_STEP_BUDGET);
        node_match(&self.root, term, &budget, &|rest| rest.is_empty())
    }

    /// The length of the shortest prefix of `term` that no matching term can
    /// begin with, or `None` when every prefix of `term` is still viable.
    ///
    /// This is the capability a `CompiledAutomaton`/`ByteRunAutomaton` gives
    /// `IntersectTermsEnum`: *the automaton is in a dead state, so stop*. Over a sorted
    /// term array it turns into a skip -- when `dead_prefix_len(term)` is
    /// `Some(k)`, every term sharing `term[..k]` is a guaranteed non-match, so
    /// a scan can binary-search straight past the whole run instead of testing
    /// each one. `crate::blocktree::FieldTerms::regexp_intersect` does exactly
    /// that.
    ///
    /// Viability is monotone -- if no term can start with `term[..k]`, none
    /// can start with any longer prefix either -- so the shortest dead prefix
    /// is found by binary search over the length, in `O(log n)` matcher runs
    /// rather than `n`.
    ///
    /// The underlying test is a sound over-approximation of "some extension of
    /// this prefix matches", so a `None` here never means a missed skip that
    /// would have been wrong; it only ever means less pruning.
    pub fn dead_prefix_len(&self, term: &[u8]) -> Option<usize> {
        if self.could_match_prefix(term) {
            return None;
        }
        // A pattern that accepts nothing at all (`#`) kills even the empty
        // prefix, which the binary search below assumes is alive.
        if !self.could_match_prefix(&[]) {
            return Some(0);
        }
        // Invariant: `lo` is viable (the empty prefix always is, since the
        // pattern would then have to reject every term), `hi` is dead.
        let (mut lo, mut hi) = (0usize, term.len());
        // ARITH: `lo < hi <= term.len() <= isize::MAX` throughout (`lo` only
        // moves up to `mid < hi` and `hi` only down to `mid > lo`), so
        // `hi - lo` cannot underflow and `lo + (hi - lo) / 2` cannot overflow.
        #[allow(clippy::arithmetic_side_effects)]
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            // Only split on a UTF-8 boundary: a dead prefix that cuts a
            // codepoint in half would skip terms that share half a character.
            let mid = (mid..=term.len())
                .find(|&i| i == term.len() || (term[i] & 0xC0) != 0x80)
                .unwrap_or(term.len());
            if mid >= hi {
                break;
            }
            if self.could_match_prefix(&term[..mid]) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(hi)
    }

    /// Whether **some** term beginning with `prefix` could match. See
    /// [`Self::dead_prefix_len`]; `false` here is the dead-state signal.
    pub fn could_match_prefix(&self, prefix: &[u8]) -> bool {
        let budget = Cell::new(MATCH_STEP_BUDGET);
        node_prefix_match(&self.root, prefix, &budget, &|rest| rest.is_empty())
    }

    /// A byte DFA accepting **exactly** this pattern's language, for
    /// term-dictionary intersection -- `&` as a product automaton and `<n-m>`
    /// as a digit automaton, as Lucene's `RegExp.toAutomaton` builds them.
    /// `None` when the pattern is too large to determinize, and then
    /// [`Self::matches`] answers alone.
    pub fn to_dfa(&self) -> Option<crate::automaton::ByteDfa> {
        let (nfa, start, end) = self.to_nfa()?;
        nfa.determinize(start, end)
    }

    /// The pattern's NFA and its start and end states, for
    /// [`crate::automaton::LazyDfa`] when [`Self::to_dfa`] is too large to
    /// build. `None` past `automaton::MAX_NFA_STATES`, and also when an `&`
    /// operand or their product exceeds `automaton::MAX_DFA_STATES` -- an
    /// intersection is built eagerly even here, so such a pattern falls back
    /// to the backtracking matcher.
    pub(crate) fn to_nfa(&self) -> Option<(crate::automaton::Nfa, u32, u32)> {
        self.nfa_with_limit(usize::MAX)
    }

    fn nfa_with_limit(&self, limit: usize) -> Option<(crate::automaton::Nfa, u32, u32)> {
        let mut nfa = crate::automaton::Nfa::new();
        let start = nfa.state()?;
        let end = node_nfa(&mut nfa, &self.root, start, &mut Construction::new(limit))?;
        Some((nfa, start, end))
    }

    /// [`Self::to_dfa`], compiled for a term-dictionary walk
    /// ([`crate::automaton::CompiledDfa`]) and cached -- on this pattern for
    /// every segment, and process-wide for the same text and options.
    /// `None` when the pattern is too large to determinize.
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
        normalize_dictionary(&mut self.root);
        if matches!(self.root, Node::Str(_))
            || matches!(&self.root, Node::Concat(parts)
                if parts.len() >= crate::automaton::MAX_NFA_STATES
                    && parts.iter().all(|p| matches!(p, Node::Char(_))))
        {
            return DictionaryMatcher::Tree;
        }
        let mut fallback = None;
        let eager = self.cached_dfa(false, || {
            let nfa = self.nfa_with_limit(DICTIONARY_SUBSET_LIMIT);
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
            None => DictionaryMatcher::mixed(&self.root).unwrap_or(DictionaryMatcher::Tree),
        }
    }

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

    /// This pattern under `RegExp.ASCII_CASE_INSENSITIVE`, which Lucene 10.5
    /// treats as `CASE_INSENSITIVE`: a character, alone, in a string or
    /// alone in a class, matches its whole case-equivalence class
    /// (`toCaseInsensitiveChar`, `CaseFolding.expand`); ranges stay as
    /// written.
    pub fn ascii_case_insensitive(&self) -> Self {
        if self.compiled.key.case_insensitive {
            return self.clone();
        }
        Self {
            root: ascii_case_fold(&self.root),
            compiled: CompileCache {
                key: CompileKey {
                    case_insensitive: true,
                    ..self.compiled.key.clone()
                },
                cell: std::sync::OnceLock::new(),
            },
        }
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

// RegExp.makeConcatenation coalesces literals through nested groups.
// Append only the written text. A Repeat is never expanded here.
fn append_literal(node: &Node, out: &mut String) -> bool {
    match node {
        Node::Char(c) => out.push(*c),
        Node::Str(s) => out.push_str(s),
        Node::Concat(parts) => return parts.iter().all(|part| append_literal(part, out)),
        _ => return false,
    }
    true
}

// Merge equivalent intervals once before expanding repeated classes.
// Do this after case folding: singleton members and explicit ranges
// have different folding rules.
fn normalize_dictionary(node: &mut Node) {
    match node {
        Node::Class { ranges, .. } if ranges.len() > 1 => {
            ranges.sort_unstable();
            ranges.dedup_by(|next, prev| {
                if next.0 <= prev.1.saturating_add(1) {
                    prev.1 = prev.1.max(next.1);
                    true
                } else {
                    false
                }
            });
        }
        Node::Concat(nodes) | Node::Alt(nodes) => nodes.iter_mut().for_each(normalize_dictionary),
        Node::Intersect(a, b) => {
            normalize_dictionary(a);
            normalize_dictionary(b);
        }
        Node::Repeat { inner, .. } => {
            normalize_dictionary(inner);
            if matches!(inner.as_ref(), Node::Concat(_)) {
                let mut literal = String::new();
                if append_literal(inner, &mut literal) {
                    **inner = Node::Str(literal);
                }
            }
        }
        _ => {}
    }
}

impl DictionaryMatcher {
    // A large literal alternative must not force unrelated branches
    // through recursive matching. Share one bounded NFA across the rest.
    fn mixed(root: &Node) -> Option<Self> {
        let Node::Alt(branches) = root else {
            return None;
        };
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
        let mut build = Construction::new(DICTIONARY_SUBSET_LIMIT);
        for (_, minimum, branch, index) in candidates {
            if failures >= 2 || minimum >= nfa.remaining_states() {
                fallback.push(index);
                continue;
            }
            let entry = nfa.state()?;
            if let Some(end) = node_nfa(&mut nfa, branch, entry, &mut build) {
                nfa.epsilon(start, entry);
                nfa.epsilon(end, accept);
            } else {
                nfa.discard_detached(entry);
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

// Shared by both sides of nested intersections and all repeated copies.
// The dictionary budget also bounds speculative work on detached branches.
struct Construction {
    limit: usize,
    remaining: usize,
    product_bytes: usize,
    products: std::collections::HashMap<usize, crate::automaton::ByteDfa>,
}

impl Construction {
    fn new(limit: usize) -> Self {
        Self {
            limit,
            remaining: limit,
            product_bytes: 16 << 20,
            products: std::collections::HashMap::new(),
        }
    }
}

/// Thompson construction of `node`'s language, entered at `from`; returns the
/// state the language ends in. Code points become UTF-8 byte paths
/// (`UTF32ToUTF8`), so an ill-formed term byte never reaches an end state --
/// the same rule [`node_match`] applies by decoding.
fn node_nfa(
    nfa: &mut crate::automaton::Nfa,
    node: &Node,
    from: u32,
    build: &mut Construction,
) -> Option<u32> {
    build.remaining = build.remaining.checked_sub(1)?;
    match node {
        // No path reaches this end: the empty language.
        Node::Empty => nfa.state(),
        Node::AnyChar => {
            let to = nfa.state()?;
            nfa.any_code_point(from, to)?;
            Some(to)
        }
        Node::Char(c) => {
            let mut buf = [0u8; 4];
            nfa.bytes(from, c.encode_utf8(&mut buf).as_bytes())
        }
        Node::Str(s) => nfa.bytes(from, s.as_bytes()),
        Node::Class { ranges, negated } => {
            let to = nfa.state()?;
            let complement;
            let ranges = if *negated {
                complement = crate::automaton::complement_ranges(ranges);
                &complement
            } else {
                ranges
            };
            build.remaining = build.remaining.checked_sub(ranges.len())?;
            for &(lo, hi) in ranges {
                nfa.code_points(from, lo, hi, to)?;
            }
            Some(to)
        }
        Node::Concat(nodes) => {
            let mut s = from;
            for n in nodes {
                s = node_nfa(nfa, n, s, build)?;
            }
            Some(s)
        }
        Node::Alt(nodes) => {
            let to = nfa.state()?;
            for n in nodes {
                // Each alternative gets its own entry state, so one branch's
                // loops can never be re-entered from another's.
                let entry = nfa.state()?;
                nfa.epsilon(from, entry);
                let end = node_nfa(nfa, n, entry, build)?;
                nfa.epsilon(end, to);
            }
            Some(to)
        }
        // `Operations.intersection`: each side determinized on its own, their
        // product taken, and the result copied in. Exact, where approximating
        // by the left side made every accepted term need the backtracker.
        Node::Intersect(a, b) => {
            // A repeat visits the same immutable subtree many times.
            // Keep products local to this build, never across queries.
            let id = std::ptr::from_ref(node).addr();
            if let Some(product) = build.products.get(&id) {
                return nfa.embed(from, product);
            }
            let product = node_dfa(a, build)?.intersect(&node_dfa(b, build)?)?;
            let end = nfa.embed(from, &product)?;
            if build.limit != usize::MAX {
                build.product_bytes = build.product_bytes.checked_sub(product.ram_bytes())?;
                build.products.insert(id, product);
            }
            Some(end)
        }
        Node::Repeat { inner, min, max } => {
            // A repeated character needs at least an entry and an end
            // state per copy, in addition to the existing start state.
            if matches!(inner.as_ref(), Node::Char(_))
                && *min as usize >= crate::automaton::MAX_NFA_STATES / 2
            {
                return None;
            }
            let mut s = from;
            for _ in 0..*min {
                let entry = nfa.state()?;
                nfa.epsilon(s, entry);
                s = node_nfa(nfa, inner, entry, build)?;
            }
            match max {
                None => {
                    let hub = nfa.state()?;
                    nfa.epsilon(s, hub);
                    let entry = nfa.state()?;
                    nfa.epsilon(hub, entry);
                    let end = node_nfa(nfa, inner, entry, build)?;
                    nfa.epsilon(end, hub);
                    Some(hub)
                }
                Some(max) => {
                    let to = nfa.state()?;
                    nfa.epsilon(s, to);
                    for _ in *min..*max {
                        let entry = nfa.state()?;
                        nfa.epsilon(s, entry);
                        s = node_nfa(nfa, inner, entry, build)?;
                        nfa.epsilon(s, to);
                    }
                    Some(to)
                }
            }
        }
        Node::Interval { min, max, digits } => interval_nfa(nfa, from, *min, *max, *digits),
    }
}

/// `node` alone, determinized: one side of an intersection.
fn node_dfa(node: &Node, build: &mut Construction) -> Option<crate::automaton::ByteDfa> {
    let mut nfa = crate::automaton::Nfa::new();
    let start = nfa.state()?;
    let end = node_nfa(&mut nfa, node, start, build)?;
    nfa.determinize_with_limit(start, end, build.limit)
}

/// `Automata.makeDecimalInterval`'s language, exactly (see [`interval_match`]
/// for the semantics this must agree with): with `digits > 0`, strings of
/// exactly that many digits whose value is in `min..=max`; with `digits ==
/// 0`, any width, leading zeros included.
// ARITH: bounds are `u32`s widened to `u64`; powers of ten go through
// `checked_pow` (`digits` can ask for up to `10^19` and beyond), so `p - 1`
// runs only on a `p >= 1`; `l` counts decimal lengths `1..=10`, so `l - 1`
// is at least 0.
#[allow(clippy::arithmetic_side_effects)]
fn interval_nfa(
    nfa: &mut crate::automaton::Nfa,
    from: u32,
    min: u32,
    max: u32,
    digits: usize,
) -> Option<u32> {
    let to = nfa.state()?;
    let (min, max) = (u64::from(min), u64::from(max));
    let pow10 = |n: usize| 10u64.checked_pow(n as u32);
    if digits > 0 {
        // Wider than `u32` can reach: only the part below 10^digits matters.
        let top = pow10(digits).map_or(u64::MAX, |p| p - 1);
        let hi = max.min(top);
        if min <= hi {
            let lo_s = format!("{min:0digits$}");
            let hi_s = format!("{hi:0digits$}");
            nfa.fixed_width_digits(from, lo_s.as_bytes(), hi_s.as_bytes(), to)?;
        }
        return Some(to);
    }
    // Any width: leading zeros, then the significant digits of a value in
    // range, one fixed-width band per length. Zero itself is one or more
    // zeros.
    let zeros = nfa.state()?;
    nfa.epsilon(from, zeros);
    nfa.range(zeros, b'0', b'0', zeros);
    if min == 0 {
        let z = nfa.state()?;
        nfa.range(from, b'0', b'0', z);
        nfa.range(z, b'0', b'0', z);
        nfa.epsilon(z, to);
    }
    for l in 1..=10usize {
        let (Some(band_lo), Some(band_hi)) = (pow10(l - 1), pow10(l)) else {
            break;
        };
        let lo = min.max(band_lo);
        let hi = max.min(band_hi - 1);
        if lo <= hi {
            let (lo_s, hi_s) = (lo.to_string(), hi.to_string());
            nfa.fixed_width_digits(zeros, lo_s.as_bytes(), hi_s.as_bytes(), to)?;
        }
    }
    Some(to)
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

/// Code points whose case equivalents a code point's own upper and lower
/// case mappings miss (`CaseFolding.expand`'s closure): the Kelvin and
/// Angstrom signs, the Ohm sign, long s, capital sharp s and the Greek
/// letters with a second lower-case form.
const EXTRA_FOLDS: &[&[char]] = &[
    &['k', 'K', '\u{212A}'],
    &['s', 'S', '\u{17F}'],
    &['\u{E5}', '\u{C5}', '\u{212B}'],
    &['\u{3C9}', '\u{3A9}', '\u{2126}'],
    &['\u{DF}', '\u{1E9E}'],
    &['\u{3B8}', '\u{398}', '\u{3D1}', '\u{3F4}'],
    &['\u{3B2}', '\u{392}', '\u{3D0}'],
    &['\u{3B5}', '\u{395}', '\u{3F5}'],
    &['\u{3BA}', '\u{39A}', '\u{3F0}'],
    &['\u{3C0}', '\u{3A0}', '\u{3D6}'],
    &['\u{3C1}', '\u{3A1}', '\u{3F1}'],
    &['\u{3C3}', '\u{3A3}', '\u{3C2}'],
    &['\u{3C6}', '\u{3A6}', '\u{3D5}'],
    &['\u{3B9}', '\u{399}', '\u{345}', '\u{1FBE}'],
    &['\u{3BC}', '\u{39C}', '\u{B5}'],
];

/// `c` and every code point of its case-equivalence class: what
/// `RegExp.toCaseInsensitiveChar` matches (`CaseFolding.expand`) under
/// `ASCII_CASE_INSENSITIVE` or `CASE_INSENSITIVE`.
fn case_equivalents(c: char) -> Vec<char> {
    let mut out = vec![c];
    let single = |v: Vec<char>| -> Option<char> {
        match v.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    };
    let mut k = 0usize;
    while let Some(&x) = out.get(k) {
        k = k.saturating_add(1);
        for y in [
            single(x.to_lowercase().collect()),
            single(x.to_uppercase().collect()),
        ]
        .into_iter()
        .flatten()
        {
            if !out.contains(&y) {
                out.push(y);
            }
        }
        if let Some(group) = EXTRA_FOLDS.iter().find(|g| g.contains(&x)) {
            for &y in *group {
                if !out.contains(&y) {
                    out.push(y);
                }
            }
        }
    }
    out.sort_unstable();
    out
}

/// `c` as `toCaseInsensitiveChar` builds it: a class of its case
/// equivalents, or `c` itself when it has none.
fn ascii_case_char(c: char) -> Node {
    let all = case_equivalents(c);
    if all.len() == 1 {
        return Node::Char(c);
    }
    Node::Class {
        ranges: all.iter().map(|&x| (x as u32, x as u32)).collect(),
        negated: false,
    }
}

/// A class under case insensitivity: each single code point gains its case
/// equivalents (`parseCharClass`); a range stays as written, as only
/// `CASE_INSENSITIVE_RANGE` widens it.
fn case_fold_class(ranges: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
    for &(lo, hi) in ranges {
        out.push((lo, hi));
        if lo == hi {
            if let Some(c) = char::from_u32(lo) {
                out.extend(
                    case_equivalents(c)
                        .into_iter()
                        .filter(|&x| x != c)
                        .map(|x| (x as u32, x as u32)),
                );
            }
        }
    }
    out
}

/// [`RegexpPattern::ascii_case_insensitive`]'s tree.
fn ascii_case_fold(node: &Node) -> Node {
    match node {
        Node::Char(c) => ascii_case_char(*c),
        Node::Str(s) => Node::Concat(s.chars().map(ascii_case_char).collect()),
        Node::Class { ranges, negated } => Node::Class {
            ranges: case_fold_class(ranges),
            negated: *negated,
        },
        Node::Concat(items) => Node::Concat(items.iter().map(ascii_case_fold).collect()),
        Node::Alt(items) => Node::Alt(items.iter().map(ascii_case_fold).collect()),
        Node::Intersect(a, b) => {
            Node::Intersect(Box::new(ascii_case_fold(a)), Box::new(ascii_case_fold(b)))
        }
        Node::Repeat { inner, min, max } => Node::Repeat {
            inner: Box::new(ascii_case_fold(inner)),
            min: *min,
            max: *max,
        },
        other => other.clone(),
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

/// Decodes the codepoint at the start of `term`, returning it with its UTF-8
/// width, or `None` when `term` is empty or does not begin with a well-formed
/// UTF-8 sequence. `None` means "no automaton compiled from a `RegExp` can
/// match here" -- real Lucene's `UTF32ToUTF8` only ever emits well-formed
/// UTF-8, so an ill-formed term byte is unmatchable there too.
fn next_char(term: &[u8]) -> Option<(u32, usize)> {
    let first = *term.first()?;
    let width = match first {
        0x00..=0x7F => return Some((first as u32, 1)),
        0xC2..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF4 => 4,
        _ => return None,
    };
    let bytes = term.get(..width)?;
    // `str::from_utf8` rejects overlongs, surrogates and out-of-range
    // sequences, which is exactly the set `UTF32ToUTF8` never produces.
    let s = std::str::from_utf8(bytes).ok()?;
    let c = s.chars().next()?;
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
                // `[^...]` is `anyChar & complement(class)` in Lucene, so it
                // is still bounded above by `MAX_CODE_POINT`; `next_char`
                // already guarantees that, but stating it keeps the parallel
                // to `Automata.makeAnyChar` explicit.
                if in_class != *negated && cp <= MAX_CODE_POINT {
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

/// Backtracking matcher in **prefix** mode: could *any* string beginning with
/// `term` match `node` (and then `cont`)?
///
/// Running out of input part-way through a node counts as success, because a
/// longer term could still supply what is missing. This is the "is this state
/// dead?" question `ByteRunAutomaton` answers for `IntersectTermsEnum` -- see
/// [`RegexpPattern::dead_prefix_len`] -- expressed for a backtracker instead
/// of a DFA.
///
/// It is a sound **over**-approximation: it may return `true` where nothing
/// actually matches (costing pruning, never correctness), and it never returns
/// `false` when some extension could match. The one place that matters is
/// `Node::Intersect`, where only the left side is consulted, since
/// `L(a & b)` is a subset of `L(a)`.
// ARITH: same two invariants as `node_match` -- the budget is checked against
// zero before it is decremented, and every `rest` is a suffix of its `term`.
#[allow(clippy::arithmetic_side_effects)]
fn node_prefix_match(
    node: &Node,
    term: &[u8],
    budget: &Cell<u64>,
    cont: &dyn Fn(&[u8]) -> bool,
) -> bool {
    let remaining = budget.get();
    if remaining == 0 {
        // Out of budget: claim viability rather than pruning, so a pattern
        // that exhausts the budget degrades to a full scan rather than to
        // wrong answers.
        return true;
    }
    budget.set(remaining - 1);
    match node {
        Node::Empty => false,
        Node::AnyChar => match next_char(term) {
            Some((_, w)) => cont(&term[w..]),
            // Empty input: a longer term supplies the character.
            None => term.is_empty(),
        },
        Node::Char(c) => match next_char(term) {
            Some((cp, w)) => cp == *c as u32 && cont(&term[w..]),
            None => term.is_empty(),
        },
        Node::Class { ranges, negated } => match next_char(term) {
            Some((cp, w)) => {
                let in_class = ranges.iter().any(|&(lo, hi)| cp >= lo && cp <= hi);
                in_class != *negated && cp <= MAX_CODE_POINT && cont(&term[w..])
            }
            None => term.is_empty(),
        },
        Node::Str(s) => {
            if let Some(rest) = term.strip_prefix(s.as_bytes()) {
                cont(rest)
            } else {
                // A term that is itself a prefix of the literal is still
                // viable.
                s.as_bytes().starts_with(term)
            }
        }
        Node::Concat(nodes) => concat_prefix_match(nodes, term, budget, cont),
        Node::Alt(alts) => alts
            .iter()
            .any(|n| node_prefix_match(n, term, budget, cont)),
        Node::Intersect(a, _) => node_prefix_match(a, term, budget, cont),
        Node::Repeat { inner, min, max } => {
            repeat_prefix_match(inner, term, *min, *max, budget, cont)
        }
        Node::Interval { min, max, digits } => {
            let available = term.iter().take_while(|b| b.is_ascii_digit()).count();
            // A digit run that reaches the end of the input can still grow
            // into (or past) a matching one, so it stays viable. Everything
            // else is decided by the real interval match, with the
            // prefix-mode continuation carrying on from there.
            if available == term.len() {
                return true;
            }
            interval_match(term, *min, *max, *digits, budget, cont)
        }
    }
}

fn concat_prefix_match(
    nodes: &[Node],
    term: &[u8],
    budget: &Cell<u64>,
    cont: &dyn Fn(&[u8]) -> bool,
) -> bool {
    match nodes.split_first() {
        None => cont(term),
        Some((first, rest)) => node_prefix_match(first, term, budget, &|r| {
            concat_prefix_match(rest, r, budget, cont)
        }),
    }
}

/// [`repeat_match`] in prefix mode.
// ARITH: identical to `repeat_match`'s: `min > 0` guards `min - 1`, and
// `max.is_none() || max >= min` (established by all five `Node::Repeat`
// construction sites, preserved by the paired decrements) plus the
// `max == Some(0)` early return guard `m - 1`.
#[allow(clippy::arithmetic_side_effects)]
fn repeat_prefix_match(
    inner: &Node,
    term: &[u8],
    min: u32,
    max: Option<u32>,
    budget: &Cell<u64>,
    cont: &dyn Fn(&[u8]) -> bool,
) -> bool {
    if term.is_empty() {
        // Anything still to come can be supplied by a longer term, except
        // where the body itself accepts nothing.
        return !matches!(inner, Node::Empty) || min == 0;
    }
    if min > 0 {
        return node_prefix_match(inner, term, budget, &|rest| {
            repeat_prefix_match(inner, rest, min - 1, max.map(|m| m - 1), budget, cont)
        });
    }
    if max == Some(0) {
        return cont(term);
    }
    if cont(term) {
        return true;
    }
    node_prefix_match(inner, term, budget, &|rest| {
        if rest.len() == term.len() {
            false
        } else {
            repeat_prefix_match(inner, rest, 0, max.map(|m| m - 1), budget, cont)
        }
    })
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

/// Recursive-descent parser mirroring `RegExp`'s own productions
/// (`parseUnionExp` / `parseInterExp` / `parseConcatExp` / `parseRepeatExp` /
/// `parseCharClassExp` / `parseCharClasses` / `parseSimpleExp` /
/// `parseCharExp`), one method each, with `RegExp.ALL` syntax flags always
/// on. Positions are codepoint indices, matching `RegExp`'s error messages
/// for a BMP-only pattern.
struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
    /// The `RegExp` syntax flags that are on: an operator whose flag is off
    /// is an ordinary codepoint.
    flags: u32,
}

impl Parser<'_> {
    fn peek_is(&self, set: &str) -> bool {
        self.chars.get(self.pos).is_some_and(|c| set.contains(*c))
    }

    fn more(&self) -> bool {
        self.pos < self.chars.len()
    }

    /// `RegExp.match(c)`: consume `c` if it is next.
    // ARITH: `self.pos` is a cursor into `self.chars`, only ever advanced past
    // a codepoint the surrounding `get`/`peek_is`/`more` proved is there, so
    // it never exceeds `self.chars.len()` -- itself at most `isize::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    fn eat(&mut self, c: char) -> bool {
        if self.chars.get(self.pos) == Some(&c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    /// `RegExp.next()`: consume and return the next codepoint, or fail.
    // ARITH: `self.pos` is a cursor into `self.chars`, only ever advanced past
    // a codepoint the surrounding `get`/`peek_is`/`more` proved is there, so
    // it never exceeds `self.chars.len()` -- itself at most `isize::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    fn next(&mut self) -> Result<char, RegexpError> {
        let c = *self
            .chars
            .get(self.pos)
            .ok_or(RegexpError::UnexpectedEndOfString)?;
        self.pos += 1;
        Ok(c)
    }

    /// `parseUnionExp`: `inter ('|' inter)*`.
    fn parse_union(&mut self) -> Result<Node, RegexpError> {
        let mut alts = vec![self.parse_inter()?];
        while self.eat('|') {
            alts.push(self.parse_inter()?);
        }
        Ok(if alts.len() == 1 {
            alts.pop().expect("just checked len == 1")
        } else {
            Node::Alt(alts)
        })
    }

    /// `parseInterExp`: `concat ('&' concat)*` (the `INTERSECTION` flag is
    /// always on here, since `RegexpQuery` uses `RegExp.ALL`).
    fn parse_inter(&mut self) -> Result<Node, RegexpError> {
        let mut node = self.parse_concat()?;
        while self.flags & INTERSECTION != 0 && self.eat('&') {
            let rhs = self.parse_concat()?;
            node = Node::Intersect(Box::new(node), Box::new(rhs));
        }
        Ok(node)
    }

    /// `parseConcatExp`: one atom, then more until `)`, `|`, `&` or end of
    /// input. The first atom is gathered **unconditionally** -- Lucene's
    /// `iterativeParseExp` calls its gather function before testing its stop
    /// condition -- so a pattern that opens with `|` or `&` takes that
    /// codepoint as an ordinary literal rather than as an operator with an
    /// empty left-hand side.
    fn parse_concat(&mut self) -> Result<Node, RegexpError> {
        let mut nodes = vec![self.parse_repeat()?];
        let stops = if self.flags & INTERSECTION != 0 {
            ")|&"
        } else {
            ")|"
        };
        while self.more() && !self.peek_is(stops) {
            nodes.push(self.parse_repeat()?);
        }
        Ok(if nodes.len() == 1 {
            nodes.pop().expect("just checked len == 1")
        } else {
            Node::Concat(nodes)
        })
    }

    /// `parseRepeatExp`: an atom followed by **any number** of postfix
    /// quantifiers -- Lucene loops `while (peek("?*+{"))`, so `a**` and
    /// `a?+` are legal (and mean the same as `a*`), not parse errors.
    // ARITH: `self.pos` is a cursor into `self.chars`, only ever advanced past
    // a codepoint the surrounding `get`/`peek_is`/`more` proved is there, so
    // it never exceeds `self.chars.len()` -- itself at most `isize::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    fn parse_repeat(&mut self) -> Result<Node, RegexpError> {
        let mut node = self.parse_char_class_exp()?;
        while self.peek_is("?*+{") {
            if self.eat('?') {
                node = Node::Repeat {
                    inner: Box::new(node),
                    min: 0,
                    max: Some(1),
                };
            } else if self.eat('*') {
                node = Node::Repeat {
                    inner: Box::new(node),
                    min: 0,
                    max: None,
                };
            } else if self.eat('+') {
                node = Node::Repeat {
                    inner: Box::new(node),
                    min: 1,
                    max: None,
                };
            } else {
                // `{`
                self.pos += 1;
                node = self.parse_repeat_bounds(node)?;
            }
        }
        Ok(node)
    }

    /// The `{n}` / `{n,}` / `{n,m}` tail of `parseRepeatExp`, entered with the
    /// `{` already consumed.
    fn parse_repeat_bounds(&mut self, inner: Node) -> Result<Node, RegexpError> {
        let digits_at = self.pos;
        let min = self
            .parse_number()?
            .ok_or(RegexpError::IntegerExpected { pos: digits_at })?;
        let max = if self.eat(',') {
            self.parse_number()?
        } else {
            Some(min)
        };
        if !self.eat('}') {
            return Err(RegexpError::ExpectedChar {
                expected: '}',
                pos: self.pos,
            });
        }
        if let Some(max) = max {
            if min > max {
                return Err(RegexpError::InvalidRepetitionRange { min, max });
            }
        }
        Ok(Node::Repeat {
            inner: Box::new(inner),
            min,
            max,
        })
    }

    /// A run of ASCII decimal digits, or `None` when there are none here.
    /// Java parses with `Integer.parseInt`, which throws on overflow; this
    /// reports the same failure as [`RegexpError::IntegerExpected`] since
    /// there is no other channel for it and no legitimate pattern reaches it.
    // ARITH: `self.pos` is a cursor into `self.chars`, only ever advanced past
    // a codepoint the surrounding `get`/`peek_is`/`more` proved is there, so
    // it never exceeds `self.chars.len()` -- itself at most `isize::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    fn parse_number(&mut self) -> Result<Option<u32>, RegexpError> {
        let start = self.pos;
        while self.peek_is("0123456789") {
            self.pos += 1;
        }
        if self.pos == start {
            return Ok(None);
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        // Java's `Integer.parseInt`: past `i32::MAX` is an error.
        text.parse::<i32>()
            .map(|n| Some(n as u32))
            .map_err(|_| RegexpError::IntegerExpected { pos: start })
    }

    /// `parseCharClassExp`: `'[' '^'? charclasses ']'` or a simple atom.
    fn parse_char_class_exp(&mut self) -> Result<Node, RegexpError> {
        if self.eat('[') {
            let negated = self.eat('^');
            let ranges = self.parse_char_classes()?;
            if !self.eat(']') {
                return Err(RegexpError::ExpectedChar {
                    expected: ']',
                    pos: self.pos,
                });
            }
            Ok(Node::Class { ranges, negated })
        } else {
            self.parse_simple()
        }
    }

    /// `parseCharClasses`: a do-while over class items, so `[]` is not an
    /// "empty class" error but a `]`-as-a-member parse that then fails to
    /// find its closing bracket -- exactly Lucene's behaviour.
    ///
    /// An **escaped** item (`\x`) is a single codepoint and may not open a
    /// range: Lucene's escape branch adds `c` and loops without ever checking
    /// for a following `-`, so `[\--z]` is the three members `-`, `-`, `z`,
    /// not the range `-`..`z`.
    fn parse_char_classes(&mut self) -> Result<Vec<(u32, u32)>, RegexpError> {
        let mut ranges = Vec::new();
        loop {
            if self.eat('\\') {
                if self.peek_is(PREDEFINED_ESCAPE_LEADS) {
                    self.expand_predefined(&mut ranges)?;
                } else {
                    let c = self.next()? as u32;
                    ranges.push((c, c));
                }
            } else {
                let lo = self.parse_char_exp()? as u32;
                if self.eat('-') {
                    let hi = self.parse_char_exp()? as u32;
                    if lo > hi {
                        return Err(RegexpError::InvalidRange { from: lo, to: hi });
                    }
                    ranges.push((lo, hi));
                } else {
                    ranges.push((lo, lo));
                }
            }
            if !(self.more() && !self.peek_is("]")) {
                break;
            }
        }
        Ok(ranges)
    }

    /// `expandPreDefined`: the `\\`, `\d`, `\D`, `\s`, `\S`, `\w`, `\W`
    /// classes, with every other alphabetic escape an error. Entered with the
    /// `\` already consumed and an alphabetic (or `\`) codepoint next.
    // ARITH: `self.pos` is a cursor into `self.chars`, only ever advanced past
    // a codepoint the surrounding `get`/`peek_is`/`more` proved is there, so
    // it never exceeds `self.chars.len()` -- itself at most `isize::MAX`.
    // The `- 1`/`+ 1` on the class boundaries are on ASCII constants
    // (`\t`, `\n`, `\r`, ' ', '0', '9', 'A', 'Z', '_', 'a', 'z'), none of
    // which is 0 or `u32::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    fn expand_predefined(&mut self, ranges: &mut Vec<(u32, u32)>) -> Result<(), RegexpError> {
        let c = *self.chars.get(self.pos).expect("caller checked peek");
        self.pos += 1;
        match c {
            '\\' => ranges.push(('\\' as u32, '\\' as u32)),
            'd' => ranges.push((u32::from(b'0'), u32::from(b'9'))),
            'D' => {
                ranges.push((0, u32::from(b'0') - 1));
                ranges.push((u32::from(b'9') + 1, MAX_CODE_POINT));
            }
            's' => {
                ranges.push((u32::from(b'\t'), u32::from(b'\n')));
                ranges.push((u32::from(b'\r'), u32::from(b'\r')));
                ranges.push((u32::from(b' '), u32::from(b' ')));
            }
            'S' => {
                ranges.push((0, u32::from(b'\t') - 1));
                ranges.push((u32::from(b'\n') + 1, u32::from(b'\r') - 1));
                ranges.push((u32::from(b'\r') + 1, u32::from(b' ') - 1));
                ranges.push((u32::from(b' ') + 1, MAX_CODE_POINT));
            }
            'w' => {
                ranges.push((u32::from(b'0'), u32::from(b'9')));
                ranges.push((u32::from(b'A'), u32::from(b'Z')));
                ranges.push((u32::from(b'_'), u32::from(b'_')));
                ranges.push((u32::from(b'a'), u32::from(b'z')));
            }
            'W' => {
                ranges.push((0, u32::from(b'0') - 1));
                ranges.push((u32::from(b'9') + 1, u32::from(b'A') - 1));
                ranges.push((u32::from(b'Z') + 1, u32::from(b'_') - 1));
                ranges.push((u32::from(b'_') + 1, u32::from(b'a') - 1));
                ranges.push((u32::from(b'z') + 1, MAX_CODE_POINT));
            }
            other => return Err(RegexpError::InvalidCharacterClass(other)),
        }
        Ok(())
    }

    /// `matchPredefinedCharacterClass`: a `\` followed by an alphabetic
    /// codepoint (or another `\`) outside a `[...]`. Returns `None` -- with
    /// the `\` consumed, exactly as Lucene's short-circuit leaves it -- when
    /// what follows is not one of those.
    fn match_predefined(&mut self) -> Result<Option<Node>, RegexpError> {
        if self.eat('\\') && self.peek_is(PREDEFINED_ESCAPE_LEADS) {
            let mut ranges = Vec::new();
            self.expand_predefined(&mut ranges)?;
            return Ok(Some(Node::Class {
                ranges,
                negated: false,
            }));
        }
        Ok(None)
    }

    /// `parseSimpleExp`.
    // ARITH: `self.pos` is a cursor into `self.chars`, only ever advanced past
    // a codepoint the surrounding `get`/`peek_is`/`more` proved is there, so
    // it never exceeds `self.chars.len()` -- itself at most `isize::MAX`.
    // The `self.pos - 1` inside is reached only after an `eat` that returned
    // true, which advanced `pos` past at least that one codepoint.
    #[allow(clippy::arithmetic_side_effects)]
    fn parse_simple(&mut self) -> Result<Node, RegexpError> {
        if self.eat('.') {
            return Ok(Node::AnyChar);
        }
        if self.flags & EMPTY != 0 && self.eat('#') {
            return Ok(Node::Empty);
        }
        if self.flags & ANYSTRING != 0 && self.eat('@') {
            // `makeAnyString()` -- any sequence of codepoints.
            return Ok(Node::Repeat {
                inner: Box::new(Node::AnyChar),
                min: 0,
                max: None,
            });
        }
        if self.eat('"') {
            let start = self.pos;
            while self.more() && !self.peek_is("\"") {
                self.pos += 1;
            }
            if !self.eat('"') {
                return Err(RegexpError::ExpectedChar {
                    expected: '"',
                    pos: self.pos,
                });
            }
            return Ok(Node::Str(self.chars[start..self.pos - 1].iter().collect()));
        }
        if self.eat('(') {
            if self.eat(')') {
                return Ok(Node::Str(String::new()));
            }
            let inner = self.parse_union()?;
            if !self.eat(')') {
                return Err(RegexpError::ExpectedChar {
                    expected: ')',
                    pos: self.pos,
                });
            }
            return Ok(inner);
        }
        if self.flags & (AUTOMATON | INTERVAL) != 0 && self.eat('<') {
            return self.parse_angle();
        }
        if let Some(node) = self.match_predefined()? {
            return Ok(node);
        }
        Ok(Node::Char(self.parse_char_exp()?))
    }

    /// The `<identifier>` / `<n-m>` production of `parseSimpleExp`, entered
    /// with the `<` already consumed.
    // ARITH: `self.pos` is a cursor into `self.chars`, only ever advanced past
    // a codepoint the surrounding `get`/`peek_is`/`more` proved is there, so
    // it never exceeds `self.chars.len()` -- itself at most `isize::MAX`.
    // `self.pos - 1` is reached only after `eat('>')` returned true. `s` is
    // non-empty whenever `s.len() - 1` runs, because `s.find('-')` returning
    // `None` returns first; `i + 1 <= s.len()` for the same reason; and
    // `s.len() - 1 - i` runs only past the `i == s.len() - 1` rejection, so
    // `i < s.len() - 1`.
    #[allow(clippy::arithmetic_side_effects)]
    fn parse_angle(&mut self) -> Result<Node, RegexpError> {
        let start = self.pos;
        while self.more() && !self.peek_is(">") {
            self.pos += 1;
        }
        if !self.eat('>') {
            return Err(RegexpError::ExpectedChar {
                expected: '>',
                pos: self.pos,
            });
        }
        let s: String = self.chars[start..self.pos - 1].iter().collect();
        let Some(i) = s.find('-') else {
            if self.flags & AUTOMATON == 0 {
                return Err(RegexpError::IntervalSyntax { pos: self.pos - 1 });
            }
            // AUTOMATON: no provider here, so this is Lucene's
            // `RegexpQuery.DEFAULT_PROVIDER` path, which always fails.
            return Err(RegexpError::NamedAutomatonNotFound(s));
        };
        if self.flags & INTERVAL == 0 {
            return Err(RegexpError::IllegalIdentifier { pos: self.pos - 1 });
        }
        let err = RegexpError::IntervalSyntax { pos: self.pos - 1 };
        if i == 0 || i == s.len() - 1 || Some(i) != s.rfind('-') {
            return Err(err);
        }
        // `Integer.parseInt` on each bound: past `i32::MAX` is a syntax error.
        let (Ok(a), Ok(b)) = (s[..i].parse::<i32>(), s[i + 1..].parse::<i32>()) else {
            return Err(err);
        };
        let (a, b) = (a as u32, b as u32);
        // `digits > 0` (a fixed, zero-padded width) only when both bounds
        // were written with the same number of characters.
        let digits = if i == s.len() - 1 - i { i } else { 0 };
        Ok(Node::Interval {
            min: a.min(b),
            max: a.max(b),
            digits,
        })
    }

    /// `parseCharExp`: an optional `\` then one codepoint.
    fn parse_char_exp(&mut self) -> Result<char, RegexpError> {
        self.eat('\\');
        self.next()
    }
}

/// The codepoints `RegExp` treats as "special escape or invalid escape" after
/// a `\`: every ASCII letter, plus `\` itself.
const PREDEFINED_ESCAPE_LEADS: &str = "\\ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

#[cfg(test)]
mod tests;
