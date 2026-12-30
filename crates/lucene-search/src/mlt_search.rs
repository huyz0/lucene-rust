//! OpenSearch's `MoreLikeThisQuery` (`org.opensearch.common.lucene.search`,
//! OpenSearch 3.10.0) as a search runs it: when the searcher rewrites it,
//! `XMoreLikeThis.createQueue` picks each group's most interesting words --
//! term frequency in the source times `ClassicSimilarity`'s `idf` over the
//! reader's live documents, the document frequency the highest of the
//! group's fields -- and `addToQuery` makes their disjunction; each part's
//! disjunction then takes its `minimum_should_match`.
//!
//! The caller analyses the source (the `like` texts, the liked documents'
//! fields) and hands each group its words with their frequencies, in the
//! order Java's `HashMap` iterates them ([`crate::mlt::java_hash_order`]):
//! the bounded queue keeps the first of equal scores, so that order decides
//! which of several equally interesting words is kept.

use crate::extended_query::{Heap, ScoreTerm, MAX_CLAUSE_COUNT};
use crate::index_searcher::IndexSearcher;
use crate::mlt::TermStatsReader;
use crate::query::{BooleanQuery, BoostQuery, Clause, TermQuery};
use crate::similarities::ClassicSimilarity;
use crate::{Error, Result};

/// One `createQueue` call: the words of a source and the fields their
/// document frequency is read from.
#[derive(Debug, Clone, PartialEq)]
pub struct MoreLikeThisWords {
    /// `fieldNames`: the first is a word's field unless another holds it in
    /// more documents.
    pub fields: Vec<String>,
    /// Each word and its frequency in the source, in the order Java's
    /// `HashMap` iterates them.
    pub words: Vec<(String, i32)>,
}

/// One boolean of `MoreLikeThisQuery.createQuery`: the `like` documents'
/// fields (a group a field) or the `like` texts (one group).
#[derive(Debug, Clone, PartialEq)]
pub struct MoreLikeThisPart {
    /// Its groups, their terms appended to one disjunction.
    pub groups: Vec<MoreLikeThisWords>,
    /// `Queries.applyMinimumShouldMatch`: the minimum for a disjunction of
    /// `n` clauses is entry `n`; past the end, or `0`, there is none. The
    /// caller gives an entry for every count the part can reach.
    pub minimum_should_match: Vec<i32>,
}

/// OpenSearch's `MoreLikeThisQuery`, rewritten against the searcher.
#[derive(Debug, Clone)]
pub struct MoreLikeThisSearch {
    /// The disjunctions, each a `SHOULD` clause of the query.
    pub parts: Vec<MoreLikeThisPart>,
    /// `minTermFreq`: a word less frequent in the source is dropped (when
    /// above 0).
    pub min_term_freq: i32,
    /// `minDocFreq`: a word in fewer documents is dropped (when above 0).
    pub min_doc_freq: i32,
    /// `maxDocFreq`: a word in more documents is dropped.
    pub max_doc_freq: i32,
    /// `maxQueryTerms`: the most words a group keeps.
    pub max_query_terms: usize,
    /// `boost`: each term boosted by its score over the score of the first
    /// popped (the group's lowest kept), times `boost_factor`.
    pub boost: bool,
    /// `boostFactor`.
    pub boost_factor: f32,
}

/// `MoreLikeThisQuery.equals`'s fields, the boost factor by `floatToIntBits`.
impl PartialEq for MoreLikeThisSearch {
    fn eq(&self, o: &Self) -> bool {
        let Self {
            parts,
            min_term_freq,
            min_doc_freq,
            max_doc_freq,
            max_query_terms,
            boost,
            boost_factor,
        } = self;
        *parts == o.parts
            && *min_term_freq == o.min_term_freq
            && *min_doc_freq == o.min_doc_freq
            && *max_doc_freq == o.max_doc_freq
            && *max_query_terms == o.max_query_terms
            && *boost == o.boost
            && crate::identity::same_f32(*boost_factor, o.boost_factor)
    }
}

