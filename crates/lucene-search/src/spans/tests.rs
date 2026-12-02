use super::*;
use crate::extended_query::{MultiTermSource, RewriteMethod, TOO_MANY_NESTED_CLAUSES};
use crate::query::{PrefixQuery, SpanQuery};

fn t(w: &str) -> SpanNode {
    SpanNode::term("f", w)
}

/// Every span query's `toString`, as Lucene prints it.
#[test]
fn the_queries_print_as_java_does() {
    let near = SpanNode::near(vec![t("a"), t("b")], 2, true).unwrap();
    assert_eq!(near.to_string(), "spanNear([f:a, f:b], 2, true)");
    let or = SpanNode::or(vec![t("a"), near.clone()]).unwrap();
    assert_eq!(
        or.to_string(),
        "spanOr([f:a, spanNear([f:a, f:b], 2, true)])"
    );
    assert_eq!(SpanNode::first(t("a"), 3).to_string(), "spanFirst(f:a, 3)");
    assert_eq!(
        SpanNode::position_range(t("a"), 1, 4).to_string(),
        "spanPosRange(f:a, 1, 4)"
    );
    assert_eq!(
        SpanNode::not(t("a"), t("b"), -1, 2).unwrap().to_string(),
        "spanNot(f:a, f:b, -1, 2)"
    );
    assert_eq!(
        SpanNode::not_within(t("a"), t("b"), 3).unwrap().to_string(),
        "spanNot(f:a, f:b, 3, 3)"
    );
    assert_eq!(
        SpanNode::containing(near.clone(), t("c"))
            .unwrap()
            .to_string(),
        "SpanContaining(spanNear([f:a, f:b], 2, true), f:c)"
    );
    assert_eq!(
        SpanNode::within(near, t("c")).unwrap().to_string(),
        "SpanWithin(spanNear([f:a, f:b], 2, true), f:c)"
    );
    assert_eq!(
        SpanNode::field_masking(SpanNode::term("g", "x"), "f").to_string(),
        "mask(g:x) as f"
    );
    let prefix = SpanNode::multi_term(MultiTermQuery::new(
        MultiTermSource::Prefix(PrefixQuery::new("f", "ap")),
        RewriteMethod::default(),
    ));
    assert_eq!(prefix.to_string(), "SpanMultiTermQueryWrapper(f:ap*)");
    assert_eq!(term_to_string(b"abc"), "abc");
    assert_eq!(term_to_string(&[0x61, 0xff, 0x01]), "[61 ff 1]");
}

/// The constructors' field checks; a field-less clause (none here) and
/// negative distances are allowed, as Java's are.
#[test]
fn clauses_of_different_fields_are_refused() {
    let other = SpanNode::term("g", "a");
    assert!(SpanNode::near(vec![t("a"), other.clone()], 0, true).is_err());
    assert!(SpanNode::or(vec![t("a"), other.clone()]).is_err());
    assert!(SpanNode::not(t("a"), other.clone(), 0, 0).is_err());
    assert!(SpanNode::containing(t("a"), other.clone()).is_err());
    assert!(SpanNode::within(t("a"), other.clone()).is_err());
    assert!(SpanNode::near(Vec::new(), 0, true).is_ok());
    assert!(SpanNode::not(t("a"), t("b"), -5, -5).is_ok());
    // A masked clause reports the masking field.
    let masked = SpanNode::field_masking(other, "f");
    assert_eq!(masked.field(), Some("f"));
    assert!(SpanNode::near(vec![t("a"), masked], 0, true).is_ok());
    assert_eq!(
        SpanNode::Near {
            clauses: Vec::new(),
            slop: 0,
            in_order: true
        }
        .field(),
        None
    );
}

