//! **The port of Lucene's classic `QueryParser` is
//! `lucene_queryparser::classic`**; this module is an older, minimal
//! parser kept for its callers.
//!
//! A minimal query-string parser inspired by real Lucene's classic
//! `org.apache.lucene.queryparser.classic.QueryParser` (and its
//! `StandardQueryParser` sibling) -- **not** a port of either class. Those
//! are large, hand-written grammars (JavaCC-generated in the classic case)
//! covering range queries, configurable boolean-operator precedence,
//! per-field analyzers, fuzzy similarity tuning, and a great deal of
//! escaping-edge-case handling. This module is a from-scratch, deliberately
//! small parser that turns a hand-picked subset of that syntax straight into
//! this port's existing [`crate::query::Clause`] tree -- reusing the
//! already-differentially-verified `TermQuery`/`PhraseQuery`/`BooleanQuery`/
//! `WildcardQuery`/`PrefixQuery`/`FuzzyQuery`/`RegexpQuery`/`BoostQuery`
//! constructors (see `crates/lucene-search/src/query.rs`) rather than adding
//! any new query representation.
//!
//! ## Supported grammar (the exact subset this module parses)
//!
//! ```text
//! query       := (modifier? atom suffix?) (conjunction modifier? atom suffix?)*
//! conjunction := 'AND' | '&&' | 'OR' | '||'        (absence => default operator)
//! modifier    := '+' | '-' | 'NOT' | '!'           (absence => MOD_NONE)
//! atom        := group | term
//! group       := '(' query ')'
//! term        := (field ':')? termbody
//! field       := identifier (ASCII letters/digits/'_'/'-'/'.', 1+ chars)
//! termbody    := phrase | regexp | range | wordterm
//! phrase      := '"' char* '"'                     => Clause::Phrase
//! regexp      := '/' char* '/'                     => Clause::Regexp
//! range       := ('['|'{') bound 'TO' bound (']'|'}')  => Clause::PointsRange
//! wordterm    := bareword                          => Clause::Wildcard / Prefix / Term
//! suffix      := '^' float ('~' number)? | '~' number ('^' float)?
//! ```
//!
//! **Boolean operators: `+`/`-` *and* `AND`/`OR`/`NOT`, with real Lucene's
//! precedence rules.** This module is a port of
//! `QueryParserBase.addClause`'s truth table, `&&`/`||`/`!` aliases included:
//!
//! - `AND` (`&&`) retroactively makes the **preceding** clause required as
//!   well as the following one, unless that preceding clause was prohibited
//!   -- which is what makes `a AND b` come out as `+a +b` rather than
//!   `a +b`.
//! - `OR` (`||`) under the `And` default operator retroactively makes the
//!   preceding clause optional, so `a OR b` is `a b`, not `+a b`.
//! - `NOT` (`!`) is a *modifier*, identical to `-`; `a AND NOT b` is
//!   therefore `+a -b`.
//! - `+`/`-` are the same modifiers they always were, and win over the
//!   conjunction.
//! - The default operator (what an absent conjunction means) is
//!   [`DefaultOperator::Or`] -- real Lucene's default -- unless the caller
//!   uses [`parse_query_with_operator`] to select
//!   [`DefaultOperator::And`].
//!
//! `AND`/`OR`/`NOT` are recognized only as a **whole** uppercase bareword
//! token, exactly as JavaCC's tokenizer does with `<AND: ("AND"|"&&")>`
//! declared ahead of `<TERM>`: `ANDROID` and `NOTHING` are ordinary terms,
//! `and` is an ordinary term, and only a standalone `AND` is the operator.
//!
//! **A query whose clause list collapses to one entry with no modifier is
//! returned unwrapped**, not as a one-clause [`crate::query::BooleanQuery`] --
//! Java's `clauses.size() == 1 && firstQuery != null` shortcut.
//!
//! **Default field.** `parse_query`'s `default_field` parameter supplies the
//! field for a bare (no `field:` prefix) term/phrase/wildcard/etc. If a bare
//! term appears and no default field was given, parsing fails with
//! [`ParseError::MissingField`] rather than guessing -- there is no implicit
//! "search every field" behavior (real Lucene's `QueryParser`
//! always requires a default field for exactly this reason).
//!
//! **One level of explicit grouping**, via `(...)`, but nesting is not
//! artificially limited -- `parse_group` recurses through the same
//! `parse_query` entry point, so `((a AND-ish b) c)`-shaped nesting parses
//! fine to arbitrary depth (the "one level" simplification in the task
//! description refers to there being exactly one grouping construct, not a
//! depth cap).
//!
//! **Wildcard vs. prefix disambiguation**: a bareword containing `*`/`?`
//! becomes a [`crate::query::WildcardQuery`], *except* when the only
//! special character is a single trailing, unescaped `*` (no `?` anywhere,
//! no other `*`), which becomes the simpler [`crate::query::PrefixQuery`] --
//! mirroring real Lucene's own `QueryParser`, which emits a `PrefixQuery`
//! for exactly the `foo*` shape and a `WildcardQuery` for anything else with
//! wildcard syntax in it.
//!
//! **Fuzzy**: `term~` (no digits) requests the default edit distance
//! ([`crate::query::FuzzyQuery::new`]'s default, `max_edits == 2`); `term~N`
//! caps whole edit distances at two. Similarities between zero and one
//! convert using the normalized term's Unicode code-point length.
//! Wildcard and prefix queries take precedence over a fuzzy suffix.
//!
//! **Phrase slop**: `"a b"~N` sets the phrase's slop, real
//! `QueryParserBase.handleQuotedTerm`'s `(int) Float.parseFloat(...)` --
//! so a fractional `~1.7` truncates to `1` and a bare `~` leaves the default
//! slop of `0`.
//!
//! **Boost and slop in either order**: `term^2~1` and `term~1^2` both parse,
//! matching real Lucene's `[ <CARAT> boost [ fuzzySlop ] | fuzzySlop
//! [ <CARAT> boost ] ]` production. At most one of each.
//!
//! **Regexp**: `/pattern/` (Lucene's own regexp delimiter convention) builds
//! a [`crate::query::RegexpQuery`] from the text between the slashes
//! verbatim; a `\/` inside a regexp escapes a literal slash without ending
//! the pattern (this is the only escape this module's regexp lexing
//! recognizes -- the regexp pattern constructor's own `\`-escaping of its operators
//! happens later, when the clause is resolved against a segment, and is
//! untouched by this module).
//!
//! **Escaping**: inside a bareword, `\` followed by any byte means that byte
//! is never treated as a wildcard/operator character (even if it's
//! `* ? : ~ ^ ( ) " / + -` or whitespace). For `Term`/`Fuzzy`/`Prefix` results
//! the escape is stripped (the resulting text is the literal bytes). For a
//! `Wildcard` result the escape is deliberately preserved in the pattern
//! handed to [`crate::query::WildcardQuery`] rather than stripped here --
//! [`lucene_codecs::wildcard::WildcardPattern::new`] does its own
//! `\`-escape parsing at resolve time, so if this parser stripped the
//! backslash first, an escaped literal `*` mixed with a genuine unescaped
//! `*` elsewhere in the same bareword would become indistinguishable from a
//! real wildcard operator once resolved. Whether a bareword ends up a
//! `Wildcard` at all is decided from genuine (unescaped) operator counts
//! tracked during the initial scan, not by re-inspecting the escaped text
//! afterward.
//!
//! **Numeric range queries**: `field:[min TO max]` --
//! an `i64` range, parsed into [`Clause::PointsRange`]. Either bound may be
//! `*` for an open end (mapped to `i64::MIN`/`i64::MAX`, matching real
//! Lucene's own unbounded-range convention), and either bound may be a
//! negative decimal integer (e.g. `field:[-100 TO 0]`). The `TO` keyword is
//! matched case-sensitively (real classic `QueryParser`'s grammar requires
//! uppercase `TO` too). **Parsing only**: the resulting
//! [`crate::query::PointsRangeQuery`] is not yet resolved against a segment
//! by anything in this crate -- see that struct's doc comment for the exact
//! deferred scope.
//!
//! **Exclusive bounds** (`{`/`}`) are supported independently per side, same
//! as real classic `QueryParser`: `[` / `]` mean inclusive, `{` / `}` mean
//! exclusive, and the two may mix in one range (`field:[0 TO 100}`,
//! `field:{0 TO 100]`, `field:{0 TO 100}`). Since [`crate::query::PointsRangeQuery`]
//! only stores one inclusive `[min, max]` pair, an exclusive *literal* bound
//! is converted to the equivalent inclusive one at parse time (stepped by
//! one toward the other bound, saturating at `i64::MIN`/`i64::MAX`) --
//! mirroring real Lucene's own `QueryParserBase.getRangeQuery`, which does
//! the same adjustment before constructing its inclusive-only
//! `PointRangeQuery`. An exclusive `*` (open) bound is left unstepped, since
//! `*` means "no bound" rather than a literal value.
//!
//! ## Deliberately deferred (parse error, not silent misinterpretation)
//!
//! - **String/date range queries** (`field:[aaa TO zzz]` over a
//!   non-numeric/`TermRangeQuery`-shaped field) -- a `[min TO max]` whose
//!   bounds don't parse as a plain (optionally negative) decimal integer or
//!   `*` is a [`ParseError::InvalidRangeBound`], not a fallback to string
//!   comparison.
//! - **Boosting a group's boost multiplying inner boosts / any boost
//!   algebra beyond one flat `^N` per atom** -- a `^` after a `)` applies
//!   exactly the same single [`crate::query::BoostQuery`] wrap a term/phrase
//!   boost gets, nothing fancier.
//! - String and date ranges use `lucene_queryparser::classic::QueryParser`.
//!   This search helper interprets ranges as numeric points. Its existing
//!   entry points accept leading wildcards. Use [`parse_query_with_options`]
//!   to select the classic parser's leading wildcard policy.

