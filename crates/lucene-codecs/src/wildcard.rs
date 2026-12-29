//! Wildcard and prefix patterns over term bytes: the term side of
//! `WildcardQuery` and `PrefixQuery`.
//!
//! A wildcard's automaton is `WildcardQuery.toAutomaton`'s
//! ([`lucene_util::automaton::wildcard_automaton`]). The pattern is kept as
//! tokens too, for what a dictionary walk asks before it runs one (a literal
//! prefix or ending, the grams every match contains) and for matching single
//! terms.

/// One token of a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Token {
    /// A single literal byte that must match exactly.
    Literal(u8),
    /// `?`: exactly one code point.
    AnyOne,
    /// `*`: any number of code points.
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

/// The width in bytes a UTF-8 lead byte claims.
fn char_width(lead: u8) -> usize {
    match lead {
        0x00..=0x7F => 1,
        0x80..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xFF => 4,
    }
}

/// A wildcard ([`Self::new`]) or prefix ([`Self::prefix`]) pattern over
/// whole terms.
///
/// A wildcard is over code points, so it matches only terms that are UTF-8.
/// The exception is one of `*`s alone, which Lucene answers with every term
/// of the field, whatever its bytes. A prefix matches any bytes after it. An
/// empty wildcard matches nothing, not even the empty term, as in Lucene.
#[derive(Debug, Clone)]
pub struct WildcardPattern {
    tokens: Vec<Token>,
    /// The wildcard as written; `None` for a prefix.
    source: Option<String>,
    /// Whether only terms that are UTF-8 can match.
    utf8: bool,
}

impl WildcardPattern {
    /// `WildcardQuery(Term)`: `*` is any run of characters, `?` any one, and
    /// `\` takes the character after it literally (itself, at the end of the
    /// pattern). Bytes that are not UTF-8 are read as replacement characters;
    /// Lucene has a `String` here.
    // ARITH: `i` is a byte index into `pattern` held below `pattern.len()` by
    // the loop condition, and a slice length is at most `isize::MAX`, so
    // `i + 1` and `i += 2` cannot reach `usize::MAX`.
    #[allow(clippy::arithmetic_side_effects)]
    pub fn new(pattern: &[u8]) -> Self {
        let source = String::from_utf8_lossy(pattern).into_owned();
        let pattern = source.as_bytes();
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
        let utf8 = tokens.iter().any(|t| *t != Token::AnyMany);
        Self {
            tokens,
            source: Some(source),
            utf8,
        }
    }

    /// `PrefixQuery(Term)`: every term starting with `prefix`, whatever the
    /// bytes after it.
    pub fn prefix(prefix: &[u8]) -> Self {
        let mut tokens: Vec<Token> = prefix.iter().map(|&b| Token::Literal(b)).collect();
        tokens.push(Token::AnyMany);
        Self {
            tokens,
            source: None,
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
        !self.tokens.is_empty() && self.accepts_bytes(term) && matches_tokens(&self.tokens, term)
    }

    /// Whether `term`'s bytes can match at all (see the type's doc).
    pub fn accepts_bytes(&self, term: &[u8]) -> bool {
        !self.utf8 || crate::automaton::is_code_points(term)
    }

    /// [`Self::to_dfa`], compiled once per pattern for the process: a query is
    /// expanded in every segment of every search. Bounded: cleared when full.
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

    /// The wildcard's byte DFA, exactly its language; `None` when it is too
    /// large to determinize, and for a [`Self::prefix`], which needs none.
    pub(crate) fn to_dfa(&self) -> Option<crate::automaton::ByteDfa> {
        use lucene_util::automaton::{wildcard_automaton, Utf32ToUtf8};
        let source = self.source.as_deref()?;
        if source.len() > crate::automaton::MAX_NFA_STATES {
            return None;
        }
        let bytes = Utf32ToUtf8::new().convert(&wildcard_automaton(source));
        crate::automaton::from_byte_automaton(&bytes)
    }

    /// Whether the pattern is a literal run then only `*`s (`foo*`).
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

    /// The bytes every match starts with: the literals before the first
    /// wildcard.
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

/// Matches the whole of `term`, which must be UTF-8 if a `?` or a further
/// token follows a `*`. A mismatch lets the last `*` take one more character:
/// where an earlier `*` ends never matters once a later one is reached.
// ARITH: `at < term.len()` where a character is stepped over, and a width is
// at most 4; `t` stays at most `tokens.len()`.
#[allow(clippy::arithmetic_side_effects)]
fn matches_tokens(tokens: &[Token], term: &[u8]) -> bool {
    let (mut t, mut at) = (0usize, 0usize);
    // After the last `*`: the token that follows it and where it was tried.
    let mut retry: Option<(usize, usize)> = None;
    loop {
        match tokens.get(t) {
            Some(Token::AnyMany) => {
                t += 1;
                if t == tokens.len() {
                    return true;
                }
                retry = Some((t, at));
                continue;
            }
            Some(Token::Literal(b)) if term.get(at) == Some(b) => {
                t += 1;
                at += 1;
                continue;
            }
            Some(Token::AnyOne) if at < term.len() => {
                t += 1;
                at += char_width(term[at]);
                continue;
            }
            None if at == term.len() => return true,
            _ => {}
        }
        let Some((after, from)) = retry else {
            return false;
        };
        if from >= term.len() {
            return false;
        }
        let from = from + char_width(term[from]);
        retry = Some((after, from));
        (t, at) = (after, from);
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
