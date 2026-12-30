//! The extended queries in the scorer tree, behind one [`Clause::Extended`]
//! variant: `SynonymQuery`, `CombinedFieldQuery`, `NGramPhraseQuery`, the
//! `MultiTermQuery` rewrite methods (`TermRangeQuery`, `AutomatonQuery`, and
//! the prefix/wildcard/regexp family under a chosen `RewriteMethod`),
//! `BlendedTermQuery`, the Indri and fusion queries (`IndriAndQuery`,
//! `LogOddsFusionQuery`, `BayesianScoreQuery`), the doc-values and
//! index-sort ranges, general points, `DocAndScoreQuery` (what a KNN or
//! vector-similarity query rewrites to), and any query of the `document`
//! package ([`DocumentClause`]: the geo point and shape queries).
//!
//! Each is a plain description of the Java query; how it runs per segment is
//! `exec::extended`, and the reader-wide work its `Weight` does
//! (`TermStates.build`, a `TermCollectingRewrite`) is gathered with the other
//! statistics in [`crate::multi_segment::global_boolean_stats`].

use std::sync::Arc;

use lucene_util::automaton::Automaton;

use crate::query::{Clause, PhraseQuery, PrefixQuery, RegexpQuery, WildcardQuery};
use crate::{Error, Result};

/// `IndexSearcher.getMaxClauseCount()`'s default.
pub const MAX_CLAUSE_COUNT: usize = 1024;

/// `IndexSearcher.TooManyNestedClauses`' message.
pub const TOO_MANY_NESTED_CLAUSES: &str =
    "Query contains too many nested clauses; maxClauseCount is set to 1024";

/// `BooleanQuery.Builder.add`'s check, for a query that has `clauses`
/// already and is given one more.
///
/// # Errors
/// [`Error::InvalidQuery`] with `IndexSearcher.TooManyClauses`' message when
/// it holds [`MAX_CLAUSE_COUNT`] already.
pub fn check_clause_room(clauses: usize) -> Result<()> {
    if clauses >= MAX_CLAUSE_COUNT {
        return Err(Error::InvalidQuery(format!(
            "maxClauseCount is set to {MAX_CLAUSE_COUNT}"
        )));
    }
    Ok(())
}

/// `IndexSearcher.getNumClausesCheckVisitor`'s count: the visitor checks
/// the count before adding each leaf, so `MAX_CLAUSE_COUNT + 1` leaves pass
/// and one more is refused with `TooManyNestedClauses`' message.
///
/// # Errors
/// [`Error::InvalidQuery`] past that count.
pub fn check_nested_clauses(leaves: usize) -> Result<()> {
    if leaves > MAX_CLAUSE_COUNT.saturating_add(1) {
        return Err(Error::InvalidQuery(TOO_MANY_NESTED_CLAUSES.into()));
    }
    Ok(())
}

/// `BooleanQuery.Builder.add`'s check: `clauses` in one query are at most
/// [`MAX_CLAUSE_COUNT`].
///
/// # Errors
/// [`Error::InvalidQuery`] (`TooManyClauses`) past that count.
pub(crate) fn check_clause_count(clauses: usize) -> Result<()> {
    if clauses > MAX_CLAUSE_COUNT {
        return Err(Error::InvalidQuery("too many clauses".into()));
    }
    Ok(())
}

/// One of the queries [`Clause::Extended`] carries.
#[derive(Debug, Clone, PartialEq)]
pub enum ExtendedQuery {
    Synonym(SynonymQuery),
    CombinedField(CombinedFieldQuery),
    NGramPhrase(NGramPhraseQuery),
    MultiTerm(MultiTermQuery),
    Blended(BlendedTermQuery),
    IndriAnd(IndriAndQuery),
    LogOddsFusion(LogOddsFusionQuery),
    BayesianScore(BayesianScoreQuery),
    DocAndScore(DocAndScoreQuery),
    NumericDocValuesRange(NumericDocValuesRangeQuery),
    IndexSortRange(IndexSortSortedNumericDocValuesRangeQuery),
    PointRange(PointRangeQuery),
    PointInSet(PointInSetQuery),
    IndexOrDocValues(IndexOrDocValuesQuery),
    /// Searched only once [`crate::rescorer::rewrite_rescore_clauses`] (which
    /// `IndexSearcher`'s searches run) has made it a [`DocAndScoreQuery`].
    RescoreTopN(crate::rescorer::RescoreTopNQuery),
    /// A query of the `document` package as a leaf of the tree.
    Document(DocumentClause),
    /// `lucene-join`'s block joins ([`crate::join`]).
    ToParentBlockJoin(crate::join::ToParentBlockJoinQuery),
    ToChildBlockJoin(crate::join::ToChildBlockJoinQuery),
    ParentChildrenBlockJoin(crate::join::ParentChildrenBlockJoinQuery),
    ParentsChildrenBlockJoin(crate::join::ParentsChildrenBlockJoinQuery),
    /// `lucene-join`'s query-time joins' to-side queries ([`crate::join`]).
    TermsIncludingScore(crate::join::TermsIncludingScoreQuery),
    GlobalOrdinals(crate::join::GlobalOrdinalsQuery),
    GlobalOrdinalsWithScore(crate::join::GlobalOrdinalsWithScoreQuery),
    PointInSetIncludingScore(crate::join::PointInSetIncludingScoreQuery),
    /// OpenSearch's `has_child`/`has_parent` join, searched only once
    /// [`crate::join::resolve_late_joins`] has made it a global-ordinals one.
    LateJoin(crate::join::LateJoinQuery),
    /// `lucene-queries`' function queries ([`crate::function`]).
    Function(crate::function::FunctionQuery),
    FunctionRange(crate::function::FunctionRangeQuery),
    FunctionMatch(crate::function::FunctionMatchQuery),
    FunctionScore(crate::function::FunctionScoreQuery),
    /// `lucene-queries`' `IntervalQuery` ([`crate::intervals`]).
    Interval(crate::intervals::IntervalQuery),
    /// `lucene-queries`' `CommonTermsQuery` ([`crate::common_terms`]),
    /// rewritten by the searcher before it is searched.
    CommonTerms(crate::common_terms::CommonTermsQuery),
    /// `lucene-queries`' `MoreLikeThisQuery` ([`crate::mlt`]), rewritten by
    /// the searcher before it is searched.
    MoreLikeThis(crate::mlt::MoreLikeThisQuery),
    /// OpenSearch's `MoreLikeThisQuery` ([`crate::mlt_search`]), rewritten
    /// by the searcher before it is searched.
    MoreLikeThisSearch(crate::mlt_search::MoreLikeThisSearch),
    /// `lucene-sandbox`'s `FuzzyLikeThisQuery` ([`crate::fuzzy_like_this`]),
    /// rewritten by the searcher before it is searched.
    FuzzyLikeThis(crate::fuzzy_like_this::FuzzyLikeThisQuery),
    /// `lucene-queries`' span and payload queries ([`crate::spans`]).
    Span(crate::spans::SpanNode),
    /// `lucene-sandbox`'s scoring queries ([`crate::sandbox::search`]).
    Covering(crate::sandbox::search::CoveringQuery),
    TermAutomaton(crate::sandbox::search::TermAutomatonQuery),
    /// Rewritten by the searcher, which expands its multi-terms per segment
    /// ([`crate::sandbox::search::PhraseWildcardQuery::resolve`]), into a
    /// [`ExtendedQuery::PhraseWildcardWeight`] before it is searched.
    PhraseWildcard(crate::sandbox::search::PhraseWildcardQuery),
    PhraseWildcardWeight(crate::sandbox::search::ResolvedPhraseWildcard),
    /// A substring, wildcard or regexp search over a `Substring90`
    /// doc-values field ([`SubstringQuery`]).
    Substring(SubstringQuery),
    /// OpenSearch's `match_phrase_prefix` query
    /// ([`MultiPhrasePrefixQuery`]); only highlighted, not searched.
    MultiPhrasePrefix(MultiPhrasePrefixQuery),
    /// OpenSearch's `MoreLikeThisQuery` as the plain highlighter reads it,
    /// rewritten over the highlighted text ([`MoreLikeThisHighlight`]); only
    /// highlighted, not searched.
    MoreLikeThisHighlight(MoreLikeThisHighlight),
    /// A query Lucene's highlighters read only through its `visit`, which
    /// visits the wrapped query as `MUST`: OpenSearch's `FunctionScoreQuery`
    /// (`function_score`), a class the span extractor does not support.
    /// Only highlighted, not searched.
    VisitOnly(Box<Clause>),
    /// A query Lucene's `unified` highlighter reads only through its
    /// `visit`, as what that visit does ([`VisitRecord`]); only highlighted,
    /// not searched.
    Visited(VisitRecord),
    /// A query only tests build ([`crate::test_support::TestQuery`]).
    #[cfg(any(test, feature = "asserting"))]
    Test(crate::test_support::TestQuery),
}

macro_rules! into_clause {
    ($($ty:ident => $variant:ident),* $(,)?) => {
        $(
            impl From<$ty> for Clause {
                fn from(q: $ty) -> Self {
                    Clause::Extended(Box::new(ExtendedQuery::$variant(q)))
                }
            }
        )*
    };
}

into_clause! {
    SynonymQuery => Synonym,
    CombinedFieldQuery => CombinedField,
    NGramPhraseQuery => NGramPhrase,
    MultiTermQuery => MultiTerm,
    BlendedTermQuery => Blended,
    IndriAndQuery => IndriAnd,
    LogOddsFusionQuery => LogOddsFusion,
    BayesianScoreQuery => BayesianScore,
    DocAndScoreQuery => DocAndScore,
    NumericDocValuesRangeQuery => NumericDocValuesRange,
    IndexSortSortedNumericDocValuesRangeQuery => IndexSortRange,
    PointRangeQuery => PointRange,
    PointInSetQuery => PointInSet,
    IndexOrDocValuesQuery => IndexOrDocValues,
    DocumentClause => Document,
    SubstringQuery => Substring,
    MultiPhrasePrefixQuery => MultiPhrasePrefix,
    MoreLikeThisHighlight => MoreLikeThisHighlight,
}

