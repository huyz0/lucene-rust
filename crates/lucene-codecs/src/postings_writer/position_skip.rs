//! Position-tail layout, skip sampling and the full `.pos`/`.pay` block writers
//! of the postings writer (a move out of `postings_writer`).

use super::*;
/// Where a term's `.pos`/`.pay` full blocks begin, so `.doc`'s level-0 and
/// level-1 skip records can point at them.
///
/// Real Lucene never needs this: `Lucene104PostingsWriter` interleaves the
/// three files and samples `posOut.getFilePointer()`/`posBufferUpto` live at
/// every `flushDocBlock`. This writer builds each file whole, one term at a
/// time, so the same samples are *reconstructed* — which is exactly as exact,
/// because the flush schedule is arithmetic: a `.pos` block closes every 256
/// occurrences, doc-boundary-agnostic.
/// [`write_position_tail`]'s per-occurrence buffers, kept across a field's
/// terms so each term reuses the last one's allocations instead of growing
/// three fresh vectors push by push.
#[derive(Default)]
pub(super) struct PositionScratch {
    pub(super) deltas: Vec<i32>,
    pub(super) offset_start_deltas: Vec<i32>,
    pub(super) offset_lengths: Vec<i32>,
}

pub(super) struct PositionLayout {
    /// The term's `posStartFP`.
    pub(super) pos_start: u64,
    /// Its `.pay` start; `None` when the field has neither offsets nor
    /// payloads (no `.pay` bytes exist, and no `.pay` skip fields are
    /// written).
    pub(super) pay_start: Option<u64>,
    /// `.pos` absolute offset after `k + 1` full blocks, for `k` in
    /// `0..num_full_blocks`.
    pub(super) pos_block_fp: Vec<u64>,
    /// The same for `.pay`, empty when `pay_start` is `None`.
    pub(super) pay_block_fp: Vec<u64>,
    /// See [`write_position_tail`]'s return doc.
    pub(super) last_pos_block_offset: usize,
}

/// `Lucene104PostingsWriter`'s `posOut.getFilePointer()` / `posBufferUpto` /
/// `payOut.getFilePointer()` / `payloadByteUpto` at one doc-block boundary.
pub(super) struct PosSkipSample {
    pos_fp: u64,
    pos_upto: u8,
    pay_fp: u64,
    pay_upto: i32,
}

impl PositionLayout {
    /// The four values `flushDocBlock`/`writeLevel1SkipData` would have
    /// sampled after `occ` occurrences have been buffered.
    ///
    /// `occ` never exceeds this term's `totalTermFreq`, so `q` never exceeds
    /// `num_full_blocks` and every lookup is in range: [`validate_field`] runs
    /// before any of this and enforces `positions[i].len() == freq` for every
    /// document, which is what makes the caller's running occurrence count and
    /// this layout's block count the same quantity. All three lookups are
    /// still written as fallible ones rather than one panicking index beside
    /// two checked ones -- if that invariant is ever broken the failure should
    /// be a wrong pointer a differential test catches, not a panic inside a
    /// writer.
    ///
    /// `payload_lengths` is the term's per-occurrence payload lengths, empty
    /// when the field has no payloads (`payloadByteUpto` then stays `0`).
    fn sample(&self, occ: u64, payload_lengths: &[u32]) -> PosSkipSample {
        // ARITH: `BLOCK_SIZE` is the non-zero constant 256, so neither the
        // division nor the remainder can trap.
        #[allow(clippy::arithmetic_side_effects)]
        let (q, r) = (
            (occ / BLOCK_SIZE as u64) as usize,
            (occ % BLOCK_SIZE as u64) as u8,
        );
        // `.pos`/`.pay` offset after `q` full blocks.
        let after = |start: u64, ends: &[u64]| match q.checked_sub(1) {
            None => start,
            Some(k) => ends.get(k).copied().unwrap_or(0),
        };
        PosSkipSample {
            pos_fp: after(self.pos_start, &self.pos_block_fp),
            pos_upto: r,
            pay_fp: self
                .pay_start
                .map_or(0, |start| after(start, &self.pay_block_fp)),
            pay_upto: payload_byte_upto(payload_lengths, occ),
        }
    }
}