/// A multi-term wrapper anywhere in the tree asks for the searcher's
/// rewrite; a query of the core span queries converts as it is.
#[test]
fn rewrite_needs_and_conversions() {
    let prefix = SpanNode::multi_term(MultiTermQuery::new(
        MultiTermSource::Prefix(PrefixQuery::new("f", "ap")),
        RewriteMethod::default(),
    ));
    assert!(prefix.needs_rewrite());
    assert!(SpanNode::first(prefix.clone(), 2).needs_rewrite());
    assert!(SpanNode::not(t("a"), prefix.clone(), 0, 0)
        .unwrap()
        .needs_rewrite());
    let check = SpanNode::PayloadCheck(Box::new(payloads::SpanPayloadCheckQuery::new(
        prefix.clone(),
        Vec::new(),
    )));
    assert!(check.needs_rewrite());
    assert!(!SpanNode::near(vec![t("a"), t("b")], 1, false)
        .unwrap()
        .needs_rewrite());
    assert_eq!(check.field(), Some("f"));

    let core = SpanQuery::span_near(
        [
            SpanQuery::span_term("f", "a"),
            SpanQuery::span_or([SpanQuery::span_term("f", "b")]),
        ],
        3,
        false,
    );
    assert_eq!(
        SpanNode::from(&core),
        SpanNode::Near {
            clauses: vec![
                t("a"),
                SpanNode::Or {
                    clauses: vec![t("b")]
                }
            ],
            slop: 3,
            in_order: false,
        }
    );
    let clause = crate::query::Clause::from(t("a"));
    assert!(matches!(clause, crate::query::Clause::Extended(_)));
}

/// The statistics a weight takes: a not query's include side only; a
/// containment's both sides; a masked query's own; the statistics pass reads
/// the exclude side too.
#[test]
fn weight_terms_follow_extract_term_states() {
    let q = SpanNode::not(SpanNode::containing(t("a"), t("b")).unwrap(), t("c"), 0, 0).unwrap();
    let mut w = Vec::new();
    weight_terms(&q, &mut w);
    let names: Vec<&[u8]> = w.iter().map(|(_, t)| t.as_slice()).collect();
    assert_eq!(names, [b"a".as_slice(), b"b"]);
    let mut all = Vec::new();
    all_terms(&q, &mut all);
    assert_eq!(all.len(), 3);
    let masked = SpanNode::field_masking(SpanNode::term("g", "x"), "f");
    assert_eq!(weight_query(&masked), &SpanNode::term("g", "x"));
    let mut m = Vec::new();
    weight_terms(&masked, &mut m);
    assert_eq!(m, [("g".to_string(), b"x".to_vec())]);
}

fn fixture() -> crate::directory_reader::DirectoryReader {
    let dir = std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/data/spans/index"
    ));
    crate::directory_reader::DirectoryReader::open(&lucene_store::FsDirectory::open(dir)).unwrap()
}

fn leaf<'a>(seg: &crate::multi_segment::OpenSegment<'a>) -> LeafContext<'a> {
    LeafContext {
        fields: seg.fields,
        doc_in: seg.doc_in,
        pos_in: seg.pos_in,
        pay_in: seg.pay_in,
        live_docs: seg.live_docs,
        points: None,
        norms: None,
        global: None,
        max_doc: seg.max_doc,
        cache: None,
        reader: None,
        similarity: None,
    }
}

/// Every span of every document: `(doc, start, end, width)`.
fn walk(spans: &mut dyn Spans) -> Vec<(i32, i32, i32, i32)> {
    let mut out = Vec::new();
    while spans.next_doc().unwrap() != NO_MORE_DOCS {
        if !spans.matches().unwrap() {
            continue;
        }
        assert_eq!((spans.start_position(), spans.end_position()), (-1, -1));
        while spans.next_start_position().unwrap() != NO_MORE_POSITIONS {
            out.push((
                spans.doc_id(),
                spans.start_position(),
                spans.end_position(),
                spans.width(),
            ));
        }
        assert_eq!(spans.start_position(), NO_MORE_POSITIONS);
        assert_eq!(spans.end_position(), NO_MORE_POSITIONS);
    }
    out
}

/// Counts the leaves a spans collects.
#[derive(Default)]
struct Leaves(Vec<(String, i32, Option<Vec<u8>>)>);

impl SpanCollector for Leaves {
    fn collect_leaf(&mut self, leaf: &mut TermSpans<'_>, position: i32) -> Result<()> {
        let payload = leaf.payload()?.map(<[u8]>::to_vec);
        self.0.push((
            String::from_utf8_lossy(&leaf.term.1).into_owned(),
            position,
            payload,
        ));
        Ok(())
    }
    fn reset(&mut self) {
        self.0.clear();
    }
}

