//! Script execution over the Java-written ScoreCorpus and GeoPoints segments.
#![allow(clippy::arithmetic_side_effects)]

use super::*;
use crate::writer_blob::test_support::Blob;
use lucene_aggs::bucket_aggs::ScriptValuesSource;
use lucene_search::directory_reader::DirectoryReader;
use lucene_search::values_source::{ConstantDoubleValues, EmptyDoubleValues};
use lucene_util::numeric_utils::double_to_sortable_long;

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/data")
        .join(name)
}

fn index(name: &str) -> DirectoryReader {
    let path = fixture(name).join("index");
    DirectoryReader::open(&lucene_store::FsDirectory::open(&path)).unwrap()
}

fn spec_blob(context: u8, script: &[u8], fields: &[(&str, u8)]) -> Blob {
    let mut blob = Blob::default()
        .u8(context)
        .bytes(script)
        .bytes(&ir::encode_constant(&ir::Constant::Map(vec![])))
        .bytes(b"products")
        .i32(3)
        .i32(17)
        .i32(fields.len() as i32);
    for &(name, kind) in fields {
        blob = blob.bytes(name.as_bytes()).bytes(name.as_bytes()).u8(kind);
    }
    blob
}

fn expression(
    context: u8,
    source: &str,
    fields: &[(&str, u8)],
    bindings: &[(&str, Blob)],
) -> Vec<u8> {
    let mut blob =
        spec_blob(context | EXPR_SCRIPT, source.as_bytes(), fields).i32(bindings.len() as i32);
    for (name, binding) in bindings {
        blob = blob.bytes(name.as_bytes());
        blob.0.extend_from_slice(&binding.0);
    }
    blob.0
}

fn field(kind: u8, id: i32) -> Blob {
    Blob::default().u8(kind).i32(id)
}

fn leaf<'a>(reader: &'a DirectoryReader, blob: &[u8]) -> ScriptScores<'a> {
    let spec = decode_spec(&mut Cursor::new(blob)).unwrap();
    spec.check().unwrap();
    scripts(
        &Arc::new(spec),
        &reader.segment_readers()[0],
        Leaf::Ord(0),
        None,
    )
    .unwrap()
}

#[test]
fn a_wide_expression_reads_the_same_columns_in_scalar_and_batch_execution() {
    let reader = index("painless-score");
    let blob = expression(
        1,
        "_score + offset + lo + hi + avg + median + total + count + absent + year + day",
        &[("vals", 0), ("price", 1), ("d", 6)],
        &[
            ("_score", Blob::default().u8(0)),
            ("offset", Blob::default().u8(1).i64(0.5f64.to_bits() as i64)),
            ("lo", field(2, 0).u8(0).u8(0)),
            ("hi", field(2, 0).u8(0).u8(1)),
            ("avg", field(2, 0).u8(0).u8(2)),
            ("median", field(2, 0).u8(0).u8(3)),
            ("total", field(2, 0).u8(0).u8(4)),
            ("count", field(4, 0)),
            ("absent", field(3, 1)),
            ("year", field(5, 2).u8(0).u8(1)),
            ("day", field(6, 2).u8(0).u8(3)),
        ],
    );
    // ScoreCorpus docs 0 and 1 contain [0,0,100] and [1,3,99]. Only
    // doc 0 lacks a price. The dates are January 1 and 2 of 2024.
    let expected = [
        2.0 + 0.5 + 100.0 + 100.0 / 3.0 + 100.0 + 3.0 + 1.0 + 2024.0 + 1.0,
        4.0 + 0.5 + 1.0 + 99.0 + 103.0 / 3.0 + 3.0 + 103.0 + 3.0 + 2024.0 + 2.0,
    ];
    let mut scalar = leaf(&reader, &blob);
    for (doc, score) in [2.0, 4.0].into_iter().enumerate() {
        scalar.env.doc = doc as i32;
        scalar.env.score = score;
        assert!((scalar.run_value().unwrap() - expected[doc]).abs() < 1e-9);
    }
    let mut batch = leaf(&reader, &blob);
    let mut out = [-1.0; 3];
    let mut has = [false; 3];
    batch
        .fill_batch(&[0, 1], &[2.0, 4.0], &mut out, &mut has)
        .unwrap();
    assert_eq!(
        out,
        [
            f64::from(expected[0] as f32),
            f64::from(expected[1] as f32),
            -1.0
        ]
    );
    assert_eq!(has, [true, true, false]);
}