impl From<crate::function::FunctionQuery> for Clause {
    fn from(q: crate::function::FunctionQuery) -> Self {
        Clause::Extended(Box::new(ExtendedQuery::Function(q)))
    }
}

impl From<crate::function::FunctionRangeQuery> for Clause {
    fn from(q: crate::function::FunctionRangeQuery) -> Self {
        Clause::Extended(Box::new(ExtendedQuery::FunctionRange(q)))
    }
}

impl From<crate::function::FunctionMatchQuery> for Clause {
    fn from(q: crate::function::FunctionMatchQuery) -> Self {
        Clause::Extended(Box::new(ExtendedQuery::FunctionMatch(q)))
    }
}

impl From<crate::function::FunctionScoreQuery> for Clause {
    fn from(q: crate::function::FunctionScoreQuery) -> Self {
        Clause::Extended(Box::new(ExtendedQuery::FunctionScore(q)))
    }
}

impl From<crate::sandbox::search::CoveringQuery> for Clause {
    fn from(q: crate::sandbox::search::CoveringQuery) -> Self {
        Clause::Extended(Box::new(ExtendedQuery::Covering(q)))
    }
}

impl From<crate::sandbox::search::TermAutomatonQuery> for Clause {
    fn from(q: crate::sandbox::search::TermAutomatonQuery) -> Self {
        Clause::Extended(Box::new(ExtendedQuery::TermAutomaton(q)))
    }
}

impl From<crate::sandbox::search::PhraseWildcardQuery> for Clause {
    fn from(q: crate::sandbox::search::PhraseWildcardQuery) -> Self {
        Clause::Extended(Box::new(ExtendedQuery::PhraseWildcard(q)))
    }
}

impl From<crate::rescorer::RescoreTopNQuery> for Clause {
    fn from(q: crate::rescorer::RescoreTopNQuery) -> Self {
        Clause::Extended(Box::new(ExtendedQuery::RescoreTopN(q)))
    }
}

impl ExtendedQuery {
    /// `Query.toString`-like name, for explanations and errors.
    pub fn name(&self) -> &'static str {
        match self {
            ExtendedQuery::Synonym(_) => "SynonymQuery",
            ExtendedQuery::CombinedField(_) => "CombinedFieldQuery",
            ExtendedQuery::NGramPhrase(_) => "NGramPhraseQuery",
            ExtendedQuery::MultiTerm(q) => q.source.name(),
            ExtendedQuery::Blended(_) => "BlendedTermQuery",
            ExtendedQuery::IndriAnd(_) => "IndriAndQuery",
            ExtendedQuery::LogOddsFusion(_) => "LogOddsFusionQuery",
            ExtendedQuery::BayesianScore(_) => "BayesianScoreQuery",
            ExtendedQuery::DocAndScore(_) => "DocAndScoreQuery",
            ExtendedQuery::NumericDocValuesRange(_) => "SortedNumericDocValuesRangeQuery",
            ExtendedQuery::Substring(_) => "SubstringQuery",
            ExtendedQuery::MultiPhrasePrefix(_) => "MultiPhrasePrefixQuery",
            ExtendedQuery::MoreLikeThisHighlight(_) => "MoreLikeThisQuery",
            ExtendedQuery::VisitOnly(_) => "FunctionScoreQuery",
            ExtendedQuery::Visited(_) => "VisitedQuery",
            ExtendedQuery::IndexSortRange(_) => "IndexSortSortedNumericDocValuesRangeQuery",
            ExtendedQuery::PointRange(_) => "PointRangeQuery",
            ExtendedQuery::PointInSet(_) => "PointInSetQuery",
            ExtendedQuery::IndexOrDocValues(_) => "IndexOrDocValuesQuery",
            ExtendedQuery::RescoreTopN(_) => "RescoreTopNQuery",
            ExtendedQuery::Document(_) => "DocumentQuery",
            ExtendedQuery::ToParentBlockJoin(_) => "ToParentBlockJoinQuery",
            ExtendedQuery::ToChildBlockJoin(_) => "ToChildBlockJoinQuery",
            ExtendedQuery::ParentChildrenBlockJoin(_) => "ParentChildrenBlockJoinQuery",
            ExtendedQuery::ParentsChildrenBlockJoin(_) => "ParentsChildrenBlockJoinQuery",
            ExtendedQuery::TermsIncludingScore(_) => "TermsIncludingScoreQuery",
            ExtendedQuery::GlobalOrdinals(_) => "GlobalOrdinalsQuery",
            ExtendedQuery::GlobalOrdinalsWithScore(_) => "GlobalOrdinalsWithScoreQuery",
            ExtendedQuery::PointInSetIncludingScore(_) => "PointInSetIncludingScoreQuery",
            ExtendedQuery::LateJoin(_) => "LateParsingQuery",
            ExtendedQuery::Function(_) => "FunctionQuery",
            ExtendedQuery::FunctionRange(_) => "FunctionRangeQuery",
            ExtendedQuery::FunctionMatch(_) => "FunctionMatchQuery",
            ExtendedQuery::Interval(_) => "IntervalQuery",
            ExtendedQuery::CommonTerms(_) => "CommonTermsQuery",
            ExtendedQuery::MoreLikeThis(_) => "MoreLikeThisQuery",
            ExtendedQuery::MoreLikeThisSearch(_) => "MoreLikeThisQuery",
            ExtendedQuery::FuzzyLikeThis(_) => "FuzzyLikeThisQuery",
            ExtendedQuery::Span(_) => "SpanQuery",
            ExtendedQuery::FunctionScore(_) => "FunctionScoreQuery",
            ExtendedQuery::Covering(_) => "CoveringQuery",
            ExtendedQuery::TermAutomaton(_) => "TermAutomatonQuery",
            ExtendedQuery::PhraseWildcard(_) | ExtendedQuery::PhraseWildcardWeight(_) => {
                "PhraseWildcardQuery"
            }
            #[cfg(any(test, feature = "asserting"))]
            ExtendedQuery::Test(q) => q.name(),
        }
    }

    /// The sub-clauses a wrapper query holds, for walks that recurse.
    pub fn children(&self) -> Vec<&Clause> {
        match self {
            ExtendedQuery::IndriAnd(q) => q.clauses.iter().collect(),
            ExtendedQuery::LogOddsFusion(q) => q.clauses.iter().collect(),
            ExtendedQuery::BayesianScore(q) => vec![q.query.as_ref()],
            ExtendedQuery::IndexSortRange(q) => vec![q.fallback.as_ref()],
            ExtendedQuery::IndexOrDocValues(q) => vec![q.index_query.as_ref(), q.dv_query.as_ref()],
            ExtendedQuery::ToParentBlockJoin(q) => vec![q.child.as_ref()],
            ExtendedQuery::ToChildBlockJoin(q) => vec![q.parent.as_ref()],
            ExtendedQuery::ParentChildrenBlockJoin(q) => vec![q.child.as_ref()],
            ExtendedQuery::ParentsChildrenBlockJoin(q) => vec![q.parent.as_ref(), q.child.as_ref()],
            // The to-query runs inside the global-ordinals joins' weights.
            ExtendedQuery::GlobalOrdinals(q) => vec![q.to_query.as_ref()],
            ExtendedQuery::GlobalOrdinalsWithScore(q) => vec![q.to_query.as_ref()],
            ExtendedQuery::FunctionScore(q) => vec![q.in_query.as_ref()],
            ExtendedQuery::VisitOnly(q) => vec![q.as_ref()],
            ExtendedQuery::Visited(r) => {
                let mut out = Vec::new();
                r.nodes(&mut out);
                out
            }
            ExtendedQuery::Covering(q) => q.queries.iter().collect(),
            ExtendedQuery::Document(q) => q
                .filter
                .iter()
                .chain(&q.fallback)
                .map(AsRef::as_ref)
                .collect(),
            #[cfg(any(test, feature = "asserting"))]
            ExtendedQuery::Test(q) => vec![q.query()],
            _ => Vec::new(),
        }
    }

    /// [`Self::children`] of the queries that are searched, in that order,
    /// to replace.
    fn children_mut(&mut self) -> Vec<&mut Clause> {
        match self {
            ExtendedQuery::IndriAnd(q) => q.clauses.iter_mut().collect(),
            ExtendedQuery::LogOddsFusion(q) => q.clauses.iter_mut().collect(),
            ExtendedQuery::BayesianScore(q) => vec![q.query.as_mut()],
            ExtendedQuery::IndexSortRange(q) => vec![q.fallback.as_mut()],
            ExtendedQuery::IndexOrDocValues(q) => vec![q.index_query.as_mut(), q.dv_query.as_mut()],
            ExtendedQuery::ToParentBlockJoin(q) => vec![q.child.as_mut()],
            ExtendedQuery::ToChildBlockJoin(q) => vec![q.parent.as_mut()],
            ExtendedQuery::ParentChildrenBlockJoin(q) => vec![q.child.as_mut()],
            ExtendedQuery::ParentsChildrenBlockJoin(q) => vec![q.parent.as_mut(), q.child.as_mut()],
            ExtendedQuery::GlobalOrdinals(q) => vec![q.to_query.as_mut()],
            ExtendedQuery::GlobalOrdinalsWithScore(q) => vec![q.to_query.as_mut()],
            ExtendedQuery::FunctionScore(q) => vec![q.in_query.as_mut()],
            ExtendedQuery::Covering(q) => q.queries.iter_mut().collect(),
            ExtendedQuery::Document(q) => q
                .filter
                .iter_mut()
                .chain(&mut q.fallback)
                .map(AsMut::as_mut)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// This query with each sub-clause `rewrite` answers for replaced;
    /// `None` when it answers for none.
    ///
    /// # Errors
    /// Whatever `rewrite` reports.
    pub(crate) fn rewrite_children(
        &self,
        rewrite: &mut dyn FnMut(&Clause) -> Result<Option<Clause>>,
    ) -> Result<Option<ExtendedQuery>> {
        let new: Vec<Option<Clause>> = self
            .children()
            .into_iter()
            .map(rewrite)
            .collect::<Result<_>>()?;
        if new.iter().all(Option::is_none) {
            return Ok(None);
        }
        let mut out = self.clone();
        for (slot, new) in out.children_mut().into_iter().zip(new) {
            if let Some(new) = new {
                *slot = new;
            }
        }
        Ok(Some(out))
    }
}

// ---------------------------------------------------------------------------
// SynonymQuery, CombinedFieldQuery
// ---------------------------------------------------------------------------

/// `SynonymQuery`: terms of one field scored as if they were one term -- the
/// document's frequency is the sum of each present term's `boost * freq`,
/// `docFreq` the largest of theirs, `totalTermFreq` the sum.
/// What a query's `visit` did, recorded event by event: replayed, it
/// visits a visitor as that query would.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VisitRecord {
    pub events: Vec<VisitEvent>,
}

