//! Lucene's `TestBooleanRewrites`: the structural rewrite rules of
//! `BooleanQuery.rewrite` (deduplication, flattening, match-all and
//! match-no-docs handling, `ConstantScoreQuery` simplification), checked on
//! the rewritten query itself.

use lucene_search::query::{
    BooleanQuery, BoostQuery, Clause, ConstantScoreQuery, MatchAllDocsQuery, MatchNoDocsQuery,
    TermQuery,
};

fn t(term: &str) -> Clause {
    Clause::Term(TermQuery::new("foo", term))
}

fn tf(field: &str, term: &str) -> Clause {
    Clause::Term(TermQuery::new(field, term))
}

fn all() -> Clause {
    Clause::MatchAllDocs(MatchAllDocsQuery::new(0))
}

fn boost(c: Clause, b: f32) -> Clause {
    BoostQuery::new(c, b).into()
}

fn csq(c: Clause) -> Clause {
    ConstantScoreQuery::new(c, 1.0).into()
}

/// `BooleanQuery.Builder` over the four occurrence lists.
fn bq(must: &[Clause], filter: &[Clause], should: &[Clause], must_not: &[Clause]) -> BooleanQuery {
    BooleanQuery {
        must: must.to_vec(),
        filter: filter.to_vec(),
        should: should.to_vec(),
        must_not: must_not.to_vec(),
        ..BooleanQuery::default()
    }
}

fn msm(mut q: BooleanQuery, n: usize) -> BooleanQuery {
    q.minimum_should_match = n;
    q
}

fn rw(q: BooleanQuery) -> Clause {
    q.rewrite()
}

fn b(q: BooleanQuery) -> Clause {
    q.into()
}

fn assert_no_docs(c: &Clause) {
    assert!(matches!(c, Clause::MatchNoDocs(_)), "{c:?}");
}

#[test]
fn test_single_filter_clause() {
    let rewritten = rw(bq(&[], &[tf("field", "a")], &[], &[]));
    match rewritten {
        Clause::Boost(bo) => assert_eq!(bo.boost, 0.0),
        other => panic!("expected a zero boost, got {other:?}"),
    }
}

#[test]
fn test_single_must_match_all() {
    let bar = t("bar");
    assert_eq!(
        rw(bq(&[all()], std::slice::from_ref(&bar), &[], &[])),
        csq(bar.clone())
    );
    assert_eq!(
        rw(bq(
            &[boost(all(), 42.0)],
            std::slice::from_ref(&bar),
            &[],
            &[]
        )),
        boost(csq(bar.clone()), 42.0)
    );
    assert_eq!(rw(bq(&[all()], &[all()], &[], &[])), all());
    assert_eq!(
        rw(bq(&[boost(all(), 42.0)], &[all()], &[], &[])),
        boost(all(), 42.0)
    );
    let q = bq(&[all()], &[], &[], std::slice::from_ref(&bar));
    assert_eq!(rw(q.clone()), b(q));
    assert_eq!(
        rw(bq(&[all()], &[bar.clone(), t("baz")], &[], &[])),
        csq(b(bq(&[], &[bar.clone(), t("baz")], &[], &[])))
    );
    assert_eq!(
        rw(bq(&[all()], std::slice::from_ref(&bar), &[], &[t("baz")])),
        csq(b(bq(&[], std::slice::from_ref(&bar), &[], &[t("baz")])))
    );
    let q = bq(&[all()], &[], std::slice::from_ref(&bar), &[]);
    assert_eq!(rw(q.clone()), b(q));
}

#[test]
fn test_single_must_match_all_with_should_clauses() {
    let q = bq(&[all()], &[t("bar")], &[t("baz"), t("quux")], &[]);
    let expected = bq(&[csq(t("bar"))], &[], &[t("baz"), t("quux")], &[]);
    assert_eq!(rw(q), b(expected));
}

#[test]
fn test_deduplicate_must_and_filter() {
    assert_eq!(rw(bq(&[t("bar")], &[t("bar")], &[], &[])), t("bar"));
    let q = bq(&[t("bar")], &[t("bar"), t("baz")], &[], &[]);
    assert_eq!(rw(q), b(bq(&[t("bar")], &[t("baz")], &[], &[])));
}

#[test]
fn test_convert_should_and_filter_to_must() {
    assert_eq!(rw(bq(&[], &[t("bar")], &[t("bar")], &[])), t("bar"));
    let q = msm(
        bq(&[], &[t("bar")], &[t("bar"), t("baz"), t("quz")], &[]),
        2,
    );
    let expected = msm(bq(&[t("bar")], &[], &[t("baz"), t("quz")], &[]), 1);
    assert_eq!(rw(q), b(expected));
}

