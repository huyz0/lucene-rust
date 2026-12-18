//! Against Lucene 10.5.0 (`fixtures/src/GenCompletion.java`):
//! `PrefixCompletionQuery` over a real Completion104 index, answered from the
//! `.cmp`/`.lkp` the writer left, 18 prefixes x 5 sizes x with and without
//! `skipDuplicates` (180 queries), and `RegexCompletionQuery` (96).

use std::fs;
use std::path::PathBuf;

use lucene_codecs::completion::CompletionFields;
use lucene_suggest::document::{lookup, SegmentView, TopSuggestDocsCollector};
use lucene_util::automaton::automata::make_binary;
use lucene_util::automaton::operations::determinize;
use lucene_util::automaton::{Automaton, RegExp, DEFAULT_DETERMINIZE_WORK_LIMIT};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/data/completion")
}

fn segment_id() -> [u8; 16] {
    let hex = fs::read_to_string(dir().join("id.hex")).unwrap();
    let mut id = [0u8; 16];
    for (b, pair) in id.iter_mut().zip(hex.trim().as_bytes().chunks(2)) {
        *b = u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
    }
    id
}

fn fixture() -> (CompletionFields, i32) {
    let suffix = fs::read_to_string(dir().join("suffix.txt")).unwrap();
    let fields = CompletionFields::open(
        "Completion104",
        &segment_id(),
        suffix.trim(),
        &fs::read(dir().join("suggest.cmp")).unwrap(),
        fs::read(dir().join("suggest.lkp")).unwrap(),
    )
    .unwrap();
    let max_doc = fs::read_to_string(dir().join("docs.tsv"))
        .unwrap()
        .lines()
        .count() as i32;
    (fields, max_doc)
}

fn check_lookups(file: &str, expected: usize, make: impl Fn(&str) -> Automaton) {
    let (fields, max_doc) = fixture();
    let suggester = fields.suggester(0).unwrap().unwrap();
    let accept = |_: i32| true;
    let view = SegmentView {
        num_docs: max_doc,
        max_doc,
        filtered: false,
        accept: &accept,
    };
    let (mut checked, mut bad) = (0, Vec::new());
    for line in fs::read_to_string(dir().join(file)).unwrap().lines() {
        let c: Vec<&str> = line.split('\t').collect();
        let (pattern, n, dedup) = (c[0], c[1].parse::<usize>().unwrap(), c[2] == "1");
        let mut collector = TopSuggestDocsCollector::new(n, dedup).unwrap();
        let automaton = make(pattern);
        lookup(&suggester, &automaton, &view, &mut collector).unwrap();
        collector.finish();
        let got = collector
            .get()
            .iter()
            .map(|h| format!("{}\u{1e}{}\u{1e}{}", h.key, h.doc, h.score as i64))
            .collect::<Vec<_>>()
            .join("\u{1f}");
        let want = c.get(3).copied().unwrap_or("");
        checked += 1;
        if got != want {
            bad.push(format!(
                "{file}: {pattern:?} n={n} dedup={dedup}\n  want {want:?}\n  got  {got:?}"
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {checked} differ:\n{}",
        bad.len(),
        bad.iter().take(4).cloned().collect::<Vec<_>>().join("\n")
    );
    assert_eq!(checked, expected, "{file}");
}

#[test]
fn prefix_completion_answers_as_lucene_does() {
    check_lookups("lookups.tsv", 18 * 10, |prefix| {
        make_binary(prefix.as_bytes())
    });
}

/// `regex.tsv`: `RegexCompletionQuery`, whose automaton intersects into
/// several prefix paths, so the collector fills before the search ends
/// (`CollectionTerminatedException` in Java) for the small sizes.
#[test]
fn regex_completion_answers_as_lucene_does() {
    check_lookups("regex.tsv", 8 * 6 * 2, |re| {
        determinize(
            &RegExp::new(re).unwrap().to_automaton().unwrap(),
            DEFAULT_DETERMINIZE_WORK_LIMIT,
        )
        .unwrap()
    });
}

#[test]
fn filtering_the_best_duplicate_keeps_the_next_matching_document() {
    let (fields, max_doc) = fixture();
    let suggester = fields.suggester(0).unwrap().unwrap();
    // docs.tsv gives the highest weights for "care" and "card" to docs 5 and 18.
    let view = SegmentView {
        num_docs: max_doc,
        max_doc,
        filtered: true,
        accept: &|doc| doc != 5 && doc != 18,
    };
    let mut collector = TopSuggestDocsCollector::new(4, true).unwrap();
    lookup(&suggester, &make_binary(b"ca"), &view, &mut collector).unwrap();
    collector.finish();
    let hits = collector.get();
    let ranked: Vec<_> = hits
        .iter()
        .map(|h| (h.key.as_str(), h.doc, h.score))
        .collect();
    assert_eq!(
        ranked,
        [
            ("cat", 46, 81.0),
            ("card", 26, 79.0),
            ("car", 40, 60.0),
            ("care", 35, 46.0)
        ]
    );
}

#[test]
fn deduplication_keeps_the_best_context_and_global_doc_across_segments() {
    let mut collector = TopSuggestDocsCollector::new(2, true).unwrap();
    collector.set_next_reader(0);
    collector.collect(3, "apple", Some("fruit"), 7.0);
    collector.collect(1, "pear", None, 6.0);
    collector.collect(2, "lemon", None, 5.0);
    assert!(collector.is_terminated());
    collector.finish();

    collector.set_next_reader(10);
    assert!(!collector.is_terminated());
    collector.collect(2, "apple", Some("brand"), 9.0);
    collector.collect(0, "pear", None, 6.0);
    collector.finish();

    let hits = collector.get();
    assert_eq!(hits.len(), 2);
    assert_eq!(
        (hits[0].key.as_str(), hits[0].doc, hits[0].score),
        ("apple", 12, 9.0)
    );
    assert_eq!(hits[0].context.as_deref(), Some("brand"));
    assert_eq!((hits[1].key.as_str(), hits[1].doc), ("pear", 1));
}