#[test]
fn geo_expressions_distinguish_missing_points_from_the_first_decoded_pair() {
    let reader = index("geo_points");
    let blob = expression(
        3,
        "lat + lon + present",
        &[("ll", 0)],
        &[
            ("lat", field(7, 0)),
            ("lon", field(8, 0)),
            ("present", field(9, 0)),
        ],
    );
    let mut s = leaf(&reader, &blob);
    s.env.doc = 0;
    // geo_points/docs.tsv, allowing one encoding step per coordinate.
    let expected = -59.66151881126743 + 125.83086063444182 + 1.0;
    assert!((s.run_value().unwrap() - expected).abs() < 2e-7);
    s.env.doc = 1;
    assert_eq!(s.run_value().unwrap(), 0.0);
}

#[test]
fn expression_scores_use_the_scorer_only_in_the_score_context() {
    let reader = index("painless-score");
    let segment = &reader.segment_readers()[0];
    let ctx = ValuesContext::for_reader(segment);
    let blob = |kind| {
        expression(
            kind,
            "_score - 1",
            &[],
            &[("_score", Blob::default().u8(0))],
        )
    };
    let score = PainlessScoreSource(Arc::new(decode_spec(&mut Cursor::new(&blob(1))).unwrap()));
    let mut values = score
        .get_values(&ctx, 0, Some(Box::new(ConstantDoubleValues(3.5))))
        .unwrap();
    assert!(values.advance_exact(0).unwrap());
    assert_eq!(values.double_value().unwrap(), 2.5);
    let mut missing = score
        .get_values(&ctx, 0, Some(Box::new(EmptyDoubleValues)))
        .unwrap();
    assert!(missing
        .advance_exact(2)
        .unwrap_err()
        .to_string()
        .contains("invalid score [-1.0] for doc [2]"));
    let err = values
        .fill_batch(&[1, 3], &[10.0, 0.0], &mut [0.0; 2], &mut [false; 2])
        .unwrap_err();
    assert!(err.to_string().contains("invalid score [-1.0] for doc [3]"));
    let sort = PainlessSort::decode(&mut Cursor::new(&blob(4))).unwrap();
    let cmp = sort.new_comparator("score", 1, false);
    assert!(cmp.reads_unscored_scorer());
    let mut key = cmp
        .leaf(LeafCtx {
            reader: segment,
            doc_base: 0,
            terms: None,
        })
        .unwrap();
    let v = key.value(0, 3.5).unwrap();
    assert_eq!(v, SortValue::Long(double_to_sortable_long(-1.0)));
    assert_eq!(
        cmp.compare_values(&v, &SortValue::Long(0)),
        std::cmp::Ordering::Less
    );
    assert_eq!(sort.value_string(double_to_sortable_long(-1.0)), "-1.0");
}

#[test]
fn expression_aggregation_reuses_the_first_input_only_within_one_document() {
    let reader = index("painless-score");
    let blob = expression(
        5,
        "_value * 2 + 1",
        &[],
        &[("_value", Blob::default().u8(10))],
    );
    let agg = PainlessAggValues::decode(&mut Cursor::new(&blob), false, None).unwrap();
    let mut values = agg.open(&reader.segment_readers()[0]).unwrap();
    let mut out = vec![13];
    values.values(0, &mut out).unwrap();
    values.mapped(1, &[2.0, 7.0], &mut out).unwrap();
    values.mapped(2, &[], &mut out).unwrap();
    values.mapped(3, &[-3.0], &mut out).unwrap();
    assert_eq!(
        out,
        [
            13,
            double_to_sortable_long(1.0),
            double_to_sortable_long(5.0),
            double_to_sortable_long(5.0),
            double_to_sortable_long(-5.0)
        ]
    );
    let blob = expression(5, "x", &[("likes", 0)], &[("x", field(2, 0).u8(0).u8(0))]);
    let agg = PainlessAggValues::decode(&mut Cursor::new(&blob), true, None).unwrap();
    let mut values = agg.open(&reader.segment_readers()[0]).unwrap();
    let mut bits = [0; 2];
    let mut vals = [-1; 65];
    assert!(values.fill_docs(1, &[1, 65], &mut vals, &mut bits).unwrap());
    assert_eq!(bits, [1, 1]);
    assert_eq!((vals[0], vals[1], vals[64]), (919, -1, 735));
}