/// One step of a [`VisitRecord`].
#[derive(Debug, Clone, PartialEq)]
pub enum VisitEvent {
    /// `consumeTerms`, behind `acceptField(guard)` when the query asked.
    Terms {
        guard: Option<String>,
        terms: Vec<crate::query_visitor::Term>,
    },
    /// `visitLeaf`, behind `acceptField(guard)` when the query asked.
    Leaf { guard: Option<String> },
    /// `getSubVisitor(occur)`, and what was done with it.
    Sub(crate::query_visitor::Occur, VisitRecord),
    /// A query handed over whole, visited as itself.
    Node(Clause),
}

impl VisitRecord {
    fn nodes<'a>(&'a self, out: &mut Vec<&'a Clause>) {
        for e in &self.events {
            match e {
                VisitEvent::Sub(_, r) => r.nodes(out),
                VisitEvent::Node(c) => out.push(c),
                VisitEvent::Terms { .. } | VisitEvent::Leaf { .. } => {}
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct SynonymQuery {
    pub field: String,
    /// `(term, boost)`, sorted by term as `Builder.build` sorts them.
    pub terms: Vec<(Vec<u8>, f32)>,
}

/// `SynonymQuery.equals`: the boosts by `floatToIntBits`.
impl PartialEq for SynonymQuery {
    fn eq(&self, o: &Self) -> bool {
        let Self { field, terms } = self;
        *field == o.field
            && terms.len() == o.terms.len()
            && terms
                .iter()
                .zip(&o.terms)
                .all(|((a, x), (b, y))| a == b && crate::identity::same_f32(*x, *y))
    }
}

impl SynonymQuery {
    /// `SynonymQuery.Builder`: every boost must be in `(0, 1]`, and there may
    /// be at most [`MAX_CLAUSE_COUNT`] terms.
    pub fn new(
        field: impl Into<String>,
        terms: impl IntoIterator<Item = (impl Into<Vec<u8>>, f32)>,
    ) -> Result<Self> {
        let mut out: Vec<(Vec<u8>, f32)> = Vec::new();
        for (t, boost) in terms {
            if boost.is_nan() || boost <= 0.0 || boost > 1.0 {
                return Err(Error::InvalidQuery(
                    "boost must be a positive float between 0 (exclusive) and 1 (inclusive)".into(),
                ));
            }
            out.push((t.into(), boost));
            if out.len() > MAX_CLAUSE_COUNT {
                return Err(Error::InvalidQuery("too many clauses".into()));
            }
        }
        // `terms.sort(Comparator.comparing(a -> a.term))`: a stable sort.
        out.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(Self {
            field: field.into(),
            terms: out,
        })
    }
}

/// `CombinedFieldQuery` (BM25F): one term searched across several fields as
/// if they were one, each field's frequency and length scaled by its weight.
/// lucene-sandbox's deprecated `CombinedFieldQuery` is the same query over
/// several terms ([`CombinedFieldQuery::with_terms`]).
#[derive(Debug, Clone)]
pub struct CombinedFieldQuery {
    /// Sorted and distinct: one for core's query, any number for the
    /// sandbox's (none matches nothing).
    pub terms: Vec<Vec<u8>>,
    /// `(field, weight)`, sorted by field (`TreeMap`), one entry per field.
    pub fields: Vec<(String, f32)>,
}

/// `CombinedFieldQuery.equals`: the weights by `floatToIntBits`.
impl PartialEq for CombinedFieldQuery {
    fn eq(&self, o: &Self) -> bool {
        let Self { terms, fields } = self;
        *terms == o.terms
            && fields.len() == o.fields.len()
            && fields
                .iter()
                .zip(&o.fields)
                .all(|((a, x), (b, y))| a == b && crate::identity::same_f32(*x, *y))
    }
}

impl CombinedFieldQuery {
    /// `CombinedFieldQuery.Builder`: every weight must be at least `1`; a
    /// field added twice keeps its last weight (`HashMap.put`).
    pub fn new(
        term: impl Into<Vec<u8>>,
        fields: impl IntoIterator<Item = (impl Into<String>, f32)>,
    ) -> Result<Self> {
        let mut map = std::collections::BTreeMap::new();
        for (f, w) in fields {
            // `weight < 1` rejects too; a NaN weight passes Java's check.
            if w < 1.0 {
                return Err(Error::InvalidQuery(
                    "weight must be greater or equal to 1".into(),
                ));
            }
            map.insert(f.into(), w);
        }
        if map.len() > MAX_CLAUSE_COUNT {
            return Err(Error::InvalidQuery("too many clauses".into()));
        }
        Ok(Self {
            terms: vec![term.into()],
            fields: map.into_iter().collect(),
        })
    }

    /// lucene-sandbox's `CombinedFieldQuery.Builder`: `addTerm` for each of
    /// `terms` (a set: duplicates collapse, and the terms are sorted), with
    /// at most [`MAX_CLAUSE_COUNT`] `(field, term)` pairs (`TooManyClauses`).
    pub fn with_terms(
        terms: impl IntoIterator<Item = impl Into<Vec<u8>>>,
        fields: impl IntoIterator<Item = (impl Into<String>, f32)>,
    ) -> Result<Self> {
        let mut set = std::collections::BTreeSet::new();
        for t in terms {
            // `addTerm`: `termsSet.size() >= getMaxClauseCount()` before adding.
            if set.len() >= MAX_CLAUSE_COUNT {
                return Err(Error::InvalidQuery("too many clauses".into()));
            }
            set.insert(t.into());
        }
        let mut q = Self::new(Vec::new(), fields)?;
        if q.fields.len().saturating_mul(set.len()) > MAX_CLAUSE_COUNT {
            return Err(Error::InvalidQuery("too many clauses".into()));
        }
        q.terms = set.into_iter().collect();
        Ok(q)
    }

    /// `validateConsistentNorms`: over all of `readers`, the fields either
    /// all have norms or all omit them.
    pub(crate) fn check_norms<'r>(
        &self,
        readers: impl IntoIterator<Item = &'r crate::directory_reader::SegmentReader>,
    ) -> Result<()> {
        let (mut all, mut none) = (true, true);
        for reader in readers {
            for (field, _) in &self.fields {
                if let Some(info) = reader.field_infos().field_by_name(field) {
                    let indexed =
                        info.index_options != lucene_codecs::field_infos::IndexOptions::None;
                    all &= indexed && !info.omit_norms;
                    none &= info.omit_norms;
                }
            }
        }
        if all || none {
            return Ok(());
        }
        Err(Error::IllegalArgument(
            "CombinedFieldQuery requires norms to be consistent across fields: some fields cannot \
             have norms enabled, while others have norms disabled"
                .into(),
        ))
    }

    /// `getTerms()`: every `(field, term)` pair, field-major.
    pub fn field_terms(&self) -> impl Iterator<Item = (&str, f32, &[u8])> + '_ {
        self.fields.iter().flat_map(move |(f, w)| {
            self.terms
                .iter()
                .map(move |t| (f.as_str(), *w, t.as_slice()))
        })
    }
}

/// `NGramPhraseQuery`: a phrase over n-gram tokens, rewritten to keep only
/// every `n`th gram (and the last) when the phrase is exact and contiguous.
#[derive(Debug, Clone, PartialEq)]
pub struct NGramPhraseQuery {
    pub n: usize,
    pub phrase: PhraseQuery,
}

impl NGramPhraseQuery {
    pub fn new(n: usize, phrase: PhraseQuery) -> Self {
        Self { n, phrase }
    }