use crate::query::{
    BooleanQuery, BoostQuery, Clause, FuzzyQuery, PhraseQuery, PointsRangeQuery, PrefixQuery,
    RegexpQuery, TermQuery, WildcardQuery,
};
use lucene_analysis::Analyzer;

/// Errors this parser can return -- every malformed input documented in the
/// module doc's "deliberately deferred" section, plus basic
/// unclosed-delimiter/unexpected-character cases, surfaces as one of these
/// rather than a panic.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The input was empty (after trimming whitespace) -- there is no
    /// well-defined "empty query" `Clause` to return.
    #[error("empty query")]
    EmptyQuery,
    /// A `"` was opened but never closed before the input ended.
    #[error("unclosed phrase quote starting at byte {0}")]
    UnclosedQuote(usize),
    /// A `/` regexp delimiter was opened but never closed.
    #[error("unclosed regexp starting at byte {0}")]
    UnclosedRegexp(usize),
    /// A `(` was opened but never matched by a `)`.
    #[error("unclosed parenthesis starting at byte {0}")]
    UnclosedParen(usize),
    /// A `)` appeared with no matching open `(`.
    #[error("unexpected ')' at byte {0}")]
    UnmatchedCloseParen(usize),
    /// A bare (no `field:` prefix) term/phrase/wildcard/etc. was found but
    /// `parse_query` was called with `default_field: None`.
    #[error("term at byte {0} has no field and no default field was given")]
    MissingField(usize),
    /// Invalid similarity or a fractional edit distance at least one.
    #[error("invalid fuzziness at byte {0}: {1}")]
    InvalidFuzziness(usize, String),
    /// `^` was followed by something that doesn't parse as a finite `f32`.
    #[error("invalid boost at byte {0}: {1}")]
    InvalidBoost(usize, String),
    /// Syntax this module explicitly does not support (see the module doc's
    /// "deliberately deferred" list).
    #[error("unsupported syntax at byte {0}: {1}")]
    UnsupportedSyntax(usize, String),
    /// A `field:[min TO max]`/`field:{min TO max}` range bound wasn't `*` and
    /// didn't parse as a plain (optionally negative) decimal `i64`, or the
    /// `TO` keyword was missing/misspelled, or the range wasn't closed by a
    /// matching `]`/`}`.
    #[error("invalid range at byte {0}: {1}")]
    InvalidRangeBound(usize, String),
    /// A character appeared where no valid token could start (e.g. a bare
    /// `:` with no preceding field name, or a stray `~`/`^` with no
    /// preceding term).
    #[error("unexpected character {1:?} at byte {0}")]
    UnexpectedChar(usize, char),
    /// The input ended mid-token where more input was expected (e.g. right
    /// after a `+`/`-` modifier, or a `field:` with nothing after the
    /// colon).
    #[error("unexpected end of input, expected {0}")]
    UnexpectedEnd(&'static str),
    /// A `(` at this byte opened a group nested deeper than
    /// [`MAX_GROUP_DEPTH`].
    #[error("query nests more than {MAX_GROUP_DEPTH} groups at byte {0}")]
    TooDeep(usize),
}

/// How a top-level clause combines into the enclosing [`BooleanQuery`] --
/// real `BooleanClause.Occur`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Occur {
    Must,
    Should,
    MustNot,
}

/// `QueryParser.Modifiers()`'s result: the `+`/`-`/`NOT`/`!` prefix (or its
/// absence) on one clause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Modifier {
    /// `MOD_NONE`.
    None,
    /// `MOD_REQ` (`+`).
    Required,
    /// `MOD_NOT` (`-`, `NOT`, `!`).
    Not,
}

/// `QueryParser.Conjunction()`'s result: the `AND`/`&&`/`OR`/`||` token (or
/// its absence) *between* two clauses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Conjunction {
    /// `CONJ_NONE`.
    None,
    /// `CONJ_AND`.
    And,
    /// `CONJ_OR`.
    Or,
}

/// `QueryParserBase.setDefaultOperator` — how two adjacent clauses with no
/// explicit `AND`/`OR` between them combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DefaultOperator {
    /// `QueryParserBase.OR_OPERATOR`, real Lucene's default: a bare clause is
    /// optional (`SHOULD`).
    #[default]
    Or,
    /// `QueryParserBase.AND_OPERATOR`: a bare clause is required (`MUST`)
    /// unless introduced by `OR`.
    And,
}

/// Parses `input` (classic-Lucene-inspired query-string syntax -- see this
/// module's doc comment for the exact supported grammar) into this port's
/// [`Clause`] tree. `default_field` supplies the field for any bare (no
/// `field:` prefix) term; `None` makes a bare term a
/// [`ParseError::MissingField`].
pub fn parse_query(input: &str, default_field: Option<&str>) -> Result<Clause, ParseError> {
    parse_query_with_analyzer(input, default_field, None)
}