#[test]
fn script_contexts_reject_other_nodes_before_a_leaf_is_opened() {
    let score = spec_blob(SOURCE_SCRIPT, b"1.0", &[]);
    let filter = spec_blob(SOURCE_SCRIPT | 2, b"true", &[]);
    let mut sub = vec![crate::query_blob::NODE_MATCH_ALL];
    sub.extend_from_slice(&filter.0);
    assert!(decode(&mut Cursor::new(&sub), 0, &mut 0).is_err());
    assert!(decode_filter(&mut Cursor::new(&score.0)).is_err());
    assert!(ScriptFunction::decode(&mut Cursor::new(&filter.0)).is_err());
    assert!(PainlessSort::decode(&mut Cursor::new(&score.0)).is_err());
    assert!(PainlessAggValues::decode(&mut Cursor::new(&score.0), false, None).is_err());
    assert!(PainlessMinimum::decode(&mut Cursor::new(&score.0)).is_err());
    assert!(PainlessInterval::decode(&mut Cursor::new(&score.0)).is_err());
    for weight in [false, true] {
        assert!(similarity_spec(&mut Cursor::new(&score.0), weight).is_err());
    }
    let invalid_contexts = [
        10,
        SOURCE_SCRIPT | JS_SCRIPT,
        SOURCE_SCRIPT | EXPR_SCRIPT,
        JS_SCRIPT | EXPR_SCRIPT,
    ];
    for context in invalid_contexts {
        assert_eq!(
            decode_spec(&mut Cursor::new(&[context])).unwrap_err(),
            Status::InvalidArgument
        );
    }
    let invalid_field = spec_blob(SOURCE_SCRIPT, b"1.0", &[("f", 8)]);
    assert_eq!(
        check(&invalid_field.0).unwrap_err(),
        Status::InvalidArgument
    );
    let mut trailing = score.0;
    trailing.push(0);
    assert_eq!(check(&trailing).unwrap_err(), Status::InvalidArgument);
}

#[test]
fn expressions_and_javascript_are_refused_in_painless_only_contexts() {
    for kind in [7, 8, 9] {
        let expr = expression(kind, "1", &[], &[]);
        assert!(check(&expr).unwrap().unwrap().contains("expressions run"));
        let js = spec_blob(JS_SCRIPT | kind, b"1", &[]).i32(1000).i32(64);
        assert!(check(&js.0).unwrap().unwrap().contains("js scripts run"));
        if kind == 7 {
            assert!(PainlessInterval::decode(&mut Cursor::new(&expr)).is_err());
            let fields = expression(kind, "x", &[("f", 0)], &[("x", field(3, 0))]);
            assert!(PainlessInterval::decode(&mut Cursor::new(&fields)).is_err());
        } else {
            assert!(similarity_spec(&mut Cursor::new(&expr), kind == 9).is_err());
            let fields = expression(kind, "x", &[("f", 0)], &[("x", field(3, 0))]);
            assert!(similarity_spec(&mut Cursor::new(&fields), kind == 9).is_err());
        }
    }
    let js = spec_blob(JS_SCRIPT, b"1", &[]).i32(0).i32(64);
    assert_eq!(check(&js.0).unwrap_err(), Status::InvalidArgument);
    let bad_weight = Blob::default().u8(0).u8(1).bytes(b"sim").u8(2);
    assert_eq!(
        ScriptedSimilarity::decode(&mut Cursor::new(&bad_weight.0)).unwrap_err(),
        Status::InvalidArgument
    );
}

