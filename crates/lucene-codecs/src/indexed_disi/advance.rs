//! Walking a region's documents: `IndexedDISI.advance`, beside the
//! `advanceExact` the rest of [`DisiCursor`] is.

use super::{DisiCursor, Method, Result, DENSE_BLOCK_LONGS, NO_MORE_DOCS};

impl DisiCursor<'_> {
    /// The first document at or after `target` that has a value,
    /// [`NO_MORE_DOCS`] when there is none: `IndexedDISI.advance`. The next
    /// `target` must be past the document returned, and [`Self::doc_id`] and
    /// [`Self::ordinal`] are that document's.
    ///
    /// # Panics
    ///
    /// As [`Self::advance_exact`]: `target` is behind the cursor.
    #[inline]
    pub fn advance(&mut self, target: i32) -> Result<i32> {
        // The next document is most often in the bitmap word the cursor is
        // in, with `index` counting the ones before `target`.
        // ARITH: `word_index` is below 1,024 once a word is loaded, and the
        // document is one of that word's 64.
        #[allow(clippy::arithmetic_side_effects)]
        if matches!(self.method, Method::Dense)
            && target & !63 == self.block | (self.word_index << 6)
            && target >= self.doc
        {
            let left = self.word >> (target & 63);
            if left != 0 {
                self.index = self.number_of_ones - i64::from(left.count_ones());
                self.doc = target + left.trailing_zeros() as i32;
                return Ok(self.doc);
            }
        }
        self.advance_slow(target)
    }

    #[inline(never)]
    fn advance_slow(&mut self, target: i32) -> Result<i32> {
        assert!(
            target >= self.doc && target >= 0,
            "IndexedDISI cursors are forward-only: advance({target}) after document {}",
            self.doc
        );
        if target == NO_MORE_DOCS {
            self.doc = target;
            return Ok(target);
        }
        let target_block = target & !0xFFFF;
        if self.block < target_block {
            self.advance_block(target_block)?;
        }
        let mut found = None;
        if self.block == target_block {
            found = self.advance_within_block(target);
            if found.is_none() {
                self.read_block_header()?;
            }
        }
        let doc = match found {
            Some(doc) => doc,
            // Every block holds a document, so the first of the next one.
            None => self
                .advance_within_block(self.block)
                .filter(|&doc| doc > target)
                .ok_or_else(|| {
                    lucene_store::Error::Corrupted(format!(
                        "IndexedDISI block at {} after document {target} is empty or out of order",
                        self.block
                    ))
                })?,
        };
        self.doc = doc;
        Ok(doc)
    }

    /// The current document's ordinal among the documents with a value, once
    /// [`Self::advance`] has returned it.
    pub fn ordinal(&self) -> i64 {
        self.index
    }

    /// `Method.advanceWithinBlock`: the first document of the loaded block at
    /// or after `target`, one of its documents.
    // ARITH: a document of the block is `block | low` with `low` below 65,536.
    // The word index stays below 1,024, `at + 8` within the bitmap's 8,192
    // bytes, and the ordinals below the block's own bounds.
    #[allow(clippy::arithmetic_side_effects)]
    fn advance_within_block(&mut self, target: i32) -> Option<i32> {
        if self.advance_exact_within_block(target) {
            return Some(target);
        }
        match self.method {
            Method::All => None,
            Method::Sparse => {
                let next = self.next_exist_doc_in_block;
                if next <= target & 0xFFFF {
                    return None;
                }
                // Read but pushed back, as `advanceExact` leaves it.
                let next = self.block | next;
                self.advance_exact_within_block(next).then_some(next)
            }
            Method::Dense => {
                let left = self.word >> (target & 63);
                if left != 0 {
                    // `index` already counts the documents before `target`.
                    return Some(target + left.trailing_zeros() as i32);
                }
                for at in self.word_index + 1..DENSE_BLOCK_LONGS as i32 {
                    let from = at as usize * 8;
                    let bytes = self.dense_bitmap.get(from..from + 8)?;
                    let word = u64::from_le_bytes(bytes.try_into().ok()?);
                    if word != 0 {
                        self.word = word;
                        self.word_index = at;
                        self.index = self.number_of_ones;
                        self.number_of_ones += i64::from(word.count_ones());
                        return Some(self.block | (at << 6 | word.trailing_zeros() as i32));
                    }
                }
                self.word = 0;
                self.word_index = DENSE_BLOCK_LONGS as i32 - 1;
                None
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use super::super::{decode_doc_ids, write_with_dense_rank_power, NO_RANK};
    use super::*;

    /// SPARSE, DENSE and ALL blocks, with absent blocks between them.
    fn docs() -> Vec<i32> {
        let mut docs: Vec<i32> = (0..3_000).map(|i| i * 7).collect();
        docs.extend((65_536..98_000).map(|i| i * 2).filter(|d| d % 5 != 0));
        docs.extend(4 * 65_536..5 * 65_536);
        docs.extend([9 * 65_536, 9 * 65_536 + 65_535, 12 * 65_536 + 7]);
        docs
    }

    #[test]
    fn advance_lands_on_the_first_document_at_or_after_the_target() {
        let docs = docs();
        for power in [NO_RANK, 9] {
            let (bytes, jumps) = write_with_dense_rank_power(&docs, power);
            assert_eq!(decode_doc_ids(&bytes, power).unwrap(), docs);
            for step in [1, 2, 63, 64, 1_000, 40_000, 70_000, 200_000] {
                let mut cursor = DisiCursor::new(&bytes, power, jumps);
                let mut target = 0;
                loop {
                    let at = docs.partition_point(|&d| d < target);
                    let want = docs.get(at).copied().unwrap_or(NO_MORE_DOCS);
                    assert_eq!(cursor.advance(target).unwrap(), want, "{step} {target}");
                    assert_eq!(cursor.doc_id(), want);
                    if want == NO_MORE_DOCS {
                        break;
                    }
                    assert_eq!(cursor.ordinal(), at as i64, "{step} {target}");
                    // Asking after the document it stands on moves nothing.
                    assert_eq!(cursor.advance_exact(want).unwrap(), Some(at));
                    target = want.saturating_add(step);
                }
                assert_eq!(cursor.advance(NO_MORE_DOCS).unwrap(), NO_MORE_DOCS);
            }
        }
    }

    #[test]
    fn advance_and_advance_exact_mix_on_one_cursor() {
        let docs = docs();
        let (bytes, jumps) = write_with_dense_rank_power(&docs, 9);
        let mut cursor = DisiCursor::new(&bytes, 9, jumps);
        let mut target = 0;
        for i in 0.. {
            if target > 13 * 65_536 {
                break;
            }
            let at = docs.partition_point(|&d| d < target);
            if i % 3 == 0 {
                let want = (docs.get(at) == Some(&target)).then_some(at);
                assert_eq!(cursor.advance_exact(target).unwrap(), want, "{target}");
                target += 1 + i % 90;
            } else {
                let want = docs.get(at).copied().unwrap_or(NO_MORE_DOCS);
                assert_eq!(cursor.advance(target).unwrap(), want, "{target}");
                target = want.saturating_add(1 + i % 50);
            }
        }
    }

    #[test]
    fn a_block_that_steps_back_is_corruption() {
        // Two SPARSE blocks of one document, the second numbered below the first.
        let bytes = [2u8, 0, 0, 0, 5, 0, 1, 0, 0, 0, 5, 0];
        let mut cursor = DisiCursor::new(&bytes, NO_RANK, -1);
        assert_eq!(cursor.advance(0).unwrap(), 2 * 65_536 + 5);
        assert!(cursor.advance(2 * 65_536 + 6).is_err());
    }
}
