//! Four-bit product quantization with one global codebook per subspace.
//! [`crate::product`] reuses it for four-bit codes of any group width.
//! A query builds a single set of byte tables for all posting lists. A shared
//! scale and the sum of table minima recover scores in the field's units.
//! State v1 stores the group width and 16 little-endian f32s per dimension
//! (group-major, then entry-major). The last group may be shorter.
//!
//! Point codes pack the first group in the low nibble. Posting blocks
//! transpose 32 codes at a time for the SIMD lookup kernel.
// ARITH: dimension is bounded below, a group has at most 255 components,
// and even 65536 tables of 255 fit in a u32. Sample indices use u128 products
// and stay within complete input rows. Block offsets stay within chunks of 32 codes.
#![allow(clippy::arithmetic_side_effects)]
use crate::{
    check_sample, prepare_vector, Error, Quantizer, QuantizerFactory, QueryScorer, Result,
    Similarity,
};
use lucene_util::simd::{lut16_accumulate32_wide, FAST_SCAN_BLOCK};
use rayon::prelude::*;

const VERSION: u8 = 1;
const ENTRIES: usize = 16;

/// A global PQ4 codebook with at most two, four, six or eight coordinates per
/// group. `Fine` is an automatic-selection candidate, not a mapping profile.
#[derive(Debug, Clone, Copy)]
pub enum Pq4Factory {
    Fine,
    Quality,
    Balanced,
    Compact,
}

impl Pq4Factory {
    fn width(self) -> usize {
        match self {
            Self::Fine => 2,
            Self::Quality => 4,
            Self::Balanced => 6,
            Self::Compact => 8,
        }
    }
}
fn validate(dim: usize, sample: &[f32]) -> Result<()> {
    check_sample(dim, sample)?;
    if dim > 65536 {
        return Err(Error::IllegalArgument("PQ4 dimension exceeds 65536".into()));
    }
    Ok(())
}

/// Trains global four-bit codebooks of `width` coordinates per group, the
/// last group possibly shorter. [`crate::product`] uses it for 4-bit codes.
pub(crate) fn train(
    width: usize,
    dim: usize,
    similarity: Similarity,
    sample: &[f32],
) -> Result<Box<dyn Quantizer>> {
    validate(dim, sample)?;
    if sample.is_empty() || sample.iter().any(|x| !x.is_finite()) {
        return Err(Error::IllegalArgument(
            "PQ4 needs finite training vectors".into(),
        ));
    }
    // Cover the whole sample even when documents are sorted by tenant.
    let rows = sample.len() / dim;
    let n = rows.min(4096);
    let mut training = vec![0.; n * dim];
    for (i, dst) in training.chunks_exact_mut(dim).enumerate() {
        let row = (i as u128 * (rows - 1) as u128 / (n - 1).max(1) as u128) as usize;
        prepare_vector(similarity, &sample[row * dim..(row + 1) * dim], dst);
    }
    let books: Vec<Vec<f32>> = (0..dim.div_ceil(width))
        .into_par_iter()
        .map(|g| {
            let offset = g * width;
            let len = width.min(dim - offset);
            let sub: Vec<_> = training
                .chunks_exact(dim)
                .flat_map(|v| v[offset..offset + len].iter().copied())
                .collect();
            if n <= ENTRIES {
                sub.iter().copied().cycle().take(len * ENTRIES).collect()
            } else {
                crate::pq::kmeans::train(&sub, len, ENTRIES, 0x505134 + g as u64)
            }
        })
        .collect();
    let books = books.concat();
    if books.iter().any(|v| !v.is_finite()) {
        return Err(Error::IllegalArgument("nonfinite PQ4 codebook".into()));
    }
    Ok(Box::new(Pq4 {
        dim,
        width,
        similarity,
        books,
    }))
}