#[test]
fn date_and_keyword_views_respect_their_different_index_bounds() {
    let reader = index("painless-score");
    let blob = spec_blob(
        SOURCE_SCRIPT,
        b"1.0",
        &[
            ("d", 6),
            ("tag", 5),
            ("vals", 0),
            ("price", 1),
            ("absent", 255),
            ("flag", 4),
        ],
    );
    let mut s = leaf(&reader, &blob.0);
    let env = &mut s.env;
    env.doc = 0;
    assert_eq!(
        env.boxed_item(0, -1).unwrap_err().class(),
        "java.lang.ArrayIndexOutOfBoundsException"
    );
    for (field, kind) in [(0, DocKind::Dates), (5, DocKind::Booleans)] {
        let view = env.view(field).unwrap();
        let values = lucene_painless::object::downcast::<DocValues>(&view).unwrap();
        assert_eq!(values.kind, kind);
        assert_eq!(values.items.len(), 1);
        if kind == DocKind::Dates {
            assert!(values.stale.is_empty());
        } else {
            assert!(matches!(values.items[0], Value::Bool(true)));
        }
    }
    let e = env.boxed_item(0, 1).unwrap_err();
    assert_eq!(e.class(), "java.lang.IndexOutOfBoundsException");
    assert_eq!(
        e.message().unwrap(),
        "attempted to fetch the [1] date when there are only [1] dates."
    );
    assert_eq!(env.boxed_item(1, 1).unwrap().java_to_string(), "tag2");
    assert_eq!(env.boxed_item(1, 2).unwrap().java_to_string(), "");
    assert_eq!(
        env.item(2, -1).unwrap_err().class(),
        "java.lang.ArrayIndexOutOfBoundsException"
    );
    assert_eq!(
        env.item(3, 0).unwrap_err().class(),
        "java.lang.IllegalStateException"
    );
    assert!(!env.doc_contains("absent").unwrap());
    assert_eq!(
        env.kind(4).unwrap_err().class(),
        "java.lang.IllegalArgumentException"
    );
    assert!(env.doc_contains("undeclared").is_err());
    assert!(env.doc_values("undeclared").is_err());
    assert!(env.score().is_err());
    assert!(env.scores(&mut [0]).is_err());
    env.doc = 1;
    assert_eq!(env.doc_count(1).unwrap(), 1);
    // Java reuses the keyword array, leaving the old second slot accessible.
    assert_eq!(env.boxed_item(1, 1).unwrap().java_to_string(), "tag2");
    assert_eq!(
        env.doc_at(2, DocAccess::Flip, -1).unwrap().java_to_string(),
        "2"
    );
    assert_eq!(
        env.doc_at(2, DocAccess::Flip, 1).unwrap().java_to_string(),
        "1"
    );
    assert_eq!(env.doc_double(3, 0).unwrap(), 2.25);
}

#[test]
fn batch_columns_restore_scalar_cursors_and_refresh_for_the_next_epoch() {
    let reader = index("painless-score");
    let blob = spec_blob(
        SOURCE_SCRIPT,
        b"1.0",
        &[("vals", 0), ("tag", 5), ("missing", 0), ("likes", 5)],
    );
    let mut s = leaf(&reader, &blob.0);
    let env = &mut s.env;
    env.doc = 0;
    env.epoch = 1;
    env.batch = vec![0, 1, 4];
    let vals = env.column(0).unwrap();
    assert_eq!(vals.counts, [3, 3, 3]);
    assert_eq!(vals.firsts, [0, 1, 4]);
    assert_eq!(env.column(1).unwrap().counts, [2, 1, 2]);
    assert_eq!(env.column(2).unwrap().counts, [0, 0, 0]);
    assert_eq!(env.doc, 0);
    env.doc = 5;
    assert_eq!(env.doc_long(0, 0).unwrap(), 5);
    assert_eq!(env.boxed_item(1, 0).unwrap().java_to_string(), "tag0");
    env.epoch = 2;
    env.batch = vec![6, 7];
    assert_eq!(env.column(0).unwrap().firsts, [6, 0]);
    assert_eq!(env.column(1).unwrap().counts, [1, 1]);
    // A stale keyword mapping over a numeric column must fail without
    // moving the scalar cursor to the first document of the failed batch.
    let err = env.read_column(3).unwrap_err().to_string();
    assert!(err.contains("likes"), "{err}");
    assert_eq!(env.doc, 5);
    env.doc = 8;
    assert_eq!(env.doc_long(0, 0).unwrap(), 3);
}

