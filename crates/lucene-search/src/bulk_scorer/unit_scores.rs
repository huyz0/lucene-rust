//! Filtered BM25 scoring for terms with totalTermFreq == docFreq.
//! Each posting then has frequency one, so the norm byte determines the
//! entire score. Use the same f32 expression as the impacts bounds.

use super::{mask_bit, similarity, DocScores, Result, TermLeg};

pub(super) struct UnitScores<'a> {
    bytes: &'a [u8],
    scores: [f32; 256],
}

impl UnitScores<'_> {
    pub(super) fn gather(&self, out: &mut DocScores) -> bool {
        if let (Some(&first), Some(&last)) = (out.docs.first(), out.docs.last()) {
            if first < 0 || last as usize >= self.bytes.len() {
                return false;
            }
        }
        out.scores.extend(
            out.docs
                .iter()
                .map(|&d| self.scores[self.bytes[d as usize] as usize]),
        );
        true
    }
}

impl TermLeg<'_> {
    /// Amortize the table only over long lists with dense byte norms.
    pub(crate) fn prepare_unit_scores(&mut self) {
        if !self.unit_freq || self.cost < 4096 {
            return;
        }
        if let Some(n) = &self.norms {
            if let Some(bytes) = n.dense_bytes() {
                self.unit_scores = Some(Box::new(UnitScores {
                    bytes,
                    scores: n
                        .norm_inverse_table()
                        .map(|v| similarity::do_score(self.weight, 1.0, v)),
                }));
            }
        }
    }

    pub(crate) fn probe_score(&mut self) -> Result<f32> {
        if let Some(unit) = &self.unit_scores {
            if let Some(&b) = unit.bytes.get(self.cursor.doc_id() as usize) {
                return Ok(unit.scores[b as usize]);
            }
        }
        self.score()
    }

    pub(super) fn masked_unit_batch(
        &mut self,
        up_to: i32,
        mask: &[u64],
        base: i32,
        out: &mut DocScores,
    ) -> Result<()> {
        loop {
            self.ensure_competitive()?;
            self.cursor
                .next_postings_at_most(up_to, usize::MAX, &mut out.docs, &mut self.freqs)?;
            if out.docs.is_empty() {
                out.scores.clear();
                return Ok(());
            }
            // Only compact document IDs. Every frequency is one and the
            // next batch overwrites the scratch buffer. An empty intersection
            // is not the end of the postings.
            let mut kept = 0;
            for i in 0..out.docs.len() {
                let d = out.docs[i];
                out.docs[kept] = d;
                // ARITH: at most one survivor per input document.
                #[allow(clippy::arithmetic_side_effects)]
                {
                    kept += usize::from(mask_bit(mask, base, d));
                }
            }
            if kept != 0 {
                out.docs.truncate(kept);
                self.freqs.truncate(kept);
                return self.score_batch(out);
            }
        }
    }
}
