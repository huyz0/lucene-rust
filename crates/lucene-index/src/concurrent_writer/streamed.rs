//! A buffer's streamed stored fields: their charge against the RAM buffer,
//! and their move to a reserved segment's `.fdt` once they grow.
use super::*;

impl ConcurrentIndexWriter<'_> {
    /// Brings `dwpt`'s charge for its streamed stored fields to their heap
    /// now: returns what it grew by, and takes off what went to disk.
    pub(super) fn recharge_stored(dwpt: &mut Dwpt) -> usize {
        let now = dwpt
            .stored
            .get_mut()
            .as_ref()
            .map_or(0, StreamedStored::ram_bytes);
        let before = std::mem::replace(&mut dwpt.stored_charged, now);
        if now < before {
            dwpt.ram_bytes = dwpt.ram_bytes.saturating_sub(before.saturating_sub(now));
        }
        now.saturating_sub(before)
    }

    /// Moves a buffer's stored fields to the `.fdt` of a segment reserved
    /// for it once they pass [`lucene_codecs::stored_fields::SPILL_BYTES`], so from then on
    /// they go to disk as documents arrive (as Lucene's `StoredFieldsConsumer`
    /// writes through the segment a `DocumentsWriterPerThread` names when it
    /// starts) instead of waiting in memory for the flush and counting
    /// against the RAM buffer. The file is pinned in the deleter until the
    /// buffer's flush publishes or fails. Never waits for the control lock:
    /// when it is busy (a commit syncing), the buffer stays in memory and
    /// tries again with its next document.
    pub(super) fn move_stored_to_disk(&self, dwpt: &mut Dwpt) {
        let Some(stored) = dwpt.stored.get_mut().as_mut() else {
            return;
        };
        if !stored.wants_disk() {
            return;
        }
        let Ok(mut core) = self.core.try_lock() else {
            return;
        };
        let (name, id) = core.writer.reserve_segment();
        let fdt = stored.fdt_name(&name);
        core.writer.hold_new_files(std::slice::from_ref(&fdt));
        drop(core);
        match self.dir.create_output(&fdt) {
            Ok(out) => stored.move_to_disk(out, name, id),
            Err(_) => {
                let _ = lock(&self.core).writer.release_files(&[fdt]);
            }
        }
    }
}