    /// `NGramPhraseQuery.rewrite`.
    pub fn rewrite(&self) -> PhraseQuery {
        let terms = &self.phrase.terms;
        let positions = self.phrase.positions();
        let mut optimizable = self.phrase.slop == 0 && self.n >= 2 && terms.len() >= 3;
        if optimizable {
            optimizable = positions
                .windows(2)
                .all(|w| i64::from(w[1]) == i64::from(w[0]) + 1);
        }
        if !optimizable {
            return self.phrase.clone();
        }
        let last = terms.len() - 1;
        let mut out_terms = Vec::new();
        let mut out_positions = Vec::new();
        for (i, t) in terms.iter().enumerate() {
            if i % self.n == 0 || i == last {
                out_terms.push(t.clone());
                // Builder.add(term, i): positions are the index, whatever the
                // original positions were.
                out_positions.push(i32::try_from(i).unwrap_or(i32::MAX));
            }
        }
        PhraseQuery {
            field: self.phrase.field.clone(),
            terms: out_terms,
            slop: 0,
            positions: out_positions,
        }
    }
}

// ---------------------------------------------------------------------------
// MultiTermQuery rewrite methods
// ---------------------------------------------------------------------------

/// `MultiTermQuery.RewriteMethod`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RewriteMethod {
    /// `CONSTANT_SCORE_BLENDED_REWRITE`, the default.
    #[default]
    ConstantScoreBlended,
    /// `CONSTANT_SCORE_REWRITE` (`MultiTermQueryConstantScoreWrapper`).
    ConstantScore,
    /// `SCORING_BOOLEAN_REWRITE`: a `BooleanQuery` of scoring terms.
    ScoringBoolean,
    /// `CONSTANT_SCORE_BOOLEAN_REWRITE`: the same boolean, constant-scored.
    ConstantScoreBoolean,
    /// `TopTermsScoringBooleanQueryRewrite(size)`.
    TopTermsScoringBoolean(usize),
    /// `TopTermsBoostOnlyBooleanQueryRewrite(size)`.
    TopTermsBoostOnlyBoolean(usize),
    /// `TopTermsBlendedFreqScoringRewrite(size)`.
    TopTermsBlendedFreqScoring(usize),
    /// `DOC_VALUES_REWRITE` (`DocValuesRewriteMethod`): matched against the
    /// field's `SORTED_SET` doc values instead of its terms.
    DocValues,
}

/// `TermRangeQuery`: the terms between two bounds, either end open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermRangeQuery {
    pub field: String,
    pub lower: Option<Vec<u8>>,
    pub upper: Option<Vec<u8>>,
    pub include_lower: bool,
    pub include_upper: bool,
}

impl TermRangeQuery {
    pub fn new(
        field: impl Into<String>,
        lower: Option<Vec<u8>>,
        upper: Option<Vec<u8>>,
        include_lower: bool,
        include_upper: bool,
    ) -> Self {
        Self {
            field: field.into(),
            lower,
            upper,
            include_lower,
            include_upper,
        }
    }

    /// Whether `term` is inside the range (`Automata.makeBinaryInterval`'s
    /// language).
    pub fn accepts(&self, term: &[u8]) -> bool {
        let above = match &self.lower {
            None => true,
            Some(lo) if self.include_lower => term >= lo.as_slice(),
            Some(lo) => term > lo.as_slice(),
        };
        let below = match &self.upper {
            None => true,
            Some(hi) if self.include_upper => term <= hi.as_slice(),
            Some(hi) => term < hi.as_slice(),
        };
        above && below
    }
}

/// `AutomatonQuery`: every term an automaton accepts. `binary` is
/// `isBinary`: the automaton is over bytes rather than code points.
#[derive(Debug, Clone)]
pub struct AutomatonQuery {
    pub field: String,
    pub automaton: Arc<Automaton>,
    pub binary: bool,
}

impl AutomatonQuery {
    pub fn new(field: impl Into<String>, automaton: Automaton, binary: bool) -> Self {
        Self {
            field: field.into(),
            automaton: Arc::new(automaton),
            binary,
        }
    }
}

impl PartialEq for AutomatonQuery {
    fn eq(&self, other: &Self) -> bool {
        self.field == other.field
            && self.binary == other.binary
            && *self.automaton == *other.automaton
    }
}

/// Which terms a [`MultiTermQuery`] enumerates.
#[derive(Debug, Clone, PartialEq)]
pub enum MultiTermSource {
    Prefix(PrefixQuery),
    Wildcard(WildcardQuery),
    Regexp(RegexpQuery),
    TermRange(TermRangeQuery),
    Automaton(AutomatonQuery),
    /// `lucene-join`'s `TermsQuery`: a sorted set of terms, found by seeking
    /// (`SeekingTermSetTermsEnum`).
    TermSet(crate::join::TermSetSource),
}

impl MultiTermSource {
    pub fn field(&self) -> &str {
        match self {
            MultiTermSource::Prefix(q) => &q.field,
            MultiTermSource::Wildcard(q) => &q.field,
            MultiTermSource::Regexp(q) => &q.field,
            MultiTermSource::TermRange(q) => &q.field,
            MultiTermSource::Automaton(q) => &q.field,
            MultiTermSource::TermSet(q) => &q.field,
        }
    }

    /// The field, to change.
    pub fn field_mut(&mut self) -> &mut String {
        match self {
            MultiTermSource::Prefix(q) => &mut q.field,
            MultiTermSource::Wildcard(q) => &mut q.field,
            MultiTermSource::Regexp(q) => &mut q.field,
            MultiTermSource::TermRange(q) => &mut q.field,
            MultiTermSource::Automaton(q) => &mut q.field,
            MultiTermSource::TermSet(q) => &mut q.field,
        }
    }

    fn name(&self) -> &'static str {
        match self {
            MultiTermSource::Prefix(_) => "PrefixQuery",
            MultiTermSource::Wildcard(_) => "WildcardQuery",
            MultiTermSource::Regexp(_) => "RegexpQuery",
            MultiTermSource::TermRange(_) => "TermRangeQuery",
            MultiTermSource::Automaton(_) => "AutomatonQuery",
            MultiTermSource::TermSet(_) => "TermsQuery",
        }
    }
}

/// `MultiTermQuery`: a term enumeration and the `RewriteMethod` that turns
/// its terms into a query.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiTermQuery {
    pub source: MultiTermSource,
    pub rewrite: RewriteMethod,
}

impl MultiTermQuery {
    pub fn new(source: MultiTermSource, rewrite: RewriteMethod) -> Self {
        Self { source, rewrite }
    }

    pub fn field(&self) -> &str {
        self.source.field()
    }
}

// ---------------------------------------------------------------------------
// BlendedTermQuery
// ---------------------------------------------------------------------------

/// `BlendedTermQuery.RewriteMethod`.
#[derive(Debug, Clone, Copy)]
pub enum BlendedRewrite {
    /// `BOOLEAN_REWRITE`: the blended terms as `SHOULD` clauses.
    Boolean,
    /// `DisjunctionMaxRewrite(tieBreakerMultiplier)`.
    DisjunctionMax(f32),
}

/// The tie breaker by `floatToIntBits`, as `BlendedTermQuery.equals` compares it.
impl PartialEq for BlendedRewrite {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Self::Boolean, Self::Boolean) => true,
            (Self::DisjunctionMax(a), Self::DisjunctionMax(b)) => crate::identity::same_f32(*a, *b),
            (Self::Boolean | Self::DisjunctionMax(_), _) => false,
        }
    }
}

impl Default for BlendedRewrite {
    /// `DISJUNCTION_MAX_REWRITE`: `DisjunctionMaxRewrite(0.01f)`.
    fn default() -> Self {
        BlendedRewrite::DisjunctionMax(0.01)
    }
}

/// `BlendedTermQuery`: terms (of any fields) that all score with the same
/// `docFreq` -- the largest of theirs -- and the sum of their
/// `totalTermFreq`s.
#[derive(Debug, Clone)]
pub struct BlendedTermQuery {
    /// `(field, term, boost)`, sorted by `Term.compareTo` (field, then
    /// bytes), stably.
    pub terms: Vec<(String, Vec<u8>, f32)>,
    pub rewrite: BlendedRewrite,
}

/// `BlendedTermQuery.equals`: the boosts by `floatToIntBits`.
impl PartialEq for BlendedTermQuery {
    fn eq(&self, o: &Self) -> bool {
        let Self { terms, rewrite } = self;
        *rewrite == o.rewrite
            && terms.len() == o.terms.len()
            && terms
                .iter()
                .zip(&o.terms)
                .all(|((f, t, x), (g, u, y))| f == g && t == u && crate::identity::same_f32(*x, *y))
    }
}

impl BlendedTermQuery {
    pub fn new(
        terms: impl IntoIterator<Item = (impl Into<String>, impl Into<Vec<u8>>, f32)>,
        rewrite: BlendedRewrite,
    ) -> Result<Self> {
        // `Builder.add` refuses the first term past the limit, before the
        // rest of the input is read.
        let mut out: Vec<(String, Vec<u8>, f32)> = Vec::new();
        for (f, t, b) in terms {
            check_clause_count(out.len().saturating_add(1))?;
            out.push((f.into(), t.into(), b));
        }
        // `InPlaceMergeSorter`: stable.
        out.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        Ok(Self {
            terms: out,
            rewrite,
        })
    }
}

// ---------------------------------------------------------------------------
// Indri, fusion, calibration
// ---------------------------------------------------------------------------

/// `IndriAndQuery`: every clause's documents, scored by `IndriAndScorer`.
/// The clauses' occurs are not read by the scorer (every clause is part of
/// the disjunction), so they are not kept.
#[derive(Debug, Clone, PartialEq)]
pub struct IndriAndQuery {
    pub clauses: Vec<Clause>,
}

impl IndriAndQuery {
    pub fn new(clauses: impl IntoIterator<Item = impl Into<Clause>>) -> Self {
        Self {
            clauses: clauses.into_iter().map(Into::into).collect(),
        }
    }
}

/// `LogOddsFusionQuery`: a disjunction whose score is the sigmoid of the
/// (weighted) mean of its clauses' gated log-odds, scaled by `n^alpha`.
#[derive(Debug, Clone)]
pub struct LogOddsFusionQuery {
    pub clauses: Vec<Clause>,
    pub alpha: f32,
    pub weights: Option<Vec<f32>>,
    /// `logitMin`/`logitMax`: both or neither.
    pub logit_bounds: Option<(Vec<f32>, Vec<f32>)>,
}

/// The floats by `floatToIntBits`, as a query's `equals` compares them.
impl PartialEq for LogOddsFusionQuery {
    fn eq(&self, o: &Self) -> bool {
        use crate::identity::{same_f32, same_f32s};
        let Self {
            clauses,
            alpha,
            weights,
            logit_bounds,
        } = self;
        *clauses == o.clauses
            && same_f32(*alpha, o.alpha)
            && match (weights, &o.weights) {
                (Some(a), Some(b)) => same_f32s(a, b),
                (None, None) => true,
                _ => false,
            }
            && match (logit_bounds, &o.logit_bounds) {
                (Some((a, b)), Some((c, d))) => same_f32s(a, c) && same_f32s(b, d),
                (None, None) => true,
                _ => false,
            }
    }
}

