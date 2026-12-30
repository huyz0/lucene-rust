use super::*;
use crate::positions_tests::{index, Doc};
use crate::spans::{segment_spans, SpanNode, NO_MORE_POSITIONS};

const WORDS: [&str; 5] = ["a", "b", "c", "d", "rare"];

/// Documents of several windows: random words, `rare` in few of them, and a stretch longer than a window with none of the words.
fn documents() -> Vec<Vec<(&'static str, i32)>> {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut below = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state % n).unwrap()
    };
    (0..12_000)
        .map(|doc| {
            if (3_000..8_000).contains(&doc) {
                return vec![("other", 0)];
            }
            let mut tokens = Vec::new();
            for p in 0..=i32::try_from(below(8)).unwrap() {
                tokens.push((WORDS[below(4)], p));
                // A second token on the position.
                if below(5) == 0 {
                    tokens.push((WORDS[below(4)], p));
                }
            }
            if below(700) == 0 {
                tokens.push(("rare", 1));
            }
            tokens.sort_unstable();
            tokens.dedup();
            tokens
        })
        .collect()
}

fn near_of(words: &[&str], slop: i32, in_order: bool) -> SpanNode {
    let terms = words.iter().map(|w| SpanNode::term("f", *w)).collect();
    SpanNode::near(terms, slop, in_order).unwrap()
}

/// The documents, frequencies and answers of [`NearUnion`], stepping with
/// cursors or with windows, are those of the span classes.
#[test]
fn a_union_of_nears_reads_as_the_span_classes_do() {
    let documents = documents();
    type Field<'a> = (&'a str, &'a [(&'a str, i32)]);
    let fields: Vec<[Field<'_>; 1]> = documents.iter().map(|d| [("f", &d[..])]).collect();
    let segment: Vec<Doc<'_>> = fields.iter().map(|d| &d[..]).collect();
    let (_dir, reader) = index(&[&segment]);
    let opened = reader.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let ctx = LeafContext {
        fields: segs[0].fields,
        doc_in: segs[0].doc_in,
        pos_in: segs[0].pos_in,
        pay_in: segs[0].pay_in,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: segs[0].max_doc,
        cache: None,
        reader: segs[0].reader,
        similarity: None,
    };
    let or = |nears| SpanNode::or(nears).unwrap();
    let queries = [
        near_of(&["a", "b"], 1, true),
        near_of(&["a", "b", "c"], 2, false),
        or(vec![
            near_of(&["a", "b"], 1, true),
            near_of(&["b", "c"], 0, true),
        ]),
        or(vec![
            near_of(&["a", "b"], 2, false),
            near_of(&["b", "c"], 2, false),
        ]),
        or(vec![
            near_of(&["a", "b", "c"], 3, true),
            near_of(&["c", "b", "d"], 5, true),
            near_of(&["a", "b", "c"], 1, true),
        ]),
        or(vec![
            near_of(&["a", "a"], 5, true),
            near_of(&["a", "d"], 0, true),
        ]),
        or(vec![
            near_of(&["rare", "a"], 5, true),
            near_of(&["a", "rare"], 5, true),
        ]),
        or(vec![
            near_of(&["rare", "a"], 5, false),
            near_of(&["b", "c"], 1, false),
        ]),
        // A near this segment has no term for is left out.
        or(vec![
            near_of(&["a", "absent"], 1, true),
            near_of(&["b", "a"], 1, true),
        ]),
    ];
    for q in &queries {
        let mut expected = Vec::new();
        let mut spans = segment_spans(&segs[0], q, false).unwrap().unwrap();
        loop {
            let doc = Spans::next_doc(&mut spans).unwrap();
            if doc == NO_MORE_DOCS {
                break;
            }
            if Spans::matches(&mut spans).unwrap() {
                expected.push((doc, Spans::sloppy_freq(&mut spans).unwrap()));
                assert_eq!(spans.start_position(), NO_MORE_POSITIONS);
            }
        }
        assert!(expected.len() > 5, "{q}: {}", expected.len());
        // Every document in turn, and only those from a target on.
        for step in [1, 7, 500, 4_096, 5_000] {
            for (windows, scored) in [(true, true), (true, false), (false, true), (false, false)] {
                let mut union = NearUnion::of(&ctx, q, scored).unwrap().unwrap();
                if !windows {
                    union.windows = None;
                }
                let mut got = Vec::new();
                let all: Vec<_> = expected
                    .iter()
                    .map(|&(d, f)| (d, if scored { f } else { 1.0 }))
                    .collect();
                let mut target = 0;
                loop {
                    // A step of one is a walk.
                    let doc = if step == 1 && target > 0 {
                        union.next_doc().unwrap()
                    } else {
                        union.advance(target).unwrap()
                    };
                    assert_eq!(doc, union.doc_id());
                    assert!(doc >= target);
                    // No match between the target and where it stopped.
                    let at = all.partition_point(|&(d, _)| d < target);
                    let skipped = all.get(at).filter(|&&(d, _)| d < doc);
                    assert_eq!(skipped, None, "{q} windows {windows} step {step}");
                    if doc == NO_MORE_DOCS {
                        break;
                    }
                    if union.matches().unwrap() {
                        got.push((doc, union.sloppy_freq().unwrap()));
                    }
                    target = doc + step;
                }
                if step == 1 {
                    assert_eq!(got, all, "{q} windows {windows} scored {scored}");
                } else {
                    assert!(got.iter().all(|hit| all.contains(hit)), "{q} step {step}");
                }
            }
        }
    }
    // `rare` beside a frequent term is followed with cursors.
    let skewed = or(vec![
        near_of(&["rare", "a"], 5, true),
        near_of(&["b", "rare"], 5, true),
    ]);
    assert!(NearUnion::of(&ctx, &skewed, true)
        .unwrap()
        .unwrap()
        .windows
        .is_none());
    assert!(NearUnion::of(&ctx, &queries[2], true)
        .unwrap()
        .unwrap()
        .windows
        .is_some());
}

