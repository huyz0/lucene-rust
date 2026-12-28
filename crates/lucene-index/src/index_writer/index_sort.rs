//! `IndexWriterConfig.setIndexSort`: the writer's sort and what it refuses.

use super::{sort_doc_values_type, Error, IndexWriter, IndexingConfig, Result};
use crate::segment_info;

impl IndexingConfig {
    /// `IndexWriter.updateNumericDocValue`/`updateBinaryDocValue`/
    /// `buildDocValuesUpdate`: `if (config.getIndexSortFields().contains(field))
    /// throw new IllegalArgumentException("cannot update docvalues field
    /// involved in the index sort, ...")`. The segment's *physical* order is
    /// defined by this column, and a doc-values update rewrites the column
    /// without moving any document, so the segment would keep claiming a sort
    /// it no longer satisfies -- silently, since nothing re-checks the order
    /// after an update.
    pub(crate) fn verify_not_index_sort_field(&self, field: &str) -> Result<()> {
        let sorts = [
            self.index_sort.as_deref().unwrap_or_default(),
            &self.cleared_index_sort,
        ];
        for sort in sorts {
            if sort.iter().any(|sf| sf.field == field) {
                return Err(Error::DocValuesUpdateOnIndexSortField {
                    field: field.to_string(),
                    sort: segment_info::describe_index_sort(Some(sort)),
                });
            }
        }
        Ok(())
    }
}

