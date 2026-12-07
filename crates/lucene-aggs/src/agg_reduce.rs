//! Merging the per-slice results of [`crate::bucket_aggs::aggregate_tree`] into the one
//! result a single slice would have made, for the trees [`is_reducible`]
//! admits: numeric metrics, `histogram`, `date_histogram`, `range` and
//! `filters`, with sub-aggregations of the same kinds.
//!
//! Terms, sketches, top hits and the rest are refused: a per-slice
//! `shard_size` cut or a sketch does not merge into what one pass would
//! have kept. Counts, minimums and maximums merge exactly; a sum merges
//! its compensated parts in slice order, so it can differ from the one-pass
//! sum in the last bit, and the same slices always give the same bits.

use std::collections::HashMap;

use crate::bucket_aggs::{AggNode, AggResult};
use crate::metric_aggs::{compensated_add, MetricState, NEED_SQ};
use lucene_search::java_math::{java_max, java_min};
use lucene_search::Result;

/// Whether every node of `nodes` (and of its sub-aggregations) is one
/// [`reduce`] merges exactly.
pub fn is_reducible(nodes: &[AggNode]) -> bool {
    nodes.iter().all(|n| match n {
        AggNode::Metric { .. } => true,
        AggNode::Histogram { subs, .. }
        | AggNode::DateHistogram { subs, .. }
        | AggNode::Range { subs, .. }
        | AggNode::Filters { subs, .. } => is_reducible(subs),
        _ => false,
    })
}

/// One slice's result for a node, and where each of its owning buckets
/// goes in the merged result.
struct Part {
    result: AggResult,
    owner_to_out: Vec<u32>,
}

/// The merged result of `parts`, each slice's results for `nodes` in order
/// (what `aggregate_tree` returns). One part is returned as it is.
///
/// # Errors
/// `TooManyBuckets` when the merged histograms hold more buckets than
/// `bucket_limit`, which each slice checked only against its own; an
/// error when a part does not match its node or `nodes` is not
/// [`is_reducible`].
pub fn reduce(
    nodes: &[AggNode],
    mut parts: Vec<Vec<AggResult>>,
    bucket_limit: usize,
) -> Result<Vec<AggResult>> {
    if parts.len() == 1 {
        return Ok(parts.remove(0));
    }
    if !is_reducible(nodes) || parts.iter().any(|p| p.len() != nodes.len()) {
        return Err(mismatch());
    }
    let mut columns: Vec<Vec<AggResult>> = nodes.iter().map(|_| Vec::new()).collect();
    for part in parts {
        for (col, r) in columns.iter_mut().zip(part) {
            col.push(r);
        }
    }
    let mut made = 0;
    let mut out = Vec::with_capacity(nodes.len());
    for (node, col) in nodes.iter().zip(columns) {
        let parts = col
            .into_iter()
            .map(|result| Part {
                result,
                owner_to_out: vec![0],
            })
            .collect();
        out.push(merge(node, parts, 1, bucket_limit, &mut made)?);
    }
    Ok(out)
}

fn mismatch() -> lucene_search::Error {
    lucene_search::Error::TermsAggType("aggregation results do not match their node".to_string())
}