/// `payloadByteUpto` once `occ` occurrences are buffered: the payload bytes
/// of the occurrences since the last full 256-occurrence block, since
/// `addPosition`'s flush resets it to `0` the moment a block fills. Summed
/// at each (rare) skip sample instead of kept per occurrence for every term
/// of the field until its `.doc` pass.
// ARITH: `occ % BLOCK_SIZE <= occ`, so the subtraction cannot underflow, and
// the at most 255 summed `u32` lengths fit a `u64`.
#[allow(clippy::arithmetic_side_effects)]
pub(super) fn payload_byte_upto(payload_lengths: &[u32], occ: u64) -> i32 {
    let block_start = (occ - occ % BLOCK_SIZE as u64) as usize;
    payload_lengths
        .get(block_start..occ as usize)
        .map_or(0, |run| run.iter().map(|&l| u64::from(l)).sum::<u64>()) as i32
}

/// The running `level0LastPosFP`/`level1LastPosFP` (and their `.pay` twins)
/// that turn [`PositionLayout`]'s absolute samples into the *deltas* the wire
/// carries, plus the running occurrence count that indexes it.
///
/// One per term. `Lucene104PostingsWriter` keeps exactly these four fields and
/// resets them at `startTerm` (`Lucene104PostingsWriter.java:244-247`).
pub(super) struct PosSkipWriter<'a> {
    /// `None` for a field that does not index positions: no pos/pay skip
    /// sub-fields exist on the wire at all, and every method here is a no-op.
    layout: Option<&'a PositionLayout>,
    /// The term's payload lengths, empty when the field has no payloads.
    payload_lengths: &'a [u32],
    has_offsets_or_payloads: bool,
    /// Occurrences of the documents written so far — `flushDocBlock`'s
    /// implicit "everything `addPosition` has seen" watermark.
    occ: u64,
    level0_last_pos_fp: u64,
    level0_last_pay_fp: u64,
    level1_last_pos_fp: u64,
    level1_last_pay_fp: u64,
}

impl<'a> PosSkipWriter<'a> {
    pub(super) fn new(
        layout: Option<&'a PositionLayout>,
        payload_lengths: &'a [u32],
        has_offsets_or_payloads: bool,
    ) -> Self {
        let pos_start = layout.map_or(0, |l| l.pos_start);
        let pay_start = layout.and_then(|l| l.pay_start).unwrap_or(0);
        PosSkipWriter {
            layout,
            payload_lengths,
            has_offsets_or_payloads,
            occ: 0,
            level0_last_pos_fp: pos_start,
            level0_last_pay_fp: pay_start,
            level1_last_pos_fp: pos_start,
            level1_last_pay_fp: pay_start,
        }
    }

    /// Accounts for one `.doc` block's documents having been added, before
    /// its skip record is written — `addPosition` runs for every occurrence
    /// of every document in the block, then `flushDocBlock` samples.
    pub(super) fn add_block_docs(&mut self, block: &[(i32, i32)]) {
        if self.layout.is_some() {
            // ARITH: every freq is `>= 1` and `<= i32::MAX` (`validate_field`),
            // and a term has at most `i32::MAX` documents, so the running
            // occurrence count stays below 2^62.
            #[allow(clippy::arithmetic_side_effects)]
            {
                self.occ += block.iter().map(|&(_, f)| f as u64).sum::<u64>();
            }
        }
    }

    /// `flushDocBlock`'s `if (writePositions)` region
    /// (`Lucene104PostingsWriter.java:413-422`), written into the level-0
    /// record right after the impacts run.
    pub(super) fn write_level0(&mut self, out: &mut Vec<u8>) {
        let Some(layout) = self.layout else { return };
        let s = layout.sample(self.occ, self.payload_lengths);
        // `sample` falls back to 0 for an out-of-range block index rather
        // than panicking (see its doc comment), and a 0 there would make this
        // delta underflow. Java's is a `long` subtraction that wraps, and a
        // wrapped pointer delta is exactly the "wrong pointer a differential
        // test catches" that fallback is written for -- an underflow panic
        // inside the writer is not.
        out.write_vlong(s.pos_fp.wrapping_sub(self.level0_last_pos_fp) as i64);
        out.write_byte(s.pos_upto);
        self.level0_last_pos_fp = s.pos_fp;
        if self.has_offsets_or_payloads {
            out.write_vlong(s.pay_fp.wrapping_sub(self.level0_last_pay_fp) as i64);
            out.write_vint(s.pay_upto);
            self.level0_last_pay_fp = s.pay_fp;
        }
    }