/// Led by a much rarer clause, the union jumps with its terms' cursors, as
/// Lucene's spans do, and reads no window; jumping less than a postings block
/// of its densest term, or walking its own documents, it reads windows and
/// steps no cursor.
#[test]
fn windows_are_read_only_when_the_union_walks() {
    let documents = documents();
    type Field<'a> = (&'a str, &'a [(&'a str, i32)]);
    let fields: Vec<[Field<'_>; 1]> = documents.iter().map(|d| [("f", &d[..])]).collect();
    let segment: Vec<Doc<'_>> = fields.iter().map(|d| &d[..]).collect();
    let (_dir, reader) = index(&[&segment]);
    let opened = reader.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let ctx = LeafContext {
        fields: segs[0].fields,
        doc_in: segs[0].doc_in,
        pos_in: segs[0].pos_in,
        pay_in: segs[0].pay_in,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: segs[0].max_doc,
        cache: None,
        reader: segs[0].reader,
        similarity: None,
    };
    let q = SpanNode::or(vec![
        near_of(&["a", "b"], 1, true),
        near_of(&["b", "c"], 0, true),
    ])
    .unwrap();
    let follow = |union: &mut NearUnion<'_>, targets: &[i32]| {
        let mut hits = Vec::new();
        for &target in targets {
            if union.doc_id() < target
                && union.advance(target).unwrap() == target
                && union.matches().unwrap()
            {
                hits.push((target, union.sloppy_freq().unwrap()));
            }
        }
        hits
    };
    let short = NearUnion::of(&ctx, &q, true)
        .unwrap()
        .unwrap()
        .windows
        .unwrap()
        .short_jump;
    assert!((100..2_000).contains(&short), "{short}");
    // Matching documents, each more than `gap` after the one before.
    let spaced = |gap: i32| {
        let mut cursors = NearUnion::of(&ctx, &q, true).unwrap().unwrap();
        cursors.windows = None;
        let mut out: Vec<i32> = Vec::new();
        while cursors.next_doc().unwrap() != NO_MORE_DOCS {
            let doc = cursors.doc_id();
            if cursors.matches().unwrap() && doc > out.last().map_or(-1, |&d| d) + gap {
                out.push(doc);
            }
        }
        out
    };
    // The second set jumps the 5,000 documents without any word once.
    for (targets, loads, seeks) in [
        (spaced(short), 0..=0, 1..=usize::MAX),
        (spaced(97), 1..=3, 0..=1),
    ] {
        assert!(targets.len() > 5);
        let mut cursors = NearUnion::of(&ctx, &q, true).unwrap().unwrap();
        cursors.windows = None;
        let expected = follow(&mut cursors, &targets);
        assert_eq!(expected.len(), targets.len());
        let mut union = NearUnion::of(&ctx, &q, true).unwrap().unwrap();
        let got = CURSOR_SEEKS.check(seeks, || {
            WINDOW_LOADS.check(loads, || follow(&mut union, &targets))
        });
        assert_eq!(got, expected);
    }

    let mut union = NearUnion::of(&ctx, &q, true).unwrap().unwrap();
    // 12,000 documents with a gap of 5,000: at most one window per 4,096.
    let walked = CURSOR_SEEKS.check(0..=0, || {
        WINDOW_LOADS.check(1..=3, || {
            let mut n = 0;
            while union.next_doc().unwrap() != NO_MORE_DOCS {
                n += usize::from(union.matches().unwrap());
            }
            n
        })
    });
    assert!(walked > 100);
}

/// The queries the union leaves to the span classes.
#[test]
fn other_shapes_are_left_to_the_span_classes() {
    let (_dir, reader) = index(&[&[&[("f", &[("a", 0), ("b", 1), ("c", 2)])]]]);
    let opened = reader.open_segments().unwrap();
    let segs = opened.as_open_segments();
    let ctx = LeafContext {
        fields: segs[0].fields,
        doc_in: segs[0].doc_in,
        pos_in: segs[0].pos_in,
        pay_in: segs[0].pay_in,
        live_docs: None,
        points: None,
        norms: None,
        global: None,
        max_doc: segs[0].max_doc,
        cache: None,
        reader: segs[0].reader,
        similarity: None,
    };
    let ab = || near_of(&["a", "b"], 1, true);
    for q in [
        SpanNode::term("f", "a"),
        near_of(&["a", "b", "c"], 1, true),
        SpanNode::or(vec![ab(), SpanNode::term("f", "c")]).unwrap(),
        SpanNode::or(vec![ab(), near_of(&["a", "b"], 1, false)]).unwrap(),
        SpanNode::or(vec![ab(), near_of(&["a", "b", "c"], 1, true)]).unwrap(),
        SpanNode::near(vec![ab(), SpanNode::term("f", "c")], 1, true).unwrap(),
        SpanNode::or(vec![near_of(&["a", "absent"], 1, true)]).unwrap(),
        near_of(&["absent", "gone"], 1, true),
    ] {
        assert!(NearUnion::of(&ctx, &q, true).unwrap().is_none(), "{q}");
    }
    let without = LeafContext {
        pos_in: None,
        ..ctx
    };
    assert!(NearUnion::of(&without, &ab(), true).unwrap().is_none());
}
