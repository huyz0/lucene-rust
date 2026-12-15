//! NativeIndexParameters, random centroid assignment and mass pruning.
use super::{invalid, quantized::List, require, Layout, NativeIndex, Quantized, Result};
use crate::{
    search::{attribute, SeismicField},
    vector::decode_forward,
    writer::{seed, ClusteringParams, SplitMix},
};
use lucene_codecs::field_infos::FieldInfo;
use std::collections::{BTreeMap, HashSet};

#[derive(Debug)]
pub struct NativeBuilder {
    field: SeismicField,
    max_doc: i32,
    params: ClusteringParams,
    disk: bool,
    batches: usize,
    docs: Vec<i32>,
    rows: Vec<Vec<(u16, f32)>>,
    dim: usize,
}

impl NativeBuilder {
    pub fn new(info: &FieldInfo, max_doc: i32) -> Result<Self> {
        let field = SeismicField::from_field_info(info)?.ok_or_else(invalid)?;
        require(!info.name.contains(['/', '\\']))?;
        require(
            field.native_engine && field.ceiling_ingest.is_finite() && field.ceiling_ingest > 0.,
        )?;
        let batches = attribute(info, "clustering_batch_size")
            .unwrap_or("1")
            .parse()
            .map_err(|_| invalid())?;
        require(batches > 0)?;
        Ok(Self {
            field,
            max_doc,
            params: ClusteringParams::from_field_info(info)?,
            disk: attribute(info, "forward_index")
                .is_some_and(|v| v.eq_ignore_ascii_case("per_block")),
            batches,
            docs: Vec::new(),
            rows: Vec::new(),
            dim: 1,
        })
    }

    pub fn add(&mut self, doc: i32, bytes: &[u8]) -> Result<()> {
        require(
            doc >= 0
                && doc < self.max_doc
                && self.docs.last().is_none_or(|last| *last < doc)
                && bytes.len().is_multiple_of(8),
        )?;
        let mut row = Vec::new();
        for (id, w) in decode_forward(bytes) {
            let token = u16::try_from(id).map_err(|_| invalid())?;
            require(w.is_finite())?;
            row.push((token, w));
        }
        row.sort_by_key(|v| v.0);
        require(row.windows(2).all(|pair| pair[0].0 != pair[1].0))?;
        if let Some((last, _)) = row.last() {
            self.dim = self.dim.max(usize::from(*last).saturating_add(1));
        }
        self.docs.push(doc);
        self.rows.push(row);
        Ok(())
    }

    pub fn finish(self, segment_id: &[u8]) -> Result<Vec<u8>> {
        let layout = if self.field.is_seismic_segment(self.max_doc) {
            let max = self.field.ceiling_ingest;
            let rows: Vec<Vec<_>> = self
                .rows
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .map(|(token, w)| (token, (w * (255. / max)).round() as u8))
                        .collect()
                })
                .collect();
            let limit = self.params.postings_per_term(self.max_doc);
            let beta = (limit as f32 * self.params.cluster_ratio) as usize;
            let mut lists = Vec::new();
            let width = self.dim.div_ceil(self.batches);
            for start in (0..self.dim).step_by(width) {
                let end = self.dim.min(start.saturating_add(width));
                let mut postings = vec![Vec::new(); end.saturating_sub(start)];
                for (doc, row) in rows.iter().enumerate() {
                    for &(token, value) in row {
                        let t = usize::from(token);
                        if (start..end).contains(&t) {
                            postings[t.saturating_sub(start)].push((doc, value));
                        }
                    }
                }
                for mut posting in postings {
                    if posting.len() > limit {
                        posting.sort_by_key(|v| std::cmp::Reverse(v.1));
                        posting.truncate(limit);
                    }
                    let mut rng = SplitMix(seed(
                        segment_id,
                        self.field.number,
                        &lists.len().to_le_bytes(),
                    ));
                    let blocks = cluster(&rows, posting, beta, &mut rng);
                    let summaries = blocks
                        .iter()
                        .map(|ids| summary(&rows, ids, self.params.summary_prune_ratio))
                        .collect();
                    lists.push(List { blocks, summaries });
                }
            }
            Layout::Clustered(Quantized {
                rows,
                lists,
                max,
                disk: self.disk,
            })
        } else {
            let mut lists = vec![Vec::new(); self.dim];
            for (doc, row) in self.rows.into_iter().enumerate() {
                for (term, value) in row {
                    lists[usize::from(term)].push((doc, value));
                }
            }
            Layout::Inverted(lists)
        };
        NativeIndex {
            docs: self.docs,
            layout,
        }
        .encode()
    }
}

fn cluster(
    rows: &[Vec<(u16, u8)>],
    posting: Vec<(usize, u8)>,
    beta: usize,
    rng: &mut SplitMix,
) -> Vec<Vec<usize>> {
    let n = posting.len();
    let k = if beta == 0 {
        (n as f64).sqrt() as usize
    } else {
        beta
    }
    .min(n);
    let mut choices: Vec<_> = posting.iter().map(|v| v.0).collect();
    let mut centers = HashSet::new();
    let mut columns = BTreeMap::<u16, Vec<(usize, u8)>>::new();
    let mut blocks = Vec::new();
    for i in 0..k {
        let id = choices.swap_remove(rng.below(choices.len()));
        centers.insert(id);
        blocks.push(vec![id]);
        for &(term, value) in &rows[id] {
            columns.entry(term).or_default().push((i, value));
        }
    }
    let mut scores = vec![0f32; k];
    for (id, _) in posting {
        if centers.contains(&id) {
            continue;
        }
        scores.fill(0.);
        for (term, value) in &rows[id] {
            if let Some(matches) = columns.get(term) {
                for &(i, w) in matches {
                    scores[i] += f32::from(*value) * f32::from(w);
                }
            }
        }
        let mut best = 0;
        for i in 1..k {
            if scores[i] > scores[best] {
                best = i;
            }
        }
        blocks[best].push(id);
    }
    blocks
}

fn summary(rows: &[Vec<(u16, u8)>], docs: &[usize], alpha: f32) -> Vec<(u16, u8)> {
    let mut maxima = BTreeMap::<u16, u8>::new();
    for &doc in docs {
        for &(term, v) in &rows[doc] {
            maxima
                .entry(term)
                .and_modify(|w| *w = (*w).max(v))
                .or_insert(v);
        }
    }
    let mut pairs: Vec<_> = maxima.into_iter().collect();
    let total: f32 = pairs.iter().map(|p| f32::from(p.1)).sum();
    pairs.sort_by_key(|p| std::cmp::Reverse(p.1));
    let mut mass = 0.0;
    for (i, p) in pairs.iter().enumerate() {
        mass += f32::from(p.1);
        if mass / total >= alpha {
            pairs.truncate(i.saturating_add(1));
            break;
        }
    }
    pairs.sort_by_key(|p| p.0);
    pairs
}