impl LogOddsFusionQuery {
    /// The constructor's checks: `alpha` in `[0, 1]`; weights, when given,
    /// one per clause, finite, non-negative, summing to `1` within `1e-3`;
    /// logit bounds, when given, one pair per clause.
    pub fn new(
        clauses: impl IntoIterator<Item = impl Into<Clause>>,
        alpha: f32,
        weights: Option<Vec<f32>>,
        logit_bounds: Option<(Vec<f32>, Vec<f32>)>,
    ) -> Result<Self> {
        let clauses: Vec<Clause> = clauses.into_iter().map(Into::into).collect();
        if alpha.is_nan() || !(0.0..=1.0).contains(&alpha) {
            return Err(Error::InvalidQuery(format!(
                "alpha must be in [0, 1], got {alpha}"
            )));
        }
        if let Some(w) = &weights {
            if w.len() != clauses.len() {
                return Err(Error::InvalidQuery(format!(
                    "weights length {} must equal clauses size {}",
                    w.len(),
                    clauses.len()
                )));
            }
            let mut sum = 0.0f32;
            for &x in w {
                if !x.is_finite() || x < 0.0 {
                    return Err(Error::InvalidQuery(format!(
                        "weights must be non-negative and finite, got {x}"
                    )));
                }
                sum += x;
            }
            if (sum - 1.0).abs() > 1e-3 {
                return Err(Error::InvalidQuery(format!(
                    "weights must sum to 1.0, got {sum}"
                )));
            }
        }
        if let Some((min, max)) = &logit_bounds {
            if min.len() != clauses.len() || max.len() != clauses.len() {
                return Err(Error::InvalidQuery(format!(
                    "logit bounds must have one entry per clause ({})",
                    clauses.len()
                )));
            }
        }
        Ok(Self {
            clauses,
            alpha,
            weights,
            logit_bounds,
        })
    }
}

/// `BayesianScoreQuery`: `sigmoid(alpha * (score - beta) + logit(baseRate))`
/// of the wrapped query's score.
#[derive(Debug, Clone)]
pub struct BayesianScoreQuery {
    pub query: Box<Clause>,
    pub alpha: f32,
    pub beta: f32,
    pub base_rate: f32,
}

/// The floats by `floatToIntBits`, as a query's `equals` compares them.
impl PartialEq for BayesianScoreQuery {
    fn eq(&self, o: &Self) -> bool {
        use crate::identity::same_f32;
        let Self {
            query,
            alpha,
            beta,
            base_rate,
        } = self;
        *query == o.query
            && same_f32(*alpha, o.alpha)
            && same_f32(*beta, o.beta)
            && same_f32(*base_rate, o.base_rate)
    }
}

impl BayesianScoreQuery {
    /// The constructor's checks: `alpha` positive and finite, `beta` finite,
    /// `baseRate` in `[0, 1)`.
    // `Range::contains` would reject a NaN `baseRate`, which Java's two
    // comparisons let through.
    #[allow(clippy::manual_range_contains)]
    pub fn new(query: impl Into<Clause>, alpha: f32, beta: f32, base_rate: f32) -> Result<Self> {
        if !alpha.is_finite() || alpha <= 0.0 {
            return Err(Error::InvalidQuery(format!(
                "alpha must be a positive finite value, got {alpha}"
            )));
        }
        if !beta.is_finite() {
            return Err(Error::InvalidQuery(format!(
                "beta must be a finite value, got {beta}"
            )));
        }
        // `baseRate < 0 || baseRate >= 1`: a NaN passes, as in Java.
        if base_rate < 0.0 || base_rate >= 1.0 {
            return Err(Error::InvalidQuery(format!(
                "baseRate must be in [0, 1), got {base_rate}"
            )));
        }
        Ok(Self {
            query: Box::new(query.into()),
            alpha,
            beta,
            base_rate,
        })
    }

    /// `logitBaseRate`: `(float) Math.log(baseRate / (1.0 - baseRate))`, `0`
    /// without a base rate.
    pub fn logit_base_rate(&self) -> f32 {
        if self.base_rate > 0.0 {
            let b = f64::from(self.base_rate);
            (b / (1.0 - b)).ln() as f32
        } else {
            0.0
        }
    }
}

// ---------------------------------------------------------------------------
// DocAndScoreQuery
// ---------------------------------------------------------------------------

/// `DocAndScoreQuery`: fixed documents with fixed scores -- what
/// `AbstractKnnVectorQuery.rewrite` turns a KNN search into, so the result
/// can sit in a boolean like any other clause.
#[derive(Debug, Clone)]
pub struct DocAndScoreQuery {
    /// Global doc ids, ascending.
    pub docs: Vec<i32>,
    /// `scores[i]` is `docs[i]`'s.
    pub scores: Vec<f32>,
    /// `segmentStarts`: the index in `docs` where each segment's documents
    /// start, one entry per segment plus a final `docs.len()`.
    pub segment_starts: Vec<usize>,
    /// Each segment's `docBase`, parallel to `segment_starts` minus its last
    /// entry.
    pub doc_bases: Vec<i32>,
}

/// `DocAndScoreQuery.equals`: the scores by `floatToIntBits`.
impl PartialEq for DocAndScoreQuery {
    fn eq(&self, o: &Self) -> bool {
        let Self {
            docs,
            scores,
            segment_starts,
            doc_bases,
        } = self;
        *docs == o.docs
            && crate::identity::same_f32s(scores, &o.scores)
            && *segment_starts == o.segment_starts
            && *doc_bases == o.doc_bases
    }
}

impl DocAndScoreQuery {
    /// `createRewrittenQuery`: `hits` in any order, as `(global doc, score)`,
    /// grouped by the segments whose `docBase`s are `doc_bases` (ascending).
    pub fn new(mut hits: Vec<(i32, f32)>, doc_bases: &[i32]) -> Self {
        hits.sort_by_key(|&(d, _)| d);
        let docs: Vec<i32> = hits.iter().map(|&(d, _)| d).collect();
        let scores: Vec<f32> = hits.iter().map(|&(_, s)| s).collect();
        let mut segment_starts = Vec::with_capacity(doc_bases.len() + 1);
        for &base in doc_bases {
            segment_starts.push(docs.partition_point(|&d| d < base));
        }
        segment_starts.push(docs.len());
        Self {
            docs,
            scores,
            segment_starts,
            doc_bases: doc_bases.to_vec(),
        }
    }

    /// The segment whose `docBase` is `doc_base`: its documents (local ids)
    /// and scores.
    pub fn segment(&self, doc_base: i32) -> Option<(Vec<i32>, &[f32])> {
        let i = self.doc_bases.partition_point(|&b| b < doc_base);
        if self.doc_bases.get(i) != Some(&doc_base) {
            return None;
        }
        let (lo, hi) = (self.segment_starts[i], self.segment_starts[i + 1]);
        let docs = self.docs[lo..hi].iter().map(|&d| d - doc_base).collect();
        Some((docs, &self.scores[lo..hi]))
    }
}

// ---------------------------------------------------------------------------
// Doc-values and index-sort ranges
// ---------------------------------------------------------------------------

/// `SortedNumericDocValuesRangeQuery` (the concrete class behind
/// `NumericDocValuesField.newSlowRangeQuery` and
/// `SortedNumericDocValuesField.newSlowRangeQuery`, whose base is
/// `NumericDocValuesRangeQuery`): documents with a value in
/// `[lower, upper]`, from the field's doc values, constant-scored.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NumericDocValuesRangeQuery {
    pub field: String,
    pub lower: i64,
    pub upper: i64,
}

impl NumericDocValuesRangeQuery {
    pub fn new(field: impl Into<String>, lower: i64, upper: i64) -> Self {
        Self {
            field: field.into(),
            lower,
            upper,
        }
    }
}

/// How a [`SubstringQuery`]'s pattern reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubstringKind {
    /// `WildcardQuery` syntax over the whole value.
    Wildcard,
    /// Lucene `RegExp` syntax over the whole value.
    Regexp,
    /// The pattern anywhere in the value.
    Contains,
    /// The whole value.
    Exact,
}

/// OpenSearch's `MultiPhrasePrefixQuery`, what `match_phrase_prefix`
/// builds: a multi-phrase whose last position's terms are prefixes. Every
/// position but the last holds whole terms.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MultiPhrasePrefixQuery {
    pub field: String,
    /// `termArrays`: each position's terms, the last one's prefixes.
    pub term_arrays: Vec<Vec<Vec<u8>>>,
    /// `positions`, one per entry of `term_arrays`, increasing.
    pub positions: Vec<i32>,
    pub slop: u32,
    /// `maxExpansions`: how many terms the prefixes expand to, at most.
    pub max_expansions: i32,
}

impl MultiPhrasePrefixQuery {
    /// A query over `term_arrays` at `positions`; the two must be as long
    /// and neither empty, and no position may hold no term.
    pub fn new(
        field: impl Into<String>,
        term_arrays: Vec<Vec<Vec<u8>>>,
        positions: Vec<i32>,
        slop: u32,
    ) -> Result<Self> {
        if term_arrays.is_empty()
            || term_arrays.len() != positions.len()
            || term_arrays.iter().any(Vec::is_empty)
        {
            return Err(Error::InvalidQuery(
                "a phrase prefix needs one or more positions of one or more terms".into(),
            ));
        }
        Ok(MultiPhrasePrefixQuery {
            field: field.into(),
            term_arrays,
            positions,
            slop,
            max_expansions: Self::DEFAULT_MAX_EXPANSIONS,
        })
    }