impl IndexWriter<'_> {
    /// `IndexWriterConfig.setIndexSort(Sort)`: fixes the (possibly
    /// multi-field) key every segment this writer flushes from here on is
    /// **physically ordered by**, and that the segment's `.si` records
    /// (`SegmentInfo.getIndexSort`, which a reader surfaces as
    /// `LeafMetaData.getSort()`).
    ///
    /// An index-sorted segment is not a segment with a sort recorded beside
    /// it: doc id 0 really is the smallest document by this key, doc id 1 the
    /// next, and so on, for **every** format the flush writes -- stored
    /// fields, postings, term vectors, norms, doc values and vectors alike.
    /// See [`IndexWriter::flush`] for how that is achieved here (one
    /// permutation applied to the document buffer before any format is
    /// built, rather than Java's per-format `Sorter.DocMap` remap).
    ///
    /// # What is validated, and against what in Java
    ///
    /// - **Non-empty** ([`Error::EmptyIndexSort`]). On disk `numSortFields ==
    ///   0` *is* "unsorted", so an empty sort has no encoding distinct from
    ///   `None`.
    /// - **Every sort field exists** in this writer's fixed `fields` list
    ///   ([`Error::UnknownIndexSortField`]). Java creates the field on
    ///   demand; this port's schema is fixed at [`IndexWriter::open`].
    /// - **Every sort field's doc-values type matches the kind of sort**
    ///   ([`Error::UnsupportedIndexSortField`]) --
    ///   `IndexingChain.validateIndexSortDVType`, which asks the
    ///   `SortField`'s own `IndexSorter` which column it reads: a numeric
    ///   `SortField` needs NUMERIC, a `SortedNumericSortField` needs
    ///   SORTED_NUMERIC, a `STRING` `SortField` needs SORTED, a
    ///   `SortedSetSortField` needs SORTED_SET and a `BinarySortField`
    ///   needs BINARY. The byte-keyed three sort by the rank of the
    ///   document's value ([`crate::index_sorter`]), which the flush computes
    ///   from the buffer before it permutes it -- the same ordinals Java's
    ///   `SortedDocValuesWriter` hands its comparator.
    ///
    ///   A `FLOAT`/`DOUBLE` sort *is* supported: Lucene's own
    ///   `FloatDocValuesField`/`DoubleDocValuesField` store
    ///   `Float.floatToRawIntBits`/`Double.doubleToRawLongBits` in a NUMERIC
    ///   column, and `FloatField`/`DoubleField` store
    ///   `NumericUtils.floatToSortableInt` in a SORTED_NUMERIC one --
    ///   [`segment_info::SortKeyComparator`] knows which encoding each kind
    ///   reads, so the caller stores what Lucene stores and nothing else
    ///   changes.
    /// - **Every sort field is actually opted into doc values**
    ///   ([`Error::IndexSortFieldWithoutDocValues`]). Java gets this for
    ///   free -- a field with a `DocValuesType` always gets a
    ///   `DocValuesWriter` -- but this writer's doc values are opt-in, and a
    ///   sort over a column nothing writes is a sort no reader can check:
    ///   real Lucene's `DocValues.getNumeric` substitutes an all-missing
    ///   instance rather than failing, so `CheckIndex.testSort` would compare
    ///   `maxDoc` equal keys and pass.
    /// - **Congruent with every segment already in the index**
    ///   ([`Error::IncongruentIndexSort`]) -- `IndexWriter.validateIndexSort`
    ///   plus `isCongruentSort`: the incoming sort must be a *prefix* of each
    ///   existing segment's, so that a later sort-preserving merge over them
    ///   is well defined. Checked against the last commit's segments and the
    ///   already-flushed-but-uncommitted ones, by reading each `.si`.
    /// - **No documents buffered** ([`Error::IndexSortChangedMidBuffer`]).
    ///   Java cannot reach this state at all: `IndexWriterConfig` is
    ///   snapshotted when the `IndexWriter` is constructed. Since this
    ///   writer's opt-ins are read at flush (see
    ///   [`IndexWriter::set_vector_field`]'s note on timing), changing the
    ///   sort mid-buffer would order one part of the batch by one key and
    ///   another part by another; refusing is the faithful lowering of "the
    ///   sort is fixed for the writer's life".
    ///
    /// Passing `None` clears the sort. That is *also* subject to the
    /// buffered-documents guard, and note it does not make an
    /// already-sorted index unsorted: existing segments keep their `.si`
    /// sort, a later `set_index_sort(Some(..))` must still be congruent
    /// with them, and doc-values updates of their sort fields stay refused.
    pub fn set_index_sort(&mut self, sort: Option<&[segment_info::IndexSortField]>) -> Result<()> {
        if self.buffered_docs() > 0 {
            return Err(Error::IndexSortChangedMidBuffer(self.buffered_docs()));
        }
        let Some(sort) = sort else {
            let cfg = self.cfg_mut();
            if let Some(old) = cfg.index_sort.take() {
                cfg.cleared_index_sort.extend(old);
            }
            return Ok(());
        };
        if sort.is_empty() {
            return Err(Error::EmptyIndexSort);
        }
        for sf in sort {
            let wanted = sort_doc_values_type(sf);
            let registered = self.cfg.field_by_name(&sf.field);
            if self.cfg.explicit {
                // Explicit documents register their fields as they arrive, as
                // Java's `IndexWriterConfig.setIndexSort` names fields no
                // document has yet: `register_field` checks the type then
                // (`IndexingChain.validateIndexSortDVType`).
                match registered {
                    Some(info) if info.doc_values_type != wanted => {
                        return Err(Error::UnsupportedIndexSortField(
                            sf.field.clone(),
                            info.doc_values_type,
                        ));
                    }
                    _ => continue,
                }
            }
            let info = registered.ok_or_else(|| Error::UnknownIndexSortField(sf.field.clone()))?;
            if info.doc_values_type != wanted {
                return Err(Error::UnsupportedIndexSortField(
                    sf.field.clone(),
                    info.doc_values_type,
                ));
            }
            if !self
                .cfg
                .doc_values_fields
                .iter()
                .any(|c| c.name == sf.field)
            {
                return Err(Error::IndexSortFieldWithoutDocValues(sf.field.clone()));
            }
        }
        self.validate_index_sort_against_existing_segments(sort)?;
        self.cfg_mut().index_sort = Some(sort.to_vec());
        Ok(())
    }

    /// The sort this writer is configured with, `None` when unsorted.
    pub fn index_sort(&self) -> Option<&[segment_info::IndexSortField]> {
        self.cfg.index_sort.as_deref()
    }

    /// `IndexWriter.validateIndexSort()`: every segment already in the index
    /// must carry a sort `incoming` is a prefix of. A segment with **no**
    /// sort fails just as hard as one with a different sort -- Java's
    /// `segmentIndexSort == null ||` branch -- because its documents are in
    /// insertion order and no merge could put them in key order without
    /// re-sorting them.
    fn validate_index_sort_against_existing_segments(
        &self,
        incoming: &[segment_info::IndexSortField],
    ) -> Result<()> {
        let existing_segments = self
            .segment_infos
            .segments
            .iter()
            .chain(self.flushed_segments.iter());
        for sci in existing_segments {
            let si_bytes = self.dir.open(&format!("{}.si", sci.segment_name))?.to_vec();
            let si = segment_info::parse_for_commit(&si_bytes, sci)?;
            let congruent = match &si.index_sort {
                None => false,
                Some(existing) => {
                    incoming.len() <= existing.len() && incoming[..] == existing[..incoming.len()]
                }
            };
            if !congruent {
                return Err(Error::IncongruentIndexSort {
                    segment: sci.segment_name.clone(),
                    existing: segment_info::describe_index_sort(si.index_sort.as_deref()),
                    incoming: segment_info::describe_index_sort(Some(incoming)),
                });
            }
        }
        Ok(())
    }
}
