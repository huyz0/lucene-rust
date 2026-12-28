//! What the writer remembers about its live segments, when they are replaced
//! by something other than a commit.

use super::IndexWriter;

impl IndexWriter<'_> {
    /// Call before the live segment list is changed in place: a rollback,
    /// `deleteAll`, another index imported, a fully deleted segment dropped,
    /// or a merge published without a commit. The next add sums the new
    /// list's documents, and the committed segments a rollback
    /// restores keep the generations written since: a generation given out
    /// twice would make two different sets of deletes or doc values equal to
    /// everything that identifies them by it (the soft-delete counts, an NRT
    /// view, a reopened reader). Java closes the writer on a rollback, so
    /// nothing outlives its generations there.
    pub(super) fn segments_replaced(&mut self) {
        self.segment_docs_total = None;
        for kept in &mut self.rollback_segments {
            let live =
                self.segment_infos.segments.iter().find(|s| {
                    s.segment_name == kept.segment_name && s.segment_id == kept.segment_id
                });
            let Some(live) = live else { continue };
            if live.next_write_del_gen() > kept.next_write_del_gen() {
                kept.set_next_write_del_gen(live.next_write_del_gen());
            }
            if live.next_write_field_infos_gen() > kept.next_write_field_infos_gen() {
                kept.set_next_write_field_infos_gen(live.next_write_field_infos_gen());
            }
            if live.next_write_doc_values_gen() > kept.next_write_doc_values_gen() {
                kept.set_next_write_doc_values_gen(live.next_write_doc_values_gen());
            }
        }
    }
}

#[cfg(test)]
mod tests;
