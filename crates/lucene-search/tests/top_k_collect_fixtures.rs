//! Compare every page, score bit and total-hit relation to GenTopKCollect.
#![allow(clippy::arithmetic_side_effects)]

use lucene_search::collector::{ScoringCollector, TopDocsCollector, TotalHitsRelation};
use std::fmt::Write;

#[test]
fn pages_match_lucene_at_queue_and_total_hits_boundaries() {
    let mut rows = include_str!("../../../fixtures/data/top_k_collect/pages.txt").lines();
    for n in [9, 10, 11, 999, 1000, 1001, 16384] {
        for k in [1, 10, 100] {
            for shape in 0..4 {
                for threshold in [0, 1000, i32::MAX as u64] {
                    let mut after = None;
                    for page in 0..3 {
                        let mut c = TopDocsCollector::with_total_hits_threshold(k, threshold);
                        if let Some(cursor) = after {
                            c = c.with_after(cursor);
                        }
                        for doc in 0..n {
                            let score = match shape {
                                0 => 1,
                                1 => doc + 1,
                                2 => n - doc,
                                _ => 1 + doc * 13 % 17,
                            };
                            c.collect(doc, score as f32);
                        }
                        let total = c.total_hits();
                        let relation = match total.relation {
                            TotalHitsRelation::EqualTo => "eq",
                            TotalHitsRelation::GreaterThanOrEqualTo => "gte",
                        };
                        let mut row = format!(
                            "{n}/{k}/{shape}/{threshold}/{page} {} {relation}",
                            total.value
                        );
                        for h in c.top_docs() {
                            write!(&mut row, " {}:{}", h.doc_id, h.score.to_bits()).unwrap();
                        }
                        assert_eq!(rows.next(), Some(row.as_str()));
                        after = c.top_docs().last().copied();
                        if after.is_none() {
                            break;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(rows.next(), None);
}