#[test]
fn unavailable_source_lookups_are_runtime_failures_even_inside_a_script() {
    let reader = index("painless-score");
    let blob = spec_blob(SOURCE_SCRIPT, b"1.0", &[]);
    let s = leaf(&reader, &blob.0);
    let Value::Map(m) = &s.env.params else {
        panic!("expected params")
    };
    let source = m.borrow().map.get(&Value::str("_source")).unwrap().clone();
    let Value::Object(obj) = &source else {
        panic!("expected a lookup")
    };
    assert!(obj.as_any().is::<Unavailable>());
    assert_eq!(
        obj.class_name(),
        "org.opensearch.search.lookup.SourceLookup"
    );
    let mut params = lucene_painless::vm::ParamsEnv {
        params: Value::Null,
    };
    let mut vm = Vm::new(s.prog.clone(), &mut params);
    for t in [
        obj.field(&mut vm, "name").unwrap().unwrap_err(),
        obj.call(&mut vm, &source, "get", &[Value::str("name")])
            .unwrap()
            .unwrap_err(),
        obj.iterate(&mut vm).unwrap().unwrap_err(),
    ] {
        assert_eq!(t.class(), lucene_painless::api::UNSUPPORTED);
        let err = interval_error(1, (1, 2, 0), 0, &t).to_string();
        assert!(err.contains("painless runtime:") && err.contains("SourceLookup"));
        assert!(!err.contains(SCRIPT_ERROR));
    }
}

// The source compiler only serves document contexts. Encode the JVM's PIR2
// for boolean execute(Interval interval) { return interval.gaps == 0; }.
fn gap_filter() -> Blob {
    let ty = b"org.opensearch.index.query.IntervalFilterScript$Interval";
    let classes = ir::ClassTable::of(lucene_painless::check::native_classes());
    let ir = Blob(b"PIR2".to_vec())
        .i32(1)
        .bytes(b"execute")
        .bytes(b"boolean")
        .i32(1)
        .bytes(ty)
        .i32(1)
        .bytes(b"interval")
        .u8(0)
        .u8(0)
        .i32(0)
        .u8(1)
        .i32(1)
        .u8(5) // block, return
        .u8(35)
        .i32(21)
        .bytes(b"boolean")
        .bytes(b"EQ")
        .bytes(b"int")
        .u8(32)
        .bytes(b"int") // receiver followed by a property lookup
        .u8(41)
        .bytes(ty)
        .bytes(b"interval")
        .u8(59)
        .i32(16)
        .bytes(b"int")
        .bytes(b"gaps")
        .u8(39)
        .bytes(b"int")
        .u8(5)
        .i32(0)
        .i32(classes.count as i32)
        .i32(classes.hash)
        .i32(0);
    spec_blob(7, &ir.0, &[])
}

#[test]
fn the_interval_filter_rechecks_gaps_on_every_interval() {
    use lucene_search::intervals::IntervalScript;
    let filter = PainlessInterval::decode(&mut Cursor::new(&gap_filter().0)).unwrap();
    let mut accept = filter.accepter().unwrap();
    assert!(accept.accept(2, 4, 0).unwrap());
    assert!(!accept.accept(2, 4, 1).unwrap());
    assert!(accept.accept(6, 6, 0).unwrap());
}

#[test]
fn interval_exceptions_keep_the_coordinates_and_an_absent_message() {
    let err = interval_error(
        17,
        (2, 6, 3),
        12,
        &Throw::no_message("java.lang.ArithmeticException"),
    );
    assert!(matches!(err, Error::IllegalArgument(ref message)
        if message == &format!("{SCRIPT_ERROR}17\u{1}0\u{1}2:6:3\u{1}0\u{1}12\u{1}java.lang.ArithmeticException\u{1}0")));
    let at = At {
        leaf: Leaf::Ord(3),
        doc: 6,
        score: -0.0,
    };
    let failure = script_error(
        17,
        at,
        12,
        &Throw::no_message("java.lang.ArithmeticException"),
    );
    assert!(matches!(failure, Error::IllegalArgument(ref message)
        if message == &format!("{SCRIPT_ERROR}17\u{1}3\u{1}6\u{1}2147483648\u{1}12\u{1}java.lang.ArithmeticException\u{1}0")));
    let unsupported = script_error(17, at, 12, &missing("unreadable segment"));
    assert!(unsupported.to_string().contains("painless runtime:"));
    let error = slot_error(17, "2:6:3", 12, &Throw::illegal_arg("bad gap"));
    assert!(error
        .to_string()
        .ends_with("java.lang.IllegalArgumentException\u{1}1bad gap"));
}

