//! Expected snippets are OpenSearch 3.9's `unified` highlighter's on the same
//! text, a `text` field (`standard` analyzer, positions only, so `ANALYSIS`).

use super::*;
use lucene_analysis::{Analyzer, StandardAnalyzer};
use lucene_search::query::{BooleanQuery, PhraseQuery, PrefixQuery, TermQuery};

const TEXT: &str = "The quick brown fox jumps over the lazy dog. A second sentence mentions \
the fox again & it ends here! Third <b>sentence</b> without the animal. The last one has quick \
foxes running quickly over the hills and far away from the lazy dogs of the village.";

fn options(breaks: Breaks, max_passages: i32) -> Options {
    Options {
        field: "body".into(),
        offset_source: OffsetSource::Analysis,
        breaks,
        max_passages,
        no_match_size: 0,
        thai: false,
        pre_tag: "<em>".into(),
        post_tag: "</em>".into(),
        html: false,
        field_matcher: Arc::new(|f: &str| f == "body"),
        masked_fields: None,
    }
}

/// OpenSearch's defaults: `fragment_size` 100, five fragments.
fn defaults() -> Options {
    options(Breaks::BoundedSentence(100), 5)
}

fn analyzer() -> Option<Arc<Analyzer>> {
    Some(Arc::new(Analyzer::new(StandardAnalyzer::new())))
}

fn term(t: &str) -> Clause {
    Clause::Term(TermQuery::new("body", t.as_bytes().to_vec()))
}

/// The snippets OpenSearch shows: those with text, in passage order.
fn run(options: Options, query: &Clause, content: &str) -> Vec<String> {
    let mut h = CustomUnifiedHighlighter::new(options, query, analyzer()).unwrap();
    let content: Vec<u16> = content.encode_utf16().collect();
    h.highlight(None, &content)
        .unwrap()
        .into_iter()
        .map(|s| String::from_utf16(&s.text).unwrap())
        .filter(|s| !s.trim().is_empty())
        .collect()
}

#[test]
fn a_term_in_bounded_sentences() {
    assert_eq!(
        run(defaults(), &term("fox"), TEXT),
        [
            "The quick brown <em>fox</em> jumps over the lazy dog.",
            "A second sentence mentions the <em>fox</em> again & it ends here! Third <b>sentence</b> without the animal."
        ]
    );
}

#[test]
fn no_fragments_is_the_whole_value() {
    assert_eq!(
        run(options(Breaks::Values, ALL_PASSAGES), &term("fox"), TEXT),
        [
            "The quick brown <em>fox</em> jumps over the lazy dog. A second sentence mentions the \
<em>fox</em> again & it ends here! Third <b>sentence</b> without the animal. The last one has \
quick foxes running quickly over the hills and far away from the lazy dogs of the village."
        ]
    );
}

#[test]
fn words_bound_each_passage() {
    let q = Clause::Boolean(Box::new(
        BooleanQuery::new().with_should([term("quick"), term("dog")]),
    ));
    assert_eq!(
        run(options(Breaks::Word, 5), &q, TEXT),
        ["<em>quick</em>", "<em>dog</em>", "<em>quick</em>"]
    );
}

#[test]
fn a_phrase_highlights_its_occurrence_only() {
    let q = Clause::Phrase(PhraseQuery::new(
        "body",
        [b"lazy".to_vec(), b"dog".to_vec()],
    ));
    assert_eq!(
        run(defaults(), &q, TEXT),
        ["The quick brown fox jumps over the <em>lazy</em> <em>dog</em>."]
    );
}

#[test]
fn a_prefix_highlights_every_expansion() {
    let q = Clause::Prefix(PrefixQuery::new("body", b"qui".to_vec()));
    assert_eq!(
        run(defaults(), &q, TEXT),
        [
            "The <em>quick</em> brown fox jumps over the lazy dog.",
            "The last one has <em>quick</em> foxes running <em>quickly</em> over the hills and far away from the lazy dogs of the village"
        ]
    );
}

#[test]
fn a_small_fragment_size_bounds_the_sentence() {
    assert_eq!(
        run(options(Breaks::BoundedSentence(20), 3), &term("fox"), TEXT),
        [
            "The quick brown <em>fox</em> jumps",
            "sentence mentions the <em>fox</em>"
        ]
    );
}

#[test]
fn fragment_size_zero_is_plain_sentences() {
    assert_eq!(
        run(options(Breaks::Sentence, 5), &term("fox"), TEXT),
        [
            "The quick brown <em>fox</em> jumps over the lazy dog.",
            "A second sentence mentions the <em>fox</em> again & it ends here!"
        ]
    );
}

