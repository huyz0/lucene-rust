//! Search predicates for IndexWriter.deleteDocuments(Query...).
//! Score the actual segment at packet application time, including newly
//! flushed private segments that were never visible to a directory reader.

use crate::collector::{ScoreMode, ScoringCollector};
use crate::directory_reader::SegmentReader;
use crate::document::DocumentQuery;
use crate::multi_segment::OpenSegment;
use crate::query::BooleanQuery;
use lucene_index::buffered_updates::{DeleteQuery, SegmentPredicate};
use lucene_index::index_writer::Error;

fn predicate(
    matches: impl Fn(&OpenSegment<'_>) -> crate::Result<Vec<i32>> + Send + Sync + 'static,
) -> DeleteQuery {
    // `applyQueryDeletes` searches the segment's one pooled reader for
    // every query of the packet: the first predicate opens it, the rest of
    // the apply reuse it.
    DeleteQuery::Search(SegmentPredicate::with_scratch(move |dir, sci, scratch| {
        scratch.with(
            || {
                #[cfg(test)]
                tests::OPENS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                SegmentReader::open_one(dir, sci).map_err(|e| Error::DeleteQuery(e.to_string()))
            },
            |reader: &SegmentReader| {
                reader
                    .with_open_segment(0, &matches)
                    .map_err(|e| Error::DeleteQuery(e.to_string()))
            },
        )
    }))
}

/// Buffer a boolean query, including phrase, wildcard and point clauses.
pub fn boolean(query: BooleanQuery) -> DeleteQuery {
    predicate(move |leaf| {
        let rewrite =
            crate::multi_segment::rewrite_points_ranges(&query, std::slice::from_ref(leaf));
        let query = rewrite.as_ref().unwrap_or(&query);
        let clause = crate::segment_match::lone_clause(query);
        let ctx = crate::segment_match::plain_context(leaf);
        let mut docs = Vec::new();
        match crate::segment_match::segment_matches(
            &ctx,
            query,
            &clause,
            leaf.live_docs,
            &mut docs,
        )? {
            None => Ok(Vec::new()),
            Some(Some(_)) => Ok(docs),
            Some(None) => Ok((0..leaf.max_doc.unwrap_or_default())
                .filter(|&d| leaf.live_docs.is_none_or(|bits| bits.get(d as usize)))
                .collect()),
        }
    })
}

/// Buffer a document query such as a numeric or sorted-set doc-values range.
pub fn document(query: impl DocumentQuery + 'static) -> DeleteQuery {
    struct Docs(Vec<i32>);
    impl ScoringCollector for Docs {
        fn collect(&mut self, doc: i32, _: f32) {
            self.0.push(doc);
        }
        fn score_mode(&self) -> ScoreMode {
            ScoreMode::CompleteNoScores
        }
    }

    predicate(move |leaf| {
        let mut docs = Docs(Vec::new());
        let rewritten = crate::document::rewrite(&query, std::slice::from_ref(leaf))?;
        rewritten
            .as_deref()
            .unwrap_or(&query)
            .score_leaf(leaf, 1.0, &mut docs)?;
        Ok(docs.0)
    })
}

#[cfg(test)]
mod tests;