impl MoreLikeThisSearch {
    /// `rewrite(searcher)`: each part's groups' interesting words over the
    /// searcher's reader.
    ///
    /// # Errors
    /// What reading the term dictionaries reports.
    pub fn rewrite(&self, searcher: &IndexSearcher<'_, '_>) -> Result<Clause> {
        let num_docs = live_docs(searcher);
        // ALLOC: one clause a part.
        let mut parts = Vec::with_capacity(self.parts.len());
        for part in &self.parts {
            // ALLOC: at most MAX_CLAUSE_COUNT clauses.
            let mut clauses = Vec::new();
            for group in &part.groups {
                self.add_group(searcher, num_docs, group, &mut clauses)?;
            }
            let msm = part
                .minimum_should_match
                .get(clauses.len())
                .copied()
                .unwrap_or(0);
            let mut bq = BooleanQuery::new().with_should(clauses);
            if msm > 0 {
                bq.minimum_should_match = usize::try_from(msm).unwrap_or(0);
            }
            parts.push(Clause::Boolean(Box::new(bq)));
        }
        Ok(Clause::Boolean(Box::new(
            BooleanQuery::new().with_should(parts),
        )))
    }

    /// `createQueue(words, fieldNames)` then `addToQuery(queue, query)`.
    fn add_group(
        &self,
        stats: &dyn TermStatsReader,
        num_docs: i64,
        group: &MoreLikeThisWords,
        clauses: &mut Vec<Clause>,
    ) -> Result<()> {
        let Some(first) = group.fields.first() else {
            return Err(Error::IllegalArgument(
                "more like this needs a field".into(),
            ));
        };
        let limit = self.max_query_terms.min(group.words.len());
        let mut queue: Heap<(&str, &str)> = Heap::new(limit);
        for (word, tf) in &group.words {
            if self.min_term_freq > 0 && *tf < self.min_term_freq {
                continue;
            }
            let mut top = first.as_str();
            let mut doc_freq = 0i64;
            for field in &group.fields {
                let freq = stats.doc_freq(field, word.as_bytes())?;
                if freq > doc_freq {
                    top = field;
                    doc_freq = freq;
                }
            }
            if self.min_doc_freq > 0 && doc_freq < i64::from(self.min_doc_freq) {
                continue;
            }
            if doc_freq > i64::from(self.max_doc_freq) || doc_freq == 0 {
                continue;
            }
            // `tf * idf`, a Java int times a float.
            let score = *tf as f32 * ClassicSimilarity::idf(doc_freq, num_docs);
            let e = ScoreTerm {
                word: (top, word.as_str()),
                score,
            };
            if queue.size < limit {
                queue.add(e);
            } else {
                queue.replace_top_if_less(e);
            }
        }
        let mut best = -1.0f32;
        while let Some(t) = queue.pop() {
            let (field, word) = t.word;
            let mut tq = Clause::Term(TermQuery::new(field.to_owned(), word.as_bytes().to_vec()));
            if self.boost {
                if best == -1.0 {
                    best = t.score;
                }
                tq = BoostQuery::new(tq, self.boost_factor * t.score / best).into();
            }
            // `IndexSearcher.TooManyClauses` ends the group's terms.
            if clauses.len() >= MAX_CLAUSE_COUNT {
                break;
            }
            clauses.push(tq);
        }
        Ok(())
    }
}

/// `IndexReader.numDocs()`: the live documents of every segment.
fn live_docs(searcher: &IndexSearcher<'_, '_>) -> i64 {
    searcher
        .segments()
        .iter()
        .map(|s| match s.live_docs {
            Some(live) => i64::try_from(live.cardinality()).unwrap_or(i64::MAX),
            None => i64::from(s.max_doc.unwrap_or(0)),
        })
        .fold(0i64, i64::saturating_add)
}

impl std::fmt::Display for MoreLikeThisSearch {
    /// `toString(field)`: `like:` and the like texts, which the caller
    /// analysed; the words of every part stand in for them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "like:[")?;
        let words = self
            .parts
            .iter()
            .flat_map(|p| p.groups.iter())
            .flat_map(|g| g.words.iter().map(|(w, _)| w.as_str()));
        for (i, w) in words.enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            f.write_str(w)?;
        }
        f.write_str("]")
    }
}

impl From<MoreLikeThisSearch> for Clause {
    fn from(q: MoreLikeThisSearch) -> Self {
        Clause::Extended(Box::new(
            crate::extended_query::ExtendedQuery::MoreLikeThisSearch(q),
        ))
    }
}

#[cfg(test)]
#[path = "mlt_search_tests.rs"]
mod tests;