#[test]
fn the_html_encoder_escapes_and_custom_tags_wrap() {
    let mut o = defaults();
    o.html = true;
    o.pre_tag = "<x>".into();
    o.post_tag = "</x>".into();
    assert_eq!(
        run(o, &term("sentence"), TEXT),
        [
            "A second <x>sentence</x> mentions the fox again &amp; it ends here! Third \
&lt;b&gt;<x>sentence</x>&lt;&#x2F;b&gt; without the animal."
        ]
    );
}

#[test]
fn a_query_on_another_field_is_a_noop_with_an_optional_summary() {
    let q = Clause::Term(TermQuery::new("title", b"none".to_vec()));
    let h = CustomUnifiedHighlighter::new(defaults(), &q, analyzer()).unwrap();
    assert!(h.is_noop());
    assert_eq!(h.no_match_size(), 0);
    assert_eq!(h.offset_source(), OffsetSource::NoneNeeded);
    assert_eq!(h.analysis_fields().count(), 0);
    let mut o = defaults();
    o.no_match_size = 30;
    assert_eq!(run(o, &q, TEXT), ["The quick brown fox jumps over"]);
}

#[test]
fn values_of_a_multi_valued_field_are_passages_of_their_own() {
    let content = "first value with fox\u{0}second value no match\u{0}third fox value";
    let expected = ["first value with <em>fox</em>", "third <em>fox</em> value"];
    assert_eq!(
        run(options(Breaks::Values, ALL_PASSAGES), &term("fox"), content),
        expected
    );
    assert_eq!(run(defaults(), &term("fox"), content), expected);
}

#[test]
fn one_fragment_is_the_best_passage() {
    let q = Clause::Boolean(Box::new(
        BooleanQuery::new().with_should([term("fox"), term("lazy")]),
    ));
    assert_eq!(
        run(options(Breaks::BoundedSentence(100), 1), &q, TEXT),
        ["The quick brown <em>fox</em> jumps over the <em>lazy</em> dog."]
    );
}

#[test]
fn analysis_needs_an_analyzer_and_reports_its_fields() {
    let h = CustomUnifiedHighlighter::new(defaults(), &term("fox"), analyzer()).unwrap();
    assert_eq!(h.analysis_fields().collect::<Vec<_>>(), ["body"]);
    assert_eq!(h.offset_source(), OffsetSource::Analysis);
    assert!(!h.is_noop());
    assert!(matches!(
        CustomUnifiedHighlighter::new(defaults(), &term("fox"), None),
        Err(Error::IllegalArgument(_))
    ));
}

#[test]
fn snippets_carry_scores_and_whether_they_are_highlighted() {
    let mut o = defaults();
    o.no_match_size = 10;
    let content: Vec<u16> = TEXT.encode_utf16().collect();
    let mut h = CustomUnifiedHighlighter::new(o, &term("fox"), analyzer()).unwrap();
    let snippets = h.highlight(None, &content).unwrap();
    assert!(snippets.iter().all(|s| s.highlighted && s.score > 0.0));
    let mut o = defaults();
    o.no_match_size = 10;
    let mut h = CustomUnifiedHighlighter::new(o, &term("absent"), analyzer()).unwrap();
    let snippets = h.highlight(None, &content).unwrap();
    assert_eq!(snippets.len(), 1);
    assert!(!snippets[0].highlighted);
    assert_eq!(
        String::from_utf16(&snippets[0].text).unwrap(),
        "The quick brown"
    );
}

#[test]
fn the_bounded_scanner_moves_like_its_sentence_iterator() {
    let mut b = BoundedBreakIteratorScanner::sentence(20, false);
    let text: Vec<u16> = "One two. Three four five six seven."
        .encode_utf16()
        .collect();
    b.set_text(&text);
    assert_eq!(b.first(), 0);
    assert_eq!(b.last(), text.len() as i32);
    assert_eq!(b.first(), 0);
    let next = b.next();
    assert!(next > 0);
    assert!(b.previous() < next);
}

fn phrase_prefix(arrays: &[&[&str]], slop: u32) -> Clause {
    phrase_prefix_at(arrays, &(0..arrays.len() as i32).collect::<Vec<_>>(), slop)
}

fn phrase_prefix_at(arrays: &[&[&str]], positions: &[i32], slop: u32) -> Clause {
    let terms: Vec<Vec<Vec<u8>>> = arrays
        .iter()
        .map(|a| a.iter().map(|t| t.as_bytes().to_vec()).collect())
        .collect();
    let positions = positions.to_vec();
    lucene_search::extended_query::MultiPhrasePrefixQuery::new("body", terms, positions, slop)
        .unwrap()
        .into()
}