    /// `maxExpansions`' default, `Integer.MAX_VALUE`.
    pub const DEFAULT_MAX_EXPANSIONS: i32 = i32::MAX;

    /// `setMaxExpansions(max)`.
    pub fn with_max_expansions(mut self, max: i32) -> Self {
        self.max_expansions = max;
        self
    }

    /// `rewrite(searcher)` over a reader of one leaf whose terms are `terms`
    /// (sorted, each once): the whole positions and the prefixes' terms as a
    /// multi-phrase, each prefix's terms in order until there are
    /// `max_expansions` of them. With no term for the prefixes, a query that
    /// matches nothing -- around the whole positions' multi-phrase when
    /// there are any, as Java keeps it for the highlighters.
    pub fn rewrite_over(&self, terms: &[Vec<u8>]) -> Clause {
        self.rewrite_with(&mut |prefix, add| {
            let start = terms.partition_point(|t| t.as_slice() < prefix);
            for t in &terms[start..] {
                if !t.starts_with(prefix) || add(t) {
                    break;
                }
            }
            Ok(())
        })
        .unwrap_or_else(|_| Clause::MatchNoDocs(crate::query::MatchNoDocsQuery::new()))
    }

    /// `rewrite(searcher)` over the reader's segments (`getPrefixTerms`):
    /// each prefix's terms leaf by leaf, each leaf in term order, until
    /// there are `max_expansions` of them in all.
    ///
    /// # Errors
    /// What reading a segment's term dictionary reports.
    pub fn resolve(&self, segments: &[crate::multi_segment::OpenSegment<'_>]) -> Result<Clause> {
        self.rewrite_with(&mut |prefix, add| {
            let source = crate::extended_query::MultiTermSource::Prefix(PrefixQuery::new(
                self.field.clone(),
                prefix.to_vec(),
            ));
            for segment in segments {
                if segment.fields.field(&self.field).is_none() {
                    continue;
                }
                let stopped = std::cell::Cell::new(false);
                crate::exec::extended::visit_terms(segment.fields, &source, None, &mut |t, _| {
                    if add(&t) {
                        stopped.set(true);
                        return Ok(std::ops::ControlFlow::Break(()));
                    }
                    Ok(std::ops::ControlFlow::Continue(()))
                })?;
                if stopped.get() {
                    break;
                }
            }
            Ok(())
        })
    }

    /// The rewrite over what `expand` finds: it is given each prefix and a
    /// sink for its terms, which answers `true` once there are
    /// `max_expansions` terms.
    fn rewrite_with(&self, expand: &mut PrefixExpander<'_>) -> Result<Clause> {
        use crate::query::{BooleanQuery, MatchNoDocsQuery, MultiPhraseQuery};
        let Some((suffixes, whole)) = self.term_arrays.split_last() else {
            return Ok(Clause::MatchNoDocs(MatchNoDocsQuery::new()));
        };
        let mut expanded: Vec<Vec<u8>> = Vec::new();
        let mut seen: std::collections::HashSet<Vec<u8>> = std::collections::HashSet::new();
        let max = usize::try_from(self.max_expansions).unwrap_or(0);
        for prefix in suffixes {
            {
                let mut add = |t: &[u8]| {
                    if seen.insert(t.to_vec()) {
                        expanded.push(t.to_vec());
                    }
                    expanded.len() >= max
                };
                expand(prefix, &mut add)?;
            }
            if expanded.len() > max {
                break;
            }
        }
        let mut arrays: Vec<(Vec<Vec<u8>>, i32)> = whole
            .iter()
            .cloned()
            .zip(self.positions.iter().copied())
            .collect();
        if expanded.is_empty() {
            if whole.is_empty() {
                return Ok(Clause::MatchNoDocs(MatchNoDocsQuery::new()));
            }
            let phrase = MultiPhraseQuery::with_positions(self.field.clone(), arrays)
                .map(|p| p.with_slop(self.slop));
            return Ok(match phrase {
                Ok(p) => Clause::Boolean(Box::new(BooleanQuery::new().with_must([
                    Clause::MultiPhrase(p),
                    Clause::MatchNoDocs(MatchNoDocsQuery::new()),
                ]))),
                Err(_) => Clause::MatchNoDocs(MatchNoDocsQuery::new()),
            });
        }
        let last = self.positions.last().copied().unwrap_or(0);
        arrays.push((expanded, last));
        Ok(
            match MultiPhraseQuery::with_positions(self.field.clone(), arrays) {
                Ok(p) => Clause::MultiPhrase(p.with_slop(self.slop)),
                Err(_) => Clause::MatchNoDocs(MatchNoDocsQuery::new()),
            },
        )
    }
}

/// What expands a prefix: given the prefix and a sink for its terms, which
/// answers `true` once enough have been taken.
type PrefixExpander<'a> = dyn FnMut(&[u8], &mut dyn FnMut(&[u8]) -> bool) -> Result<()> + 'a;

/// A search over a BINARY doc-values field of the `Substring90` format
/// ([`lucene_codecs::substring`]) -- OpenSearch's `wildcard` field
/// queries: the field's trigram index narrows the blocks, the values settle
/// each document. On a segment where the field's doc values are plain
/// BINARY, every value is tested. Constant-scored.
#[derive(Debug, Clone)]
pub struct SubstringQuery {
    field: String,
    kind: SubstringKind,
    pattern: String,
    case_insensitive: bool,
    /// The `RegExp` syntax flags of a [`SubstringKind::Regexp`] query.
    regexp_flags: u32,
    matcher: Arc<lucene_codecs::substring::SubstringMatcher>,
    /// Asked for each block a scan decompresses; `None` asks nothing.
    reserve: Option<lucene_codecs::substring::Reserve>,
}

impl PartialEq for SubstringQuery {
    fn eq(&self, o: &Self) -> bool {
        self.field == o.field
            && self.kind == o.kind
            && self.pattern == o.pattern
            && self.case_insensitive == o.case_insensitive
            && self.regexp_flags == o.regexp_flags
    }
}

impl SubstringQuery {
    /// A query of `kind` for `pattern`; a malformed regexp is an error.
    pub fn new(
        field: impl Into<String>,
        kind: SubstringKind,
        pattern: impl Into<String>,
        case_insensitive: bool,
    ) -> Result<Self> {
        Self::with_regexp_flags(
            field,
            kind,
            pattern,
            case_insensitive,
            lucene_codecs::regexp::ALL,
        )
    }

    /// [`Self::new`] with the `RegExp` syntax flags a regexp query reads
    /// its pattern under; other kinds ignore them.
    pub fn with_regexp_flags(
        field: impl Into<String>,
        kind: SubstringKind,
        pattern: impl Into<String>,
        case_insensitive: bool,
        regexp_flags: u32,
    ) -> Result<Self> {
        use lucene_codecs::substring::SubstringMatcher;
        let pattern = pattern.into();
        let matcher = match kind {
            SubstringKind::Wildcard => SubstringMatcher::wildcard(&pattern, case_insensitive),
            SubstringKind::Contains => SubstringMatcher::contains(&pattern, case_insensitive),
            SubstringKind::Exact => SubstringMatcher::exact(&pattern, case_insensitive),
            SubstringKind::Regexp => {
                SubstringMatcher::regexp_with_flags(&pattern, case_insensitive, regexp_flags)
                    .map_err(|e| Error::InvalidQuery(format!("regexp [{pattern}]: {e}")))?
            }
        };
        Ok(SubstringQuery {
            field: field.into(),
            kind,
            pattern,
            case_insensitive,
            regexp_flags,
            matcher: Arc::new(matcher),
            reserve: None,
        })
    }

    /// This query reserving each decompressed block through `reserve`: a
    /// refusal fails the search, and the bytes return when the next block
    /// replaces the last or the scan ends.
    #[must_use]
    pub fn with_reserve(mut self, reserve: lucene_codecs::substring::Reserve) -> Self {
        self.reserve = Some(reserve);
        self
    }

    /// The reserve each decompressed block asks, if any.
    pub fn reserve(&self) -> Option<&lucene_codecs::substring::Reserve> {
        self.reserve.as_ref()
    }

    /// The field searched.
    pub fn field(&self) -> &str {
        &self.field
    }

    /// How the pattern is read.
    pub fn kind(&self) -> SubstringKind {
        self.kind
    }

    /// The pattern, as given.
    pub fn pattern(&self) -> &str {
        &self.pattern
    }

    /// The compiled pattern.
    pub fn matcher(&self) -> &Arc<lucene_codecs::substring::SubstringMatcher> {
        &self.matcher
    }
}

/// `IndexSortSortedNumericDocValuesRangeQuery`: a range over the field the
/// segment is sorted by, answered by two binary searches over the doc
/// values; any segment it cannot take runs `fallback`.
#[derive(Debug, Clone, PartialEq)]
pub struct IndexSortSortedNumericDocValuesRangeQuery {
    pub field: String,
    pub lower: i64,
    pub upper: i64,
    pub fallback: Box<Clause>,
}

impl IndexSortSortedNumericDocValuesRangeQuery {
    pub fn new(
        field: impl Into<String>,
        lower: i64,
        upper: i64,
        fallback: impl Into<Clause>,
    ) -> Self {
        Self {
            field: field.into(),
            lower,
            upper,
            fallback: Box::new(fallback.into()),
        }
    }
}

// ---------------------------------------------------------------------------
// Points
// ---------------------------------------------------------------------------

/// `PointRangeQuery` over any number of dimensions and any width: the
/// packed lower and upper corners, inclusive.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PointRangeQuery {
    pub field: String,
    pub num_dims: usize,
    pub bytes_per_dim: usize,
    pub lower: Vec<u8>,
    pub upper: Vec<u8>,
}