#[test]
fn interval_and_similarity_getters_match_property_access() {
    use lucene_painless::api::dynamic::{call, load_dot};
    let mut env = lucene_painless::vm::ParamsEnv {
        params: Value::Null,
    };
    let mut vm = Vm::new(Rc::new(Program::default()), &mut env);
    let [query, field, term] = SimStats {
        boost: 2.5,
        doc_count: 11,
        sum_doc_freq: 19,
        sum_total_term_freq: 33,
        doc_freq: 5,
        total_term_freq: 12,
    }
    .objects();
    let doc = Value::object(SimDoc {
        freq: 3.5.into(),
        norm: 9.into(),
    });
    let interval = Value::object(Interval {
        start: 4,
        end: 10,
        gaps: 2,
    });
    for (object, property, method, want) in [
        (&interval, "start", "getStart", 4.0),
        (&interval, "end", "getEnd", 10.0),
        (&interval, "gaps", "getGaps", 2.0),
        (&query, "boost", "getBoost", 2.5),
        (&field, "docCount", "getDocCount", 11.0),
        (&field, "sumDocFreq", "getSumDocFreq", 19.0),
        (&field, "sumTotalTermFreq", "getSumTotalTermFreq", 33.0),
        (&term, "docFreq", "getDocFreq", 5.0),
        (&term, "totalTermFreq", "getTotalTermFreq", 12.0),
        (&doc, "freq", "getFreq", 3.5),
        (&doc, "length", "getLength", 9.0),
    ] {
        let value = load_dot(&mut vm, object, property).unwrap();
        let getter = call(&mut vm, object, method, &[]).unwrap();
        assert_eq!(lucene_painless::types::as_f64(&value), Some(want));
        assert_eq!(lucene_painless::types::as_f64(&getter), Some(want));
        assert_eq!(getter.class_name(), value.class_name());
        let err = call(&mut vm, object, method, &[Value::Int(0)]).unwrap_err();
        assert!(err.message().unwrap().contains(method));
    }
    for object in [interval, query, field, term, doc] {
        assert!(load_dot(&mut vm, &object, "unknown").is_err());
    }
}

#[test]
fn scripted_similarity_sums_term_scores_and_explains_a_missing_doc_count() {
    let bytes = std::fs::read(fixture("painless-score/similarity.bin")).unwrap();
    let mut c = Cursor::new(&bytes);
    assert_eq!(c.take(4).unwrap(), b"PSS1");
    assert!(c.i32().unwrap() > 0);
    let source = c.bytes().unwrap();
    assert_eq!(
        source,
        b"return query.boost * doc.freq / Math.sqrt(doc.length);"
    );
    let script = c.bytes().unwrap();
    assert_eq!(c.u8().unwrap(), 0);
    let mut blob = Blob::default().u8(1).u8(0).bytes(source).u8(0);
    blob.0.extend_from_slice(&spec_blob(8, script, &[]).0);
    let sim = ScriptedSimilarity::decode(&mut Cursor::new(&blob.0)).unwrap();
    let collection = CollectionStatistics {
        max_doc: 20,
        doc_count: -1,
        sum_total_term_freq: 90,
        sum_doc_freq: 30,
    };
    let terms = [
        TermStatistics::new(3, 4).unwrap(),
        TermStatistics::new(5, 7).unwrap(),
    ];
    let shared = sim.shared().unwrap();
    assert_eq!(shared.simple_name(), "ScriptedSimilarity");
    let scorer = shared.scorer("body", 2.0, &collection, &terms);
    assert_eq!(scorer.score(3.0, 4), 6.0);
    let explanation = scorer.explain(Explanation::match_(6.0, "freq"), 9);
    assert_eq!(explanation.value, 8.0);
    assert_eq!(explanation.description, "Sum of:");
    assert_eq!(explanation.details.len(), 2);
    for detail in explanation.details {
        assert_eq!(detail.value, 4.0);
        assert_eq!(detail.details[2].description, "field.docCount");
        assert_eq!(detail.details[2].value, 20.0);
        assert_eq!(detail.details[8].value, 9.0);
    }
    assert!(shared.take_failure().is_none());
}

