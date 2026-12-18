//! Which fields' norms a scored search loads for each clause.
use super::clause_field_names;
use lucene_search::extended_query::ExtendedQuery;
use lucene_search::query::{BooleanQuery, Clause};
use lucene_search::spans::SpanNode;

fn span_clause(node: SpanNode) -> BooleanQuery {
    BooleanQuery::new().with_must([Clause::Extended(Box::new(ExtendedQuery::Span(node)))])
}

/// A top-level field-masking span query scores with its masked query's weight, so the norms
/// it reads are the masked query's field's, not the field it reports.
#[test]
fn top_level_field_masking_loads_the_masked_querys_norms() {
    let masked = SpanNode::field_masking(SpanNode::term("title", b"tau".to_vec()), "body");
    assert_eq!(clause_field_names(&span_clause(masked)), vec!["title"]);
}

/// Inside a near query the masking clause reports its field: the near weight's field is the
/// first clause's.
#[test]
fn nested_field_masking_keeps_the_reported_field() {
    let masked = SpanNode::field_masking(SpanNode::term("title", b"tau".to_vec()), "body");
    let near = SpanNode::near(
        vec![masked, SpanNode::term("body", b"alpha".to_vec())],
        3,
        false,
    )
    .unwrap();
    assert_eq!(clause_field_names(&span_clause(near)), vec!["body"]);
}

#[test]
fn invalid_clause_metadata_is_rejected_before_term_lookup() {
    use super::{read_boolean_clauses, CLAUSE_KIND_BOOLEAN, CLAUSE_KIND_TERM, OCCUR_MUST};
    use crate::status::{last_error, Status};
    for (kind, param, root_min, message) in [
        (CLAUSE_KIND_TERM, 0, -1, "minimumNumberShouldMatch"),
        (CLAUSE_KIND_TERM, 1, 0, "clause_params must be 0"),
        (CLAUSE_KIND_BOOLEAN, -1, 0, "minimumNumberShouldMatch"),
    ] {
        let result = read_boolean_clauses(
            &[OCCUR_MUST],
            &[kind],
            None,
            Some(&[param]),
            &|_| Err(Status::InvalidUtf8),
            root_min,
        );
        assert!(matches!(result, Err(Status::InvalidArgument)));
        assert!(last_error().contains(message));
    }
}

#[test]
fn nested_boolean_clause_depth_boundary_counts_the_leaf() {
    use super::{
        read_boolean_clauses, CLAUSE_KIND_BOOLEAN, CLAUSE_KIND_TERM, MAX_CLAUSE_DEPTH, OCCUR_MUST,
    };
    use crate::status::{last_error, Status};
    let nested = |count: usize| {
        let parents: Vec<_> = (-1..).take(count).collect();
        let mut kinds = vec![CLAUSE_KIND_BOOLEAN; count];
        *kinds.last_mut().unwrap() = CLAUSE_KIND_TERM;
        read_boolean_clauses(
            &vec![OCCUR_MUST; count],
            &kinds,
            Some(&parents),
            None,
            &|_| Ok(("body", b"term")),
            0,
        )
    };
    let query = nested(MAX_CLAUSE_DEPTH).unwrap();
    assert_eq!(clause_field_names(&query), vec!["body"]);
    assert!(matches!(
        nested(MAX_CLAUSE_DEPTH.saturating_add(1)),
        Err(Status::InvalidArgument)
    ));
    assert!(last_error().contains("nesting depth"));
}

#[test]
fn too_many_buckets_preserves_the_count_for_the_host() {
    assert_eq!(
        super::map_search_error(lucene_search::Error::TooManyBuckets(401, 400)),
        crate::status::Status::TooManyBuckets
    );
    assert_eq!(crate::status::last_error(), "401");
}
