//! Product quantization with Faiss's parameters: `m` sub-quantizers, each a
//! global codebook of `2^bits` entries (`bits` from 1 to 8) over `dim / m`
//! contiguous coordinates, so a code is `ceil(m * bits / 8)` bytes. This is
//! Faiss's `PQ<m>x<bits>` encoder for the `extended` engine's IVF and HNSW
//! fields.
//!
//! The codebooks are global, not trained on residuals against a partition
//! centroid, so one set of query tables scores every probed partition and an
//! HNSW field (which has no partitions) uses the same codes.
//!
//! Four-bit codes whose groups have at most 255 coordinates are [`crate::pq4`]
//! codes, scored by its SIMD lookup kernel; every other shape is a
//! [`Product`] code. Labels pack from the low bit, sub-quantizer by
//! sub-quantizer, crossing byte boundaries as Faiss's `PQEncoderGeneric`
//! packs them (one label per byte at 8 bits).
//!
//! State v1: version, bits, `m` (`u32` LE), then `m x 2^bits x (dim / m)`
//! `f32` (LE), sub-quantizer major.
// ARITH: offsets are a sub-quantizer index below `m` times a codebook row,
// whose total `m * 2^bits * dsub` is checked against the state or built by
// training; bit offsets are below `m * 8` with `m <= dim <= 65536`; sample
// indices use u128 products and stay within complete rows.
#![allow(clippy::arithmetic_side_effects)]

use rayon::prelude::*;

use crate::{
    check_sample, prepare_vector, Error, Quantizer, QuantizerFactory, QueryScorer, Result,
    Similarity,
};

/// The registry name of [`ProductFactory`]'s non-four-bit codes.
pub const NAME: &str = "product";

const VERSION: u8 = 1;
/// Faiss's `max_points_per_centroid`.
const POINTS_PER_ENTRY: usize = 256;
/// The fewest rows a codebook trains on when the field has them.
const MIN_TRAINING_ROWS: usize = 4096;
/// The widest group a four-bit code takes [`crate::pq4`]'s layout for: its
/// state stores the width in one byte.
const PQ4_MAX_WIDTH: usize = 255;
const SEED: u64 = 0x5052_4f44_5543_5451;
/// [`Quantizer::scan_cost`] of 8-bit labels (GloVe and fastText: 2.8x to 3.5x
/// PQ4's time per scanned byte).
const SCAN_COST_BYTE_LABELS: f64 = 3.0;
/// [`Quantizer::scan_cost`] of labels that cross bytes (6 bits on GloVe:
/// about 8x).
const SCAN_COST_PACKED_LABELS: f64 = 8.0;

/// Builds product quantizers of `m` sub-quantizers of `bits` bits each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductFactory {
    m: usize,
    bits: u8,
}

impl ProductFactory {
    /// A factory for `m` sub-quantizers of `bits` (1 to 8) bits. `m` must
    /// divide the dimension at [`QuantizerFactory::train`].
    /// [`QuantizerFactory::read`] takes both from the stored state.
    pub fn new(m: usize, bits: u8) -> Self {
        ProductFactory { m, bits }
    }

    /// Sub-quantizers.
    pub fn m(&self) -> usize {
        self.m
    }

    /// Bits per sub-quantizer label.
    pub fn bits(&self) -> u8 {
        self.bits
    }
}

/// Product codes of about `width` coordinates per sub-quantizer whatever the
/// dimension: `m` is the dimension over its smallest divisor of at least
/// `width`. A candidate to compare in automatic selection (the IVF
/// benchmark's `pqw<width>x<bits>`); the defaults leave it out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductWidthFactory {
    width: usize,
    bits: u8,
}

impl ProductWidthFactory {
    /// Sub-quantizers of `width` (at least 1) coordinates and `bits` bits.
    pub fn new(width: usize, bits: u8) -> Self {
        ProductWidthFactory {
            width: width.max(1),
            bits,
        }
    }

    fn m(&self, dim: usize) -> usize {
        let width = (self.width..dim)
            .find(|w| dim.is_multiple_of(*w))
            .unwrap_or(dim);
        dim / width.max(1)
    }
}

