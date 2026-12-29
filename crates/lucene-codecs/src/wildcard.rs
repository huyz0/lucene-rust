//! Wildcard/prefix glob matching over already-decoded term bytes — the term
//! side of what real Lucene's `o.a.l.util.automaton` + `WildcardQuery`/
//! `PrefixQuery`/`AutomatonQuery` machinery does when it compiles a pattern
//! into a `CompiledAutomaton`/`ByteRunAutomaton` and drives
//! `IntersectTermsEnum` to walk only the trie blocks that can possibly
//! contain a match.
//!
//! ## What is here
//!
//! A glob-style pattern (`*` = zero-or-more code points, `?` = exactly one code
//! point, everything else literal) plus prefix matching, tested by linear scan
//! over [`crate::blocktree::FieldTerms`]'s sorted terms
//! ([`crate::blocktree::FieldTerms::intersect`]). This covers `PrefixQuery`
//! and `WildcardQuery`. A prefix pattern narrows the scan to a binary-searched
//! range first (see [`WildcardPattern::literal_prefix`]). Regular expressions and
//! the edit-distance automaton are in [`crate::regexp`] and [`crate::fuzzy`];
//! the compiled-automaton intersection of the block tree is in
//! [`crate::automaton`].
//!
//! `\`-escaping of literal `*`/`?` **is** supported (see
//! [`WildcardPattern::new`]'s doc comment) — this mirrors real
//! `WildcardQuery.toAutomaton`'s `WILDCARD_ESCAPE` handling exactly.

/// One token of a compiled glob pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Token {
    /// A single literal byte that must match exactly.
    Literal(u8),
    /// `?` — exactly one arbitrary Unicode codepoint (1-4 UTF-8 bytes; see
    /// [`WildcardPattern`]'s doc for why this isn't 1 byte).
    AnyOne,
    /// `*` — zero or more arbitrary codepoints.
    AnyMany,
}

/// Mandatory end of a wildcard term. The offset is a lower bound
/// on the number of bytes before the final pair.
#[derive(Clone, Copy)]
pub(crate) struct LiteralTail {
    pub offset: u16,
    pub pair: [u8; 2],
    pub earlier: Option<[u8; 2]>,
}

/// Number of UTF-8 bytes the codepoint starting at `term`'s first byte
/// occupies, or `1` as a fallback when `term` is empty or its first byte
/// isn't a valid UTF-8 lead byte (this port's terms have no guaranteed UTF-8
/// validity — see [`WildcardPattern`]'s doc). Only inspects the leading
/// byte's high bits, the same cheap technique `Character.charCount`'s
/// surrogate-pair check mirrors for UTF-16 -- doesn't validate continuation
/// bytes, so a truncated/invalid multi-byte sequence still advances by the
/// lead byte's nominal width rather than falling back to 1, matching "best
/// effort at the position claimed by the lead byte" rather than full UTF-8
/// validation (this module already doesn't validate term bytes as UTF-8
/// anywhere else).
fn utf8_codepoint_len(term: &[u8]) -> usize {
    match term.first() {
        None => 1,
        Some(&b) if b & 0x80 == 0x00 => 1, // 0xxxxxxx: ASCII
        Some(&b) if b & 0xE0 == 0xC0 => 2, // 110xxxxx
        Some(&b) if b & 0xF0 == 0xE0 => 3, // 1110xxxx
        Some(&b) if b & 0xF8 == 0xF0 => 4, // 11110xxx
        Some(_) => 1,                      // continuation byte or invalid lead: fall back
    }
}

/// A compiled glob-style wildcard pattern over raw term bytes: `*` matches
/// zero or more codepoints, `?` matches exactly one Unicode **codepoint** (1-4
/// UTF-8 bytes), every other byte matches itself literally. `?`'s width
/// deliberately isn't 1 byte: real Lucene's `WildcardQuery.toAutomaton`
/// (`WildcardQuery.java`) walks the pattern with `codePointAt`/`charCount`
/// and maps `?` to `Automata.makeAnyChar()` — one arbitrary codepoint, not
/// one encoded byte — so a `?` next to a multi-byte character (e.g. `"a?"`
/// against `"a€"`, `€` = 3 UTF-8 bytes) must consume the whole character to
/// match what real Lucene returns for the equivalent `WildcardQuery`.
///
/// A glob ([`Self::new`]) matches only terms that are valid UTF-8, as
/// Lucene's `WildcardQuery` automaton is built over code points and so has no
/// path through other bytes; a [`Self::prefix`] pattern matches any bytes
/// after the prefix, as `PrefixQuery`'s binary automaton does.
#[derive(Debug, Clone)]
pub struct WildcardPattern {
    tokens: Vec<Token>,
    utf8: bool,
}