/// The spans' own contract, walked directly: positions `-1` before a
/// document's first span and `NO_MORE_POSITIONS` after its last, for the
/// spans a scorer only ever reads through its frequency (containment and
/// payload spans nested, payload spans at the top); collection; the
/// refusals.
#[test]
fn spans_walk_and_collect_by_their_contract() {
    let reader = fixture();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let body = |w: &str| SpanNode::term("body", w);
    // A containment's spans are its source's.
    let near = SpanNode::near(vec![body("apple"), body("cat")], 4, true).unwrap();
    let containing = SpanNode::containing(near.clone(), body("bank")).unwrap();
    // The segment the containment matches in.
    let ctx = segments
        .iter()
        .map(leaf)
        .find(|ctx| {
            spans_with(ctx, &containing, false)
                .unwrap()
                .is_some_and(|mut c| !walk(&mut c).is_empty())
        })
        .expect("a segment with a containing span");
    let mut c = spans_with(&ctx, &containing, false).unwrap().unwrap();
    let spans = walk(&mut c);
    let mut b = spans_with(&ctx, &near, false).unwrap().unwrap();
    let bigs = walk(&mut b);
    assert!(spans.iter().all(|s| bigs.contains(s)), "{spans:?} {bigs:?}");
    let mut w = spans_with(
        &ctx,
        &SpanNode::within(near.clone(), body("bank")).unwrap(),
        false,
    )
    .unwrap()
    .unwrap();
    let littles = walk(&mut w);
    assert!(littles.iter().all(|&(_, s, e, wd)| e == s + 1 && wd == 0));
    // Collected: the big spans' terms, then the little one's.
    let mut c = spans_with(&ctx, &containing, false).unwrap().unwrap();
    let mut leaves = Leaves::default();
    while c.next_doc().unwrap() != NO_MORE_DOCS {
        if c.matches().unwrap() {
            c.next_start_position().unwrap();
            c.collect(&mut leaves).unwrap();
            break;
        }
    }
    let names: Vec<&str> = leaves.0.iter().map(|(t, _, _)| t.as_str()).collect();
    assert_eq!(names, ["apple", "cat", "bank"]);

    // A payload score query's spans at the top: the inner's, collected
    // with payloads.
    let pay = SpanNode::term("pay", "apple");
    let inner = spans_with(&ctx, &pay, true).unwrap().unwrap();
    let mut p = payloads::PayloadSpans::new(
        inner,
        payloads::PayloadFunction::Sum,
        payloads::PayloadDecoder::Float,
    );
    assert!(p.two_phase());
    assert!(p.match_cost() > 0.0 && p.cost() > 0);
    let walked = walk(&mut p);
    let mut plain = spans_with(&ctx, &pay, false).unwrap().unwrap();
    assert_eq!(walked, walk(&mut plain));
    let inner = spans_with(&ctx, &pay, true).unwrap().unwrap();
    let mut p = payloads::PayloadSpans::new(
        inner,
        payloads::PayloadFunction::Max,
        payloads::PayloadDecoder::Float,
    );
    p.next_doc().unwrap();
    assert!(p.matches().unwrap());
    p.next_start_position().unwrap();
    let mut leaves = Leaves::default();
    p.collect(&mut leaves).unwrap();
    assert_eq!(leaves.0.len(), 1);
    assert_eq!(leaves.0[0].0, "apple");

    // The pulsed singleton's payloads come from its decoded posting.
    let zeta = SpanNode::term("pay", "zeta");
    let mut z = None;
    for seg in &segments {
        let ctx = leaf(seg);
        if let Some(s) = spans_with(&ctx, &zeta, true).unwrap() {
            z = Some((ctx, s));
        }
    }
    let (_, mut z) = z.expect("zeta is in one segment");
    z.next_doc().unwrap();
    z.next_start_position().unwrap();
    let mut leaves = Leaves::default();
    z.collect(&mut leaves).unwrap();
    assert_eq!(leaves.0.len(), 1);

    // Refusals: a field without positions, one near clause, an unrewritten
    // wrapper.
    assert!(segments.iter().map(leaf).any(|ctx| matches!(
        spans_with(&ctx, &SpanNode::term("id", "d1"), false),
        Err(Error::IllegalState(_))
    )));
    let one = SpanNode::Near {
        clauses: vec![body("apple")],
        slop: 0,
        in_order: true,
    };
    assert!(matches!(
        spans_with(&ctx, &one, false),
        Err(Error::IllegalArgument(_))
    ));
    let prefix = SpanNode::multi_term(MultiTermQuery::new(
        MultiTermSource::Prefix(PrefixQuery::new("body", "ap")),
        RewriteMethod::default(),
    ));
    assert!(matches!(
        spans_with(&ctx, &prefix, false),
        Err(Error::IllegalArgument(_))
    ));
    let mut none = Vec::new();
    weight_terms(&prefix, &mut none);
    assert!(none.is_empty());
}