fn merge(
    node: &AggNode,
    parts: Vec<Part>,
    owners_out: usize,
    limit: usize,
    made: &mut usize,
) -> Result<AggResult> {
    match node {
        AggNode::Metric { needs, .. } => {
            let mut out = vec![MetricState::default(); owners_out];
            for p in parts {
                let AggResult::Metric(states) = p.result else {
                    return Err(mismatch());
                };
                for (s, &o) in states.iter().zip(&p.owner_to_out) {
                    merge_metric(out.get_mut(o as usize).ok_or_else(mismatch)?, s, *needs);
                }
            }
            Ok(AggResult::Metric(out))
        }
        AggNode::Histogram {
            subs,
            interval,
            offset,
            ..
        } => {
            let mut lists = Vec::with_capacity(parts.len());
            let mut sub_parts: Vec<Vec<AggResult>> = Vec::new();
            let mut maps = Vec::with_capacity(parts.len());
            for p in parts {
                let AggResult::Histogram { buckets, subs } = p.result else {
                    return Err(mismatch());
                };
                lists.push((buckets, p.owner_to_out));
                sub_parts.push(subs);
            }
            let (interval, offset) = (*interval, *offset);
            let (buckets, total) = merge_keyed(
                lists
                    .iter()
                    .map(|(b, m)| {
                        (
                            b.iter()
                                .map(|l| l.iter().map(|&(k, n)| (k.to_bits(), n)).collect())
                                .collect::<Vec<Vec<(u64, u64)>>>(),
                            m.as_slice(),
                        )
                    })
                    .collect(),
                owners_out,
                |a, b| {
                    let key = |bits: u64| f64::from_bits(bits) * interval + offset;
                    key(a).total_cmp(&key(b))
                },
                &mut maps,
            );
            *made = made.saturating_add(total);
            check(*made, limit)?;
            let subs = merge_subs(subs, sub_parts, maps, total, limit, made)?;
            Ok(AggResult::Histogram {
                buckets: buckets
                    .into_iter()
                    .map(|l| l.into_iter().map(|(k, n)| (f64::from_bits(k), n)).collect())
                    .collect(),
                subs,
            })
        }
        AggNode::DateHistogram { subs, .. } => {
            let mut lists = Vec::with_capacity(parts.len());
            let mut sub_parts: Vec<Vec<AggResult>> = Vec::new();
            let mut maps = Vec::with_capacity(parts.len());
            for p in parts {
                let AggResult::DateHistogram { buckets, subs } = p.result else {
                    return Err(mismatch());
                };
                lists.push((buckets, p.owner_to_out));
                sub_parts.push(subs);
            }
            // Keys are carried as their bits, ordered as signed numbers.
            let (buckets, total) = merge_keyed(
                lists
                    .iter()
                    .map(|(b, m)| {
                        (
                            b.iter()
                                .map(|l| l.iter().map(|&(k, n)| (k as u64, n)).collect())
                                .collect::<Vec<Vec<(u64, u64)>>>(),
                            m.as_slice(),
                        )
                    })
                    .collect(),
                owners_out,
                |a, b| (a as i64).cmp(&(b as i64)),
                &mut maps,
            );
            *made = made.saturating_add(total);
            check(*made, limit)?;
            let subs = merge_subs(subs, sub_parts, maps, total, limit, made)?;
            Ok(AggResult::DateHistogram {
                buckets: buckets
                    .into_iter()
                    .map(|l| l.into_iter().map(|(k, n)| (k as i64, n)).collect())
                    .collect(),
                subs,
            })
        }
        AggNode::Range { subs, .. } | AggNode::Filters { subs, .. } => {
            let mut width_out = None;
            let mut sub_parts: Vec<Vec<AggResult>> = Vec::new();
            let mut docs_parts = Vec::new();
            for p in parts {
                let AggResult::Fixed { width, docs, subs } = p.result else {
                    return Err(mismatch());
                };
                if width_out.replace(width).is_some_and(|w| w != width) {
                    return Err(mismatch());
                }
                docs_parts.push((docs, p.owner_to_out));
                sub_parts.push(subs);
            }
            let width = width_out.ok_or_else(mismatch)?;
            let mut docs_out = vec![0u64; owners_out * width];
            let mut maps = Vec::with_capacity(docs_parts.len());
            for (docs, map) in &docs_parts {
                let mut child_map = Vec::with_capacity(docs.len());
                for (i, &n) in docs.iter().enumerate() {
                    let owner = map.get(i / width.max(1)).ok_or_else(mismatch)?;
                    let at = *owner as usize * width + i % width.max(1);
                    let slot = docs_out.get_mut(at).ok_or_else(mismatch)?;
                    *slot = slot.saturating_add(n);
                    child_map.push(u32::try_from(at).map_err(|_| mismatch())?);
                }
                maps.push(child_map);
            }
            let subs = merge_subs(subs, sub_parts, maps, owners_out * width, limit, made)?;
            Ok(AggResult::Fixed {
                width,
                docs: docs_out,
                subs,
            })
        }
        _ => Err(mismatch()),
    }
}

fn check(made: usize, limit: usize) -> Result<()> {
    if made > limit {
        return Err(lucene_search::Error::TooManyBuckets(made, limit));
    }
    Ok(())
}

