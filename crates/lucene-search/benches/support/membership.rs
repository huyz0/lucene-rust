//! Eager postings reference for the streaming Boolean query benchmarks.
use lucene_codecs::postings::PostingsFlags;
use lucene_search::multi_segment::OpenSegment;
use lucene_util::fixed_bit_set::FixedBitSet;

pub fn docs(seg: &OpenSegment<'_>, term: &str) -> FixedBitSet {
    let postings = seg
        .fields
        .field("body")
        .unwrap()
        .postings_with_flags(term.as_bytes(), seg.doc_in, PostingsFlags::DocsOnly)
        .unwrap();
    // GenCorpus uses 200,000 base-36 terms. t10000 (36^4) is a miss.
    assert_eq!(postings.is_some(), term != "t10000", "body:{term}");
    let mut result = FixedBitSet::new(seg.max_doc.unwrap() as usize);
    if let Some(postings) = postings {
        for doc in postings.docs {
            result.set(doc as usize);
        }
    }
    result
}