/// Searched through the searcher: a multi-term wrapper rewritten anywhere
/// in the tree, every wrapper kind; a top-terms rewrite keeps its size; a
/// filter clause scores nothing; another similarity names itself.
#[test]
fn searched_rewritten_and_explained() {
    use crate::extended_query::TermRangeQuery;
    use crate::query::{BooleanQuery, Clause, RegexpQuery, WildcardQuery};
    let reader = fixture();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let mut searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let prefix = |p: &str| {
        SpanNode::multi_term(MultiTermQuery::new(
            MultiTermSource::Prefix(PrefixQuery::new("body", p)),
            RewriteMethod::default(),
        ))
    };
    let wrapped = [
        SpanNode::first(prefix("ap"), 4),
        SpanNode::position_range(prefix("ap"), 1, 5),
        SpanNode::not(prefix("ba"), SpanNode::term("body", "x"), 0, 0).unwrap(),
        SpanNode::containing(prefix("ap"), prefix("ap")).unwrap(),
        SpanNode::within(prefix("ap"), prefix("ap")).unwrap(),
        SpanNode::field_masking(prefix("ap"), "body"),
        SpanNode::or(vec![prefix("ap"), prefix("ca")]).unwrap(),
        SpanNode::PayloadCheck(Box::new(payloads::SpanPayloadCheckQuery::new(
            prefix("ap"),
            vec![None],
        ))),
        SpanNode::PayloadScore(Box::new(payloads::PayloadScoreQuery::new(
            prefix("ap"),
            payloads::PayloadFunction::Sum,
            payloads::PayloadDecoder::Float,
            false,
        ))),
    ];
    for q in wrapped {
        assert!(q.needs_rewrite());
        let r = q.rewrite(&searcher).unwrap();
        assert!(!r.needs_rewrite(), "{r}");
        let bq = BooleanQuery {
            must: vec![Clause::from(q.clone())],
            ..Default::default()
        };
        searcher.search(&bq, 5).unwrap();
    }
    let top = SpanNode::multi_term(MultiTermQuery::new(
        MultiTermSource::Prefix(PrefixQuery::new("body", "ap")),
        RewriteMethod::TopTermsBoostOnlyBoolean(1),
    ));
    let SpanNode::Or { clauses } = top.rewrite(&searcher).unwrap() else {
        panic!("a disjunction")
    };
    assert_eq!(clauses, [SpanNode::term("body", "ape")]);
    for source in [
        MultiTermSource::Wildcard(WildcardQuery::new("body", "ca?")),
        MultiTermSource::Regexp(RegexpQuery::new("body", "ca.")),
        MultiTermSource::TermRange(TermRangeQuery::new(
            "body",
            Some(b"*".to_vec()),
            None,
            true,
            false,
        )),
    ] {
        let q = SpanNode::multi_term(MultiTermQuery::new(source, RewriteMethod::default()));
        assert!(
            q.to_string().starts_with("SpanMultiTermQueryWrapper(body:"),
            "{q}"
        );
    }
    assert_eq!(
        multi_term_string(&MultiTermSource::TermRange(TermRangeQuery::new(
            "body",
            Some(b"*".to_vec()),
            None,
            true,
            false
        ))),
        "body:[\\* TO *}"
    );

    // An `INT` comparison of one-byte payloads is refused; more collected
    // terms than payloads to match is no match.
    let check = |inner: SpanNode, kind, pays: Vec<Option<Vec<u8>>>| BooleanQuery {
        must: vec![Clause::from(SpanNode::PayloadCheck(Box::new(
            payloads::SpanPayloadCheckQuery::with(inner, pays, kind, payloads::MatchOperation::Gt),
        )))],
        ..Default::default()
    };
    let short = check(
        SpanNode::term("pay", "apple"),
        payloads::PayloadType::Int,
        vec![Some(0i32.to_be_bytes().to_vec())],
    );
    assert!(matches!(
        searcher.search(&short, 5),
        Err(Error::IllegalArgument(_))
    ));
    let pair = SpanNode::near(
        vec![
            SpanNode::term("pay", "apple"),
            SpanNode::term("pay", "bank"),
        ],
        3,
        false,
    )
    .unwrap();
    let fewer = check(pair, payloads::PayloadType::String, vec![Some(vec![0])]);
    assert_eq!(searcher.search(&fewer, 5).unwrap().total_hits.value, 0);

    // A filter scores nothing: only the optional term's score is left.
    let near = SpanNode::near(
        vec![
            SpanNode::term("body", "apple"),
            SpanNode::term("body", "bank"),
        ],
        2,
        false,
    )
    .unwrap();
    let filtered = BooleanQuery {
        filter: vec![Clause::from(near.clone())],
        ..Default::default()
    };
    let td = searcher.search(&filtered, 50).unwrap();
    assert!(!td.score_docs.is_empty());
    assert!(td.score_docs.iter().all(|d| d.score == 0.0));

    // Another similarity: its scores, its name, no breakdown.
    let classic = crate::similarities::ClassicSimilarity::default();
    searcher.set_similarity(&classic);
    let scored = BooleanQuery {
        must: vec![Clause::from(near)],
        ..Default::default()
    };
    let td = searcher.search(&scored, 1).unwrap();
    let doc = td.score_docs[0].doc;
    let e = searcher.explain(&scored, doc).unwrap();
    assert_eq!(e.value, td.score_docs[0].score);
    assert!(
        e.description.ends_with("[ClassicSimilarity], result of:"),
        "{}",
        e.description
    );
    assert!(e.details.is_empty());

    // A phrase explains `TFIDFScorer`'s breakdown, its value the score
    // (`GenTestFrameworkSearch`'s Classic `phrase`/`phrase_sloppy` rows).
    let phrase = BooleanQuery {
        must: vec![Clause::Phrase(
            crate::query::PhraseQuery::new("body", ["apple", "bank"]).with_slop(3),
        )],
        ..Default::default()
    };
    let td = searcher.search(&phrase, 1).unwrap();
    let hit = &td.score_docs[0];
    let e = searcher.explain(&phrase, hit.doc).unwrap();
    assert_eq!(e.value, hit.score, "{e}");
    assert!(e.description.ends_with("[ClassicSimilarity], result of:"));
    let parts = &e.details[0].details;
    assert_eq!(
        (parts[0].description.as_str(), parts[0].details.len()),
        ("idf(), sum of:", 2),
        "{e}"
    );
    assert!(parts[1].description.starts_with("tf(freq="), "{e}");
    assert!(parts[1].details[0].description.starts_with("phraseFreq="));
    assert_eq!(parts[2].description, "fieldNorm");

    // A multi-phrase explains the score its scorer gives under the
    // searcher's similarity (`GenTestFrameworkSearch`'s Classic `mpq`).
    let multi = BooleanQuery {
        must: vec![Clause::MultiPhrase(
            crate::query::MultiPhraseQuery::new("body", [vec!["apple"], vec!["bank", "zzz"]])
                .with_slop(3),
        )],
        ..Default::default()
    };
    let td = searcher.search(&multi, 1).unwrap();
    let hit = &td.score_docs[0];
    let e = searcher.explain(&multi, hit.doc).unwrap();
    assert_eq!(e.value, hit.score, "{e}");
    assert!(e.description.ends_with("[ClassicSimilarity], result of:"));

    // `PhraseWeight.explain`'s two no-matches, on documents chosen for
    // them: one lacking `apple` (its approximation skips it, "no matching
    // terms") and one holding `apple` and `bank` where no `apple bank`
    // lines up within the slop (approximation lands, positions do not
    // match, "no matching phrase").
    let max_doc: i32 = segments.iter().map(|s| s.max_doc.unwrap()).sum();
    let all = usize::try_from(max_doc).unwrap();
    let docs_of = |q: &BooleanQuery| -> Vec<i32> {
        let mut d: Vec<i32> = searcher
            .search(q, all)
            .unwrap()
            .score_docs
            .iter()
            .map(|h| h.doc)
            .collect();
        d.sort_unstable();
        d
    };
    let term = |t: &str| Clause::Term(crate::query::TermQuery::new("body", t));
    let with_apple = docs_of(&BooleanQuery {
        must: vec![term("apple")],
        ..Default::default()
    });
    let with_both = docs_of(&BooleanQuery {
        must: vec![term("apple"), term("bank")],
        ..Default::default()
    });
    let phrase_hits = docs_of(&multi);
    let lacking = (0..max_doc)
        .find(|d| with_apple.binary_search(d).is_err())
        .expect("a document without apple");
    let e = searcher.explain(&multi, lacking).unwrap();
    let text = e.to_string();
    assert!(!e.matched && text.contains("no matching terms"), "{e}");
    assert!(!text.contains("no matching phrase"), "{e}");
    let misaligned = with_both
        .iter()
        .copied()
        .find(|d| phrase_hits.binary_search(d).is_err())
        .expect("a document with apple and bank not lined up");
    let e = searcher.explain(&multi, misaligned).unwrap();
    let text = e.to_string();
    assert!(!e.matched && text.contains("no matching phrase"), "{e}");
    assert!(!text.contains("no matching terms"), "{e}");
    let absent = BooleanQuery {
        must: vec![Clause::MultiPhrase(crate::query::MultiPhraseQuery::new(
            "body",
            [vec!["zzz"], vec!["yyy"]],
        ))],
        ..Default::default()
    };
    let e = searcher.explain(&absent, hit.doc).unwrap();
    assert!(
        !e.matched && e.to_string().contains("no matching terms"),
        "{e}"
    );
}

