use super::*;

impl LazyDocsCursor<'_> {
    /// `PostingsEnum.nextPostings(upTo, buffer)` (`BlockPostingsEnum`'s
    /// override): the current document and every later one in the **same
    /// decoded block** that is below `up_to`, with their frequencies, copied
    /// into `docs`/`freqs` (both cleared first). The cursor is left on the
    /// first document *not* returned -- the next one in the block, or the
    /// first one `>= up_to`, decoding the next block if it has to -- exactly
    /// as Java's trailing `advance(upTo)` leaves it.
    ///
    /// Empty output means the cursor is at or past `up_to` (or exhausted).
    ///
    /// This is what lets a scorer work a block at a time: one bulk copy of the
    /// already-decoded block instead of a `next_doc()` + `freq()` round trip
    /// per document, each returning a `Result`.
    ///
    /// Must be called with the cursor positioned on a document (after
    /// `next_doc`/`advance`), as Java asserts `needsRefilling == false`. A
    /// shallow move that has not been materialized is resolved by decoding the
    /// pending block and starting at its first document, since every document
    /// left in the previous block is behind the shallow target.
    pub fn next_postings(
        &mut self,
        up_to: i32,
        docs: &mut Vec<i32>,
        freqs: &mut Vec<i32>,
    ) -> Result<()> {
        self.next_postings_at_most(up_to, usize::MAX, docs, freqs)
    }

    /// Intersect a positioned bit-set block with a filter window without
    /// expanding rejected postings. The rank in the unfiltered word still
    /// identifies the frequency. Bit zero maps to `base`, missing words are
    /// zero. True consumes the rest of one block, even for an empty result.
    /// False leaves both cursor and output untouched for the normal batch path.
    pub fn try_masked_block(
        &mut self,
        base: i32,
        end: i32,
        mask: &[u64],
        docs: &mut Vec<i32>,
        freqs: &mut Vec<i32>,
    ) -> Result<bool> {
        let Some((origin, n)) = self.bits else {
            return Ok(false);
        };
        if !self.needs_freq
            || self.pending.is_some()
            || self.doc_id < origin
            || self.doc_id < base
            || self.doc_id >= end
            || self.prev_doc_id >= end
            || base < 0
        {
            return Ok(false);
        }
        docs.clear();
        freqs.clear();
        // The first posting may be in the middle of an unaligned word.
        // ARITH: each offset is the difference of i32 IDs widened to i64.
        #[allow(clippy::arithmetic_side_effects)]
        let delta = i64::from(origin) - i64::from(base);
        let first = (self.doc_id.wrapping_sub(origin) as u32 as usize) >> 6;
        for i in first..n {
            let word = self.scratch.bitset[i];
            // ARITH: at most 128 words per block, with an offset bounded by
            // the distance between two document IDs. Shifts are in 0..64.
            #[allow(clippy::arithmetic_side_effects)]
            let mut matches = {
                let offset = delta + (i * 64) as i64;
                let j = offset >> 6;
                let shift = (offset & 63) as u32;
                let mut allowed = mask.get(j as usize).copied().unwrap_or(0) >> shift;
                if shift != 0 {
                    allowed |= mask.get((j + 1) as usize).copied().unwrap_or(0) << (64 - shift);
                }
                word & allowed
            };
            if i == first {
                matches &= u64::MAX << (self.doc_id.wrapping_sub(origin) & 63);
            }
            while matches != 0 {
                // ARITH: bit < 64. A rank is bounded by the 8192 bits in
                // the block. A match is a document of the decoded block.
                #[allow(clippy::arithmetic_side_effects)]
                let (doc, rank) = {
                    let bit = matches.trailing_zeros();
                    let rank = usize::from(self.scratch.word_ranks[i])
                        + (word & ((1u64 << bit) - 1)).count_ones() as usize;
                    matches &= matches - 1;
                    (origin.wrapping_add((i * 64) as i32 + bit as i32), rank)
                };
                let freq = self
                    .block_freqs
                    .get(rank)
                    .ok_or_else(|| corrupted("bit-set rank exceeds posting block"))?;
                docs.push(doc);
                freqs.push(*freq);
            }
        }
        self.advance(self.prev_doc_id.saturating_add(1))?;
        Ok(true)
    }

    /// [`Self::next_postings`], returning at most `max` documents (`max >=
    /// 1`): a caller that must stop after a given number of matches -- a
    /// conjunction filling `Scorer.nextDocsAndScores`' batch of 64 -- takes
    /// no document from the block it cannot use.
    pub fn next_postings_at_most(
        &mut self,
        up_to: i32,
        max: usize,
        docs: &mut Vec<i32>,
        freqs: &mut Vec<i32>,
    ) -> Result<()> {
        docs.clear();
        freqs.clear();
        if self.pending.is_some() {
            self.refill()?;
            self.materialize_bits();
            self.doc_id = self.block_docs[0];
        }
        // The rest of this block is copied out as an array.
        self.materialize_bits();
        if self.doc_id < 0 || self.doc_id >= up_to {
            return Ok(());
        }
        let start = self.block_pos;
        let len = self.block_len;
        debug_assert!(start < len && self.block_docs[start] == self.doc_id);
        let block = &self.block_docs[start..len];
        // `computeBufferEndBoundary`: the whole rest of the block when its
        // last document is under `up_to`, else the first one that is not.
        let block_last = block.last().copied().unwrap_or(NO_MORE_DOCS);
        let n = if block_last < up_to {
            block.len()
        } else {
            find_next_geq(block, up_to)
        }
        .min(max.max(1));
        docs.extend_from_slice(&block[..n]);
        freqs.extend_from_slice(&self.block_freqs[start..len][..n]);
        // ARITH: `n <= len - start`, so `start + n <= len <= BLOCK_SIZE`.
        #[allow(clippy::arithmetic_side_effects)]
        let next = start + n;
        if next < len {
            self.block_pos = next;
            self.doc_id = self.block_docs[next];
            return Ok(());
        }
        // The block is used up: move on exactly as `advance` past its last
        // document would, which decodes the next block (if any).
        self.block_pos = len;
        self.advance(block_last.saturating_add(1))?;
        Ok(())
    }
}