#[test]
fn a_phrase_prefix_highlights_the_phrase_it_completes() {
    assert_eq!(
        run(defaults(), &phrase_prefix(&[&["quick"], &["fo"]], 0), TEXT),
        ["The last one has <em>quick</em> <em>foxes</em> running quickly over the hills and far away from the lazy dogs of the village"]
    );
}

#[test]
fn a_phrase_prefix_of_one_position_is_its_prefix() {
    assert_eq!(
        run(defaults(), &phrase_prefix(&[&["qui"]], 0), TEXT),
        run(
            defaults(),
            &Clause::Prefix(PrefixQuery::new("body", b"qui".to_vec())),
            TEXT
        ),
    );
}

#[test]
fn a_sloppy_phrase_prefix_matches_out_of_order() {
    // slop 2: "brown ... quick" within two moves
    assert_eq!(
        run(defaults(), &phrase_prefix(&[&["brown"], &["qu"]], 2), TEXT),
        ["The <em>quick</em> <em>brown</em> fox jumps over the lazy dog."]
    );
}

#[test]
fn a_phrase_prefix_s_whole_terms_alone_do_not_highlight() {
    // "lazy" is a whole term of the phrase: no "lazy z*" anywhere
    let h = CustomUnifiedHighlighter::new(
        defaults(),
        &phrase_prefix(&[&["lazy"], &["z"]], 0),
        analyzer(),
    )
    .unwrap();
    assert!(!h.is_noop());
    assert!(run(defaults(), &phrase_prefix(&[&["lazy"], &["z"]], 0), TEXT).is_empty());
}

#[test]
fn a_phrase_in_a_visit_only_wrapper_highlights_as_its_terms() {
    // stock's phrase helper skips a function_score: its phrase is two terms
    let phrase = Clause::Phrase(PhraseQuery::new(
        "body",
        [b"lazy".to_vec(), b"dog".to_vec()],
    ));
    let wrapped = Clause::Extended(Box::new(
        lucene_search::extended_query::ExtendedQuery::VisitOnly(Box::new(phrase)),
    ));
    let snippets = run(defaults(), &wrapped, TEXT);
    assert!(
        snippets.contains(
            &"The quick brown fox jumps over the <em>lazy</em> <em>dog</em>.".to_string()
        ),
        "{snippets:?}"
    );
    assert!(
        snippets
            .iter()
            .any(|s| s.contains("the <em>lazy</em> dogs")),
        "{snippets:?}"
    );
}

#[test]
fn a_phrase_prefix_s_position_gap_widens_its_slop() {
    // a stop word's hole between "over" and "la*": the gap is slop, and the
    // phrase still matches in order
    let gapped = run(
        defaults(),
        &phrase_prefix_at(&[&["over"], &["la"]], &[0, 2], 0),
        TEXT,
    );
    assert_eq!(
        gapped,
        ["The quick brown fox jumps <em>over</em> the <em>lazy</em> dog."]
    );
    // without the gap the two must touch, and "the" is between them
    assert!(run(defaults(), &phrase_prefix(&[&["over"], &["la"]], 0), TEXT).is_empty());
}

#[test]
fn several_prefixes_at_the_last_position_are_one_span_or() {
    let both = run(
        defaults(),
        &phrase_prefix(&[&["quick"], &["fo", "br"]], 0),
        TEXT,
    );
    assert!(
        both.iter()
            .any(|s| s.contains("<em>quick</em> <em>brown</em>")),
        "{both:?}"
    );
    assert!(
        both.iter()
            .any(|s| s.contains("<em>quick</em> <em>foxes</em>")),
        "{both:?}"
    );
}

#[test]
fn a_span_past_the_clause_count_is_refused() {
    // stock's searcher refuses the rewritten span (TooManyClauses)
    let words: Vec<String> = (0..1100).map(|i| format!("pre{i:04}")).collect();
    let text = format!("start {}", words.join(" "));
    let q = phrase_prefix(&[&["start"], &["pre"]], 0);
    let mut h = CustomUnifiedHighlighter::new(defaults(), &q, analyzer()).unwrap();
    let content: Vec<u16> = text.encode_utf16().collect();
    assert!(h.highlight(None, &content).is_err());
    let few = format!("start {}", words[..10].join(" "));
    let content: Vec<u16> = few.encode_utf16().collect();
    assert!(h.highlight(None, &content).is_ok());
}