/// Same as [`parse_query`], but when `analyzer` is `Some`, every bareword
/// term's text -- both plain `wordterm`s and each whitespace-separated word of
/// a quoted `phrase` -- is run through the analyzer before becoming a
/// [`Clause`], mirroring real Lucene's `QueryParser`, which analyzes query
/// text through the same `Analyzer` used at index time rather than treating
/// the raw query string as literal terms.
///
/// Multi-term patterns use field normalization without tokenization.
///
/// **Multi-token/zero-token handling** for an analyzed bareword or phrase
/// word (a simplification of real `QueryParserBase.newFieldQuery`'s fuller
/// multi-token handling, which additionally builds position-aware
/// `SynonymQuery`/graph queries in some cases -- out of scope here): if the
/// analyzer produces exactly one token, it becomes a single `Clause::Term`
/// (or, within a phrase, a single phrase position); if it produces zero
/// tokens (e.g. the bareword was itself a single stopword), the result is an
/// empty [`BooleanQuery`] (`must`/`should`/`must_not` all empty), which
/// already means "matches nothing" throughout this crate (see
/// `matched_boolean_docs`'s doc comment) -- a clean no-match rather than an
/// error; if it produces multiple tokens, they become a [`Clause::Phrase`] in
/// order (for a bareword) or are spliced in place (for one word of an
/// already-multi-word phrase).
pub fn parse_query_with_analyzer(
    input: &str,
    default_field: Option<&str>,
    analyzer: Option<&Analyzer>,
) -> Result<Clause, ParseError> {
    parse_query_with_operator(input, default_field, analyzer, DefaultOperator::Or)
}

/// Same as [`parse_query_with_analyzer`], but with an explicit
/// [`DefaultOperator`] — real `QueryParserBase.setDefaultOperator`. `Or` (real
/// Lucene's default, what the other two entry points use) makes a clause with
/// no `+`/`-`/`AND`/`OR` optional; `And` makes it required unless an `OR`
/// introduces it.
pub fn parse_query_with_operator(
    input: &str,
    default_field: Option<&str>,
    analyzer: Option<&Analyzer>,
    default_operator: DefaultOperator,
) -> Result<Clause, ParseError> {
    parse_query_with_options(input, default_field, analyzer, default_operator, true)
}

/// As [`parse_query_with_operator`], with the classic parser's
/// `setAllowLeadingWildcard` option (false by default in Java).
pub fn parse_query_with_options(
    input: &str,
    default_field: Option<&str>,
    analyzer: Option<&Analyzer>,
    default_operator: DefaultOperator,
    allow_leading_wildcard: bool,
) -> Result<Clause, ParseError> {
    let bytes: Vec<char> = input.chars().collect();
    let mut parser = Parser {
        chars: &bytes,
        pos: 0,
        default_field,
        analyzer,
        default_operator,
        allow_leading_wildcard,
        multi_fields: &[],
        used_default_field: false,
        depth: 0,
    };
    parser.skip_ws();
    if parser.pos >= parser.chars.len() {
        return Err(ParseError::EmptyQuery);
    }
    // `parse_clause_list(false)` only returns `Ok` once it has consumed every
    // remaining character (its loop only exits normally on `peek() == None`;
    // a `')'` at the top level is rejected inside the loop itself, before
    // ever returning `Ok`) -- so there is no "trailing unparsed input" case
    // to check for here.
    parser.parse_clause_list(false)
}

/// `MultiFieldQueryParser(fields, analyzer)` -- parses `input` fanning every
/// **bare** (unqualified) atom out across `fields` as a `SHOULD` disjunction.
///
/// An atom that names its own field (`title:cat`) is left alone, exactly as
/// Java's `field != null` branch does. `title:cat dog` over
/// `["title", "body"]` is `title:cat (title:dog body:dog)`.
///
/// # Errors
///
/// [`ParseError::MissingField`] never fires in multi-field mode (there is
/// always a field), but `fields` must be non-empty -- an empty `fields` is
/// [`ParseError::MissingField`] at byte 0, since every bare atom would then
/// have nowhere to go. A single-element `fields` is exactly
/// [`parse_query_with_analyzer`] with that default field.
pub fn parse_multi_field_query(
    input: &str,
    fields: &[&str],
    analyzer: Option<&Analyzer>,
) -> Result<Clause, ParseError> {
    let with_boosts: Vec<(&str, f32)> = fields.iter().map(|f| (*f, 1.0)).collect();
    parse_multi_field_query_with_boosts(input, &with_boosts, analyzer, DefaultOperator::Or)
}

/// `MultiFieldQueryParser(fields, analyzer, boosts)` plus
/// `setDefaultOperator` -- the full form.
///
/// Each `(field, boost)` pair fans a bare atom out to `field`, wrapping that
/// field's clause in a [`BoostQuery`] when `boost != 1.0` (Java looks the
/// boost up in its `Map<String, Float>` and skips the wrap when the map has
/// no entry; a `1.0` here is the same no-op, since a `BoostQuery` of `1.0`
/// multiplies every score by one).
///
/// With [`DefaultOperator::And`], `cat dog` over `title`/`body` with boosts
/// `title => 5, body => 10` is Java's documented
/// `+(title:cat^5.0 body:cat^10.0) +(title:dog^5.0 body:dog^10.0)`.
pub fn parse_multi_field_query_with_boosts(
    input: &str,
    fields: &[(&str, f32)],
    analyzer: Option<&Analyzer>,
    default_operator: DefaultOperator,
) -> Result<Clause, ParseError> {
    if fields.is_empty() {
        return Err(ParseError::MissingField(0));
    }
    let owned: Vec<(String, f32)> = fields.iter().map(|(f, b)| ((*f).to_string(), *b)).collect();
    let chars: Vec<char> = input.chars().collect();
    let mut parser = Parser {
        chars: &chars,
        pos: 0,
        default_field: Some(&owned[0].0),
        analyzer,
        default_operator,
        allow_leading_wildcard: true,
        multi_fields: &owned,
        used_default_field: false,
        depth: 0,
    };
    parser.skip_ws();
    if parser.pos >= parser.chars.len() {
        return Err(ParseError::EmptyQuery);
    }
    parser.parse_clause_list(false)
}

/// `MultiFieldQueryParser.applyBoost`: wraps `clause` in a [`BoostQuery`]
/// when this field has a boost configured. `1.0` is Java's "no entry in the
/// boosts map" -- left unwrapped, since the query is identical either way.
fn apply_field_boost(clause: Clause, boost: f32) -> Clause {
    if boost == 1.0 {
        clause
    } else {
        Clause::Boost(Box::new(BoostQuery::new(clause, boost)))
    }
}

/// Runs `text` through `analyzer` (if any), returning the resulting term
/// strings in order. `None` means "no analysis" -- `text` passes through
/// unchanged as a single term, preserving this parser's pre-analyzer literal
/// behavior exactly.
fn analyze_term_text(
    analyzer: Option<&Analyzer>,
    field: &str,
    text: &str,
    pos: usize,
) -> Result<Vec<String>, ParseError> {
    let Some(analyzer) = analyzer else {
        return Ok(vec![text.to_string()]);
    };
    let tokens = analyzer
        .token_stream(field, text)
        .and_then(|mut stream| lucene_analysis::collect_tokens(&mut stream))
        .map_err(|err| ParseError::UnsupportedSyntax(pos, err.to_string()))?;
    Ok(tokens.tokens.into_iter().map(|t| t.term).collect())
}

