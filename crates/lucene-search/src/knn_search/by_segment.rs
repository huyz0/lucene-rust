//! The best hits of each segment on its own, with the reads of all of them
//! asked for together.

use std::sync::Arc;

use lucene_ivf::{IvfField, IvfReader, Probes, Rerank, SearchParams, VectorEncoding};

use super::{knn_top_hits_with, open_leaf, KnnTarget};
use crate::collector::ScoreDoc;
use crate::multi_segment::OpenSegment;
use crate::prefetch::prefetch_query;
use crate::query::{BooleanQuery, Clause};
use crate::Result;

/// What [`knn_top_hits_with`] finds in each of `segments` alone, all
/// together and in no order: up to `k` hits of each.
///
/// Segments with an IVF index and full `f32` vectors to rerank with are searched in steps, each in all of them:
/// where files are read by page, a search without a filter waits for two
/// rounds of reads (the clusters, the vectors to rerank), however many
/// segments there are.
///
/// `ivf_nprobes` clusters of an IVF index are scanned, those it was calibrated
/// for with 0; [`knn_top_hits_by_segment_with`] knows more ways.
///
/// # Errors
/// As [`knn_top_hits_with`].
pub fn knn_top_hits_by_segment(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    ivf_nprobes: usize,
) -> Result<Vec<ScoreDoc>> {
    let probes = match ivf_nprobes {
        0 => Probes::Auto,
        n => Probes::Fixed(n),
    };
    knn_top_hits_by_segment_with(segments, field, target, k, candidates, filter, probes)
}

/// [`knn_top_hits_by_segment`] with `probes` of an IVF index scanned in each
/// segment. A search under a filter, and one that deleted documents were in
/// the way of, does not grow: it scans the `most` of [`Probes::Growing`].
///
/// # Errors
/// As [`knn_top_hits_with`].
pub fn knn_top_hits_by_segment_with(
    segments: &[OpenSegment<'_>],
    field: &str,
    target: &KnnTarget,
    k: usize,
    candidates: usize,
    filter: Option<&Clause>,
    probes: Probes,
) -> Result<Vec<ScoreDoc>> {
    let ivf_nprobes = match probes {
        Probes::Auto => 0,
        Probes::Fixed(n) => n,
        Probes::Growing { most, .. } => most,
    };
    let alone = |segment: &OpenSegment<'_>| {
        let one = std::slice::from_ref(segment);
        knn_top_hits_with(one, field, target, k, candidates, filter, ivf_nprobes)
    };
    if let Some(filter) = filter {
        let mut query = BooleanQuery::new();
        query.filter.push(filter.clone());
        // Only a hint: a page it could not fetch is retried by the read.
        let _ = prefetch_query(segments, &query);
    }
    let mut hits = Vec::new();
    let mut begun = Vec::with_capacity(segments.len()); // alloc-ok: one per segment
    for segment in segments {
        let staged = match (target, filter) {
            (KnnTarget::Float(target), None) if k > 0 => {
                Staged::of(segment, field, target, k.max(candidates), probes)?
                    .map(|staged| (staged, target))
            }
            _ => None,
        };
        if let Some((staged, target)) = staged {
            let probing = staged.ivf.begin(staged.field, target, &staged.params)?;
            begun.push((staged, probing));
        } else {
            hits.extend(alone(segment)?);
        }
    }
    let mut scanned = Vec::with_capacity(begun.len()); // alloc-ok: one per segment
    for (staged, probing) in begun {
        let live = staged.segment.live_docs;
        let accept = |doc: i32| live.is_none_or(|l| l.get_doc(doc));
        let accept: Option<&dyn Fn(i32) -> bool> = live.is_some().then_some(&accept);
        let shortlist = staged.ivf.shortlist(probing, accept)?;
        scanned.push((staged, shortlist));
    }
    for (staged, shortlist) in scanned {
        let found = staged.ivf.rerank_shortlist(shortlist)?.hits;
        if found.len() < staged.enough {
            // Deleted documents lie nearest: that search looks further.
            hits.extend(alone(staged.segment)?);
            continue;
        }
        let base = staged.segment.doc_base;
        hits.extend(found.iter().take(k).map(|hit| ScoreDoc {
            doc_id: hit.doc.saturating_add(base),
            score: hit.score,
        }));
    }
    Ok(hits)
}

/// The hits that a field's depth is calibrated for.
const CALIBRATED_HITS: usize = 10;
/// The candidates reranked for each further hit.
const DEEPER: usize = 8;

/// A segment whose field has an IVF index, and how it is searched.
struct Staged<'s, 'd> {
    segment: &'s OpenSegment<'d>,
    ivf: Arc<IvfReader>,
    field: i32,
    params: SearchParams,
    /// With fewer hits, deletions were in the way.
    enough: usize,
}

impl<'s, 'd> Staged<'s, 'd> {
    /// `None` for a segment to be searched otherwise, or refused.
    fn of(
        segment: &'s OpenSegment<'d>,
        name: &str,
        target: &[f32],
        candidates: usize,
        probes: Probes,
    ) -> Result<Option<Self>> {
        let Some(reader) = segment.reader else {
            return Ok(None);
        };
        let infos = &reader.field_infos().fields;
        let Some(number) = infos.iter().find(|f| f.name == name).map(|f| f.number) else {
            return Ok(None);
        };
        let Some(ivf) = open_leaf(reader, name)?.and_then(|leaf| leaf.ivf) else {
            return Ok(None);
        };
        // Hits reranked on narrower vectors are scored once more.
        let fits =
            |f: &&IvfField| f.dimension() == target.len() && f.encoding() == VectorEncoding::F32;
        let Some(field) = ivf.field(number).filter(fits) else {
            return Ok(None);
        };
        let docs = usize::try_from(reader.max_doc).unwrap_or(0).max(1);
        let k = candidates.min(docs);
        let nprobe = match probes {
            Probes::Fixed(n) => Probes::Fixed(n.min(field.clusters().max(1))),
            other => other,
        };
        let rerank = match probes {
            // The depth was calibrated for a few hits. For many the worst of
            // them are what an estimate may miss, not each.
            Probes::Growing { .. } => {
                let few = field.auto_rerank(CALIBRATED_HITS);
                let cap = few.saturating_add(k.saturating_mul(DEEPER));
                Rerank::Bounded {
                    cap: cap.min(field.auto_rerank(k)),
                }
            }
            _ => Rerank::Auto,
        };
        let live = segment.live_docs;
        let live = live.map(|l| l.cardinality().min(field.count()));
        Ok(Some(Staged {
            segment,
            field: number,
            params: SearchParams { k, nprobe, rerank },
            enough: live.map_or(0, |live| k.min(live)),
            ivf,
        }))
    }
}