impl QuantizerFactory for ProductWidthFactory {
    fn name(&self) -> &str {
        NAME
    }

    fn train(
        &self,
        dim: usize,
        similarity: Similarity,
        sample: &[f32],
    ) -> Result<Box<dyn Quantizer>> {
        ProductFactory::new(self.m(dim).max(1), self.bits).train(dim, similarity, sample)
    }

    fn read(&self, dim: usize, similarity: Similarity, state: &[u8]) -> Result<Box<dyn Quantizer>> {
        ProductFactory::new(1, self.bits).read(dim, similarity, state)
    }
}

fn check(dim: usize, m: usize, bits: u8) -> std::result::Result<(), String> {
    if !(1..=8).contains(&bits) {
        return Err(format!("PQ code_size must be 1 to 8 bits; got {bits}"));
    }
    if m == 0 || m > dim || !dim.is_multiple_of(m) {
        return Err(format!("PQ m ({m}) must divide the dimension ({dim})"));
    }
    if dim > 65536 {
        return Err("PQ dimension exceeds 65536".into());
    }
    Ok(())
}

impl QuantizerFactory for ProductFactory {
    fn name(&self) -> &str {
        NAME
    }

    fn train(
        &self,
        dim: usize,
        similarity: Similarity,
        sample: &[f32],
    ) -> Result<Box<dyn Quantizer>> {
        check_sample(dim, sample)?;
        check(dim, self.m, self.bits).map_err(Error::IllegalArgument)?;
        if sample.is_empty() || sample.iter().any(|x| !x.is_finite()) {
            return Err(Error::IllegalArgument(
                "PQ needs finite training vectors".into(),
            ));
        }
        let dsub = dim / self.m;
        if self.bits == 4 && dsub <= PQ4_MAX_WIDTH {
            return crate::pq4::train(dsub, dim, similarity, sample);
        }
        let entries = 1usize << self.bits;
        // Evenly spaced rows, so index-sorted segments train on every part.
        let rows = sample.len() / dim;
        let n = rows.min((entries * POINTS_PER_ENTRY).max(MIN_TRAINING_ROWS));
        let mut training = vec![0.; n * dim];
        for (i, dst) in training.chunks_exact_mut(dim).enumerate() {
            let row = (i as u128 * (rows - 1) as u128 / (n - 1).max(1) as u128) as usize;
            prepare_vector(similarity, &sample[row * dim..(row + 1) * dim], dst);
        }
        let books: Vec<Vec<f32>> = (0..self.m)
            .into_par_iter()
            .map(|s| {
                let sub: Vec<f32> = training
                    .chunks_exact(dim)
                    .flat_map(|v| v[s * dsub..(s + 1) * dsub].iter().copied())
                    .collect();
                if n <= entries {
                    sub.iter().copied().cycle().take(dsub * entries).collect()
                } else {
                    crate::pq::kmeans::train(&sub, dsub, entries, SEED.wrapping_add(s as u64))
                }
            })
            .collect();
        let books = books.concat();
        if books.iter().any(|v| !v.is_finite()) {
            return Err(Error::IllegalArgument("nonfinite PQ codebook".into()));
        }
        Ok(Box::new(Product {
            dim,
            m: self.m,
            bits: self.bits,
            similarity,
            books,
        }))
    }

    fn read(&self, dim: usize, similarity: Similarity, state: &[u8]) -> Result<Box<dyn Quantizer>> {
        check_sample(dim, &[])?;
        let corrupt = |why: String| Error::CorruptState(format!("product state: {why}"));
        if state.len() < 6 || state[0] != VERSION {
            return Err(corrupt(format!("{} bytes", state.len())));
        }
        let bits = state[1];
        let m = u32::from_le_bytes([state[2], state[3], state[4], state[5]]) as usize;
        check(dim, m, bits).map_err(corrupt)?;
        if state.len() != 6 + 4 * dim * (1 << bits) {
            return Err(corrupt(format!(
                "{} bytes for m {m}, {bits} bits, dimension {dim}",
                state.len()
            )));
        }
        let books: Vec<f32> = state[6..]
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        if books.iter().any(|v| !v.is_finite()) {
            return Err(corrupt("a codebook entry is not finite".into()));
        }
        Ok(Box::new(Product {
            dim,
            m,
            bits,
            similarity,
            books,
        }))
    }
}

