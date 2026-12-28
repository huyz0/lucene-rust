use super::*;

/// The statistics a sorted search hands its leaves, index-wide: every
/// scored term's when the sort scores, else only what the query needs of
/// the whole reader in any score mode
/// ([`crate::multi_segment::unscored_preparation`]). `statistics` replaces
/// the segments' own. Beside them, `query` with its
/// [equal terms merged](crate::multi_segment::merge_terms()) if it scores.
pub(super) fn merged_stats<'q>(
    segments: &[OpenSegment<'_>],
    query: &'q BooleanQuery,
    sort: &[SortField],
    track: bool,
    similarity: Option<&dyn crate::similarities::Similarity>,
    statistics: Option<&dyn crate::index_searcher::StatisticsSource>,
) -> Result<(
    std::borrow::Cow<'q, BooleanQuery>,
    Option<crate::GlobalStats>,
)> {
    for key in sort {
        if let SortType::Custom(id) = key.ty {
            if let Some(source) = key_source(key, id) {
                source.prepare(segments)?;
            }
        }
    }
    let scores = track || sort.iter().any(key_needs_scores);
    let mut global = crate::multi_segment::leaf_stats(segments, query, scores, similarity)?;
    if let (Some(g), Some(source)) = (global.as_mut(), statistics) {
        g.override_statistics(source)?;
    }
    let merged = crate::multi_segment::merge_terms(global.as_ref().filter(|_| scores), query)?;
    Ok((merged, global))
}

/// `sort` with each nested key's two queries rewritten over the reader, as
/// `XFieldComparatorSource.Nested` rewrites its inner query with the searcher
/// before it asks a segment for the children.
pub(super) fn reader_sort<'s>(
    segments: &[OpenSegment<'_>],
    sort: &'s [SortField],
) -> Result<std::borrow::Cow<'s, [SortField]>> {
    let mut out = std::borrow::Cow::Borrowed(sort);
    for (i, key) in sort.iter().enumerate() {
        let Some(nested) = &key.nested else { continue };
        let over = |q| crate::exec::extended::rewrite_over_reader(segments, q);
        let (parents, children) = (over(&nested.parents)?, over(&nested.children)?);
        if parents.is_none() && children.is_none() {
            continue;
        }
        let mut nested = NestedSort::clone(nested);
        nested.parents = parents.unwrap_or(nested.parents);
        nested.children = children.unwrap_or(nested.children);
        out.to_mut()[i].nested = Some(Arc::new(nested));
    }
    Ok(out)
}
