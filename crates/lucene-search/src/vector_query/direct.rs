use super::*;

pub(super) fn search_one_segment<Q: KnnQuery>(
    input: &VectorsInput<'_>,
    query: &Q,
) -> Result<Vec<ScoreDoc>> {
    Ok(run(input, query, visit_limit(query))?.0)
}

pub(crate) fn nearest(
    input: &VectorsInput<'_>,
    field: &str,
    target: crate::knn_search::KnnTarget,
    k: usize,
    limit: u64,
) -> Result<(Vec<ScoreDoc>, bool)> {
    use crate::knn_search::KnnTarget;
    match target {
        KnnTarget::Float(v) => run(input, &KnnFloatVectorQuery::new(field, v, k)?, limit),
        KnnTarget::Byte(v) => run(input, &KnnByteVectorQuery::new(field, v, k)?, limit),
    }
}

fn run<Q: KnnQuery>(
    input: &VectorsInput<'_>,
    query: &Q,
    visited_limit: u64,
) -> Result<(Vec<ScoreDoc>, bool)> {
    check_k(query.k())?;
    check_target(query.target())?;
    let resolved = resolve_field(input, query)?;
    let plan = LeafPlan {
        k: query.k(),
        per_leaf_top_k: query.k(),
        collector_k: query.k().max(query.ef_search()),
        visited_limit,
        filtered: input.filter.is_some(),
        extras: LeafExtras {
            filtered_search_threshold: query.filtered_search_threshold(),
            ivf_nprobes: query.ivf_nprobes(),
            exploration_slack: query.exploration_slack(),
            search_effort: query.search_effort(),
            native_ef_search: query.native_ef_search(),
            ..LeafExtras::default()
        },
    };
    let (mut leaf, early) = search_leaf(input, &resolved, query.target(), &plan, None, None)?;
    leaf.hits.truncate(query.k());
    Ok((leaf.hits, early))
}