/// A trained product quantizer with global codebooks.
#[derive(Debug, Clone)]
struct Product {
    dim: usize,
    m: usize,
    bits: u8,
    similarity: Similarity,
    /// `m x 2^bits x dsub`, sub-quantizer major.
    books: Vec<f32>,
}

impl Product {
    fn dsub(&self) -> usize {
        self.dim / self.m
    }

    fn entries(&self) -> usize {
        1 << self.bits
    }

    fn book(&self, s: usize) -> &[f32] {
        let len = self.entries() * self.dsub();
        &self.books[s * len..(s + 1) * len]
    }
}

/// Label `s` of a code of `bits`-bit labels.
fn label(code: &[u8], bits: u8, s: usize) -> usize {
    if bits == 8 {
        return usize::from(code[s]);
    }
    let bits = usize::from(bits);
    let off = s * bits;
    let mut v = u16::from(code[off / 8]) >> (off % 8);
    if off % 8 + bits > 8 {
        v |= u16::from(code[off / 8 + 1]) << (8 - off % 8);
    }
    usize::from(v & ((1 << bits) - 1))
}

impl Quantizer for Product {
    fn name(&self) -> &str {
        NAME
    }

    fn dimension(&self) -> usize {
        self.dim
    }

    fn similarity(&self) -> Similarity {
        self.similarity
    }

    fn code_len(&self) -> usize {
        (self.m * usize::from(self.bits)).div_ceil(8)
    }

    fn uses_centroid(&self) -> bool {
        false
    }

    /// Measured per code byte against PQ4's SIMD scan at equal bytes: about
    /// 3x for one gather per byte (8 bits), and more for labels that cross
    /// bytes.
    fn scan_cost(&self) -> f64 {
        if self.bits == 8 {
            SCAN_COST_BYTE_LABELS
        } else {
            SCAN_COST_PACKED_LABELS
        }
    }

    fn encode(&self, vector: &[f32], _centroid: &[f32], out: &mut [u8]) {
        assert_eq!(vector.len(), self.dim, "vector dimension");
        assert_eq!(out.len(), self.code_len(), "code length");
        let mut x = vec![0.; self.dim];
        prepare_vector(self.similarity, vector, &mut x);
        out.fill(0);
        let dsub = self.dsub();
        let bits = usize::from(self.bits);
        for (s, sub) in x.chunks_exact(dsub).enumerate() {
            let mut best = 0usize;
            let mut best_d = f32::INFINITY;
            for (j, entry) in self.book(s).chunks_exact(dsub).enumerate() {
                let d = lucene_util::simd::square_distance_f32(sub, entry);
                if d < best_d {
                    best_d = d;
                    best = j;
                }
            }
            let off = s * bits;
            // `best` is below 2^bits <= 256.
            let v = (best as u16) << (off % 8);
            out[off / 8] |= v as u8;
            if off % 8 + bits > 8 {
                out[off / 8 + 1] |= (v >> 8) as u8;
            }
        }
    }

    fn query_scorer(&self, query: &[f32]) -> Box<dyn QueryScorer + '_> {
        assert_eq!(query.len(), self.dim, "query dimension");
        let mut q = vec![0.; self.dim];
        prepare_vector(self.similarity, query, &mut q);
        let dsub = self.dsub();
        let entries = self.entries();
        let mut table = vec![0f32; self.m * entries];
        for (s, sub) in q.chunks_exact(dsub).enumerate() {
            for (slot, e) in table[s * entries..(s + 1) * entries]
                .iter_mut()
                .zip(self.book(s).chunks_exact(dsub))
            {
                *slot = if self.similarity == Similarity::Euclidean {
                    lucene_util::simd::square_distance_f32(sub, e)
                } else {
                    lucene_util::simd::dot_f32(sub, e)
                };
            }
        }
        Box::new(Scorer {
            table,
            m: self.m,
            bits: self.bits,
            similarity: self.similarity,
        })
    }

    fn state(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(6 + self.books.len() * 4);
        out.push(VERSION);
        out.push(self.bits);
        out.extend_from_slice(&(self.m as u32).to_le_bytes());
        out.extend(self.books.iter().flat_map(|v| v.to_le_bytes()));
        out
    }
}