/// `SpanNearQuery.GapSpans`: positions without limit, skipped to a position
/// at once, and a gap and a no-match clause print and report their field.
#[test]
fn a_gap_spans_every_position_and_skips() {
    let mut g = GapSpans::new(2);
    assert_eq!(g.next_doc().unwrap(), 0);
    assert_eq!(g.next_start_position().unwrap(), 0);
    assert_eq!((g.start_position(), g.end_position(), g.width()), (0, 2, 2));
    assert_eq!(g.advance_position(7).unwrap(), 7);
    assert_eq!(g.end_position(), 9);
    assert_eq!(g.advance(5).unwrap(), 5);
    assert_eq!(g.start_position(), -1);
    assert!(g.matches().unwrap() && !g.two_phase());
    assert_eq!((g.cost(), g.match_cost()), (0, 0.0));
    let gap = SpanNode::gap("f", 3);
    let none = SpanNode::no_match("f");
    assert_eq!(gap.to_string(), "SpanGap(f:3)");
    assert_eq!(none.to_string(), "SpanMatchNoDocsQuery(f)");
    assert_eq!((gap.field(), none.field()), (Some("f"), Some("f")));
    assert_eq!((gap.term_count(), none.term_count()), (1, 1));
    let near = SpanNode::near(vec![t("a"), gap, t("b")], 0, true).unwrap();
    let mut terms = Vec::new();
    weight_terms(&near, &mut terms);
    assert_eq!(terms.len(), 2);
}