impl WildcardPattern {
    /// Compiles a glob pattern from raw bytes (e.g. `b"foo*"`, `b"a?c"`),
    /// supporting `\` as an escape character exactly the way real Lucene's
    /// `WildcardQuery.toAutomaton` (`WILDCARD_ESCAPE = '\\'`) does: a `\`
    /// followed by another byte forces that following byte to be treated as
    /// a plain literal, even if it's itself `*` or `?` (`\*` matches a
    /// literal `*`, `\?` matches a literal `?`, `\\` matches a literal `\`).
    /// A trailing `\` with nothing after it (no byte left to escape) falls
    /// back to matching a literal `\` itself, mirroring
    /// `WildcardQuery.toAutomaton`'s `case WILDCARD_ESCAPE` fallthrough to
    /// its `default` branch when `i + length >= wildcardText.length()`.
    /// Escaping any byte other than `*`/`?`/`\` is a harmless no-op: that
    /// byte would already have been a plain `Literal` unescaped, same as
    /// real Lucene (escaping a non-special codepoint just re-adds it as
    /// `Automata.makeChar`, identical to the unescaped `default` case).
    // ARITH: `i` is a byte index into `pattern` held below `pattern.len()` by
    // the loop condition, and a slice length is at most `isize::MAX`, so
    // `i + 1` and `i += 2` cannot reach `usize::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    pub fn new(pattern: &[u8]) -> Self {
        let mut tokens = Vec::with_capacity(pattern.len());
        let mut i = 0;
        while i < pattern.len() {
            let b = pattern[i];
            if b == b'\\' {
                if let Some(&escaped) = pattern.get(i + 1) {
                    tokens.push(Token::Literal(escaped));
                    i += 2;
                    continue;
                }
                // Trailing, unpaired `\`: literal backslash.
                tokens.push(Token::Literal(b'\\'));
                i += 1;
                continue;
            }
            tokens.push(match b {
                b'*' => Token::AnyMany,
                b'?' => Token::AnyOne,
                other => Token::Literal(other),
            });
            i += 1;
        }
        Self { tokens, utf8: true }
    }

    /// A pure prefix pattern (`PrefixQuery`-equivalent): every term starting
    /// with `prefix` matches, nothing else. Expressed as a `WildcardPattern`
    /// so it shares the same `matches`/`intersect` machinery as glob
    /// patterns (`prefix*` would do the same thing via [`Self::new`]; this
    /// constructor just avoids relying on the caller to append `*` itself).
    pub fn prefix(prefix: &[u8]) -> Self {
        let mut tokens: Vec<Token> = prefix.iter().map(|&b| Token::Literal(b)).collect();
        tokens.push(Token::AnyMany);
        Self {
            tokens,
            utf8: false,
        }
    }

    /// Grams ([`crate::term_ngram`]) every matching term contains: the literal
    /// runs between wildcards, with the term's start and end as boundary
    /// symbols where a run touches them (`*ing` needs `ing` then the end).
    /// Empty when no run is long enough to form a gram. A superset filter:
    /// each candidate is still confirmed by [`Self::matches`].
    pub(crate) fn required_grams(&self) -> Vec<u32> {
        use crate::term_ngram::{gram_key, BOUNDARY};
        fn flush(run: &mut Vec<u32>, keys: &mut Vec<u32>) {
            if run.len() >= 3 {
                keys.extend(run.windows(3).map(gram_key));
            } else if run.len() == 2 {
                keys.push(gram_key(run));
            }
            run.clear();
        }
        let mut keys = Vec::new();
        let mut run: Vec<u32> = Vec::new();
        if matches!(self.tokens.first(), Some(Token::Literal(_))) {
            run.push(BOUNDARY);
        }
        for t in &self.tokens {
            match t {
                Token::Literal(b) => run.push(u32::from(*b)),
                _ => flush(&mut run, &mut keys),
            }
        }
        if matches!(self.tokens.last(), Some(Token::Literal(_))) {
            run.push(BOUNDARY);
        }
        flush(&mut run, &mut keys);
        keys.sort_unstable();
        keys.dedup();
        keys
    }

    /// Tests whether `term` matches this pattern in full (the entire term
    /// must be consumed — `matches` is not a "contains" or "starts with"
    /// test unless the pattern itself ends in `*`).
    pub fn matches(&self, term: &[u8]) -> bool {
        self.accepts_bytes(term) && matches_from(&self.tokens, term)
    }

    /// Whether `term`'s bytes can match at all: any bytes for a prefix
    /// pattern, valid UTF-8 only for a glob (see the type's doc).
    pub fn accepts_bytes(&self, term: &[u8]) -> bool {
        !self.utf8 || std::str::from_utf8(term).is_ok()
    }

    /// A byte DFA accepting a **superset** of this pattern's matches, for
    /// term-dictionary intersection (see `crate::automaton`). Literals and `*`
    /// are exact; `?` is [`crate::automaton::Nfa::lenient_char`], exact for
    /// ASCII and a superset around multi-byte or truncated characters. Every
    /// term it accepts is still confirmed by [`Self::matches`].
    /// [`Self::to_dfa`], compiled once per pattern for the process: a prefix
    /// or wildcard query is expanded in every segment of every search, and the
    /// subset construction behind the automaton was half of a keyword prefix
    /// query's time. Lucene compiles its automaton once per query; this keeps
    /// the last few hundred patterns. Bounded: cleared when full.
    pub(crate) fn to_dfa_cached(&self) -> Option<std::sync::Arc<crate::automaton::CompiledDfa>> {
        if let Some(hit) = DFA_CACHE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&self.tokens)
        {
            return hit.clone();
        }
        let dfa = self.to_dfa().map(|dfa| {
            use crate::automaton::CompiledDfa;
            std::sync::Arc::new(if self.tokens.contains(&Token::AnyMany) {
                CompiledDfa::new(dfa)
            } else {
                CompiledDfa::finite(dfa)
            })
        });
        let bytes = entry_bytes(&self.tokens, &dfa);
        if bytes > MAX_CACHED_BYTES / 4 {
            return dfa;
        }
        let mut cache = DFA_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let held: usize = cache
            .iter()
            .map(|(tokens, dfa)| entry_bytes(tokens, dfa))
            .sum();
        if cache.len() >= MAX_CACHED_PATTERNS || held.saturating_add(bytes) > MAX_CACHED_BYTES {
            cache.clear();
        }
        cache.insert(self.tokens.clone(), dfa.clone());
        dfa
    }

    /// Each question mark consumes at least one byte. Stars may be empty.
    /// Decline the optional filter if the offset does not fit.
    pub(crate) fn literal_tail(&self) -> Option<LiteralTail> {
        let [before @ .., Token::Literal(a), Token::Literal(b)] = self.tokens.as_slice() else {
            return None;
        };
        Some(LiteralTail {
            offset: u16::try_from(before.iter().filter(|t| **t != Token::AnyMany).count()).ok()?,
            pair: [*a, *b],
            earlier: match before {
                [.., Token::Literal(x), Token::Literal(y)] => Some([*x, *y]),
                _ => None,
            },
        })
    }

    /// A bounded wildcard has no loop and can prune whole term blocks.
    pub(crate) fn bounded_wildcard(&self) -> bool {
        self.tokens.contains(&Token::AnyOne) && !self.tokens.contains(&Token::AnyMany)
    }

    pub(crate) fn to_dfa(&self) -> Option<crate::automaton::ByteDfa> {
        let mut nfa = crate::automaton::Nfa::new();
        let start = nfa.state()?;
        let mut s = start;
        for token in &self.tokens {
            s = match *token {
                Token::Literal(b) => {
                    let t = nfa.state()?;
                    nfa.range(s, b, b, t);
                    t
                }
                Token::AnyMany => {
                    let hub = nfa.state()?;
                    nfa.epsilon(s, hub);
                    nfa.range(hub, 0x00, 0xFF, hub);
                    hub
                }
                Token::AnyOne => {
                    let t = nfa.state()?;
                    nfa.lenient_char(s, t)?;
                    t
                }
            };
        }
        nfa.determinize(start, s)
    }

    /// Whether the pattern is a literal run then only `*`s (`foo*`): every
    /// term starting with [`Self::literal_prefix`] matches.
    pub fn is_bare_prefix(&self) -> bool {
        let lit = self
            .tokens
            .iter()
            .take_while(|t| matches!(t, Token::Literal(_)))
            .count();
        lit < self.tokens.len()
            && self.tokens[lit..]
                .iter()
                .all(|t| matches!(t, Token::AnyMany))
    }

    /// The pattern's longest literal leading byte run, e.g. `b"foo*ba?"` ->
    /// `b"foo"`, `b"*abc"` -> `b""`, `b"abc"` -> `b"abc"`. Every term this
    /// pattern can match must start with this run, since a `Literal` token
    /// can never match a different byte and `AnyOne`/`AnyMany` only appear
    /// after it — used by [`crate::blocktree::FieldTerms::intersect`] to
    /// narrow its scan to a contiguous sorted range via binary search before
    /// falling back to a per-candidate [`Self::matches`] test, rather than
    /// scanning the field's entire term `Vec` unconditionally.
    pub fn literal_prefix(&self) -> Vec<u8> {
        self.tokens
            .iter()
            .take_while(|t| matches!(t, Token::Literal(_)))
            .map(|t| match t {
                Token::Literal(b) => *b,
                _ => unreachable!("take_while already filtered to Literal"),
            })
            .collect()
    }
}