/// A query's `m x 2^bits` lookup table.
struct Scorer {
    table: Vec<f32>,
    m: usize,
    bits: u8,
    similarity: Similarity,
}

impl QueryScorer for Scorer {
    fn set_centroid(&mut self, _: &[f32]) {}

    fn score(&self, code: &[u8]) -> f32 {
        assert_eq!(
            code.len(),
            (self.m * usize::from(self.bits)).div_ceil(8),
            "code length"
        );
        let entries = 1usize << self.bits;
        let sum: f32 = if self.bits == 8 {
            code.iter()
                .zip(self.table.chunks_exact(entries))
                .map(|(&j, row)| row[usize::from(j)])
                .sum()
        } else {
            // Eight labels fill `bits` whole bytes: read them as one word.
            let bits = usize::from(self.bits);
            let mask = entries as u64 - 1;
            let full = self.m / 8;
            let mut sum = 0f32;
            for (c, bytes) in code.chunks_exact(bits).take(full).enumerate() {
                let mut word = [0u8; 8];
                word[..bits].copy_from_slice(bytes);
                let word = u64::from_le_bytes(word);
                let rows = &self.table[c * 8 * entries..(c + 1) * 8 * entries];
                for i in 0..8 {
                    sum += rows[i * entries + ((word >> (i * bits)) & mask) as usize];
                }
            }
            for s in full * 8..self.m {
                sum += self.table[s * entries + label(code, self.bits, s)];
            }
            sum
        };
        match self.similarity {
            Similarity::Euclidean => 1. / (1. + sum),
            Similarity::MaximumInnerProduct => {
                lucene_util::quantization::scale_max_inner_product_score(sum)
            }
            _ => ((1. + sum) * 0.5).max(0.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Similarity::*;

    fn rows(n: usize, dim: usize) -> Vec<f32> {
        (0..n * dim)
            .map(|i| ((i * 37 % 101) as f32 - 50.) / 100.)
            .collect()
    }

    #[test]
    fn every_width_round_trips_and_scores_its_own_codes() {
        for bits in 1..=8u8 {
            for (dim, m) in [(8, 1), (8, 4), (12, 12), (24, 3)] {
                let data = rows(300, dim);
                let f = ProductFactory::new(m, bits);
                let q = f.train(dim, Euclidean, &data).unwrap();
                assert_eq!(q.dimension(), dim);
                assert!(!q.uses_centroid());
                if bits == 4 {
                    assert_eq!(q.name(), "pq4");
                    assert_eq!(q.code_len(), dim.div_ceil(2 * (dim / m)));
                    continue;
                }
                assert_eq!(q.name(), NAME);
                assert_eq!(q.code_len(), (m * usize::from(bits)).div_ceil(8));
                let copy = ProductFactory::new(1, 1)
                    .read(dim, Euclidean, &q.state())
                    .unwrap();
                assert_eq!(copy.state(), q.state());
                let mut codes = vec![0u8; 300 * q.code_len()];
                for (v, c) in data.chunks(dim).zip(codes.chunks_mut(q.code_len())) {
                    q.encode(v, &[], c);
                }
                let scorer = copy.query_scorer(&data[..dim]);
                let mut block = Vec::new();
                q.write_block(&codes, &mut block);
                let mut out = vec![0.; 300];
                scorer.score_block(&block, &mut out);
                for (s, c) in out.iter().zip(codes.chunks(q.code_len())) {
                    assert_eq!(*s, scorer.score(c));
                }
                // A vector's own code scores above the average code.
                let mean = out.iter().sum::<f32>() / out.len() as f32;
                assert!(out[0] > mean, "bits {bits} dim {dim} m {m}: {}", out[0]);
            }
        }
    }

    #[test]
    fn width_factory_picks_a_dividing_group_and_costs_scans() {
        let data = rows(300, 24);
        for (width, bits, m) in [(4, 8, 6), (5, 8, 4), (7, 6, 3), (30, 8, 1)] {
            let f = ProductWidthFactory::new(width, bits);
            assert_eq!(f.name(), NAME);
            let q = f.train(24, Euclidean, &data).unwrap();
            assert_eq!(q.code_len(), (m * usize::from(bits)).div_ceil(8));
            let want = if bits == 8 { 3.0 } else { 8.0 };
            assert_eq!(q.scan_cost(), want);
            let copy = f.read(24, Euclidean, &q.state()).unwrap();
            assert_eq!(copy.state(), q.state());
        }
        let pq4 = ProductWidthFactory::new(2, 4)
            .train(24, Euclidean, &data)
            .unwrap();
        assert_eq!(pq4.name(), "pq4");
        assert_eq!(pq4.scan_cost(), 1.0);
    }

    #[test]
    fn every_packed_width_encodes_each_entry_to_its_own_label() {
        // As many distinct rows as entries: each row is a codebook entry, so
        // it encodes to its own index in every sub-quantizer and scores exactly.
        let (dim, m) = (12, 12);
        for bits in [1u8, 2, 3, 5, 6, 7] {
            let n = 1usize << bits;
            let data: Vec<f32> = (0..n * dim)
                .map(|i| ((i / dim) * 7 + i % dim) as f32)
                .collect();
            let q = ProductFactory::new(m, bits)
                .train(dim, Euclidean, &data)
                .unwrap();
            let entries = (0..n).map(|r| &data[r * dim..(r + 1) * dim]);
            for (r, row) in entries.enumerate() {
                let mut code = vec![0; q.code_len()];
                q.encode(row, &[], &mut code);
                let book = |s: usize| {
                    let book = &q.state()[6 + 4 * s * n..6 + 4 * (s + 1) * n];
                    book.chunks_exact(4)
                        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                        .collect::<Vec<_>>()
                };
                for (s, &x) in row.iter().enumerate().take(m) {
                    assert_eq!(
                        book(s)[label(&code, bits, s)],
                        x,
                        "bits {bits} row {r} sub {s}"
                    );
                }
                assert_eq!(q.query_scorer(row).score(&code), 1.0, "bits {bits} row {r}");
            }
        }
    }

    #[test]
    fn labels_pack_across_bytes() {
        // Three 3-bit labels 5, 2, 7: 101 | 010 << 3 | 111 << 6 = 0b1101_0101 + 1 << 8.
        let code = [0b1101_0101u8, 0b1];
        assert_eq!(label(&code, 3, 0), 5);
        assert_eq!(label(&code, 3, 1), 2);
        assert_eq!(label(&code, 3, 2), 7);
    }

    #[test]
    fn exact_entries_score_exactly() {
        // Two rows of dimension 2 with m = 2, 8 bits: fewer rows than entries,
        // so every row is an entry and encodes without loss.
        let data = [1., 0., 0., 1.];
        for (sim, want) in [(Euclidean, 1.), (DotProduct, 1.)] {
            let q = ProductFactory::new(2, 8).train(2, sim, &data).unwrap();
            let mut c = vec![0; q.code_len()];
            q.encode(&[1., 0.], &[], &mut c);
            assert_eq!(q.query_scorer(&[1., 0.]).score(&c), want);
        }
    }

    #[test]
    fn invalid_inputs() {
        let data = rows(10, 6);
        for (m, bits) in [(0, 8), (4, 8), (7, 8), (3, 0), (3, 9)] {
            assert!(ProductFactory::new(m, bits)
                .train(6, Cosine, &data)
                .is_err());
        }
        assert!(ProductFactory::new(3, 8)
            .train(6, Cosine, &[f32::NAN; 6])
            .is_err());
        let state = ProductFactory::new(3, 8)
            .train(6, Cosine, &data)
            .unwrap()
            .state();
        let f = ProductFactory::new(1, 1);
        assert!(f.read(6, Cosine, &state[..5]).is_err());
        assert!(f.read(6, Cosine, &state[..state.len() - 4]).is_err());
        for (i, x) in [(0, 2), (1, 0), (1, 9), (2, 4)] {
            let mut bad = state.clone();
            bad[i] = x;
            assert!(f.read(6, Cosine, &bad).is_err(), "byte {i} = {x}");
        }
    }
}