/// The searcher's rewrite counts the rewritten tree's terms as Java's
/// clause-count visitor does: wrappers that each fit can still expand past
/// the limit together.
#[test]
fn a_rewritten_tree_past_the_clause_limit_is_refused() {
    use crate::query::{BooleanQuery, Clause};
    let reader = fixture();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let prefix = SpanNode::multi_term(MultiTermQuery::new(
        MultiTermSource::Prefix(PrefixQuery::new("body", "ap")),
        RewriteMethod::TopTermsBoostOnlyBoolean(MAX_CLAUSE),
    ));
    let per = prefix.rewrite(&searcher).unwrap().term_count();
    assert!(per >= 2, "the prefix expands to {per} terms");
    let copies = |n: usize| SpanNode::Or {
        clauses: vec![prefix.clone(); n],
    };
    let fits = MAX_CLAUSE / per;
    assert!(copies(fits).rewrite_checked(&searcher).is_ok());
    match copies(fits + 1).rewrite_checked(&searcher) {
        Err(Error::InvalidQuery(m)) => assert_eq!(m, TOO_MANY_NESTED_CLAUSES),
        other => panic!("{other:?}"),
    }
    // Through a search, the same refusal.
    let bq = BooleanQuery {
        must: vec![Clause::from(copies(fits + 1))],
        ..Default::default()
    };
    let e = searcher.search(&bq, 5).expect_err("refused");
    assert_eq!(e.to_string(), TOO_MANY_NESTED_CLAUSES);
}

const MAX_CLAUSE: usize = crate::extended_query::MAX_CLAUSE_COUNT;