impl QuantizerFactory for Pq4Factory {
    fn name(&self) -> &str {
        "pq4"
    }
    fn train(
        &self,
        dim: usize,
        similarity: Similarity,
        sample: &[f32],
    ) -> Result<Box<dyn Quantizer>> {
        train(self.width(), dim, similarity, sample)
    }
    fn read(&self, dim: usize, similarity: Similarity, state: &[u8]) -> Result<Box<dyn Quantizer>> {
        validate(dim, &[])?;
        if state.len() != 2 + dim * ENTRIES * 4 || state[0] != VERSION || state[1] == 0 {
            return Err(Error::CorruptState(
                "invalid PQ4 version, width or length".into(),
            ));
        }
        let books: Vec<_> = state[2..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        if books.iter().any(|v| !v.is_finite()) {
            return Err(Error::CorruptState("nonfinite PQ4 codebook".into()));
        }
        Ok(Box::new(Pq4 {
            dim,
            width: state[1] as usize,
            similarity,
            books,
        }))
    }
}

#[derive(Debug)]
struct Pq4 {
    dim: usize,
    width: usize,
    similarity: Similarity,
    books: Vec<f32>,
}
impl Pq4 {
    fn book(&self, g: usize) -> &[f32] {
        &self.books[g * self.width * ENTRIES..((g + 1) * self.width).min(self.dim) * ENTRIES]
    }
}
impl Quantizer for Pq4 {
    fn name(&self) -> &str {
        "pq4"
    }
    fn dimension(&self) -> usize {
        self.dim
    }
    fn similarity(&self) -> Similarity {
        self.similarity
    }
    fn code_len(&self) -> usize {
        self.dim.div_ceil(2 * self.width)
    }
    fn uses_centroid(&self) -> bool {
        false
    }
    fn encode(&self, v: &[f32], _c: &[f32], out: &mut [u8]) {
        assert_eq!(v.len(), self.dim);
        assert_eq!(out.len(), self.code_len());
        let mut x = vec![0.; self.dim];
        prepare_vector(self.similarity, v, &mut x);
        out.fill(0);
        for (g, sub) in x.chunks(self.width).enumerate() {
            let mut best = f32::INFINITY;
            for (j, entry) in self.book(g).chunks_exact(sub.len()).enumerate() {
                let d = lucene_util::simd::square_distance_f32(sub, entry);
                if d < best {
                    best = d;
                    let shift = 4 * (g % 2);
                    out[g / 2] = (out[g / 2] & !(15 << shift)) | ((j as u8) << shift);
                }
            }
        }
    }
    fn state(&self) -> Vec<u8> {
        let mut v = vec![VERSION, self.width as u8];
        v.extend(self.books.iter().flat_map(|x| x.to_le_bytes()));
        v
    }
    fn block_len(&self, n: usize) -> usize {
        n.div_ceil(FAST_SCAN_BLOCK)
            .saturating_mul(FAST_SCAN_BLOCK * self.code_len())
    }
    fn write_block(&self, codes: &[u8], out: &mut Vec<u8>) {
        let len = self.code_len();
        assert!(codes.len().is_multiple_of(len));
        for block in codes.chunks(32 * len) {
            for g in 0..2 * len {
                let code = |i: usize| {
                    (block.get(i * len + g / 2).copied().unwrap_or(0) >> (4 * (g % 2))) & 15
                };
                for i in 0..16 {
                    out.push(code(i) | (code(i + 16) << 4));
                }
            }
        }
    }
    fn query_scorer(&self, query: &[f32]) -> Box<dyn QueryScorer + '_> {
        assert_eq!(query.len(), self.dim);
        let mut q = vec![0.; self.dim];
        prepare_vector(self.similarity, query, &mut q);
        let mut values = vec![0f32; 32 * self.code_len()];
        let mut offset = 0.;
        let mut range = 0f32;
        for (g, sub) in q.chunks(self.width).enumerate() {
            let row = &mut values[16 * g..16 * g + 16];
            for (s, e) in row.iter_mut().zip(self.book(g).chunks_exact(sub.len())) {
                *s = if self.similarity == Similarity::Euclidean {
                    lucene_util::simd::square_distance_f32(sub, e)
                } else {
                    lucene_util::simd::dot_f32(sub, e)
                };
            }
            let min = row.iter().copied().fold(f32::INFINITY, f32::min);
            offset += min;
            for x in row {
                *x -= min;
                range = range.max(*x);
            }
        }
        // Sixteen-bit table entries, split into a high and a low byte table
        // that the kernel accumulates separately: one shared eight-bit step
        // over hundreds of groups lost most of the ranking on wide codes.
        let step = range / f32::from(u16::MAX);
        let mut hi = Vec::with_capacity(values.len());
        let mut lo = Vec::with_capacity(values.len());
        for x in values {
            let q = if step > 0. {
                (x / step).round().min(f32::from(u16::MAX)) as u16
            } else {
                0
            };
            hi.push((q >> 8) as u8);
            lo.push(q as u8);
        }
        Box::new(Scorer {
            hi,
            lo,
            step,
            offset,
            similarity: self.similarity,
        })
    }
}
struct Scorer {
    /// High and low bytes of the sixteen-bit tables, 32 bytes per code byte.
    hi: Vec<u8>,
    lo: Vec<u8>,
    step: f32,
    offset: f32,
    similarity: Similarity,
}
impl Scorer {
    fn finish(&self, sum: u64) -> f32 {
        let s = self.offset + self.step * sum as f32;
        match self.similarity {
            Similarity::Euclidean => 1. / (1. + s),
            Similarity::MaximumInnerProduct => {
                lucene_util::quantization::scale_max_inner_product_score(s)
            }
            _ => ((1. + s) * 0.5).max(0.),
        }
    }
}
impl QueryScorer for Scorer {
    fn set_centroid(&mut self, _: &[f32]) {}
    fn score(&self, code: &[u8]) -> f32 {
        assert_eq!(code.len(), self.hi.len() / 32);
        let entry = |i: usize| (u64::from(self.hi[i]) << 8) | u64::from(self.lo[i]);
        self.finish(
            code.iter()
                .enumerate()
                .map(|(g, &v)| {
                    entry(32 * g + usize::from(v & 15)) + entry(32 * g + 16 + usize::from(v >> 4))
                })
                .sum(),
        )
    }
    fn score_block(&self, codes: &[u8], scores: &mut [f32]) {
        let len = self.hi.len();
        assert_eq!(
            scores.len().div_ceil(32).checked_mul(len),
            Some(codes.len())
        );
        for (block, out) in codes.chunks_exact(len).zip(scores.chunks_mut(32)) {
            let mut hi = [0; 32];
            let mut lo = [0; 32];
            lut16_accumulate32_wide(&self.hi, block, &mut hi);
            lut16_accumulate32_wide(&self.lo, block, &mut lo);
            for ((x, h), l) in out.iter_mut().zip(hi).zip(lo) {
                *x = self.finish((u64::from(h) << 8) + u64::from(l));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pq4Factory::*;
    use Similarity::*;
    #[test]
    fn blocks_and_state() {
        for f in [Fine, Quality, Balanced, Compact] {
            for dim in [1, 13, 25] {
                let rows: Vec<_> = (0..67 * dim)
                    .map(|i| ((i * 37 % 101) as f32 - 50.) / 100.)
                    .collect();
                let q = f.train(dim, DotProduct, &rows).unwrap();
                assert_eq!(q.dimension(), dim);
                assert_eq!(q.similarity(), DotProduct);
                assert!(!q.uses_centroid());
                assert_eq!(q.name(), f.name());
                let copy = Balanced.read(dim, DotProduct, &q.state()).unwrap();
                assert_eq!(q.state(), copy.state());
                let mut codes = vec![0; 67 * q.code_len()];
                for (v, c) in rows.chunks(dim).zip(codes.chunks_mut(q.code_len())) {
                    q.encode(v, &[], c);
                }
                let mut scorer = copy.query_scorer(&rows[..dim]);
                scorer.set_centroid(&[]);
                for n in [0, 1, 31, 32, 33, 67] {
                    let mut b = vec![33];
                    let c = &codes[..n * q.code_len()];
                    q.write_block(c, &mut b);
                    assert_eq!(b.len(), 1 + q.block_len(n));
                    let mut out = vec![0.; n];
                    scorer.score_block(&b[1..], &mut out);
                    assert_eq!(
                        out,
                        c.chunks(q.code_len())
                            .map(|v| scorer.score(v))
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
    }
    #[test]
    fn duplicate_rows_always_leave_a_donor_for_empty_clusters() {
        let mut rows = [0.; 17];
        rows[15] = 1.;
        rows[16] = 2.;
        let q = Balanced.train(1, Euclidean, &rows).unwrap();
        for v in [0., 1., 2.] {
            let mut code = [0];
            q.encode(&[v], &[], &mut code);
            assert_eq!(q.query_scorer(&[v]).score(&code), 1.);
        }
    }

    #[test]
    fn sorted_training_rows_include_late_vectors() {
        let mut rows = vec![0.; 8192];
        rows[4096..].fill(3.);
        let q = Balanced.train(1, Cosine, &rows).unwrap();
        let mut first = [0];
        let mut last = [0];
        q.encode(&[0.], &[], &mut first);
        q.encode(&[3.], &[], &mut last);
        let scorer = q.query_scorer(&[1.]);
        assert!(scorer.score(&last) > scorer.score(&first));
    }

    #[test]
    fn known_scores() {
        for (sim, want) in [
            (Cosine, 0.),
            (DotProduct, 0.),
            (Euclidean, 0.2),
            (MaximumInnerProduct, 0.5),
        ] {
            let q = Quality.train(1, sim, &[-1., 1.]).unwrap();
            let mut c = [0];
            q.encode(&[1.], &[], &mut c);
            assert_eq!(c, [1]);
            assert_eq!(q.query_scorer(&[-1.]).score(&c), want);
        }
        let q = Compact.train(2, Cosine, &[3., 4.]).unwrap();
        assert_eq!(q.query_scorer(&[6., 8.]).score(&[0]), 1.);
    }
    #[test]
    fn invalid_inputs() {
        for (d, v) in [
            (0, &[][..]),
            (2, &[1.]),
            (1, &[]),
            (1, &[f32::NAN]),
            (65537, &[]),
        ] {
            assert!(Balanced.train(d, Cosine, v).is_err());
        }
        let state = Balanced.train(1, Cosine, &[1.]).unwrap().state();
        assert!(Balanced.read(1, Cosine, &[]).is_err());
        for (i, x) in [(0, 2), (1, 0), (5, 127)] {
            let mut bad = state.clone();
            bad[i] = x;
            assert!(Balanced.read(1, Cosine, &bad).is_err());
        }
    }
}