#[test]
fn script_identity_ignores_run_numbers_but_distinguishes_expressions() {
    let reader = index("painless-score");
    let ctx = ValuesContext::for_reader(&reader.segment_readers()[0]);
    let mut first = spec_blob(
        SOURCE_SCRIPT,
        b"_score + doc['likes'].value",
        &[("likes", 0)],
    );
    let function = ScriptFunction::decode(&mut Cursor::new(&first.0)).unwrap();
    assert!(function.needs_score());
    assert_eq!(function.fields().collect::<Vec<_>>(), ["likes"]);
    let at = function.script_id_at();
    first.0[at..at + 4].copy_from_slice(&19_i32.to_le_bytes());
    let again = ScriptFunction::decode(&mut Cursor::new(&first.0)).unwrap();
    assert_eq!(function, again);
    assert_eq!(again.leaf(&ctx, 0).unwrap().score(1, 0.25).unwrap(), 919.25);
    let filter = spec_blob(SOURCE_SCRIPT | 2, b"true", &[]);
    let source =
        |blob: &[u8]| PainlessScoreSource(Arc::new(decode_spec(&mut Cursor::new(blob)).unwrap()));
    let f = source(&filter.0);
    assert_eq!(f.describe(), "painless_filter");
    let s = source(&first.0);
    assert_eq!(s.describe(), "painless_score");
    assert!(lucene_search::values_source::same_values(
        &s,
        &PainlessScoreSource(function.0)
    ));
    let binding = |v: f64| {
        source(&expression(
            0,
            "x",
            &[],
            &[("x", Blob::default().u8(1).i64(v.to_bits() as i64))],
        ))
    };
    assert!(!lucene_search::values_source::same_values(
        &binding(1.0),
        &binding(2.0)
    ));
}

#[test]
fn terms_set_distinguishes_null_from_zero_and_narrows_integer_results() {
    let reader = index("painless-score");
    let ctx = ValuesContext::for_reader(&reader.segment_readers()[0]);
    for (script, want) in [
        ("return null;", None),
        ("return 0L;", Some(0)),
        ("return 5L;", Some(5)),
    ] {
        let blob = spec_blob(SOURCE_SCRIPT | 6, script.as_bytes(), &[]);
        let min = PainlessMinimum::decode(&mut Cursor::new(&blob.0)).unwrap();
        assert!(!min.needs_scores());
        assert!(!min.is_cacheable(&ctx, 0));
        let mut leaf = min.get_values(&ctx, 0, None).unwrap();
        assert_eq!(leaf.advance_exact(0).unwrap(), want.is_some());
        if let Some(expected) = want {
            assert_eq!(leaf.long_value().unwrap(), expected);
        }
    }
    assert_eq!(long_value(&Value::Byte(i8::MIN)).unwrap(), -128);
    assert_eq!(long_value(&Value::Short(i16::MAX)).unwrap(), 32767);
    assert!(long_value(&Value::Bool(true))
        .unwrap_err()
        .to_string()
        .contains("terms_set minimum true"));
}

#[test]
fn aggregation_scripts_only_sort_the_appended_document_values() {
    let reader = index("painless-score");
    for (source, want) in [
        ("return null;", vec![500]),
        ("return [7, 4, 7];", vec![500, 4, 7, 7]),
        ("return new int[] { 7, 4 };", vec![500, 4, 7]),
        ("return doc['vals'];", vec![500, 1, 3, 99]),
    ] {
        let blob = spec_blob(SOURCE_SCRIPT | 5, source.as_bytes(), &[("vals", 0)]);
        let agg = PainlessAggValues::decode(&mut Cursor::new(&blob.0), true, None).unwrap();
        let mut values = agg.open(&reader.segment_readers()[0]).unwrap();
        let mut out = vec![500];
        values.values(1, &mut out).unwrap();
        assert_eq!(out, want, "{source}");
    }
}

#[test]
fn a_missing_date_and_an_unmapped_field_report_distinct_failures() {
    let reader = index("painless-score");
    let blob = spec_blob(SOURCE_SCRIPT, b"1.0", &[("nanos", 7), ("absent", 255)]);
    let mut s = leaf(&reader, &blob.0);
    s.env.doc = 0;
    assert_eq!(
        s.env.boxed_item(0, 0).unwrap_err().class(),
        "java.lang.IllegalStateException"
    );
    assert_eq!(
        s.env.boxed_item(1, 0).unwrap_err().class(),
        "java.lang.IllegalArgumentException"
    );
    let unsupported = spec_blob(SOURCE_SCRIPT, b"doc['other'].value", &[("other", 254)]);
    assert!(check(&unsupported.0)
        .unwrap()
        .unwrap()
        .contains("no native reading"));
    let scalar = Blob::default()
        .u8(SOURCE_SCRIPT)
        .bytes(b"1.0")
        .bytes(&ir::encode_constant(&ir::Constant::Long(1)));
    assert_eq!(check(&scalar.0).unwrap_err(), Status::InvalidArgument);
}