/// Java's visitor checks the count before adding each leaf: one more than
/// the limit passes, two more are refused.
#[test]
fn a_span_tree_of_one_more_leaf_than_the_limit_passes_and_two_more_do_not() {
    let reader = fixture();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let or = |n: usize| SpanNode::Or {
        clauses: (0..n).map(|i| t(&format!("x{i}"))).collect(),
    };
    assert!(or(MAX_CLAUSE + 1).rewrite_checked(&searcher).is_ok());
    match or(MAX_CLAUSE + 2).rewrite_checked(&searcher) {
        Err(Error::InvalidQuery(m)) => assert_eq!(m, TOO_MANY_NESTED_CLAUSES),
        other => panic!("{other:?}"),
    }
    // The plain rewrite holds no count of its own for terms it was given.
    assert!(or(MAX_CLAUSE + 2).rewrite(&searcher).is_ok());
}

/// One document holding `n` distinct terms `p0000`, `p0001`, ... in `body`.
fn many_terms(
    n: usize,
) -> (
    lucene_store::byte_buffers_directory::ByteBuffersDirectory,
    crate::directory_reader::DirectoryReader,
) {
    use lucene_codecs::field_infos::{FieldInfo, IndexOptions};
    use lucene_index::index_writer::{
        ExplicitDocument, ExplicitFields, IndexWriter, InvertedField, InvertedTerm,
    };
    let dir = lucene_store::byte_buffers_directory::ByteBuffersDirectory::new();
    {
        let mut w = IndexWriter::open(
            &dir,
            Vec::new(),
            "Lucene104",
            lucene_index::merge_policy::upgrade::LATEST,
        )
        .unwrap();
        w.set_use_compound_file(false);
        w.enable_explicit_documents().unwrap();
        w.register_field(
            FieldInfo::new("body", 0).with_index_options(IndexOptions::DocsAndFreqsAndPositions),
        )
        .unwrap();
        let terms = (0..n)
            .map(|i| InvertedTerm {
                term: format!("p{i:04}").into_bytes(),
                freq: 1,
                // ARITH: i < n, a few thousand at most.
                positions: vec![i32::try_from(i).unwrap()],
                offsets: Vec::new(),
                payloads: Vec::new(),
            })
            .collect();
        let doc = ExplicitDocument {
            stored: Vec::new(),
            fields: ExplicitFields {
                inverted: vec![InvertedField {
                    field_number: 0,
                    terms,
                    norm: Some(1),
                }],
                ..ExplicitFields::default()
            },
        };
        w.add_explicit_documents(vec![doc]).unwrap();
        w.commit().unwrap();
    }
    let reader = crate::directory_reader::DirectoryReader::open(&dir).unwrap();
    (dir, reader)
}

/// A wrapper with no top-terms size stops expanding at the visitor's count,
/// with its message, for every caller of `rewrite`, and a search reports the
/// same refusal.
#[test]
fn an_unbounded_wrapper_stops_at_the_visitor_count() {
    use crate::query::{BooleanQuery, Clause};
    let prefix = SpanNode::multi_term(MultiTermQuery::new(
        MultiTermSource::Prefix(PrefixQuery::new("body", "p")),
        RewriteMethod::ScoringBoolean,
    ));
    for (n, passes) in [(MAX_CLAUSE + 1, true), (MAX_CLAUSE + 2, false)] {
        let (_dir, reader) = many_terms(n);
        let opened = reader.open_segments().unwrap();
        let segments = opened.as_open_segments();
        let norms = vec![None; segments.len()];
        let searcher = IndexSearcher::new(&segments, &norms).unwrap();
        let rewritten = prefix.rewrite(&searcher);
        let bq = BooleanQuery {
            must: vec![Clause::from(prefix.clone())],
            ..Default::default()
        };
        let searched = searcher.search(&bq, 5);
        if passes {
            assert_eq!(rewritten.unwrap().term_count(), n);
            assert_eq!(searched.unwrap().total_hits.value, 1);
        } else {
            match rewritten {
                Err(Error::InvalidQuery(m)) => assert_eq!(m, TOO_MANY_NESTED_CLAUSES),
                other => panic!("{other:?}"),
            }
            assert_eq!(
                searched.expect_err("refused").to_string(),
                TOO_MANY_NESTED_CLAUSES
            );
        }
    }
}