impl PointRangeQuery {
    /// `new PointRangeQuery(field, lowerPoint, upperPoint, numDims)`, with
    /// `PointRangeQuery.checkArgs`' checks and messages: the corners must be
    /// `num_dims * bytes_per_dim` bytes each.
    pub fn new(
        field: impl Into<String>,
        num_dims: usize,
        lower: Vec<u8>,
        upper: Vec<u8>,
    ) -> Result<Self> {
        if num_dims == 0 {
            return Err(Error::InvalidQuery(
                "numDims must be positive, got 0".into(),
            ));
        }
        if lower.is_empty() {
            return Err(Error::InvalidQuery("lowerPoint has length of zero".into()));
        }
        if !lower.len().is_multiple_of(num_dims) {
            return Err(Error::InvalidQuery(
                "lowerPoint is not a fixed multiple of numDims".into(),
            ));
        }
        if lower.len() != upper.len() {
            return Err(Error::InvalidQuery(format!(
                "lowerPoint has length={} but upperPoint has different length={}",
                lower.len(),
                upper.len()
            )));
        }
        Ok(Self {
            field: field.into(),
            num_dims,
            bytes_per_dim: lower.len() / num_dims,
            lower,
            upper,
        })
    }

    /// `IntPoint.newRangeQuery(field, int[], int[])`.
    pub fn int_range(field: impl Into<String>, lower: &[i32], upper: &[i32]) -> Result<Self> {
        let pack = |v: &[i32]| -> Vec<u8> { v.iter().flat_map(|&x| int_bytes(x)).collect() };
        Self::new(field, lower.len(), pack(lower), pack(upper))
    }

    /// `LongPoint.newRangeQuery(field, long[], long[])`.
    pub fn long_range(field: impl Into<String>, lower: &[i64], upper: &[i64]) -> Result<Self> {
        let pack = |v: &[i64]| -> Vec<u8> { v.iter().flat_map(|&x| long_bytes(x)).collect() };
        Self::new(field, lower.len(), pack(lower), pack(upper))
    }

    /// `InetAddressPoint.newRangeQuery`: IPv4 addresses as their IPv4-mapped
    /// IPv6 form, 16 bytes.
    pub fn inet_range(
        field: impl Into<String>,
        lower: std::net::IpAddr,
        upper: std::net::IpAddr,
    ) -> Result<Self> {
        Self::new(
            field,
            1,
            inet_bytes(lower).to_vec(),
            inet_bytes(upper).to_vec(),
        )
    }
}

/// `PointInSetQuery`: documents with a point equal to one of a set.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PointInSetQuery {
    pub field: String,
    pub num_dims: usize,
    pub bytes_per_dim: usize,
    /// Packed points, sorted and deduplicated (`PointInSetQuery`'s
    /// `PrefixCodedTerms` of the sorted set).
    pub points: Vec<Vec<u8>>,
}

impl PointInSetQuery {
    /// `new PointInSetQuery(field, numDims, bytesPerDim, packedPoints)`, with
    /// its checks and messages.
    pub fn new(
        field: impl Into<String>,
        num_dims: usize,
        bytes_per_dim: usize,
        points: impl IntoIterator<Item = Vec<u8>>,
    ) -> Result<Self> {
        if !(1..=16).contains(&bytes_per_dim) {
            return Err(Error::InvalidQuery(format!(
                "bytesPerDim must be > 0 and <= 16; got {bytes_per_dim}"
            )));
        }
        if !(1..=8).contains(&num_dims) {
            return Err(Error::InvalidQuery(format!(
                "numDims must be > 0 and <= 8; got {num_dims}"
            )));
        }
        let mut points: Vec<Vec<u8>> = points.into_iter().collect();
        let want = num_dims.saturating_mul(bytes_per_dim);
        if let Some(bad) = points.iter().find(|p| p.len() != want) {
            return Err(Error::InvalidQuery(format!(
                "packed point length should be {want} but got {}",
                bad.len()
            )));
        }
        points.sort();
        points.dedup();
        Ok(Self {
            field: field.into(),
            num_dims,
            bytes_per_dim,
            points,
        })
    }

    /// `IntPoint.newSetQuery`.
    pub fn int_set(field: impl Into<String>, values: &[i32]) -> Result<Self> {
        Self::new(field, 1, 4, values.iter().map(|&v| int_bytes(v).to_vec()))
    }

    /// `LongPoint.newSetQuery`.
    pub fn long_set(field: impl Into<String>, values: &[i64]) -> Result<Self> {
        Self::new(field, 1, 8, values.iter().map(|&v| long_bytes(v).to_vec()))
    }

    /// `InetAddressPoint.newSetQuery`.
    pub fn inet_set(field: impl Into<String>, values: &[std::net::IpAddr]) -> Result<Self> {
        Self::new(field, 1, 16, values.iter().map(|&v| inet_bytes(v).to_vec()))
    }
}

/// `IndexOrDocValuesQuery`: one set of matches two ways -- `index_query`
/// (points or terms: costly to set up, a good lead iterator) and `dv_query`
/// (doc values: cheap to start, good at verifying documents another clause
/// leads). Both must match the same documents with the same constant score.
///
/// Per segment, as `IndexOrDocValuesQuery.createWeight`'s `ScorerSupplier`
/// decides: nothing when either side has no scorer supplier (the segment lacks
/// the points or the doc values); run alone (`bulkScorer`) the index side;
/// inside a boolean, [`crate::doc_value_query::plan_index_or_doc_values`] over
/// the index side's `cost()` and the boolean's lead cost
/// (`ScorerSupplier.get(leadCost)`).
#[derive(Debug, Clone, PartialEq)]
pub struct IndexOrDocValuesQuery {
    pub index_query: Box<Clause>,
    pub dv_query: Box<Clause>,
}

impl IndexOrDocValuesQuery {
    /// `new IndexOrDocValuesQuery(indexQuery, dvQuery)`.
    pub fn new(index_query: impl Into<Clause>, dv_query: impl Into<Clause>) -> Self {
        Self {
            index_query: Box::new(index_query.into()),
            dv_query: Box::new(dv_query.into()),
        }
    }
}

/// `NumericUtils.intToSortableBytes`.
pub fn int_bytes(v: i32) -> [u8; 4] {
    ((v as u32) ^ 0x8000_0000).to_be_bytes()
}

/// `NumericUtils.longToSortableBytes`.
pub fn long_bytes(v: i64) -> [u8; 8] {
    ((v as u64) ^ 0x8000_0000_0000_0000).to_be_bytes()
}

/// `InetAddressPoint.encode`: IPv4 as IPv4-mapped IPv6.
pub fn inet_bytes(v: std::net::IpAddr) -> [u8; 16] {
    match v {
        std::net::IpAddr::V4(a) => a.to_ipv6_mapped().octets(),
        std::net::IpAddr::V6(a) => a.octets(),
    }
}

// ---------------------------------------------------------------------------
// The document package's queries
// ---------------------------------------------------------------------------

/// A [`crate::document::DocumentQuery`] -- `LatLonPointDistanceQuery`,
/// `LatLonPointQuery`, `LatLonShapeQuery` and the rest of the geo package,
/// each a `ConstantScoreWeight` -- as a leaf of the scorer tree: per segment
/// its matches before deletions (the tree applies them, as Lucene's bulk
/// scorer does), every one scored the boost.
///
/// `key` is the query's identity, which Java's `Query.equals` is: two
/// clauses are equal exactly when their keys, filters and fallbacks are (and
/// what [`crate::document::DocumentQuery::identity`] adds), which is how the
/// query cache tells two geo queries apart. The caller builds it from
/// everything the query depends on -- the FFI decoder uses the query's own
/// wire bytes.
#[derive(Clone)]
pub struct DocumentClause {
    pub key: String,
    pub query: Arc<dyn crate::document::DocumentQuery>,
    /// Documents the query is restricted to, as a KNN query's filter is: each
    /// segment's live matches reach [`crate::document::DocumentQuery::score_leaf_filtered`].
    pub filter: Option<Box<Clause>>,
    /// What runs on a segment the query does not score itself
    /// ([`crate::document::DocumentQuery::scores_leaf`]).
    pub fallback: Option<Box<Clause>>,
}

impl DocumentClause {
    /// `query`, identified by `key`.
    pub fn new(key: impl Into<String>, query: Arc<dyn crate::document::DocumentQuery>) -> Self {
        Self {
            key: key.into(),
            query,
            filter: None,
            fallback: None,
        }
    }

    /// What the query adds to the key.
    pub(crate) fn identity(&self) -> crate::identity::Identity {
        let mut id = crate::identity::Identity::default();
        self.query.identity(&mut id);
        id
    }

    /// This clause restricted to `filter`'s documents.
    #[must_use]
    pub fn with_filter(mut self, filter: Clause) -> Self {
        self.filter = Some(Box::new(filter));
        self
    }

    /// This clause running `fallback` on the segments its query does not score.
    #[must_use]
    pub fn with_fallback(mut self, fallback: Clause) -> Self {
        self.fallback = Some(Box::new(fallback));
        self
    }
}

impl std::fmt::Debug for DocumentClause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DocumentClause({}", self.key)?;
        if let Some(filter) = &self.filter {
            write!(f, ", filter {filter:?}")?;
        }
        if let Some(fallback) = &self.fallback {
            write!(f, ", fallback {fallback:?}")?;
        }
        f.write_str(")")
    }
}

impl PartialEq for DocumentClause {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
            && self.filter == other.filter
            && self.fallback == other.fallback
            && self.identity() == other.identity()
    }
}

#[cfg(test)]
mod tests;

/// One field's terms of a [`MoreLikeThisHighlight`]: `XMoreLikeThis.createQueue`'s
/// candidates, in the order Java's `HashMap` iterates them.
#[derive(Debug, Clone)]
pub struct MoreLikeThisGroup {
    /// The field the terms are of (`topField`).
    pub field: String,
    /// `min(maxQueryTerms, words.size())`: the queue's size.
    pub limit: usize,
    /// Each word that passed the filters that need no index, with its
    /// `tf * idf`; the document frequency of a word in the one-document index
    /// the plain highlighter rewrites over is 1 when the text holds it.
    pub candidates: Vec<(Vec<u8>, f32)>,
}

