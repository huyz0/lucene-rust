//! Boundary and error handling of `FreeTextSuggester` that the
//! Java-fixture differential tests do not reach.

use std::sync::Arc;

use lucene_analysis::Analyzer;
use lucene_store::{SliceInput, VecDataOutput};
use lucene_suggest::free_text::FreeTextSuggester;
use lucene_suggest::input::{InputIterator, InputIteratorWrapper};
use lucene_suggest::lookup::Lookup;

fn one(text: &str) -> impl InputIterator {
    InputIteratorWrapper::new(std::iter::once(text.as_bytes().to_vec()))
}

#[test]
fn a_term_over_the_index_writer_limit_is_refused() {
    let mut s = FreeTextSuggester::new(Arc::new(Analyzer::keyword()));
    let err = s.build(&mut one(&"x".repeat(32767))).unwrap_err();
    assert!(err.to_string().contains("immense term"), "{err}");
    s.build(&mut one(&"x".repeat(32766))).unwrap();
    assert_eq!(s.get_count().unwrap(), 1);
}

#[test]
fn a_saved_model_that_is_cut_short_is_refused() {
    let analyzer = Arc::new(Analyzer::standard(None));
    let mut s = FreeTextSuggester::new(analyzer.clone());
    s.build(&mut one("hello world hello there")).unwrap();
    let mut out = VecDataOutput::new();
    assert!(s.store(&mut out).unwrap());
    let bytes = out.into_inner();
    for cut in [0, 1, 4, 20, bytes.len() / 2, bytes.len() - 1] {
        let mut fresh = FreeTextSuggester::new(analyzer.clone());
        assert!(
            fresh.load(&mut SliceInput::new(&bytes[..cut])).is_err(),
            "cut at {cut}"
        );
    }
    let mut fresh = FreeTextSuggester::new(analyzer);
    assert!(fresh.load(&mut SliceInput::new(&bytes)).unwrap());
    let hits = fresh.lookup("hello ", None, false, 5).unwrap();
    assert!(hits[0].key.starts_with("hello\u{1e}"), "{hits:?}");
}

#[test]
fn a_rebuild_replaces_the_model() {
    let mut s = FreeTextSuggester::new(Arc::new(Analyzer::standard(None)));
    s.build(&mut one("first phrase here")).unwrap();
    s.build(&mut one("second phrase there")).unwrap();
    assert!(s.lookup("first ", None, false, 3).unwrap().is_empty());
    assert!(!s.lookup("second ", None, false, 3).unwrap().is_empty());
}

#[test]
fn continuation_ranking_survives_loading_a_saved_model() {
    let analyzer = Arc::new(Analyzer::standard(None));
    let mut model = FreeTextSuggester::new(analyzer.clone());
    model.build(&mut one("red fox red kite red fox")).unwrap();
    let mut out = VecDataOutput::new();
    assert!(model.store(&mut out).unwrap());
    let mut loaded = FreeTextSuggester::new(analyzer);
    assert!(loaded
        .load(&mut SliceInput::new(&out.into_inner()))
        .unwrap());

    let hits = loaded.lookup("red ", None, false, 2).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].key, "red\u{1e}fox");
    assert_eq!(hits[1].key, "red\u{1e}kite");
    assert!(hits[0].value > hits[1].value);
    let original = model.lookup("red ", None, false, 2).unwrap();
    assert_eq!(hits, original);
    assert_eq!(hits[0].value, original[0].value);
    assert_eq!(hits[1].value, original[1].value);
}
