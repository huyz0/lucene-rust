//! NativeIndexScorer with nsparse's cut, heap and block budget semantics.
use super::{Layout, NativeIndex, Quantized};
use crate::{vector::TOKEN_MODULUS, Error, Result, SparseAnnQuery};
use lucene_util::fixed_bit_set::FixedBitSet;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BinaryHeap, HashSet},
};

// The stock heap rejects an equal score once full. Do not break ties by ID.
struct Hit(usize, f32);
impl PartialEq for Hit {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Hit {}
impl PartialOrd for Hit {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Hit {
    fn cmp(&self, other: &Self) -> Ordering {
        other.1.total_cmp(&self.1)
    }
}

struct Top {
    heap: BinaryHeap<Hit>,
    k: usize,
}
impl Top {
    fn threshold(&self) -> f32 {
        if self.heap.len() < self.k {
            f32::NEG_INFINITY
        } else {
            self.heap.peek().map_or(f32::NEG_INFINITY, |h| h.1)
        }
    }
    fn add(&mut self, id: usize, score: f32) {
        if score <= self.threshold() {
            return;
        }
        if self.heap.len() == self.k {
            self.heap.pop();
        }
        self.heap.push(Hit(id, score));
    }
}

fn allowed(mask: Option<&FixedBitSet>, doc: i32) -> bool {
    let i = doc as usize;
    mask.is_none_or(|set| i < set.len() && set.get(i))
}

impl NativeIndex {
    /// Segment hits in ascending document order. Only an explicit filter can
    /// trigger exact vector enumeration. Deletions use stock's expanding fetch.
    pub fn search(
        &self,
        query: &SparseAnnQuery,
        ceiling: f32,
        live: Option<&FixedBitSet>,
        filter: Option<&FixedBitSet>,
    ) -> Result<Vec<(i32, f32)>> {
        if !(query.heap_factor > 0.0 && ceiling > 0.0) {
            return Err(Error::IllegalArgument(
                "invalid native sparse search parameters".into(),
            ));
        }
        let mut folded = BTreeMap::<usize, f32>::new();
        for &(id, w) in &query.tokens {
            folded
                .entry((id % TOKEN_MODULUS) as usize)
                .and_modify(|v| *v = v.max(w))
                .or_insert(w);
        }
        let k = if query.k == 0 { 10 } else { query.k };
        let accepts = |i: usize| {
            filter.is_none() || (allowed(filter, self.docs[i]) && allowed(live, self.docs[i]))
        };
        let mut fetch = k;
        loop {
            let mut top = Top {
                heap: BinaryHeap::new(),
                k: fetch,
            };
            let scale = match &self.layout {
                Layout::Inverted(lists) => {
                    let mut scores = BTreeMap::new();
                    for (&term, &w) in &folded {
                        if let Some(list) = lists.get(term) {
                            for &(id, value) in list {
                                if accepts(id) {
                                    *scores.entry(id).or_insert(0.0) += value * w;
                                }
                            }
                        }
                    }
                    for (id, score) in scores {
                        top.add(id, score);
                    }
                    1.0
                }
                Layout::Clustered(index) => {
                    let mut dense = vec![0u8; index.lists.len()];
                    let mut cut = Vec::new();
                    for (&token, &value) in &folded {
                        let code = (value * (255.0 / ceiling)).round() as u8;
                        if let Some(slot) = dense.get_mut(token) {
                            *slot = code;
                        }
                        cut.push((token, code));
                    }
                    if cut.len() > query.top_n {
                        cut.sort_by_key(|v| std::cmp::Reverse(v.1));
                        cut.truncate(query.top_n);
                    }
                    let dot = |row: &[(u16, u8)]| {
                        row.iter()
                            .map(|&(t, v)| f32::from(v) * f32::from(dense[usize::from(t)]))
                            .sum::<f32>()
                    };
                    let exact = filter.is_some()
                        && (0..self.docs.len())
                            .filter(|&id| accepts(id))
                            .take(fetch.saturating_add(1))
                            .count()
                            <= fetch;
                    if exact {
                        for (id, row) in index.rows.iter().enumerate() {
                            if accepts(id) {
                                top.add(id, dot(row));
                            }
                        }
                    } else {
                        index.visit(&cut, query.heap_factor, &mut top, dot, accepts);
                    }
                    (index.max * ceiling) / (255.0 * 255.0)
                }
            };
            let exhausted = top.heap.len() < fetch;
            let mut hits: Vec<_> = top
                .heap
                .into_iter()
                .filter_map(|Hit(i, s)| {
                    let doc = self.docs[i];
                    allowed(live, doc).then_some((doc, s * scale))
                })
                .collect();
            if filter.is_some() || hits.len() >= k || exhausted || fetch >= self.docs.len() {
                if hits.len() > k {
                    hits.sort_by(|a, b| b.1.total_cmp(&a.1));
                    hits.truncate(k);
                }
                hits.sort_unstable_by_key(|h| h.0);
                return Ok(hits);
            }
            let projected = if hits.is_empty() {
                0
            } else {
                fetch.saturating_mul(k).div_ceil(hits.len())
            };
            fetch = fetch.saturating_mul(2).max(projected).min(self.docs.len());
        }
    }
}

impl Quantized {
    fn visit(
        &self,
        cut: &[(usize, u8)],
        factor: f32,
        top: &mut Top,
        dot: impl Fn(&[(u16, u8)]) -> f32,
        accepts: impl Fn(usize) -> bool,
    ) {
        let mut blocks = Vec::new();
        let mut seen = HashSet::new();
        let mut visit = |ids: &[usize], top: &mut Top| {
            for &id in ids {
                if seen.insert(id) && accepts(id) {
                    top.add(id, dot(&self.rows[id]));
                }
            }
        };
        let mut first = true;
        for &(token, _) in cut {
            let Some(list) = self.lists.get(token) else {
                continue;
            };
            for (row, ids) in list.summaries.iter().zip(&list.blocks) {
                blocks.push((dot(row), ids));
            }
            if self.disk {
                continue;
            }
            if first {
                blocks.sort_by(|a, b| b.0.total_cmp(&a.0));
            }
            for (score, ids) in blocks.drain(..) {
                if score * factor >= top.threshold() {
                    visit(ids, top);
                }
            }
            first = false;
        }
        if self.disk {
            let budget = (20.0 + 100.0 * (f64::from(factor) - 1.0)).round().max(1.0) as usize;
            blocks.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, ids) in blocks.into_iter().take(budget) {
                visit(ids, top);
            }
        }
    }
}