    /// `writeLevel1SkipData`'s `if (writePositions)` region
    /// (`Lucene104PostingsWriter.java:513-521`), written into the level-1
    /// entry's `scratchOutput` right after the impacts run — so it lands
    /// *inside* the `skip1EndFP` extent but *outside* `numImpactBytes`.
    pub(super) fn write_level1(&mut self, out: &mut Vec<u8>) {
        let Some(layout) = self.layout else { return };
        let s = layout.sample(self.occ, self.payload_lengths);
        // `sample` falls back to 0 for an out-of-range block index rather
        // than panicking (see its doc comment), and a 0 there would make this
        // delta underflow. Java's is a `long` subtraction that wraps, and a
        // wrapped pointer delta is exactly the "wrong pointer a differential
        // test catches" that fallback is written for -- an underflow panic
        // inside the writer is not.
        out.write_vlong(s.pos_fp.wrapping_sub(self.level1_last_pos_fp) as i64);
        out.write_byte(s.pos_upto);
        self.level1_last_pos_fp = s.pos_fp;
        if self.has_offsets_or_payloads {
            out.write_vlong(s.pay_fp.wrapping_sub(self.level1_last_pay_fp) as i64);
            out.write_vint(s.pay_upto);
            self.level1_last_pay_fp = s.pay_fp;
        }
    }
}

/// Writes one full 256-occurrence `.pos` `PForUtil` block — no skip header
/// at all (unlike [`write_full_block`]'s `.doc` full blocks): `.pos` full
/// blocks are just a bare `for_util::pfor_encode`'d array of position deltas,
/// read back by a plain `for_util::pfor_decode` call with no header framing
/// whatsoever, per `crate::postings::read_positions`'s `num_full_blocks` loop.
/// `deltas` must be exactly `BLOCK_SIZE` (256) position deltas.
pub(super) fn write_full_position_block(out: &mut Vec<u8>, deltas: &[i32]) {
    debug_assert_eq!(deltas.len(), BLOCK_SIZE as usize);
    let mut vals = [0u32; for_util::BLOCK_SIZE];
    for (v, &d) in vals.iter_mut().zip(deltas) {
        *v = d as u32;
    }
    for_util::pfor_encode(&mut vals, out);
}

/// Writes one full 256-occurrence `.pay` offset block: two back-to-back
/// bare `PForUtil` arrays (offset start-deltas, then offset lengths), same
/// "no skip header at all" shape as [`write_full_position_block`] — the
/// exact write-side inverse of `crate::postings::read_positions`'s
/// `has_offsets` full-block branch (`Lucene104PostingsWriter.java:350-353`:
/// `pforUtil.encode(offsetStartDeltaBuffer, payOut);
/// pforUtil.encode(offsetLengthBuffer, payOut);`). Both slices must be
/// exactly `BLOCK_SIZE` (256) long.
pub(super) fn write_full_offset_block(out: &mut Vec<u8>, start_deltas: &[i32], lengths: &[i32]) {
    debug_assert_eq!(start_deltas.len(), BLOCK_SIZE as usize);
    debug_assert_eq!(lengths.len(), BLOCK_SIZE as usize);
    let mut starts = [0u32; for_util::BLOCK_SIZE];
    for (v, &d) in starts.iter_mut().zip(start_deltas) {
        *v = d as u32;
    }
    for_util::pfor_encode(&mut starts, out);
    let mut lens = [0u32; for_util::BLOCK_SIZE];
    for (v, &l) in lens.iter_mut().zip(lengths) {
        *v = l as u32;
    }
    for_util::pfor_encode(&mut lens, out);
}

/// Writes one full 256-occurrence `.pay` payload block: a bare `PForUtil`
/// array of raw (unsuppressed — see the module/`write_position_tail` doc
/// comments, full blocks never suppress repeated lengths, only the vint tail
/// does) payload lengths, followed by a vint byte-count and that many raw
/// payload bytes — the exact write-side inverse of `crate::postings::
/// read_positions`'s `has_payloads` full-block branch
/// (`Lucene104PostingsWriter.java:344-349`: `pforUtil.encode(payloadLengthBuffer,
/// payOut); payOut.writeVInt(payloadByteUpto); payOut.writeBytes(payloadBytes,
/// 0, payloadByteUpto);`). Always written *before* this same block's offset
/// fields (see [`write_full_offset_block`]) when both are present, matching
/// `addPosition`'s own payload-then-offsets order. `lengths` must be exactly
/// `BLOCK_SIZE` (256) long; `bytes` must be exactly `lengths.iter().sum()`
/// long.
pub(super) fn write_full_payload_length_block(out: &mut Vec<u8>, lengths: &[u32], bytes: &[u8]) {
    debug_assert_eq!(lengths.len(), BLOCK_SIZE as usize);
    debug_assert_eq!(
        lengths.iter().map(|&l| l as usize).sum::<usize>(),
        bytes.len()
    );
    let mut lens = [0u32; for_util::BLOCK_SIZE];
    lens.copy_from_slice(lengths);
    for_util::pfor_encode(&mut lens, out);
    out.write_vint(bytes.len() as i32);
    out.write_bytes(bytes);
}