/// Merges each sub-aggregation's results: part `i`'s child owner `c` goes to
/// `maps[i][c]` of `total` merged owners.
fn merge_subs(
    nodes: &[AggNode],
    mut sub_parts: Vec<Vec<AggResult>>,
    maps: Vec<Vec<u32>>,
    total: usize,
    limit: usize,
    made: &mut usize,
) -> Result<Vec<AggResult>> {
    if sub_parts.iter().any(|s| s.len() != nodes.len()) {
        return Err(mismatch());
    }
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes.iter().rev() {
        let parts = sub_parts
            .iter_mut()
            .zip(&maps)
            .map(|(subs, map)| {
                Ok(Part {
                    result: subs.pop().ok_or_else(mismatch)?,
                    owner_to_out: map.clone(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        out.push(merge(node, parts, total, limit, made)?);
    }
    out.reverse();
    Ok(out)
}

/// Merges keyed bucket lists (each part's, per owning bucket, with its
/// owners' place in the output): per output owner the buckets of equal key
/// add their counts, in `order` of their keys, ties in slice order. Fills
/// `maps` with each part's child index (its buckets numbered owner by owner)
/// to the merged one, and returns the merged lists and the bucket total.
#[allow(clippy::type_complexity)]
fn merge_keyed(
    parts: Vec<(Vec<Vec<(u64, u64)>>, &[u32])>,
    owners_out: usize,
    order: impl Fn(u64, u64) -> std::cmp::Ordering,
    maps: &mut Vec<Vec<u32>>,
) -> (Vec<Vec<(u64, u64)>>, usize) {
    // Per output owner: key bits -> (count, [(part, child index)]).
    let mut merged: Vec<(Vec<u64>, HashMap<u64, (u64, Vec<(usize, usize)>)>)> =
        (0..owners_out).map(|_| Default::default()).collect();
    let mut child_counts = Vec::with_capacity(parts.len());
    for (pi, (lists, owner_to_out)) in parts.iter().enumerate() {
        let mut child = 0usize;
        for (oi, list) in lists.iter().enumerate() {
            let out = owner_to_out.get(oi).copied().unwrap_or(0) as usize;
            if let Some((keys, by_key)) = merged.get_mut(out) {
                for &(key, n) in list {
                    let e = by_key.entry(key).or_insert_with(|| {
                        keys.push(key);
                        (0, Vec::new())
                    });
                    e.0 = e.0.saturating_add(n);
                    e.1.push((pi, child));
                    child += 1;
                }
            }
        }
        child_counts.push(child);
    }
    let mut maps_out: Vec<Vec<u32>> = child_counts.iter().map(|&n| vec![0; n]).collect();
    let mut total = 0usize;
    let mut result = Vec::with_capacity(owners_out);
    for (mut keys, by_key) in merged {
        keys.sort_by(|&a, &b| order(a, b));
        let mut list = Vec::with_capacity(keys.len());
        for key in keys {
            let (n, from) = &by_key[&key];
            for &(pi, child) in from {
                maps_out[pi][child] = total as u32;
            }
            total += 1;
            list.push((key, *n));
        }
        result.push(list);
    }
    *maps = maps_out;
    (result, total)
}

/// Adds `other`'s fold into `into`: counts add, the extremes keep Java's
/// `Math.min`/`max`, the sums add compensated.
fn merge_metric(into: &mut MetricState, other: &MetricState, needs: u8) {
    into.count += other.count;
    compensated_add(&mut into.sum, &mut into.delta, other.sum);
    into.min = java_min(into.min, other.min);
    into.max = java_max(into.max, other.max);
    if needs & NEED_SQ != 0 {
        // A slice that matched nothing never started its sum of squares
        // (`for_needs`), and holds the fold's empty `min`/`max` there.
        let untouched =
            |m: &MetricState| m.min_of_mins == f64::INFINITY && m.max_of_maxes == f64::NEG_INFINITY;
        if untouched(other) {
        } else if untouched(into) {
            into.min_of_mins = other.min_of_mins;
            into.max_of_maxes = other.max_of_maxes;
        } else {
            compensated_add(
                &mut into.min_of_mins,
                &mut into.max_of_maxes,
                other.min_of_mins,
            );
        }
    } else {
        into.min_of_mins = java_min(into.min_of_mins, other.min_of_mins);
        into.max_of_maxes = java_max(into.max_of_maxes, other.max_of_maxes);
    }
}
