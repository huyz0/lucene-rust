//! Faiss ProductQuantizer. Each group owns a separate L2 codebook.
//! Packing starts at the low bit and restarts on a byte boundary per row.
use crate::distance::distance;
use crate::format::{Flat, Metric, SqList};
use crate::store::VectorStore;
use crate::{kmeans, Error, Result};

/// Product quantizer as stored by Faiss.
#[derive(Debug, Clone, PartialEq)]
pub struct Product {
    pub(crate) d: usize,
    pub(crate) m: usize,
    pub(crate) bits: usize,
    pub(crate) centers: Vec<f32>,
}

impl Product {
    pub(crate) fn width(&self) -> usize {
        (self.m * self.bits).div_ceil(8)
    }
    pub(crate) fn train(d: usize, m: usize, bits: usize, rows: &[f32]) -> Result<(Self, Vec<u8>)> {
        if d == 0
            || m == 0
            || !d.is_multiple_of(m)
            || !(1..=8).contains(&bits)
            || rows.len() / d < 1 << bits
        {
            return Err(Error::Invalid(
                "PQ requires m dividing d, 1..8 bits and at least 2^bits vectors".into(),
            ));
        }
        let sub = d / m;
        let mut pq = Self {
            d,
            m,
            bits,
            centers: Vec::with_capacity(d * (1 << bits)),
        };
        let mut codes = vec![0; rows.len() / d * pq.width()];
        for j in 0..m {
            let x: Vec<f32> = rows
                .chunks_exact(d)
                .flat_map(|r| r[j * sub..(j + 1) * sub].iter().copied())
                .collect();
            let book = kmeans::train(&x, sub, 1 << bits, Metric::L2, 1234);
            Self::pack(
                &mut codes,
                pq.width(),
                j,
                bits,
                kmeans::assign_all(&x, sub, &book),
            );
            pq.centers.extend(book.data);
        }
        Ok((pq, codes))
    }
    /// Assign each subvector to an existing centroid, without updating the book.
    pub(crate) fn encode(&self, rows: &[f32]) -> Vec<u8> {
        let sub = self.d / self.m;
        let mut codes = vec![0; rows.len() / self.d * self.width()];
        for (j, centers) in self.centers.chunks_exact(sub << self.bits).enumerate() {
            let book = Flat {
                d: sub,
                metric: Metric::L2,
                data: centers.to_vec(),
            };
            let x: Vec<f32> = rows
                .chunks_exact(self.d)
                .flat_map(|r| r[j * sub..(j + 1) * sub].iter().copied())
                .collect();
            Self::pack(
                &mut codes,
                self.width(),
                j,
                self.bits,
                kmeans::assign_all(&x, sub, &book),
            );
        }
        codes
    }

    fn pack(codes: &mut [u8], width: usize, j: usize, bits: usize, labels: Vec<usize>) {
        let off = j * bits;
        for (code, label) in codes.chunks_exact_mut(width).zip(labels) {
            let v = (label as u16) << (off % 8);
            code[off / 8] |= v as u8;
            if off % 8 + bits > 8 {
                code[off / 8 + 1] |= (v >> 8) as u8;
            }
        }
    }