#[test]
fn a_failed_sort_window_replays_the_requested_document_alone() {
    let reader = index("painless-score");
    let segment = &reader.segment_readers()[0];
    let blob = spec_blob(SOURCE_SCRIPT | 3, b"doc['price'].value", &[("price", 1)]);
    let sort = PainlessSort::decode(&mut Cursor::new(&blob.0)).unwrap();
    let cmp = sort.new_comparator("price", 2, false);
    let mut leaf = cmp
        .leaf(LeafCtx {
            reader: segment,
            doc_base: 0,
            terms: None,
        })
        .unwrap();
    SORT_WINDOWS.with(|w| w.set(0));
    // Document 7 lacks a price, so a speculative window containing it
    // cannot determine the result for a hit on document 2.
    for (doc, price) in [(1, 2.25), (2, 4.0), (6, 11.0)] {
        assert_eq!(
            leaf.value(doc, 0.0).unwrap(),
            SortValue::Long(double_to_sortable_long(price))
        );
        if doc == 2 {
            // Nearby hits after the failed window: each would have asked for
            // a window of its own, and lost it to document 7.
            for doc in 3..=5 {
                leaf.value(doc, 0.0).unwrap();
            }
        }
    }
    let e = leaf.value(7, 0.0).unwrap_err().to_string();
    assert!(
        e.contains("java.lang.IllegalStateException") && e.contains("\u{1}b0\u{1}7\u{1}"),
        "{e}"
    ); // The failed window was the only one: the hits after it run alone, as
       // Java runs the script once per collected document.
    assert_eq!(SORT_WINDOWS.with(std::cell::Cell::get), 1);
}

#[cfg(not(feature = "js"))]
#[test]
fn a_build_without_javascript_refuses_host_scripts_before_execution() {
    let reader = index("painless-score");
    let blob = spec_blob(JS_SCRIPT, b"1", &[]).i32(1000).i32(64);
    assert!(check(&blob.0).unwrap().unwrap().contains("feature js"));
    let spec = Arc::new(decode_spec(&mut Cursor::new(&blob.0)).unwrap());
    assert!(
        matches!(scripts(&spec,&reader.segment_readers()[0],Leaf::Ord(0),None),
        Err(Error::IllegalArgument(message)) if message.contains("feature js"))
    );
}

#[test]
fn similarity_scripts_require_a_double_even_for_numeric_results() {
    assert_eq!(script_double(&Value::Double(1.25)).unwrap(), 1.25);
    let error = script_double(&Value::Int(7)).unwrap_err();
    assert!(error.to_string().contains("a similarity script returned 7"));
}

#[test]
fn aggregation_script_is_bound_to_the_metric_and_sum_is_computed_per_document() {
    use crate::agg_tree::{aggregate_tree_blobs, AGG_SCRIPT_METRIC};
    use lucene_aggs::metric_aggs::{NEED_COUNT, NEED_SUM};
    let script = spec_blob(SOURCE_SCRIPT | 5, b"return 2.5;", &[]);
    let mut tree = Blob::default()
        .u8(1)
        .u8(AGG_SCRIPT_METRIC)
        .u8(NEED_COUNT | NEED_SUM);
    tree.0.extend_from_slice(&script.0);
    let tree = tree.u8(0).i32(0);
    let h = crate::query_tests::reader();
    let result = aggregate_tree_blobs(
        &h,
        &[
            crate::query_blob::QUERY_TREE,
            crate::query_blob::NODE_MATCH_ALL,
        ],
        &tree.0,
    )
    .unwrap();
    let mut c = Cursor::new(&result);
    assert_eq!(c.i32().unwrap(), 1);
    assert_eq!(c.i64().unwrap(), 4);
    assert_eq!(c.f64().unwrap(), 10.0);
}
