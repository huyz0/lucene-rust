//! Ranking by a similarity the caller chooses, and what BM25 counts.

use lucene_search::index_searcher::StatisticsSource;
use lucene_search::query::{BooleanQuery, Clause, TermQuery};
use lucene_search::similarities::Similarity;

use super::{Hit, Snapshot};
use crate::versions::Totals;
use crate::Result;

/// What BM25 knows of a field: see [`Snapshot::counts`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    /// The documents with the field.
    pub docs: i64,
    /// The tokens of all of them.
    pub tokens: i64,
    /// For each term asked for, the documents that have it.
    pub with_term: Vec<i64>,
}

impl Snapshot {
    /// As [`Self::search`], but scored by `similarity`. One other than the
    /// default BM25 looks at every match, where that skips what cannot be
    /// among the best.
    ///
    /// # Errors
    /// As [`Self::search`].
    pub fn search_with(
        &self,
        query: &BooleanQuery,
        k: usize,
        similarity: &dyn Similarity,
    ) -> Result<Vec<Hit>> {
        if similarity.is_default_bm25() {
            return self.search(query, k);
        }
        let best = self.searching(query, Some(similarity), |searcher, _| {
            Ok(searcher.search(query, k)?)
        })?;
        best.score_docs
            .iter()
            .map(|h| self.hit(h.doc, h.score))
            .collect()
    }

    /// The counts that [`Self::search`] scores `terms` of `field` by, so that
    /// a caller can score a document it has at hand as a search does. They
    /// are exact but for the documents of sealed segments that this snapshot
    /// does not see: those count until a merge drops them.
    ///
    /// # Errors
    /// Whatever reading the index reports.
    pub fn counts(&self, field: &str, terms: &[&[u8]]) -> Result<Counts> {
        let term = |t: &&[u8]| Clause::Term(TermQuery::new(field, *t));
        let query = BooleanQuery {
            should: terms.iter().map(term).collect(),
            ..BooleanQuery::default()
        };
        let with_term = match terms {
            [] => Vec::new(),
            _ => self.searching(&query, None, |searcher, exact| {
                let count = |term: &&[u8]| {
                    let Some(all) = searcher.term_statistics(field, term)? else {
                        return Ok(0);
                    };
                    let seen = match exact {
                        Some(exact) => exact.term_statistics(field, term, all)?,
                        None => all,
                    };
                    Ok(seen.doc_freq)
                };
                terms.iter().map(count).collect()
            })?,
        };
        let of_field = self.statistics(&[field.to_string()])?;
        let Totals {
            doc_count,
            sum_total_term_freq,
            ..
        } = of_field.get(field).copied().unwrap_or_default();
        Ok(Counts {
            docs: doc_count,
            tokens: sum_total_term_freq,
            with_term,
        })
    }
}