/// Recursive backtracking glob matcher (`tokens` against `term`). `*` is the
/// only token that can match a variable number of bytes, so the recursion
/// only branches there (try consuming 0, 1, 2, ... bytes of `term` for the
/// `*`, short-circuiting as soon as one branch matches) — every other token
/// advances both `tokens` and `term` by exactly one step (`?` by one
/// codepoint's worth of bytes, everything else by exactly one byte). Worst
/// case this is **multiplicative**, not additive, in the number of `*`
/// tokens: each `*` tries up to `term.len()+1` splits and recurses into the
/// rest of the pattern, which can itself branch at a later `*` -- `O(term.
/// len()^k)` for `k` non-adjacent stars, not `O(k * term.len())`. Real
/// wildcard queries are short and rarely have more than one or two `*`s, so
/// this is not worth replacing with a DP/NFA table here (a real automaton
/// is in [`crate::automaton`]), but a
/// pattern with several `*`s against a long term is a genuine, unguarded
/// pathological case, not just a theoretical one.
fn matches_from(tokens: &[Token], term: &[u8]) -> bool {
    match tokens.first() {
        None => term.is_empty(),
        Some(Token::Literal(b)) => match term.first() {
            Some(t) if t == b => matches_from(&tokens[1..], &term[1..]),
            _ => false,
        },
        Some(Token::AnyOne) => {
            if term.is_empty() {
                false
            } else {
                let n = utf8_codepoint_len(term).min(term.len());
                matches_from(&tokens[1..], &term[n..])
            }
        }
        Some(Token::AnyMany) => {
            // Consume the run of consecutive `*`s at once (collapses
            // `**`/`***` to the same behavior as a single `*`, avoiding
            // exponential blowup on adjacent stars) then try every possible
            // split of `term` between "consumed by this `*`" and "left for
            // the rest of the pattern."
            let mut rest_tokens = tokens;
            while matches!(rest_tokens.first(), Some(Token::AnyMany)) {
                rest_tokens = &rest_tokens[1..];
            }
            // Lucene's star is a loop over code points, so it never ends inside
            // one: `*??` does not match the lone character `€`. A literal that
            // follows starts a character, and so only matches at one's start.
            let splits = 0..=term.len();
            match rest_tokens.first() {
                None => return true,
                Some(Token::Literal(b)) => {
                    for split in splits {
                        if term.get(split) == Some(b) && matches_from(rest_tokens, &term[split..]) {
                            return true;
                        }
                    }
                }
                Some(_) => {
                    for split in splits {
                        let inside = term.get(split).is_some_and(|b| b & 0xC0 == 0x80);
                        if !inside && matches_from(rest_tokens, &term[split..]) {
                            return true;
                        }
                    }
                }
            }
            false
        }
    }
}

type DfaCache = std::collections::HashMap<Vec<Token>, CachedDfa>;

type CachedDfa = Option<std::sync::Arc<crate::automaton::CompiledDfa>>;

/// What an entry of [`DFA_CACHE`] holds: the pattern and its automaton.
fn entry_bytes(tokens: &[Token], dfa: &CachedDfa) -> usize {
    size_of_val(tokens).saturating_add(dfa.as_ref().map_or(0, |d| d.ram_bytes()))
}

/// The process-wide automata of [`WildcardPattern::to_dfa_cached`], by
/// pattern.
static DFA_CACHE: std::sync::LazyLock<std::sync::Mutex<DfaCache>> =
    std::sync::LazyLock::new(Default::default);

/// Patterns [`DFA_CACHE`] holds before it is cleared.
const MAX_CACHED_PATTERNS: usize = 512;

/// Bytes ([`entry_bytes`]) [`DFA_CACHE`] holds before it is cleared; an
/// entry over a quarter of this is used and not kept.
const MAX_CACHED_BYTES: usize = 16 << 20;

#[cfg(test)]
mod tests;