#[test]
fn test_duplicate_must_or_filter_with_must_not() {
    let bar = t("bar");
    let wrapped = boost(boost(csq(bar.clone()), 2.0), 5.0);
    for (must, filter) in [
        (vec![bar.clone(), t("baz")], vec![]),
        (vec![t("baz")], vec![bar.clone()]),
        (vec![t("baz")], vec![wrapped.clone()]),
        (vec![wrapped.clone(), t("baz")], vec![]),
    ] {
        assert_no_docs(&rw(bq(
            &must,
            &filter,
            &[t("bad")],
            std::slice::from_ref(&bar),
        )));
    }
}

#[test]
fn test_match_all_must_not() {
    let q = bq(&[t("bar")], &[t("baz")], &[t("bad")], &[all()]);
    assert_no_docs(&rw(q));
    let q = bq(&[t("bar")], &[t("baz")], &[t("bad")], &[t("bor"), all()]);
    assert_no_docs(&rw(q));
}

#[test]
fn test_remove_match_all_filter() {
    assert_eq!(rw(bq(&[t("bar")], &[all()], &[], &[])), t("bar"));
    assert_eq!(
        rw(bq(&[t("bar"), t("baz")], &[all()], &[], &[])),
        b(bq(&[t("bar"), t("baz")], &[], &[], &[]))
    );
    assert_eq!(
        rw(bq(&[], &[t("bar"), all()], &[], &[])),
        boost(csq(t("bar")), 0.0)
    );
    assert_eq!(
        rw(bq(&[], &[all(), all()], &[], &[])),
        boost(csq(all()), 0.0)
    );
}

#[test]
fn test_deduplicate_should_clauses() {
    assert_eq!(
        rw(bq(&[], &[], &[t("bar"), t("bar")], &[])),
        boost(t("bar"), 2.0)
    );
    let q = bq(&[], &[], &[t("bar"), boost(t("bar"), 2.0), t("quux")], &[]);
    assert_eq!(
        rw(q),
        b(bq(&[], &[], &[boost(t("bar"), 3.0), t("quux")], &[]))
    );
    let q = msm(bq(&[], &[], &[t("bar"), t("bar"), t("quux")], &[]), 2);
    assert_eq!(rw(q.clone()), b(q));
}

#[test]
fn test_deduplicate_must_clauses() {
    assert_eq!(
        rw(bq(&[t("bar"), t("bar")], &[], &[], &[])),
        boost(t("bar"), 2.0)
    );
    let q = bq(&[t("bar"), boost(t("bar"), 2.0), t("quux")], &[], &[], &[]);
    assert_eq!(
        rw(q),
        b(bq(&[boost(t("bar"), 3.0), t("quux")], &[], &[], &[]))
    );
}

#[test]
fn test_flatten_inner_disjunctions() {
    let inner = b(bq(&[], &[], &[t("bar"), t("quux")], &[]));
    let q = bq(&[], &[], &[inner.clone(), t("baz")], &[]);
    assert_eq!(
        rw(q),
        b(bq(&[], &[], &[t("bar"), t("quux"), t("baz")], &[]))
    );
    for n in [0, 1] {
        let q = msm(bq(&[t("baz")], &[], std::slice::from_ref(&inner), &[]), n);
        let expected = msm(bq(&[t("baz")], &[], &[t("bar"), t("quux")], &[]), n);
        assert_eq!(rw(q), b(expected), "msm {n}");
    }
    let q = msm(bq(&[t("baz")], &[], std::slice::from_ref(&inner), &[]), 2);
    assert_no_docs(&rw(q));
    let inner = b(msm(bq(&[], &[], &[t("bar"), t("quux"), t("baz")], &[]), 2));
    let q = bq(&[], &[], &[inner, t("baz")], &[]);
    assert_eq!(rw(q.clone()), b(q));
}