/// A [`Clause`] that matches no documents -- an empty [`BooleanQuery`] (no
/// `must`/`should`/`must_not` clauses), which `matched_boolean_docs` already
/// treats as `MatchNoDocsQuery` (see that function's doc comment). Used for
/// the zero-token case: a bareword or phrase that analyzed away to nothing
/// (e.g. it was itself a stopword) is a clean no-match, not an error.
fn no_match_clause() -> Clause {
    Clause::Boolean(Box::new(BooleanQuery {
        must: Vec::new(),
        filter: Vec::new(),
        should: Vec::new(),
        must_not: Vec::new(),
        minimum_should_match: 0,
    }))
}

/// Builds the [`Clause`] for one analyzed bareword, applying the
/// zero/one/multi-token handling documented on [`parse_query_with_analyzer`]:
/// zero tokens => [`no_match_clause`]; one token => `Clause::Term`; more than
/// one => `Clause::Phrase` in order.
fn clause_from_analyzed_terms(field: &str, mut terms: Vec<String>) -> Clause {
    match terms.len() {
        0 => no_match_clause(),
        1 => Clause::Term(TermQuery::new(field, terms.remove(0))),
        _ => Clause::Phrase(PhraseQuery::new(field, terms)),
    }
}

struct Parser<'a> {
    chars: &'a [char],
    pos: usize,
    default_field: Option<&'a str>,
    analyzer: Option<&'a Analyzer>,
    allow_leading_wildcard: bool,
    default_operator: DefaultOperator,
    /// `MultiFieldQueryParser.fields` + `.boosts`, or empty for the
    /// single-field parser. See [`parse_multi_field_query_with_boosts`].
    multi_fields: &'a [(String, f32)],
    /// Set by [`Self::parse_term`]/[`Self::parse_atom`] whenever an atom fell
    /// back to `default_field` -- i.e. Java's `field == null` condition inside
    /// `MultiFieldQueryParser.getFieldQuery`. Cleared by
    /// [`Self::parse_boosted_atom`] once it has expanded that atom, so an
    /// enclosing group never expands a second time.
    used_default_field: bool,
    /// How many `(` groups the parse is inside, bounded by
    /// [`MAX_GROUP_DEPTH`].
    depth: usize,
}

