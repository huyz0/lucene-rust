//! Whether a lone term set's exact total is counted in the ranking pass.

use super::OpenSegment;
use crate::query::{BooleanQuery, Clause};

/// [`sparse_lone_term_set`]: a lone term set matching fewer than
/// `maxDoc >> TERM_SET_ONE_PASS_SHIFT` documents runs as one pass.
const TERM_SET_ONE_PASS_SHIFT: u32 = 3;

/// [`sparse_lone_term_set`]: without deletions the split's count is the
/// summed `docFreq`, so its second pass costs only the seeks; one pass wins
/// only while collecting its matches costs less, under this many expected
/// documents per term (a seek costs about as much as collecting 40-60).
const TERM_SET_ONE_PASS_DOCS_PER_TERM: u64 = 128;

/// `query` is one term set, required or filtering (under any boost or
/// constant score), expected to match under an eighth of the documents (its
/// terms times the field's mean postings per term, `sumDocFreq / size`) and,
/// without deletions, few documents per term.
/// Both passes of a split seek every term and read every posting (a constant
/// score leaves the ranking no bound to skip by within a segment), so one
/// pass, Lucene's, does that once. Over a dense set, collecting one document
/// at a time costs more than the second pass.
pub(super) fn sparse_lone_term_set(segments: &[OpenSegment<'_>], query: &BooleanQuery) -> bool {
    let mut lone = match (query.must.as_slice(), query.filter.as_slice()) {
        ([c], []) | ([], [c]) => c,
        _ => return false,
    };
    loop {
        lone = match lone {
            Clause::Boost(b) => &b.inner,
            Clause::ConstantScore(c) => &c.inner,
            _ => break,
        };
    }
    let Clause::TermInSet(set) = lone else {
        return false;
    };
    if !query.should.is_empty() || !query.must_not.is_empty() {
        return false;
    }
    let terms = set.terms.len() as u64;
    let (mut expected, mut docs) = (0u64, 0u64);
    for seg in segments {
        let Some(field) = seg.fields.field(&set.field) else {
            continue;
        };
        let per_term = u64::try_from(field.sum_doc_freq).unwrap_or(0)
            / u64::try_from(field.num_terms).unwrap_or(1).max(1);
        expected = expected.saturating_add(terms.saturating_mul(per_term.max(1)));
        docs =
            docs.saturating_add(u64::try_from(seg.max_doc.unwrap_or(field.doc_count)).unwrap_or(0));
    }
    let deletions = segments.iter().any(|s| s.live_docs.is_some());
    expected < docs >> TERM_SET_ONE_PASS_SHIFT
        && (deletions || expected < terms.saturating_mul(TERM_SET_ONE_PASS_DOCS_PER_TERM))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::TermInSetQuery;
    use lucene_index::document::{Document, Store, StringField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;

    #[test]
    fn a_sparse_term_set_counts_in_its_one_pass_and_a_dense_one_splits() {
        let dir = lucene_store::ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for i in 0..8192 {
                let mut doc = Document::new();
                doc.add(StringField::new("id", format!("id{i}"), Store::No));
                doc.add(StringField::new("kind", format!("k{}", i % 4), Store::No));
                writer.add_fields_document(&doc).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = crate::directory_reader::DirectoryReader::open(&dir).unwrap();
        reader.disable_query_caching();
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let filter = |set: TermInSetQuery| BooleanQuery {
            filter: vec![Clause::TermInSet(set)],
            ..Default::default()
        };
        // 20 ids: one document per term.
        let sparse = filter(TermInSetQuery::new("id", (0..20).map(|i| format!("id{i}"))));
        assert!(sparse_lone_term_set(&segments, &sparse));
        // Two kinds: half the documents.
        let dense = filter(TermInSetQuery::new("kind", ["k0", "k1"]));
        assert!(!sparse_lone_term_set(&segments, &dense));
        // Anything beside the set keeps the planner's other rules.
        let mut mixed = sparse.clone();
        mixed.must_not = vec![Clause::Term(crate::query::TermQuery::new("kind", "k0"))];
        assert!(!sparse_lone_term_set(&segments, &mixed));
        // Under a boost or constant score it is still the lone set.
        let wrapped = BooleanQuery {
            must: vec![Clause::ConstantScore(Box::new(
                crate::query::ConstantScoreQuery {
                    inner: Box::new(sparse.filter[0].clone()),
                    score: 1.0,
                },
            ))],
            ..Default::default()
        };
        assert!(sparse_lone_term_set(&segments, &wrapped));
    }
}