/// The scores by `floatToIntBits`, as a query's `equals` compares them.
impl PartialEq for MoreLikeThisGroup {
    fn eq(&self, o: &Self) -> bool {
        let Self {
            field,
            limit,
            candidates,
        } = self;
        *field == o.field
            && *limit == o.limit
            && candidates.len() == o.candidates.len()
            && candidates
                .iter()
                .zip(&o.candidates)
                .all(|((a, x), (b, y))| a == b && crate::identity::same_f32(*x, *y))
    }
}

/// OpenSearch's `MoreLikeThisQuery` rewritten (`XMoreLikeThis`) over the
/// one-document index of the text the plain highlighter highlights, in which
/// every term the text holds has document frequency 1 in every field and the
/// index has 1 document: the candidates the Java side collected, narrowed to
/// the text's terms, then Lucene's bounded priority queue.
#[derive(Debug, Clone)]
pub struct MoreLikeThisHighlight {
    /// The boolean queries the `like` fields and the `like` texts make, each
    /// the groups whose terms it holds.
    pub parts: Vec<Vec<MoreLikeThisGroup>>,
    /// `boost`, and `boostFactor`.
    pub boost: bool,
    pub boost_factor: f32,
}

/// The boost factor by `floatToIntBits`, as a query's `equals` compares it.
impl PartialEq for MoreLikeThisHighlight {
    fn eq(&self, o: &Self) -> bool {
        let Self {
            parts,
            boost,
            boost_factor,
        } = self;
        *parts == o.parts
            && *boost == o.boost
            && crate::identity::same_f32(*boost_factor, o.boost_factor)
    }
}

/// An entry of a [`Heap`]: what is ranked, and its score.
pub(crate) struct ScoreTerm<T> {
    pub(crate) word: T,
    pub(crate) score: f32,
}

/// `org.apache.lucene.util.PriorityQueue` over scores, least on top: the
/// `FreqQ` of `XMoreLikeThis`.
pub(crate) struct Heap<T> {
    heap: Vec<Option<ScoreTerm<T>>>,
    pub(crate) size: usize,
}

impl<T> Heap<T> {
    pub(crate) fn new(max: usize) -> Self {
        let mut heap = Vec::new();
        heap.resize_with(max.max(1) + 1, || None);
        Heap { heap, size: 0 }
    }

    fn less(&self, a: usize, b: usize) -> bool {
        match (&self.heap[a], &self.heap[b]) {
            (Some(x), Some(y)) => x.score < y.score,
            _ => false,
        }
    }

    pub(crate) fn add(&mut self, e: ScoreTerm<T>) {
        self.size += 1;
        self.heap[self.size] = Some(e);
        self.up_heap(self.size);
    }

    fn up_heap(&mut self, orig: usize) {
        let mut i = orig;
        let node = self.heap[i].take();
        let mut j = i >> 1;
        while j > 0 {
            let lt = match (&node, &self.heap[j]) {
                (Some(n), Some(h)) => n.score < h.score,
                _ => false,
            };
            if !lt {
                break;
            }
            self.heap[i] = self.heap[j].take();
            i = j;
            j >>= 1;
        }
        self.heap[i] = node;
    }

    fn down_heap(&mut self, mut i: usize) {
        let node = self.heap[i].take();
        let mut j = i << 1;
        let k = j + 1;
        if k <= self.size && self.less(k, j) {
            j = k;
        }
        loop {
            if j > self.size {
                break;
            }
            let lt = match (&self.heap[j], &node) {
                (Some(h), Some(n)) => h.score < n.score,
                _ => false,
            };
            if !lt {
                break;
            }
            self.heap[i] = self.heap[j].take();
            i = j;
            j = i << 1;
            let k = j + 1;
            if k <= self.size && self.less(k, j) {
                j = k;
            }
        }
        self.heap[i] = node;
    }

    /// `top()` and `updateTop()` with the replacement: the least term is
    /// overwritten by `e` when it scores less.
    pub(crate) fn replace_top_if_less(&mut self, e: ScoreTerm<T>) {
        let replace = matches!(&self.heap[1], Some(t) if t.score < e.score);
        if replace {
            self.heap[1] = Some(e);
            self.down_heap(1);
        }
    }

    pub(crate) fn pop(&mut self) -> Option<ScoreTerm<T>> {
        if self.size == 0 {
            return None;
        }
        let result = self.heap[1].take();
        self.heap[1] = self.heap[self.size].take();
        self.size -= 1;
        if self.size > 0 {
            self.down_heap(1);
        }
        result
    }
}

impl MoreLikeThisHighlight {
    /// `rewrite(searcher)` over a one-leaf reader whose terms are `terms`
    /// (sorted, each once).
    pub fn rewrite_over(&self, terms: &[Vec<u8>]) -> Clause {
        use crate::query::{BooleanQuery, BoostQuery, TermQuery};
        let present = |w: &[u8]| terms.binary_search_by(|t| t.as_slice().cmp(w)).is_ok();
        let mut outer = BooleanQuery::new();
        let mut shoulds = Vec::new();
        for part in &self.parts {
            let mut inner = Vec::new();
            'groups: for group in part {
                let mut queue = Heap::new(group.limit);
                for (word, score) in &group.candidates {
                    if !present(word) {
                        continue;
                    }
                    let e = ScoreTerm {
                        word,
                        score: *score,
                    };
                    if queue.size < group.limit {
                        queue.add(e);
                    } else {
                        queue.replace_top_if_less(e);
                    }
                }
                let mut best = -1.0f32;
                while let Some(t) = queue.pop() {
                    let tq: Clause =
                        Clause::Term(TermQuery::new(group.field.clone(), t.word.to_vec()));
                    let tq = if self.boost {
                        if best == -1.0 {
                            best = t.score;
                        }
                        BoostQuery::new(tq, self.boost_factor * t.score / best).into()
                    } else {
                        tq
                    };
                    if inner.len() >= MAX_CLAUSE_COUNT {
                        // `TooManyClauses` ends this group's terms
                        continue 'groups;
                    }
                    inner.push(tq);
                }
            }
            shoulds.push(Clause::Boolean(Box::new(
                BooleanQuery::new().with_should(inner),
            )));
        }
        outer = outer.with_should(shoulds);
        Clause::Boolean(Box::new(outer))
    }
}

#[cfg(test)]
mod more_like_this_tests {
    use super::*;
    use crate::query::{BoostQuery, TermQuery};

    fn group(limit: usize, words: &[(&str, f32)]) -> MoreLikeThisGroup {
        MoreLikeThisGroup {
            field: "body".into(),
            limit,
            candidates: words
                .iter()
                .map(|(w, s)| (w.as_bytes().to_vec(), *s))
                .collect(),
        }
    }

    fn terms(words: &[&str]) -> Vec<Vec<u8>> {
        words.iter().map(|w| w.as_bytes().to_vec()).collect()
    }

    /// The clauses of the one inner boolean of the one part.
    fn inner(c: Clause) -> Vec<Clause> {
        let Clause::Boolean(outer) = c else {
            panic!("outer")
        };
        let Clause::Boolean(inner) = outer.should.into_iter().next().unwrap() else {
            panic!("inner")
        };
        inner.should
    }

    fn term(w: &str) -> Clause {
        Clause::Term(TermQuery::new("body", w.as_bytes().to_vec()))
    }

    #[test]
    fn the_queue_keeps_the_best_and_pops_the_least_first() {
        let q = MoreLikeThisHighlight {
            parts: vec![vec![group(
                2,
                &[("a", 1.0), ("b", 3.0), ("c", 2.0), ("d", 0.5), ("e", 3.0)],
            )]],
            boost: false,
            boost_factor: 1.0,
        };
        // a and b fill it; c replaces a, d scores less than the top, e replaces
        // c; the least pops first, and a tie with the top never replaces
        let kept = inner(q.rewrite_over(&terms(&["a", "b", "c", "d", "e"])));
        assert_eq!(kept, [term("e"), term("b")]);
    }

    #[test]
    fn a_word_the_text_lacks_is_not_a_candidate() {
        let q = MoreLikeThisHighlight {
            parts: vec![vec![group(5, &[("a", 1.0), ("zz", 9.0), ("b", 2.0)])]],
            boost: false,
            boost_factor: 1.0,
        };
        assert_eq!(
            inner(q.rewrite_over(&terms(&["a", "b"]))),
            [term("a"), term("b")]
        );
    }

    #[test]
    fn boosts_are_relative_to_the_first_popped() {
        let q = MoreLikeThisHighlight {
            parts: vec![vec![group(3, &[("a", 2.0), ("b", 4.0), ("c", 8.0)])]],
            boost: true,
            boost_factor: 2.0,
        };
        let got = inner(q.rewrite_over(&terms(&["a", "b", "c"])));
        let boosted = |w: &str, b: f32| -> Clause { BoostQuery::new(term(w), b).into() };
        assert_eq!(
            got,
            [boosted("a", 2.0), boosted("b", 4.0), boosted("c", 8.0)]
        );
    }

    #[test]
    fn too_many_clauses_end_the_group() {
        let words: Vec<String> = (0..1100).map(|i| format!("w{i:04}")).collect();
        let cands: Vec<(&str, f32)> = words.iter().map(|w| (w.as_str(), 1.0)).collect();
        let refs: Vec<&str> = words.iter().map(String::as_str).collect();
        let q = MoreLikeThisHighlight {
            parts: vec![vec![group(1100, &cands)]],
            boost: false,
            boost_factor: 1.0,
        };
        assert_eq!(inner(q.rewrite_over(&terms(&refs))).len(), MAX_CLAUSE_COUNT);
    }
}