#[test]
fn test_flatten_inner_conjunctions() {
    let inner = b(bq(&[t("bar"), t("quux")], &[], &[], &[]));
    let q = bq(std::slice::from_ref(&inner), &[t("baz")], &[], &[]);
    assert_eq!(rw(q), b(bq(&[t("bar"), t("quux")], &[t("baz")], &[], &[])));
    let q = bq(std::slice::from_ref(&inner), &[], &[t("baz")], &[]);
    assert_eq!(rw(q), b(bq(&[t("bar"), t("quux")], &[], &[t("baz")], &[])));
    let q = bq(std::slice::from_ref(&inner), &[], &[], &[t("baz")]);
    assert_eq!(rw(q), b(bq(&[t("bar"), t("quux")], &[], &[], &[t("baz")])));
    let inner = b(bq(&[t("bar")], &[t("quux")], &[], &[]));
    let q = bq(&[inner.clone(), t("baz")], &[], &[], &[]);
    assert_eq!(rw(q), b(bq(&[t("bar"), t("baz")], &[t("quux")], &[], &[])));
    let q = bq(&[t("baz")], &[inner], &[], &[]);
    assert_eq!(rw(q), b(bq(&[t("baz")], &[t("bar"), t("quux")], &[], &[])));
    let inner = b(bq(&[t("bar")], &[], &[], &[t("quux")]));
    let q = bq(&[t("baz")], &[inner], &[], &[]);
    assert_eq!(rw(q), b(bq(&[t("baz")], &[t("bar")], &[], &[t("quux")])));
}

#[test]
fn test_flatten_disjunction_in_must_clause() {
    let inner = b(bq(&[], &[], &[t("bar"), t("quux")], &[]));
    let q = bq(&[inner], &[t("baz")], &[], &[]);
    let expected = msm(bq(&[], &[t("baz")], &[t("bar"), t("quux")], &[]), 1);
    assert_eq!(rw(q), b(expected));
    let inner = b(msm(bq(&[], &[], &[t("bar"), t("quux"), t("foo")], &[]), 2));
    let q = bq(&[inner], &[t("baz")], &[], &[]);
    let expected = msm(
        bq(&[], &[t("baz")], &[t("bar"), t("quux"), t("foo")], &[]),
        2,
    );
    assert_eq!(rw(q), b(expected));
}

#[test]
fn test_discard_should_clauses() {
    let f = |s: &str| tf("field", s);
    let q1 = csq(b(bq(&[f("a")], &[], &[f("b")], &[])));
    assert_eq!(q1.rewrite(), csq(f("a")));
    let q2 = csq(b(bq(&[f("a")], &[f("c")], &[f("b")], &[])));
    assert_eq!(q2.rewrite(), csq(b(bq(&[], &[f("a"), f("c")], &[], &[]))));
    let q3 = csq(b(bq(&[], &[], &[f("a"), f("b")], &[])));
    assert_eq!(q3.clone().rewrite(), q3);
    let q4 = csq(b(bq(&[], &[], &[f("a")], &[f("b")])));
    assert_eq!(q4.clone().rewrite(), q4);
    let q5 = csq(b(msm(bq(&[], &[f("c")], &[f("a"), f("b")], &[]), 1)));
    assert_eq!(q5.clone().rewrite(), q5);
}

#[test]
fn test_should_match_no_docs_query() {
    let m: Clause = MatchNoDocsQuery::new().into();
    assert_eq!(rw(bq(&[], &[], &[t("bar"), m], &[])), t("bar"));
}

#[test]
fn test_must_not_match_no_docs_query() {
    let m: Clause = MatchNoDocsQuery::new().into();
    assert_eq!(rw(bq(&[], &[], &[t("bar")], &[m])), t("bar"));
}

#[test]
fn test_must_match_no_docs_query() {
    let m: Clause = MatchNoDocsQuery::new().into();
    assert_no_docs(&rw(bq(&[t("bar"), m], &[], &[], &[])));
}

#[test]
fn test_filter_match_no_docs_query() {
    let m: Clause = MatchNoDocsQuery::new().into();
    assert_no_docs(&rw(bq(&[t("bar")], &[m], &[], &[])));
}

#[test]
fn test_empty_boolean() {
    assert_no_docs(&rw(BooleanQuery::default()));
}

#[test]
fn test_simplify_filter_clauses() {
    let q = bq(&[t("bar")], &[csq(t("baz"))], &[], &[]);
    assert_eq!(rw(q), b(bq(&[t("bar")], &[t("baz")], &[], &[])));
    let q = bq(&[], &[t("bar"), csq(t("bar"))], &[], &[]);
    assert_eq!(rw(q), boost(csq(t("bar")), 0.0));
}

#[test]
fn test_simplify_must_not_clauses() {
    let q = bq(&[t("bar")], &[], &[], &[csq(t("baz"))]);
    assert_eq!(rw(q), b(bq(&[t("bar")], &[], &[], &[t("baz")])));
}

#[test]
fn test_simplify_non_scoring_should_clauses() {
    let q = csq(b(bq(&[], &[], &[t("bar"), csq(t("baz"))], &[])));
    let expected = csq(b(bq(&[], &[], &[t("bar"), t("baz")], &[])));
    assert_eq!(q.rewrite(), expected);
}