/// The deepest `(` nesting [`parse_query`] accepts. Each level recurses a
/// few frames deep, and a Rust stack overflow aborts the process (Java's
/// `StackOverflowError` is at least catchable), so a hostile `((((...` gets
/// [`ParseError::TooDeep`] instead. An unoptimised build overflows a 2 MiB
/// thread stack at about 250 levels, hence the margin.
pub const MAX_GROUP_DEPTH: usize = 128;

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }

    /// `QueryParser.Query(field)`: `(Modifiers Clause) (Conjunction Modifiers
    /// Clause)*`, folded into a [`Clause`] by [`Self::add_clause`] --
    /// `QueryParserBase.addClause`'s exact `conj`/`mods`/`defaultOperator`
    /// truth table, including its retroactive rewrite of the *previous*
    /// clause when an `AND`/`OR` follows it.
    ///
    /// As in Java, a query whose clause list collapsed to exactly one entry
    /// that carried no modifier is returned unwrapped rather than as a
    /// one-clause [`BooleanQuery`] (`clauses.size() == 1 && firstQuery !=
    /// null`).
    fn parse_clause_list(&mut self, inside_group: bool) -> Result<Clause, ParseError> {
        let mut clauses: Vec<(Occur, Clause)> = Vec::new();
        let mut first_query: Option<Clause> = None;
        let mut first = true;

        loop {
            self.skip_ws();
            match self.peek() {
                None => break,
                Some(')') if inside_group => break,
                Some(')') => return Err(ParseError::UnmatchedCloseParen(self.pos)),
                _ => {}
            }

            // `Conjunction()` -- never consumed before the first clause
            // (Java's grammar only allows one from the second iteration on).
            let conj = if first {
                Conjunction::None
            } else {
                self.parse_conjunction()
            };
            self.skip_ws();
            if self.peek().is_none() {
                return Err(ParseError::UnexpectedEnd("a clause after a conjunction"));
            }

            let mods = self.parse_modifiers();
            self.skip_ws();
            let clause = self.parse_boosted_atom()?;

            if first && mods == Modifier::None {
                first_query = Some(clause.clone());
            }
            if !first && first_query.is_some() {
                first_query = None;
            }
            self.add_clause(&mut clauses, conj, mods, clause);
            first = false;
        }

        if clauses.is_empty() {
            return Err(ParseError::EmptyQuery);
        }
        if clauses.len() == 1 {
            if let Some(clause) = first_query {
                return Ok(clause);
            }
        }

        let mut must = Vec::new();
        let mut should = Vec::new();
        let mut must_not = Vec::new();
        for (occur, clause) in clauses {
            match occur {
                Occur::Must => must.push(clause),
                Occur::Should => should.push(clause),
                Occur::MustNot => must_not.push(clause),
            }
        }
        Ok(Clause::Boolean(Box::new(BooleanQuery {
            must,
            // `QueryParserBase.addClause` never produces `Occur.FILTER`: its
            // three outcomes are MUST (`+`/`AND`), SHOULD and MUST_NOT
            // (`-`/`NOT`). Classic query syntax has no filter operator.
            filter: Vec::new(),
            should,
            must_not,
            minimum_should_match: 0,
        })))
    }

    /// `QueryParserBase.addClause`, verbatim -- including the two retroactive
    /// rewrites of the previous clause that make `a AND b` and (under
    /// `AND_OPERATOR`) `a OR b` come out right, and the operator-dependent
    /// `required`/`prohibited` derivation.
    fn add_clause(
        &self,
        clauses: &mut Vec<(Occur, Clause)>,
        conj: Conjunction,
        mods: Modifier,
        query: Clause,
    ) {
        // "If this term is introduced by AND, make the preceding term
        // required, unless it's already prohibited."
        if conj == Conjunction::And {
            if let Some(last) = clauses.last_mut() {
                if last.0 != Occur::MustNot {
                    last.0 = Occur::Must;
                }
            }
        }
        // "If this term is introduced by OR, make the preceding term
        // optional, unless it's prohibited" -- only under AND_OPERATOR, where
        // the preceding term would otherwise already be required.
        if self.default_operator == DefaultOperator::And && conj == Conjunction::Or {
            if let Some(last) = clauses.last_mut() {
                if last.0 != Occur::MustNot {
                    last.0 = Occur::Should;
                }
            }
        }

        let (required, prohibited) = match self.default_operator {
            DefaultOperator::Or => {
                let prohibited = mods == Modifier::Not;
                let required =
                    mods == Modifier::Required || (conj == Conjunction::And && !prohibited);
                (required, prohibited)
            }
            DefaultOperator::And => {
                let prohibited = mods == Modifier::Not;
                let required = !prohibited && conj != Conjunction::Or;
                (required, prohibited)
            }
        };
        let occur = match (required, prohibited) {
            (true, false) => Occur::Must,
            (false, false) => Occur::Should,
            // `required && prohibited` is unreachable: `required` is only ever
            // set when `prohibited` is false in both branches above, exactly
            // as Java's `throw new RuntimeException("Clause cannot be both
            // required and prohibited")` is unreachable there.
            (_, true) => Occur::MustNot,
        };
        clauses.push((occur, query));
    }

    /// `QueryParser.Conjunction()`: `AND` / `&&` / `OR` / `||`, or nothing.
    ///
    /// The word forms are recognized only when the whole bareword token is
    /// exactly `AND`/`OR` (uppercase, and not a prefix of a longer word) --
    /// the same thing JavaCC's longest-match-then-first-rule tokenizer does
    /// with `<AND: ("AND"|"&&")>` declared ahead of `<TERM>`, which is why
    /// `ANDROID` is a term and `AND` is an operator.
    fn parse_conjunction(&mut self) -> Conjunction {
        if self.try_consume_symbol("&&") {
            return Conjunction::And;
        }
        if self.try_consume_symbol("||") {
            return Conjunction::Or;
        }
        if self.try_consume_keyword("AND") {
            return Conjunction::And;
        }
        if self.try_consume_keyword("OR") {
            return Conjunction::Or;
        }
        Conjunction::None
    }

    /// `QueryParser.Modifiers()`: `+` / `-` / `NOT` / `!`, or nothing.
    fn parse_modifiers(&mut self) -> Modifier {
        match self.peek() {
            Some('+') => {
                self.advance();
                Modifier::Required
            }
            Some('-') => {
                self.advance();
                Modifier::Not
            }
            Some('!') => {
                self.advance();
                Modifier::Not
            }
            _ => {
                if self.try_consume_keyword("NOT") {
                    Modifier::Not
                } else {
                    Modifier::None
                }
            }
        }
    }

    /// Consumes `symbol` if it sits at the cursor. Used for `&&`/`||`, which
    /// -- unlike `AND`/`OR` -- need no word boundary after them.
    fn try_consume_symbol(&mut self, symbol: &str) -> bool {
        let chars: Vec<char> = symbol.chars().collect();
        if self.chars[self.pos..].starts_with(&chars) {
            self.pos += chars.len();
            true
        } else {
            false
        }
    }

    /// Consumes `keyword` if the *whole* bareword token at the cursor is
    /// exactly it -- i.e. the next character after it is not another bareword
    /// character. `AND`/`OR`/`NOT` are matched case-sensitively, as real
    /// `QueryParser`'s grammar does.
    fn try_consume_keyword(&mut self, keyword: &str) -> bool {
        let chars: Vec<char> = keyword.chars().collect();
        if !self.chars[self.pos..].starts_with(&chars) {
            return false;
        }
        let after = self.chars.get(self.pos + chars.len()).copied();
        // A bareword character right after means this is a longer term
        // ("ANDROID", "NOTHING"), not the operator.
        if let Some(c) = after {
            if !is_term_stop_char(c) || c == ':' {
                return false;
            }
        }
        self.pos += chars.len();
        true
    }

    /// `QueryParser.Term`'s suffix rule, applied to any atom:
    /// `[ '^' boost [ '~' n ] | '~' n [ '^' boost ] ]` -- real Lucene accepts
    /// the fuzziness/phrase-slop marker and the boost in **either** order, and
    /// at most one of each.
    fn parse_boosted_atom(&mut self) -> Result<Clause, ParseError> {
        let atom_start = self.pos;
        self.used_default_field = false;
        let clause = self.parse_atom_with_suffixes()?;
        if self.multi_fields.len() > 1 && self.used_default_field {
            self.used_default_field = false;
            return self.expand_across_fields(atom_start, clause);
        }
        self.used_default_field = false;
        Ok(clause)
    }

    /// `MultiFieldQueryParser.getMultiFieldQuery(queries)`: the same atom,
    /// once per configured field, joined as `SHOULD` clauses.
    ///
    /// Java expands inside `getFieldQuery(null, ...)` -- calling
    /// `super.getFieldQuery(fields[i], queryText, quoted)` per field and
    /// `builder.add(sub, Occur.SHOULD)` -- so the disjunction sits at the
    /// *leaf*, under the outer query's own conjunctions and modifiers.
    /// `cat AND dog` over `title`/`body` is therefore
    /// `+(title:cat body:cat) +(title:dog body:dog)`, which requires each term
    /// in *some* field, and not `+(title:cat title:dog) +(body:cat body:dog)`,
    /// which would require both terms in the same field. Re-parsing the atom's
    /// own span once per field reproduces that placement exactly.
    ///
    /// Two things about doing it by re-parsing rather than by rewriting the
    /// built clause:
    ///
    /// - **The precondition that makes it faithful is that a bare term never
    ///   becomes a multi-clause `BooleanQuery` here.** Java's `maxTerms` loop
    ///   zips per *analyzed token* -- `(title:t1 body:t1) (title:t2 body:t2)`
    ///   -- whereas re-parsing a span per field groups per *field*:
    ///   `(title:(t1 t2)) (body:(t1 t2))`. Those are different queries. They
    ///   coincide here only because [`clause_from_analyzed_terms`] turns
    ///   a multi-token bareword into a single [`Clause::Phrase`], never a
    ///   multi-clause `BooleanQuery`, which is Java's `else if (termNum == 0)`
    ///   branch with `maxTerms == 1` -- one sub-query per field, zipped
    ///   trivially. **If `clause_from_analyzed_terms` ever gains a `Boolean`
    ///   shape, this expansion silently produces the wrong query and must be
    ///   changed to zip.** Each field gets its own analyzer token stream.
    /// - **Nested groups expand once, not twice.** `used_default_field` is
    ///   cleared here, so `(cat dog)` has each of `cat`/`dog` expanded by its
    ///   own `parse_boosted_atom` and the enclosing group sees no bare field
    ///   left to expand. The re-parse also runs with `multi_fields` disabled
    ///   for the same reason.
    ///
    /// A per-field boost wraps that field's clause in a [`BoostQuery`], as
    /// Java's `new BoostQuery(q, boost)` does. A `^n` written in the query
    /// text is *inside* each expansion here and *outside* the disjunction in
    /// Java; the two score identically, because a `SHOULD` `BooleanQuery`
    /// sums its clauses' scores and `sum(b * s_i) == b * sum(s_i)`.
    fn expand_across_fields(
        &mut self,
        atom_start: usize,
        first: Clause,
    ) -> Result<Clause, ParseError> {
        let atom_end = self.pos;
        let fields = self.multi_fields;
        let mut should = Vec::with_capacity(fields.len());
        should.push(apply_field_boost(first, fields[0].1));
        for (field, boost) in &fields[1..] {
            let mut sub = Parser {
                chars: self.chars,
                pos: atom_start,
                default_field: Some(field),
                analyzer: self.analyzer,
                allow_leading_wildcard: self.allow_leading_wildcard,
                default_operator: self.default_operator,
                multi_fields: &[],
                used_default_field: false,
                depth: self.depth,
            };
            let clause = sub.parse_atom_with_suffixes()?;
            debug_assert_eq!(
                sub.pos, atom_end,
                "re-parsing the same span must consume the same characters"
            );
            should.push(apply_field_boost(clause, *boost));
        }
        self.pos = atom_end;
        Ok(Clause::Boolean(Box::new(
            BooleanQuery::new().with_should(should),
        )))
    }

    /// One atom plus its
    /// `^boost` / `~slop` suffixes, in either order.
    fn parse_atom_with_suffixes(&mut self) -> Result<Clause, ParseError> {
        let atom = self.parse_atom()?;
        let (mut clause, bare) = atom;

        let mut boost: Option<f32> = None;
        if self.peek() == Some('^') {
            boost = Some(self.parse_boost()?);
            if self.peek() == Some('~') {
                clause = self.parse_tilde_suffix(clause, bare)?;
            }
        } else if self.peek() == Some('~') {
            clause = self.parse_tilde_suffix(clause, bare)?;
            if self.peek() == Some('^') {
                boost = Some(self.parse_boost()?);
            }
        }

        if let Some(boost) = boost {
            return Ok(Clause::Boost(Box::new(BoostQuery::new(clause, boost))));
        }
        Ok(clause)
    }

    /// `<CARAT> <NUMBER>`.
    fn parse_boost(&mut self) -> Result<f32, ParseError> {
        let start = self.pos;
        self.advance(); // consume '^'
        let num_start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '.') {
            self.pos += 1;
        }
        let text: String = self.chars[num_start..self.pos].iter().collect();
        let boost: f32 = text
            .parse()
            .map_err(|_| ParseError::InvalidBoost(start, text.clone()))?;
        if !boost.is_finite() {
            return Err(ParseError::InvalidBoost(start, text));
        }
        Ok(boost)
    }

    /// `<FUZZY_SLOP>` (`'~' [digits ['.' digits]]`) applied to an already-built
    /// atom -- real Lucene's one token serving two purposes:
    ///
    /// - after a quoted phrase it is the **phrase slop**
    ///   (`handleQuotedTerm`: `(int) Float.parseFloat(...)`, so a fractional
    ///   value truncates, and a bare `~` leaves the default slop of 0);
    /// - after a bareword it is the **fuzzy edit distance**
    ///   (`handleBareFuzzy`), rejected when fractional and `>= 1.0`
    ///   ("Fractional edit distances are not allowed!") and capped at
    ///   `LevenshteinAutomata.MAXIMUM_SUPPORTED_DISTANCE == 2` here;
    /// - after a wildcard/prefix bareword it is **ignored**, because
    ///   `handleBareTokenQuery` checks `wildcard`/`prefix` *before* `fuzzy`;
    /// - after anything else (a group, a range) real Lucene's grammar has no
    ///   production for it at all, so it is a
    ///   [`ParseError::UnsupportedSyntax`] rather than a silent no-op.
    fn parse_tilde_suffix(
        &mut self,
        clause: Clause,
        bare: Option<BareToken>,
    ) -> Result<Clause, ParseError> {
        let tilde_pos = self.pos;
        self.advance(); // consume '~'
        let digits_start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.peek() == Some('.') {
            self.pos += 1;
            while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        let text: String = self.chars[digits_start..self.pos].iter().collect();

        match clause {
            Clause::Phrase(phrase) if bare.is_none() => {
                // `handleQuotedTerm`: `(int) Float.parseFloat(image)`, i.e. a
                // fractional slop truncates toward zero; an unparsable value
                // silently keeps the default (Java swallows the exception).
                let slop = text.parse::<f32>().map(|v| v as u32).unwrap_or(0);
                Ok(Clause::Phrase(phrase.with_slop(slop)))
            }
            // `handleBareTokenQuery` checks wildcard/prefix before fuzzy.
            other @ (Clause::Wildcard(_) | Clause::Prefix(_)) => Ok(other),
            other if matches!(bare, Some(BareToken::Quoted)) => Ok(other),
            _ => {
                let Some(BareToken::Text { field, text: term }) = bare else {
                    return Err(ParseError::UnsupportedSyntax(
                        tilde_pos,
                        "'~' is only meaningful after a quoted phrase or a bareword".to_string(),
                    ));
                };
                let term = self.normalize(&field, &term)?;
                let similarity = if text.is_empty() {
                    2.0
                } else {
                    text.parse::<f32>()
                        .map_err(|_| ParseError::InvalidFuzziness(tilde_pos, text.clone()))?
                };
                if !(0.0..=i32::MAX as f32).contains(&similarity)
                    || (similarity >= 1.0 && similarity.fract() != 0.0)
                {
                    return Err(ParseError::InvalidFuzziness(tilde_pos, text));
                }
                // FuzzyQuery.floatToEdits uses a double subtraction after Float.parseFloat.
                let edits = if similarity == 0.0 || similarity >= 1.0 {
                    similarity.min(2.0) as u8
                } else {
                    ((1.0 - f64::from(similarity)) * term.chars().count() as f64).min(2.0) as u8
                };
                Ok(Clause::Fuzzy(
                    FuzzyQuery::new(field, term).with_max_edits(edits),
                ))
            }
        }
    }

    /// One atom, plus (when it was a plain bareword) the raw token it came
    /// from -- [`Self::parse_tilde_suffix`] needs the *unanalyzed* term text
    /// to build a `FuzzyQuery`, since real Lucene's `getFuzzyQuery` never runs
    /// the analyzer over a fuzzy term.
    fn parse_atom(&mut self) -> Result<(Clause, Option<BareToken>), ParseError> {
        match self.peek() {
            None => Err(ParseError::UnexpectedEnd("an atom")),
            Some('(') => Ok((self.parse_group()?, None)),
            Some('[') | Some('{') => {
                let start = self.pos;
                let field = self
                    .default_field
                    .map(str::to_string)
                    .ok_or(ParseError::MissingField(start))?;
                self.used_default_field = true;
                Ok((self.parse_range(&field)?, None))
            }
            Some(')') => Err(ParseError::UnexpectedChar(self.pos, ')')),
            _ => self.parse_term(),
        }
    }

    fn parse_group(&mut self) -> Result<Clause, ParseError> {
        let open_pos = self.pos;
        self.advance(); // consume '('
        self.skip_ws();
        if self.peek() == Some(')') {
            self.advance();
            return Err(ParseError::UnexpectedChar(open_pos, '('));
        }
        if self.depth >= MAX_GROUP_DEPTH {
            return Err(ParseError::TooDeep(open_pos));
        }
        self.depth += 1;
        let inner = self.parse_clause_list(true);
        self.depth -= 1;
        let inner = inner?;
        self.skip_ws();
        if self.peek() != Some(')') {
            return Err(ParseError::UnclosedParen(open_pos));
        }
        self.advance(); // consume ')'
        Ok(inner)
    }

    /// `(field ':')? termbody`
    fn parse_term(&mut self) -> Result<(Clause, Option<BareToken>), ParseError> {
        let start = self.pos;
        let field = self.try_parse_field()?;
        let field = match field {
            Some(f) => f,
            None => {
                self.used_default_field = true;
                self.default_field
                    .map(str::to_string)
                    .ok_or(ParseError::MissingField(start))?
            }
        };

        match self.peek() {
            Some('"') => {
                let clause = self.parse_phrase(&field)?;
                let marker = (!matches!(clause, Clause::Phrase(_))).then_some(BareToken::Quoted);
                Ok((clause, marker))
            }
            Some('/') => Ok((self.parse_regexp(&field)?, None)),
            Some('[') | Some('{') => Ok((self.parse_range(&field)?, None)),
            None => Err(ParseError::UnexpectedEnd("a term after ':'")),
            _ => self.parse_wordterm(&field),
        }
    }

    /// `('[' | '{') bound 'TO' bound (']' | '}')` -- a numeric range, called
    /// with `self.pos` at the opening delimiter. `bound` is `*` (open end) or
    /// an optionally-negative decimal `i64`; see the module doc comment for
    /// the exact supported/deferred syntax.
    ///
    /// Each side's delimiter is inclusive/exclusive independently, matching
    /// real classic `QueryParser`: `[` / `]` mean inclusive, `{` / `}` mean
    /// exclusive, and the two sides may mix (e.g. `{a TO b]`). Since
    /// [`PointsRangeQuery`] only stores an inclusive `[min, max]` `i64` pair
    /// (there is no separate min/max-inclusive flag -- see that struct's doc
    /// comment), an exclusive *literal* bound is turned into the equivalent
    /// inclusive one here by stepping it one closer to the other bound
    /// (`min + 1` / `max - 1`, saturating so an exclusive bound already at
    /// `i64::MAX`/`i64::MIN` doesn't overflow). This mirrors real Lucene's own
    /// `QueryParserBase.getRangeQuery`, which does the identical adjustment
    /// before constructing the (inclusive-only) `PointRangeQuery`. An
    /// exclusive `*` (open) bound is left untouched -- `*` denotes "no bound
    /// at all" rather than a literal value to step away from, so
    /// `{* TO 100]`'s low end is still fully unbounded, same as `[* TO 100]`.
    fn parse_range(&mut self, field: &str) -> Result<Clause, ParseError> {
        let open_pos = self.pos;
        let min_inclusive = self.peek() == Some('[');
        self.advance(); // consume '[' or '{'
        self.skip_ws();
        let (min, min_is_open) = self.parse_range_bound(i64::MIN, open_pos)?;
        self.skip_ws();
        self.expect_keyword("TO", open_pos)?;
        self.skip_ws();
        let (max, max_is_open) = self.parse_range_bound(i64::MAX, open_pos)?;
        self.skip_ws();
        let max_inclusive = match self.peek() {
            Some(']') => true,
            Some('}') => false,
            _ => {
                return Err(ParseError::InvalidRangeBound(
                    open_pos,
                    "expected closing ']' or '}'".to_string(),
                ));
            }
        };
        self.advance(); // consume ']' or '}'

        let min = if !min_inclusive && !min_is_open {
            min.saturating_add(1)
        } else {
            min
        };
        let max = if !max_inclusive && !max_is_open {
            max.saturating_sub(1)
        } else {
            max
        };
        Ok(Clause::PointsRange(PointsRangeQuery::new(field, min, max)))
    }

    /// One `[`/`{`-range bound: `*` (mapped to `open_value`, second element
    /// `true`) or a plain, optionally-negative, decimal `i64` (second element
    /// `false`) -- the second element tells [`Self::parse_range`] whether the
    /// bound was a literal value (eligible for the exclusive +-1/-1 step) or
    /// an open `*` (never stepped).
    fn parse_range_bound(
        &mut self,
        open_value: i64,
        open_pos: usize,
    ) -> Result<(i64, bool), ParseError> {
        let bound_start = self.pos;
        if self.peek() == Some('*') {
            self.advance();
            return Ok((open_value, true));
        }
        if self.peek() == Some('-') {
            self.advance();
        }
        let digits_start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == digits_start {
            let text: String = self.chars[bound_start..self.pos].iter().collect();
            return Err(ParseError::InvalidRangeBound(
                open_pos,
                format!("expected a number or '*', found {text:?}"),
            ));
        }
        let text: String = self.chars[bound_start..self.pos].iter().collect();
        let value = text.parse::<i64>().map_err(|_| {
            ParseError::InvalidRangeBound(open_pos, format!("invalid integer {text:?}"))
        })?;
        Ok((value, false))
    }

    /// Consumes exactly the literal `keyword` (case-sensitive), preceded and
    /// followed by nothing (caller handles surrounding whitespace) --
    /// requires a word boundary after it (not immediately followed by
    /// another identifier char) so `TOxyz` isn't mistaken for `TO`.
    fn expect_keyword(&mut self, keyword: &str, open_pos: usize) -> Result<(), ParseError> {
        let start = self.pos;
        for expected in keyword.chars() {
            if self.peek() != Some(expected) {
                let found: String = self.chars[start..self.pos.min(self.chars.len())]
                    .iter()
                    .collect();
                return Err(ParseError::InvalidRangeBound(
                    open_pos,
                    format!("expected {keyword:?}, found {found:?}"),
                ));
            }
            self.advance();
        }
        if matches!(self.peek(), Some(c) if !c.is_whitespace()) {
            return Err(ParseError::InvalidRangeBound(
                open_pos,
                format!("expected {keyword:?} followed by whitespace"),
            ));
        }
        Ok(())
    }

    /// Looks ahead for `identifier ':'` and, if found, consumes it and
    /// returns the field name; otherwise consumes nothing and returns
    /// `None`.
    fn try_parse_field(&mut self) -> Result<Option<String>, ParseError> {
        let start = self.pos;
        let mut name = String::new();
        while let Some(c) = self.peek() {
            if c == ':' && !name.is_empty() {
                self.advance();
                return Ok(Some(name));
            }
            if c == '\\' {
                self.advance();
                match self.advance() {
                    Some('u') => name.push(self.unicode_escape()?),
                    Some(ch) => name.push(ch),
                    None => break,
                }
            } else if is_field_char(c) {
                self.advance();
                name.push(c);
            } else {
                break;
            }
        }
        self.pos = start;
        Ok(None)
    }

    fn parse_phrase(&mut self, field: &str) -> Result<Clause, ParseError> {
        let open_pos = self.pos;
        self.advance(); // consume opening '"'
        let mut text = String::new();
        loop {
            match self.advance() {
                None => return Err(ParseError::UnclosedQuote(open_pos)),
                Some('"') => break,
                Some('\\') => match self.advance() {
                    None => return Err(ParseError::UnclosedQuote(open_pos)),
                    Some('u') => text.push(self.unicode_escape()?),
                    Some(c) => text.push(c),
                },
                Some(c) => text.push(c),
            }
        }
        if let Some(analyzer) = self.analyzer {
            let mut tokens = analyzer
                .token_stream(field, &text)
                .and_then(|mut stream| lucene_analysis::collect_tokens(&mut stream))
                .map_err(|e| ParseError::UnsupportedSyntax(open_pos, e.to_string()))?
                .tokens;
            if tokens.len() == 1 {
                return Ok(Clause::Term(TermQuery::new(field, tokens.remove(0).term)));
            }
            if tokens.iter().skip(1).any(|t| t.position_increment != 1) {
                let mut position = 0;
                let terms = tokens.into_iter().enumerate().map(|(i, t)| {
                    if i != 0 {
                        position += t.position_increment
                    }
                    (t.term, position)
                });
                return PhraseQuery::with_positions(field, terms)
                    .map(Clause::Phrase)
                    .map_err(|e| ParseError::UnsupportedSyntax(open_pos, e.to_string()));
            }
            return Ok(clause_from_analyzed_terms(
                field,
                tokens.into_iter().map(|t| t.term).collect(),
            ));
        }
        let terms: Vec<_> = text.split_whitespace().collect();
        if terms.is_empty() {
            return Ok(no_match_clause());
        }
        Ok(Clause::Phrase(PhraseQuery::new(field, terms)))
    }

    fn parse_regexp(&mut self, field: &str) -> Result<Clause, ParseError> {
        let open_pos = self.pos;
        self.advance(); // consume opening '/'
        let mut text = String::new();
        loop {
            match self.advance() {
                None => return Err(ParseError::UnclosedRegexp(open_pos)),
                Some('/') => break,
                Some('\\') => match self.advance() {
                    None => return Err(ParseError::UnclosedRegexp(open_pos)),
                    Some('/') => text.push('/'),
                    Some(c) => {
                        text.push('\\');
                        text.push(c);
                    }
                },
                Some(c) => text.push(c),
            }
        }
        Ok(Clause::Regexp(RegexpQuery::new(
            field,
            self.normalize(field, &text)?,
        )))
    }

    fn normalize(&self, field: &str, text: &str) -> Result<String, ParseError> {
        let Some(a) = self.analyzer else {
            return Ok(text.to_owned());
        };
        let bytes = a
            .normalize(field, text)
            .map_err(|e| ParseError::UnsupportedSyntax(self.pos, e.to_string()))?;
        String::from_utf8(bytes).map_err(|e| ParseError::UnsupportedSyntax(self.pos, e.to_string()))
    }

    fn normalize_wildcard(&self, field: &str, text: &str) -> Result<String, ParseError> {
        let mut out = String::new();
        let mut start = 0;
        let mut chars = text.char_indices();
        while let Some((i, c)) = chars.next() {
            if matches!(c, '*' | '?' | '\\') {
                if i > start {
                    out.push_str(&self.normalize(field, &text[start..i])?);
                }
                if c == '\\' {
                    chars.next();
                }
                start = text.len() - chars.as_str().len();
                out.push_str(&text[i..start]);
            }
        }
        if start < text.len() {
            out.push_str(&self.normalize(field, &text[start..])?);
        }
        Ok(out)
    }

    fn unicode_escape(&mut self) -> Result<char, ParseError> {
        let start = self.pos - 2;
        let invalid = || ParseError::UnsupportedSyntax(start, "invalid Unicode escape".into());
        let mut value = 0;
        for i in 0..2 {
            let mut unit = 0;
            for _ in 0..4 {
                unit = unit * 16
                    + self
                        .advance()
                        .and_then(|c| c.to_digit(16))
                        .ok_or_else(invalid)?;
            }
            if i == 0 {
                if !(0xd800..=0xdbff).contains(&unit) {
                    return char::from_u32(unit).ok_or_else(invalid);
                }
                value = (unit - 0xd800) * 1024 + 0x10000;
                if self.advance() != Some('\\') || self.advance() != Some('u') {
                    return Err(invalid());
                }
            } else if (0xdc00..=0xdfff).contains(&unit) {
                return char::from_u32(value + unit - 0xdc00).ok_or_else(invalid);
            }
        }
        Err(invalid())
    }

    /// A bareword: runs of non-whitespace, non-`"/():^~` characters (with
    /// `\`-escaping of any byte). Decides between `Term`/`Wildcard`/`Prefix`
    /// per the module doc's disambiguation rules; a trailing `~` (fuzzy) is
    /// [`Self::parse_tilde_suffix`]'s job, which is why a plain bareword also
    /// returns its raw, *unanalyzed* text as a [`BareToken`].
    fn parse_wordterm(&mut self, field: &str) -> Result<(Clause, Option<BareToken>), ParseError> {
        if !self.allow_leading_wildcard && matches!(self.peek(), Some('*' | '?')) {
            return Err(ParseError::UnsupportedSyntax(
                self.pos,
                "leading wildcard".into(),
            ));
        }
        // `text` is the fully-unescaped bareword, used for Term/Fuzzy/Prefix
        // (none of which re-interpret `\` at resolve time -- `PrefixQuery`
        // never does, and Term/Fuzzy match byte-for-byte). `wildcard_text`
        // instead preserves the backslash in front of an escaped `*`/`?`/`\`
        // (re-escaping it as `\\X`), since `WildcardPattern::new` (the
        // consumer for `Clause::Wildcard`) does its OWN `\`-escape parsing
        // at resolve time -- if this parser stripped the backslash here,
        // an escaped literal `*` mixed with a genuine unescaped `*` elsewhere
        // in the same term would become indistinguishable from a real
        // wildcard operator once handed to `WildcardPattern::new`, silently
        // turning an intended literal into a live wildcard match.
        let mut text = String::new();
        let mut wildcard_text = String::new();
        let mut has_wildcard_char = false;
        // Counts/positions of GENUINE (unescaped) wildcard operators only --
        // derived here, during the scan, rather than by re-inspecting `text`
        // afterward, since `text` has already lost the distinction between an
        // escaped literal `*`/`?` and a real one.
        let mut star_count = 0usize;
        let mut has_question = false;
        let mut last_char_is_unescaped_star = false;

        loop {
            match self.peek() {
                None => break,
                Some(c) if is_term_stop_char(c) => break,
                Some('\\') => {
                    self.advance();
                    match self.advance() {
                        None => return Err(ParseError::UnexpectedEnd("a character after '\\'")),
                        Some(c) => {
                            let escape_start = self.pos - 2;
                            let c = if c == 'u' { self.unicode_escape()? } else { c };
                            text.push(c);
                            wildcard_text.extend(&self.chars[escape_start..self.pos]);
                            last_char_is_unescaped_star = false;
                        }
                    }
                }
                Some(c) => {
                    self.advance();
                    if c == '*' || c == '?' {
                        has_wildcard_char = true;
                    }
                    if c == '*' {
                        star_count += 1;
                    }
                    if c == '?' {
                        has_question = true;
                    }
                    last_char_is_unescaped_star = c == '*';
                    text.push(c);
                    wildcard_text.push(c);
                }
            }
        }

        if text.is_empty() {
            return Err(ParseError::UnexpectedChar(
                self.pos,
                self.peek().unwrap_or(' '),
            ));
        }

        if has_wildcard_char {
            // A prefix query is exactly "one genuine, unescaped trailing
            // star, no genuine `?` anywhere" -- checked against the counts
            // gathered above (real operators only), not by re-scanning
            // `text` (which can no longer tell an escaped `*` from a real
            // one). An escaped `*` elsewhere in the term correctly falls
            // through to the `Wildcard` branch below instead, since
            // `star_count`/`has_question` never counted it.
            let only_trailing_star =
                star_count == 1 && last_char_is_unescaped_star && !has_question;
            if only_trailing_star {
                // Safe to strip the last (unescaped, real) `*` off `text`
                // for the prefix literal: PrefixQuery never re-interprets
                // backslashes, so the fully-unescaped `text` is correct here.
                let prefix = self.normalize(field, &text[..text.len() - 1])?;
                return Ok((Clause::Prefix(PrefixQuery::new(field, prefix)), None));
            }
            return Ok((
                Clause::Wildcard(WildcardQuery::new(
                    field,
                    self.normalize_wildcard(field, &wildcard_text)?,
                )),
                None,
            ));
        }

        let terms = analyze_term_text(self.analyzer, field, &text, self.pos)?;
        Ok((
            clause_from_analyzed_terms(field, terms),
            Some(BareToken::Text {
                field: field.to_string(),
                text,
            }),
        ))
    }
}

/// The raw bareword one atom was built from, carried alongside the built
/// [`Clause`] so a following `~` can build a `FuzzyQuery` from the
/// *unanalyzed* term -- real Lucene's `getFuzzyQuery` never runs the analyzer
/// over a fuzzy term either.
enum BareToken {
    Quoted,
    Text { field: String, text: String },
}

fn is_field_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-' || c == '.'
}

/// Characters that end a bareword token -- whitespace, the delimiters this
/// grammar gives special meaning to, and `^`/`~` (handled by their own
/// lookahead in [`Parser::parse_boosted_atom`]/[`Parser::parse_wordterm`]).
fn is_term_stop_char(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '/' | '(' | ')' | ':' | '^' | '~')
}

#[cfg(test)]
mod tests;