/// The count runs over the whole tree as wrappers expand: two that fit
/// alone are refused together before the second holds every term.
#[test]
fn the_expansion_count_runs_over_the_whole_tree() {
    let wrapper = |prefix: &str| {
        SpanNode::multi_term(MultiTermQuery::new(
            MultiTermSource::Prefix(PrefixQuery::new("body", prefix)),
            RewriteMethod::ScoringBoolean,
        ))
    };
    // `p0` matches p0000..p0999 and `p10` p1000..p1099.
    let (_dir, reader) = many_terms(1100);
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    assert_eq!(wrapper("p0").rewrite(&searcher).unwrap().term_count(), 1000);
    assert_eq!(wrapper("p10").rewrite(&searcher).unwrap().term_count(), 100);
    let both = SpanNode::Or {
        clauses: vec![wrapper("p0"), wrapper("p10")],
    };
    match both.rewrite(&searcher) {
        Err(Error::InvalidQuery(m)) => assert_eq!(m, TOO_MANY_NESTED_CLAUSES),
        other => panic!("{other:?}"),
    }
    // The boundary across wrappers: 1,000 + 10 + 10 + five single terms is
    // 1,025 and passes; one more single term is refused.
    let tree = |last: usize| SpanNode::Or {
        clauses: ["p0", "p100", "p101"]
            .into_iter()
            .map(String::from)
            .chain((1020..last).map(|i| format!("p{i}")))
            .map(|p| wrapper(&p))
            .collect(),
    };
    assert_eq!(tree(1025).rewrite(&searcher).unwrap().term_count(), 1025);
    match tree(1026).rewrite(&searcher) {
        Err(Error::InvalidQuery(m)) => assert_eq!(m, TOO_MANY_NESTED_CLAUSES),
        other => panic!("{other:?}"),
    }
    // A top-terms wrapper counts only the terms it keeps.
    let top = SpanNode::multi_term(MultiTermQuery::new(
        MultiTermSource::Prefix(PrefixQuery::new("body", "p")),
        RewriteMethod::TopTermsBoostOnlyBoolean(5),
    ));
    let mixed = SpanNode::Or {
        clauses: vec![top, wrapper("p0"), wrapper("p100"), wrapper("p101")],
    };
    assert_eq!(mixed.rewrite(&searcher).unwrap().term_count(), 1025);
}

/// The searcher rewrites a span wrapper held by a `FunctionScoreQuery` or
/// a `ToParentBlockJoinQuery`, as their `rewrite` rewrites what they wrap.
#[test]
fn a_wrapped_span_wrapper_is_rewritten_by_the_searcher() {
    use crate::join::{QueryBitSetProducer, ScoreMode, ToParentBlockJoinQuery};
    use crate::query::{BooleanQuery, Clause, TermQuery};
    let reader = fixture();
    let opened = reader.open_segments().unwrap();
    let segments = opened.as_open_segments();
    let norms = vec![None; segments.len()];
    let searcher = IndexSearcher::new(&segments, &norms).unwrap();
    let prefix = || {
        Clause::from(SpanNode::multi_term(MultiTermQuery::new(
            MultiTermSource::Prefix(PrefixQuery::new("body", "ap")),
            RewriteMethod::ScoringBoolean,
        )))
    };
    let alone = BooleanQuery {
        must: vec![prefix()],
        ..Default::default()
    };
    let hits = searcher.search(&alone, 100).unwrap().total_hits.value;
    assert!(hits > 0);
    let scored = BooleanQuery {
        must: vec![Clause::from(crate::function::FunctionScoreQuery::new(
            prefix(),
            crate::values_source::constant(1.0),
        ))],
        ..Default::default()
    };
    assert_eq!(
        searcher.search(&scored, 100).unwrap().total_hits.value,
        hits
    );
    // No parents: nothing to join to, but the child is rewritten.
    let parents = std::sync::Arc::new(QueryBitSetProducer::new(BooleanQuery {
        must: vec![Clause::Term(TermQuery::new("no_such_field", "x"))],
        ..Default::default()
    }));
    let joined = BooleanQuery {
        must: vec![ToParentBlockJoinQuery::new(prefix(), parents, ScoreMode::Max).into()],
        ..Default::default()
    };
    assert_eq!(searcher.search(&joined, 100).unwrap().total_hits.value, 0);
}
