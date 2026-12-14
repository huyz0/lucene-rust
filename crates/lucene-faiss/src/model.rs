//! OpenSearch k-NN stores an empty, trained Faiss index as the model blob.
//! Training owns the codebooks. Adding documents only assigns labels and builds links.
use crate::build::{build, new_hnsw};
use crate::field::normalise;
use crate::format::{InvList, IvfFlat, SqList};
use crate::pq::{IvfPq, PqFlat, Product};
use crate::{
    kmeans, parse_description, parse_params, read_index, write_index, Error, FaissField, Index,
    Kind, Result, Similarity,
};

fn invalid() -> Error {
    Error::Invalid("expected a trained, empty Faiss index matching the field".into())
}

/// Train an IVF or HNSW-PQ template without adding the training examples.
///
/// # Errors
/// Invalid shape, unsupported method or too few training vectors.
pub fn train(
    factory: &str,
    params: &str,
    sim: Similarity,
    d: usize,
    mut rows: Vec<f32>,
) -> Result<Vec<u8>> {
    let desc = parse_description(factory)?;
    let params = parse_params(params)?;
    if desc.id_map
        || desc.sq8
        || !(1..=16000).contains(&d)
        || rows.is_empty()
        || !rows.len().is_multiple_of(d)
        || !rows.iter().all(|x| x.is_finite())
    {
        return Err(invalid());
    }
    if sim == Similarity::Cosine {
        rows.chunks_exact_mut(d).for_each(normalise);
    }
    let metric = sim.metric()?;
    let model = match desc.kind {
        Kind::Ivf { nlist }
            if nlist <= 65536 && nlist <= rows.len().checked_div(d).unwrap_or(0) =>
        {
            let quantizer = kmeans::train(&rows, d, nlist, metric, 12345);
            let nprobe = params.nprobe.unwrap_or(1);
            if let Some((m, bits)) = desc.pq {
                let labels = kmeans::assign_all(&rows, d, &quantizer);
                for (row, label) in rows.chunks_exact_mut(d).zip(labels) {
                    for (x, c) in row.iter_mut().zip(quantizer.vector(label)) {
                        *x -= c;
                    }
                }
                let (pq, _) = Product::train(d, m, bits, &rows)?;
                Index::IvfPq(IvfPq {
                    metric,
                    pq,
                    quantizer,
                    nprobe,
                    by_residual: true,
                    lists: vec![SqList::default(); nlist],
                })
            } else {
                Index::IvfFlat(IvfFlat {
                    d,
                    metric,
                    nprobe,
                    quantizer,
                    lists: vec![InvList::default(); nlist],
                })
            }
        }
        Kind::Hnsw { m } if (2..=512).contains(&m) => {
            let (groups, bits) = desc.pq.filter(|p| p.1 == 8).ok_or_else(invalid)?;
            let (pq, _) = Product::train(d, groups, bits, &rows)?;
            let mut hnsw = new_hnsw(m, 0);
            hnsw.ef_construction = params.ef_construction.unwrap_or(100) as i32;
            hnsw.ef_search = params.ef_search.unwrap_or(100) as i32;
            let storage = PqFlat {
                metric,
                pq,
                codes: Vec::new(),
                threshold: groups.saturating_mul(bits).saturating_add(1) as i32,
            };
            Index::HnswPq { hnsw, storage }
        }
        _ => return Err(invalid()),
    };
    Ok(write_index(&model))
}

/// Populate a trained template, wrapping ordinals in the stock ID map.
///
/// # Errors
/// Refuses untrained, populated or mismatched models.
pub fn populate(
    blob: &[u8],
    factory: &str,
    params: &str,
    sim: Similarity,
    d: usize,
    rows: &[f32],
    docs: &[i32],
) -> Result<FaissField> {
    let model = read_index(blob)?;
    let desc = parse_description(factory)?;
    let mut params = parse_params(params)?;
    if blob.get(32) != Some(&1)
        || !desc.id_map
        || desc.sq8
        || model.d() != d
        || d == 0
        || model.metric() != sim.metric()?
        || model.ntotal() != 0
        || docs.len().checked_mul(d) != Some(rows.len())
    {
        return Err(invalid());
    }
    match (&model, desc.kind) {
        (Index::IvfFlat(v), Kind::Ivf { nlist }) if v.lists.len() == nlist && desc.pq.is_none() => {
            params.nprobe = Some(v.nprobe)
        }
        (Index::IvfPq(v), Kind::Ivf { nlist })
            if v.by_residual && v.lists.len() == nlist && desc.pq == Some((v.pq.m, v.pq.bits)) =>
        {
            params.nprobe = Some(v.nprobe)
        }
        (Index::HnswPq { hnsw, storage }, Kind::Hnsw { m })
            if (2..=512).contains(&m)
                && hnsw.cum_nneighbor_per_level.get(1).copied()
                    == Some(m.saturating_mul(2) as i32)
                && desc.pq == Some((storage.pq.m, 8))
                && storage.pq.bits == 8 =>
        {
            params.ef_search = Some(hnsw.ef_search.clamp(1, 65536) as usize);
            params.ef_construction = Some(hnsw.ef_construction.clamp(1, 3200) as usize);
        }
        _ => return Err(invalid()),
    }
    let mut normalized;
    let vectors = if sim == Similarity::Cosine {
        normalized = rows.to_vec();
        normalized.chunks_exact_mut(d).for_each(normalise);
        &normalized
    } else {
        rows
    };
    let ids: Vec<_> = docs.iter().map(|&doc| i64::from(doc)).collect();
    FaissField::from_index(
        sim,
        build(&desc, &params, sim.metric()?, d, vectors, &ids, Some(model))?,
    )
}