    fn label(&self, code: &[u8], j: usize) -> usize {
        if self.bits == 8 {
            return usize::from(code[j]);
        }
        let off = j * self.bits;
        let word = usize::from(code[off / 8])
            | (usize::from(code.get(off / 8 + 1).copied().unwrap_or(0)) << 8);
        (word >> (off % 8)) & ((1 << self.bits) - 1)
    }
    /// Faiss asymmetric distance computation. Small lists take less work to
    /// score directly than computing every query-to-centroid distance.
    pub(crate) fn table(&self, metric: Metric, q: &[f32]) -> Vec<f32> {
        let sub = self.d / self.m;
        let mut table = Vec::with_capacity(self.m << self.bits);
        for (x, book) in q
            .chunks_exact(sub)
            .zip(self.centers.chunks_exact(sub << self.bits))
        {
            table.extend(book.chunks_exact(sub).map(|c| distance(metric, x, c)));
        }
        table
    }
    #[inline]
    pub(crate) fn lookup(&self, table: &[f32], code: &[u8]) -> f32 {
        match self.bits {
            8 => code
                .iter()
                .enumerate()
                .map(|(j, &v)| table[j * 256 + usize::from(v)])
                .sum(),
            4 => {
                let mut sum = 0.;
                for (j, &pair) in code.iter().take(self.m / 2).enumerate() {
                    sum += table[j * 32 + usize::from(pair & 15)];
                    sum += table[j * 32 + 16 + usize::from(pair >> 4)];
                }
                if self.m % 2 == 1 {
                    sum += table[(self.m - 1) * 16 + usize::from(code[self.m / 2] & 15)];
                }
                sum
            }
            _ => (0..self.m)
                .map(|j| table[(j << self.bits) + self.label(code, j)])
                .sum(),
        }
    }
    fn center(&self, code: &[u8], j: usize) -> &[f32] {
        let sub = self.d / self.m;
        let at = ((j << self.bits) + self.label(code, j)) * sub;
        &self.centers[at..at + sub]
    }
    pub(crate) fn score(&self, metric: Metric, q: &[f32], code: &[u8]) -> f32 {
        let sub = self.d / self.m;
        if self.bits == 8 && sub == 8 {
            return code
                .iter()
                .enumerate()
                .map(|(j, &label)| {
                    let at = (j * 256 + usize::from(label)) * 8;
                    let x = &q[j * 8..j * 8 + 8];
                    let y = &self.centers[at..at + 8];
                    distance(metric, x, y)
                })
                .sum();
        }
        q.chunks_exact(sub)
            .enumerate()
            .map(|(j, x)| distance(metric, x, self.center(code, j)))
            .sum()
    }
}

/// Faiss IndexPQ, also used by IndexHNSWPQ.
#[derive(Clone, Debug, PartialEq)]
pub struct PqFlat {
    pub(crate) metric: Metric,
    pub(crate) pq: Product,
    pub(crate) codes: Vec<u8>,
    pub(crate) threshold: i32,
}

impl PqFlat {
    pub(crate) fn code(&self, i: usize) -> &[u8] {
        let w = self.pq.width();
        &self.codes[i * w..(i + 1) * w]
    }
}
impl VectorStore for PqFlat {
    fn len(&self) -> usize {
        self.codes.len() / self.pq.width()
    }
    fn metric(&self) -> Metric {
        self.metric
    }
    fn dis_query(&self, q: &[f32], i: usize) -> f32 {
        self.pq.score(self.metric, q, self.code(i))
    }
    fn scorer(&self, q: &[f32]) -> impl Fn(usize) -> f32 {
        let table = self.pq.table(self.metric, q);
        move |i| self.pq.lookup(&table, self.code(i))
    }
    fn dis_pair(&self, a: usize, b: usize) -> f32 {
        (0..self.pq.m)
            .map(|j| {
                distance(
                    self.metric,
                    self.pq.center(self.code(a), j),
                    self.pq.center(self.code(b), j),
                )
            })
            .sum()
    }
    fn prefetch(&self, _: usize) {}
}

/// Faiss IndexIVFPQ, with optional residual coding.
#[derive(Clone, Debug, PartialEq)]
pub struct IvfPq {
    pub(crate) metric: Metric,
    pub(crate) pq: Product,
    pub(crate) quantizer: Flat,
    pub(crate) nprobe: usize,
    pub(crate) by_residual: bool,
    pub(crate) lists: Vec<SqList>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_labels_have_the_same_distance_as_the_lookup_table() {
        // Odd group count, straddling bytes and a partially used final byte.
        for bits in 1..=8 {
            let d = 24;
            let x: Vec<_> = (0..256 * d).map(|i| ((i as f32) * 0.027).sin()).collect();
            let (pq, codes) = Product::train(d, 3, bits, &x).unwrap();
            assert_eq!(codes.len(), 256 * (3 * bits).div_ceil(8));
            for metric in [Metric::L2, Metric::InnerProduct] {
                let q = &x[10..10 + d];
                let table = pq.table(metric, q);
                for row in codes.chunks_exact(pq.width()) {
                    let decoded: Vec<_> = (0..3)
                        .flat_map(|j| pq.center(row, j).iter().copied())
                        .collect();
                    let expected = distance(metric, q, &decoded);
                    assert!((pq.score(metric, q, row) - expected).abs() < 1e-4);
                    assert!((pq.lookup(&table, row) - expected).abs() < 1e-4);
                }
            }
        }
    }
}