#[test]
fn a_host_word_iterator_is_a_cursor_over_its_boundaries() {
    use crate::unified::break_iterators::{BreakIterator, ListBreakIterator, DONE};
    let mut b = ListBreakIterator::with_boundaries(10, vec![]);
    assert_eq!((b.first(), b.next(), b.next(), b.last()), (0, 10, DONE, 10));
    // boundaries the host gave: unsorted, repeated, the ends missing
    let mut b = ListBreakIterator::with_boundaries(10, vec![7, 3, 3, 5]);
    assert_eq!(
        (b.first(), b.next(), b.next(), b.next(), b.next(), b.next()),
        (0, 3, 5, 7, 10, DONE)
    );
    assert_eq!((b.current(), b.previous(), b.previous()), (10, 7, 5));
    assert_eq!(
        (b.following(3), b.following(4), b.following(10)),
        (5, 5, DONE)
    );
    assert_eq!(
        (b.preceding(10), b.preceding(5), b.preceding(0)),
        (7, 3, DONE)
    );
    assert_eq!(b.text_end(), 10);
}

#[test]
fn summaries_skip_empty_values_and_escape_quotes() {
    let opts = || Options {
        no_match_size: 100,
        html: true,
        ..defaults()
    };
    for empty in ["", "\0", "\0\0"] {
        assert!(run(opts(), &term("fox"), empty).is_empty());
    }
    assert_eq!(
        run(opts(), &term("fox"), "\0\0\"bird's\"\u{2029}\0fish"),
        ["&quot;bird&#x27;s&quot;"]
    );
}

#[test]
fn passage_selection_rejects_missing_offsets_and_stops_at_truncation() {
    use crate::unified::passage::OfPostings;
    let mut h = CustomUnifiedHighlighter::new(defaults(), &term("fox"), analyzer()).unwrap();
    let text: Vec<_> = "fox dog".encode_utf16().collect();
    h.highlighter.break_iterator.set_text(&text);
    let mut missing = OfPostings::new(b"fox".to_vec(), 1, vec![(-1, -1)]);
    assert!(
        matches!(h.highlight_offsets_enums(&mut missing),Err(Error::IllegalArgument(message)) if message.contains("indexed without offsets"))
    );
    let mut truncated = OfPostings::new(b"fox".to_vec(), 3, vec![(0, 3), (5, 8), (9, 12)]);
    let passages = h.highlight_offsets_enums(&mut truncated).unwrap();
    assert_eq!(passages.len(), 1);
    assert_eq!(passages[0].match_starts(), [0]);
    h.highlighter.max_passages = 0;
    assert!(
        matches!(h.highlight(None,&text),Err(Error::IllegalArgument(message)) if message.contains("maxPassages"))
    );
}

#[test]
fn cloned_analysis_strategy_reads_offsets_from_the_new_content() {
    let mut h = CustomUnifiedHighlighter::new(defaults(), &term("fox"), analyzer()).unwrap();
    assert_eq!(
        h.highlight(None, &"fox".encode_utf16().collect::<Vec<_>>())
            .unwrap()
            .len(),
        1
    );
    let cloned = h.strategies[0].clone();
    let content: Vec<_> = "🐾 fox".encode_utf16().collect();
    let mut offsets = cloned.offsets_enum(None, &content).unwrap().unwrap();
    assert!(offsets.next_position().unwrap());
    assert_eq!((offsets.start_offset(), offsets.end_offset()), (3, 6));
    assert!(!offsets.next_position().unwrap());
}

#[test]
fn masked_fields_merge_overlapping_terms_into_one_marked_span() {
    let mut opts = defaults();
    opts.masked_fields = Some(Arc::new(|_| Some(["alias".to_string()].into())));
    opts.field_matcher = Arc::new(|_| true);
    let value = run(opts, &term("fox"), "red fox");
    assert_eq!(value, ["red <em>fox</em>"]);
}

#[test]
fn successive_matches_in_a_long_sentence_advance_the_window() {
    let mut scanner = BoundedBreakIteratorScanner::sentence(9, false);
    let text: Vec<u16> = "One two three four five six.".encode_utf16().collect();
    scanner.set_text(&text);
    assert_eq!(scanner.text_end(), text.len() as i32);
    assert_eq!(scanner.preceding(1), 0);
    let first_end = scanner.following(0);
    assert_eq!(first_end, 13); // Finish the word crossing the length goal.
    let start = scanner.preceding(first_end + 1);
    assert_eq!(start, first_end);
    assert!(scanner.following(first_end) > start);
}
