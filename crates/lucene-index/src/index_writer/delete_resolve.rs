use super::*;
use crate::buffered_updates::MAX_DOC_ID_UPTO;

// A query can read a column updated by the same batch. On a partial failure
// replaying against the new values could delete additional documents.
pub(super) fn retry_snapshot(
    packets: &[FrozenBufferedUpdates],
    committed: &[SegmentCommitInfo],
    flushed: &[SegmentCommitInfo],
) -> Option<Vec<SegmentCommitInfo>> {
    (packets.iter().any(|p| !p.delete_queries.is_empty())
        && packets.iter().any(|p| !p.field_updates.is_empty()))
    .then(|| committed.iter().chain(flushed).cloned().collect())
}

pub(super) fn restore_snapshot(
    snapshot: Option<Vec<SegmentCommitInfo>>,
    committed: &mut [SegmentCommitInfo],
    flushed: &mut [SegmentCommitInfo],
) {
    let Some(snapshot) = snapshot else { return };
    for (mut before, after) in snapshot
        .into_iter()
        .zip(committed.iter_mut().chain(flushed))
    {
        // Never reuse the names of files the failed attempt may have created.
        before.set_next_write_del_gen(after.next_write_del_gen());
        before.set_next_write_field_infos_gen(after.next_write_field_infos_gen());
        before.set_next_write_doc_values_gen(after.next_write_doc_values_gen());
        *after = before;
    }
}

/// Everything resolving a buffered delete against one segment needs, owned:
/// this port's slice of Java's `ReadersAndUpdates`. [`OpenedDeleteSegment::view`]
/// turns it into the borrowed form the resolvers take, which is the only way to
/// express "a `DocInput` borrowing the `.doc` bytes next to it" without a
/// self-referential struct.
pub(super) struct OpenedDeleteSegment {
    max_doc: usize,
    live_docs: Option<FixedBitSet>,
    /// The term dictionary and the `.doc` file's bytes -- the latter held as
    /// the `Input` the directory handed over rather than copied into a `Vec`
    /// (on an `MmapDirectory` that `Input` *is* the mapping, so a `to_vec()`
    /// would heap-copy the whole postings file on every buffered-delete
    /// round). Pooled across rounds ([`crate::reader_pool`]).
    postings: std::sync::Arc<crate::reader_pool::PooledPostings>,
    segment_id: [u8; ID_LENGTH],
    suffix: String,
}

impl IndexingConfig {
    /// `FrozenBufferedUpdates.apply(SegmentState[])` for one segment: resolve
    /// every applicable packet's term deletes, query deletes and doc-values
    /// updates against it, then write the results out as one `.liv` generation
    /// and one doc-values-update generation.
    ///
    /// Java resolves and writes per packet through a pooled
    /// `ReadersAndUpdates`; this port has no reader pool, so it opens the
    /// segment once, resolves *all* applicable packets against that one open,
    /// and writes once. Same outcome (deletes are a set union; doc-values
    /// updates are applied in ascending generation order so the newest still
    /// wins), one open and one generation bump instead of N.
    /// Returns whether this apply left the segment 100% hard-deleted, which is
    /// `closeSegmentStates`' `rld.isFullyDeleted()` -- see
    /// [`IndexWriter::drop_fully_deleted_segments`].
    pub(crate) fn apply_packets_to_segment(
        &self,
        dir: &dyn Directory,
        packets: &[FrozenBufferedUpdates],
        sci: &mut SegmentCommitInfo,
        pending_sort_map: Option<&(String, Vec<usize>)>,
    ) -> Result<bool> {
        let seg_gen = sci.buffered_deletes_gen;
        self.apply_packets_at_gen(dir, packets, sci, seg_gen, pending_sort_map)
    }

    /// `DocumentsWriterPerThread.flush`'s `applyDeletes` half: a segment just
    /// built, not yet published, has its own buffer's deletes resolved against
    /// it -- each limited to the documents added before it (in `sort_map`'s
    /// pre-sort order, when the flush sorted) -- by the thread that built it,
    /// with no writer lock held. Java does this during the flush too, from the
    /// in-RAM postings. The segment is then published with no private packet.
    /// Returns whether it left every document deleted.
    pub(crate) fn apply_flush_private_updates(
        &self,
        dir: &dyn Directory,
        private: &crate::buffered_updates::BufferedUpdates,
        sci: &mut SegmentCommitInfo,
        sort_map: Option<&(String, Vec<usize>)>,
    ) -> Result<bool> {
        // The packet and the segment share generation 0 for this one apply:
        // equal generations are what makes the per-entry limits apply.
        let packet = FrozenBufferedUpdates::new(private, Some(sci.segment_name.clone()))
            .with_flush_generation();
        self.apply_packets_at_gen(dir, std::slice::from_ref(&packet), sci, 0, sort_map)
    }

    pub(super) fn apply_packets_at_gen(
        &self,
        dir: &dyn Directory,
        packets: &[FrozenBufferedUpdates],
        sci: &mut SegmentCommitInfo,
        seg_gen: i64,
        pending_sort_map: Option<&(String, Vec<usize>)>,
    ) -> Result<bool> {
        let applicable: Vec<&FrozenBufferedUpdates> = packets
            .iter()
            .filter(|p| p.applies_to(seg_gen))
            .filter(|p| {
                // A segment-private packet belongs to exactly one segment;
                // `applies_to` alone would also let it reach an older segment
                // that happens to share the generation boundary.
                p.private_segment
                    .as_deref()
                    .is_none_or(|name| name == sci.segment_name)
            })
            .collect();
        if applicable.is_empty() {
            // Not a candidate for the fully-deleted drop: Java's
            // `openSegmentStates` never opened a state for it.
            return Ok(false);
        }

        // `ReadersAndUpdates.sortMap` for this segment, if this writer's
        // flush just sorted it. Every `docIDUpto` limit below is a position
        // in the **pre-sort** buffer, so a doc id from the sorted segment has
        // to be mapped back through `newToOld` before it is compared -- Java
        // does the same in `FrozenBufferedUpdates`' two `sortMap.newToOld(doc)
        // < limit` branches.
        let sort_map: Option<&Vec<usize>> = pending_sort_map
            .filter(|(name, _)| name == &sci.segment_name)
            .map(|(_, map)| map);
        // "Is this doc id below the packet's pre-sort limit?" -- the one
        // predicate every filter below uses, so the mapping cannot be applied
        // in one place and forgotten in another.
        let owned = self.open_segment_for_deletes(dir, sci)?;
        let opened = owned.view(dir, sci)?;
        let max_doc = opened.max_doc;
        // A doc id the postings decoder produced out of range is the
        // `DocOutOfRange` corruption `deletes::mark_deleted` reports; checking
        // it here, before `below_limit` indexes the sort map or `deleted` sets
        // a bit, keeps it an error rather than an index panic.
        let in_range = |doc_id: i32| -> std::result::Result<usize, deletes::Error> {
            usize::try_from(doc_id)
                .ok()
                .filter(|idx| *idx < max_doc)
                .ok_or(deletes::Error::DocOutOfRange { doc_id, max_doc })
        };
        let below_limit = |doc: usize, limit: i32| -> bool {
            match &sort_map {
                None => i64::try_from(doc).is_ok_and(|d| d < i64::from(limit)),
                Some(map) => map
                    .get(doc)
                    .is_some_and(|&old| i64::try_from(old).is_ok_and(|o| o < i64::from(limit))),
            }
        };
        // `below_limit` indexes the map by doc id. The invariant is
        // maintained by construction (the map is the permutation of the
        // buffer that became this segment, and the name filter above picks
        // the segment it names), but it is maintained by three separate
        // assignments rather than by a type, so pin it here.
        debug_assert!(
            sort_map.as_ref().is_none_or(|m| m.len() == opened.max_doc),
            "the sort map must have one entry per document of the segment it names"
        );
        // A set, not a list: `applyDocValuesUpdates` has to ask whether a doc
        // is already dead, and the same doc can be named by several packets.
        // A bitset over the segment's docs: one bit test per lookup, and it
        // comes out in doc id order for `apply_deletes`.
        let mut deleted = FixedBitSet::new(max_doc);
        // The deletes matched something; whether it was still live is asked
        // once, at the end.
        let mut any_deleted = false;
        // field number -> updates in ascending packet-generation order, so the
        // last write for a doc wins (`DocValuesFieldUpdates.mergedIterator`).
        let mut numeric_updates: Vec<PerFieldNumericUpdates> = Vec::new();
        let mut binary_updates: Vec<PerFieldBinaryUpdates> = Vec::new();

        let soft_field = self.soft_deletes_field().map(|f| f.name.as_str());
        let mut soft_mask = soft_deletes::SoftMask::default();

        for packet in &applicable {
            for (term, entry_limit) in &packet.delete_terms {
                let limit = packet.limit_for(seg_gen, *entry_limit);
                if sort_map.is_none() || limit == MAX_DOC_ID_UPTO {
                    term_delete::mark_term_docs(
                        opened.fields,
                        opened.doc_in.as_ref(),
                        &term.field,
                        &term.bytes,
                        query_bound(limit),
                        &mut deleted,
                    )?;
                    any_deleted = true;
                    continue;
                }
                let docs = term_delete::resolve_term_doc_ids(
                    opened.fields,
                    opened.doc_in.as_ref(),
                    opened.live_docs,
                    &term.field,
                    &term.bytes,
                )?;
                for d in docs {
                    let d = in_range(d)?;
                    if below_limit(d, limit) {
                        // FBS: `deleted` is `FixedBitSet::new(max_doc)` and
                        // `in_range` returned `d < max_doc`.
                        deleted.set(d);
                        any_deleted = true;
                    }
                }
            }
            for (query, entry_limit) in &packet.delete_queries {
                let limit = packet.limit_for(seg_gen, *entry_limit);
                // A sorted segment scatters the documents below the limit
                // across the whole doc id range, so the scan cannot stop
                // early -- Java's own sorted branch likewise drops the
                // `docID < limit` loop bound and filters instead.
                let bound = if sort_map.is_some() {
                    opened.max_doc
                } else {
                    query_bound(limit)
                };
                let docs = IndexWriter::resolve_delete_query(query, &opened, bound)?;
                for d in docs {
                    let d = in_range(d)?;
                    if below_limit(d, limit) {
                        // FBS: `deleted` is `FixedBitSet::new(max_doc)` and
                        // `in_range` returned `d < max_doc`.
                        deleted.set(d);
                        any_deleted = true;
                    }
                }
            }
            for (field, buffer) in &packet.field_updates {
                let Some(info) = self.field_by_name(field) else {
                    // Java's `verifyOrCreateDvOnlyField` already rejected an
                    // unknown field at buffer time; reaching here means the
                    // update was buffered before this writer's field list was
                    // in play, and there is nothing to write it against.
                    continue;
                };
                for update in &buffer.updates {
                    let limit = packet.limit_for(seg_gen, update.doc_id_upto);
                    let docs = term_delete::resolve_term_doc_ids(
                        opened.fields,
                        opened.doc_in.as_ref(),
                        opened.live_docs,
                        &update.term.field,
                        &update.term.bytes,
                    )?;
                    // `applyDocValuesUpdates` reads
                    // `segState.rld.getLiveDocs()`, which by then already
                    // reflects *this packet's* term and query deletes (Java
                    // runs the three in that order inside one
                    // `FrozenBufferedUpdates.apply`). So a document this packet
                    // just killed takes no update. `resolve_term_doc_ids` has
                    // already filtered by the segment's pre-pass live docs;
                    // `deleted` is the rest of the answer.
                    let mut matched: Vec<i32> = Vec::with_capacity(docs.len());
                    for d in docs {
                        let idx = in_range(d)?;
                        // FBS: `deleted` is `FixedBitSet::new(max_doc)` and
                        // `in_range` returned `idx < max_doc`.
                        if below_limit(idx, limit) && !deleted.get(idx) {
                            matched.push(d);
                        }
                    }
                    if let Some(soft) = soft_field.filter(|_| !matched.is_empty()) {
                        if !soft_mask.is_open() {
                            let si = self.reader_pool.segment_info(dir, sci)?;
                            soft_mask.open(soft, dir, sci, &si)?;
                        }
                        soft_mask.retain_live(&mut matched)?;
                        if field.as_str() == soft && applicable.len() > 1 {
                            let on = !matches!(update.value, UpdateValue::None);
                            soft_mask.mark(&matched, on);
                        }
                    }
                    if matched.is_empty() {
                        continue;
                    }
                    if buffer.is_numeric {
                        let value = match &update.value {
                            UpdateValue::Numeric(v) => Some(*v),
                            // `hasValue == false` -> `reset(doc)`.
                            _ => None,
                        };
                        let slot = entry_for(&mut numeric_updates, info.number);
                        slot.extend(matched.into_iter().map(|d| (d, value)));
                    } else {
                        let value = match &update.value {
                            UpdateValue::Binary(v) => Some(v.clone()),
                            _ => None,
                        };
                        let slot = entry_for(&mut binary_updates, info.number);
                        slot.extend(matched.into_iter().map(|d| (d, value.clone())));
                    }
                }
            }
            soft_mask.end_packet();
        }

        if any_deleted {
            if let Some(live) = opened.live_docs {
                deleted.and(live);
            }
            any_deleted = !deleted.scan_is_empty();
        }
        if any_deleted {
            // Ascending doc id order, straight off the bitset; every set bit
            // is below `max_doc`, which fits an `i32` (it is a `.si` count).
            let deleted_ids = std::iter::successors(deleted.next_set_bit(0), |&d| {
                d.checked_add(1).and_then(|n| deleted.next_set_bit(n))
            })
            .filter_map(|d| i32::try_from(d).ok());
            let updated = deletes::apply_deletes_with_codec(
                dir,
                sci,
                opened.live_docs,
                opened.max_doc,
                deleted_ids,
                self.codec.as_deref(),
            );
            if updated.is_err() {
                // `PendingDeletes.writeLiveDocs`' failure path:
                // `info.advanceNextWriteDelGen()`, so a retry never asks for
                // the name a failed attempt may have left behind.
                let next = sci.next_write_del_gen();
                sci.set_next_write_del_gen(next.saturating_add(1));
            }
            *sci = updated?;
        }

        if !numeric_updates.is_empty() || !binary_updates.is_empty() {
            self.write_doc_values_update_generation(dir, sci, &numeric_updates, &binary_updates)?;
        }
        // `PendingDeletes.isFullyDeleted`: `getDelCount() == info.info.maxDoc()`.
        Ok(i64::from(sci.del_count) == max_doc as i64)
    }

    /// Writes one doc-values-update generation for `sci` --
    /// `ReadersAndUpdates.writeFieldUpdates`, delegated to
    /// [`crate::field_updates`], which owns the file naming, the
    /// `FieldInfos` generation and the `SegmentCommitInfo` bookkeeping.
    ///
    /// The bytes are **real Lucene's**: each updated field's whole column is
    /// rewritten through the `Lucene90DocValuesFormat` writer into a
    /// generation-suffixed `.dvm`/`.dvd`/`.dvs` triple, and a new `.fnm`
    /// generation records the field's `FieldInfo.docValuesGen`.
    pub(super) fn write_doc_values_update_generation(
        &self,
        dir: &dyn Directory,
        sci: &mut SegmentCommitInfo,
        numeric: &[PerFieldNumericUpdates],
        binary: &[PerFieldBinaryUpdates],
    ) -> Result<()> {
        crate::field_updates::write_field_updates_with_codec(
            dir,
            sci,
            numeric,
            binary,
            &per_field_codec_suffix(DOC_VALUES_FORMAT_NAME),
            &self.fields,
            self.codec.as_deref(),
        )?;
        self.merging_updates
            .record(&sci.segment_name, numeric, binary);
        Ok(())
    }

    /// Opens exactly what resolving a buffered delete against one segment
    /// needs: its `max_doc` (from the `.si`, not from a stored-fields open --
    /// the doc count is already recorded there), its current live docs, and
    /// its term dictionary + `.doc` postings when it has any.
    ///
    /// This is the slice of Java's `ReaderPool`/`ReadersAndUpdates` that
    /// buffered deletes actually use. A segment with no postings files opens
    /// with an empty [`lucene_codecs::blocktree::BlockTreeFields`], which
    /// resolves every term to zero documents -- the same outcome as Java's
    /// `TermDocsIterator.nextTerm` returning null, and the reason a delete
    /// against a stored-fields-only segment is a legitimate no-op rather than
    /// an error.
    pub(super) fn open_segment_for_deletes(
        &self,
        dir: &dyn Directory,
        sci: &SegmentCommitInfo,
    ) -> Result<OpenedDeleteSegment> {
        let si = self.reader_pool.segment_info(dir, sci)?;
        let max_doc = si.doc_count as usize;

        let live_docs = if sci.del_gen >= 0 {
            let liv = dir.open(&deletes::liv_file_name(&sci.segment_name, sci.del_gen))?;
            Some(lucene_codecs::live_docs::parse(
                &liv,
                &sci.segment_id,
                sci.del_gen,
                max_doc,
                sci.del_count as usize,
            )?)
        } else {
            None
        };

        let postings = self.reader_pool.get_or_open(sci, || {
            Self::open_postings_for_deletes(dir, sci, &si, max_doc)
        })?;
        let suffix = postings.suffix.clone();
        Ok(OpenedDeleteSegment {
            max_doc,
            live_docs,
            postings,
            segment_id: sci.segment_id,
            suffix,
        })
    }

    /// The part of [`Self::open_segment_for_deletes`] that does not change
    /// between delete rounds, and so is pooled: the segment's term dictionary
    /// and `.doc` input, from `.cfs` for a compound segment.
    pub(super) fn open_postings_for_deletes(
        dir: &dyn Directory,
        sci: &SegmentCommitInfo,
        si: &segment_info::SegmentInfo,
        max_doc: usize,
    ) -> Result<crate::reader_pool::PooledPostings> {
        // A compound segment -- one real Lucene flushed -- keeps its term
        // dictionary inside `.cfs`, and its `.si` lists no `.tim` at all:
        // testing `si.files` alone would report "no postings" and every
        // delete against it would silently match nothing.
        let compound = if si.is_compound_file {
            Some(CompoundReader::open(
                dir,
                &sci.segment_name,
                &sci.segment_id,
            )?)
        } else {
            None
        };
        let seg_dir: &dyn Directory = match &compound {
            Some(c) => c,
            None => dir,
        };
        let seg_files: Vec<String> = match &compound {
            Some(c) => c.member_files(),
            None => si.files.clone(),
        };

        // The segment's own postings format: an older Lucene's segment names
        // its files (and frames their headers) after it, not after this
        // writer's.
        let (seg, suffix) = postings_file_base(&seg_files, &sci.segment_name);
        if !per_field_postings::has_postings_files(&seg_files) {
            return Ok(crate::reader_pool::PooledPostings {
                fields: lucene_codecs::blocktree::BlockTreeFields::empty(),
                doc_input: None,
                suffix,
                combined: false,
            });
        }

        // The segment's **own** field infos, every indexed field of them:
        // `blocktree::open` resolves the `.tmd`'s field numbers through this
        // list, and those numbers are the segment's -- a segment another
        // writer (real Lucene) produced numbers its fields its own way, which
        // this writer's schema need not match. Java's `SegmentReader` reads
        // the same `.fnm` for the same reason.
        let own = crate::field_updates::read_current_field_infos(seg_dir, sci, &seg_files)?;
        let field_infos = lucene_codecs::field_infos::FieldInfos {
            fields: own
                .fields
                .into_iter()
                .filter(|f| f.index_options != IndexOptions::None)
                .collect(),
        };
        // `PerFieldPostingsFormat` with more than one format: every group,
        // combined into one dictionary over one concatenated `.doc`.
        let suffixes = per_field_postings::group_suffixes(&seg_files, &sci.segment_name);
        if suffixes.len() > 1 || suffixes.iter().any(|s| is_foreign_postings_group(s)) {
            let mut opened = Vec::with_capacity(suffixes.len());
            for suffix in &suffixes {
                let seg = format!("{}_{suffix}", sci.segment_name);
                let open = |ext: &str| seg_dir.open(&format!("{seg}.{ext}"));
                let format = per_field_postings::format_of_suffix(suffix);
                let dictionary = per_field_postings::dictionary_extensions(format)
                    .iter()
                    .map(|ext| {
                        if !seg_files.contains(&format!("{seg}.{ext}"))
                            && !per_field_postings::dictionary_file_required(format, ext)
                        {
                            return Ok(lucene_store::directory::Input::Owned(Vec::new()));
                        }
                        open(ext)
                    })
                    .collect::<lucene_store::Result<Vec<_>>>()?;
                let doc = if seg_files.contains(&format!("{seg}.doc")) {
                    Some(open("doc")?)
                } else {
                    None
                };
                opened.push((suffix, dictionary, doc));
            }
            let groups: Vec<per_field_postings::GroupFiles<'_>> = opened
                .iter()
                .map(|(suffix, dictionary, doc)| per_field_postings::GroupFiles {
                    suffix,
                    dictionary: dictionary.iter().map(|d| &**d).collect(),
                    doc: doc.as_deref(),
                    pos: None,
                    pay: None,
                })
                .collect();
            let combined = per_field_postings::open_groups(
                &groups,
                &field_infos,
                &sci.segment_id,
                max_doc as i32,
            )?;
            return Ok(crate::reader_pool::PooledPostings {
                fields: combined.fields,
                doc_input: Some(lucene_store::directory::Input::Owned(combined.doc)),
                suffix,
                combined: true,
            });
        }
        // Borrowed from the directory's `Input` (a mapping, under
        // `MmapDirectory`), not copied: `blocktree::open` builds its own
        // structures from these and does not retain the slices, and the `.doc`
        // `Input` is kept alive in the returned struct for `DocInput` to
        // borrow.
        let tim = seg_dir.open(&format!("{seg}.tim"))?;
        let tip = seg_dir.open(&format!("{seg}.tip"))?;
        let tmd = seg_dir.open(&format!("{seg}.tmd"))?;
        let doc_input = seg_dir.open(&format!("{seg}.doc"))?;
        let fields = lucene_codecs::blocktree::open(
            &tim,
            &tip,
            &tmd,
            &field_infos,
            &sci.segment_id,
            &suffix,
            max_doc as i32,
        )?;
        Ok(crate::reader_pool::PooledPostings {
            fields,
            doc_input: Some(doc_input),
            suffix,
            combined: false,
        })
    }
}

impl OpenedDeleteSegment {
    fn view<'a>(
        &'a self,
        dir: &'a dyn Directory,
        sci: &'a SegmentCommitInfo,
    ) -> Result<DeleteSegmentView<'a>> {
        let doc_in = match &self.postings.doc_input {
            Some(bytes) if self.postings.combined => {
                Some(lucene_codecs::postings::DocInput::validated(bytes))
            }
            Some(bytes) => Some(lucene_codecs::postings::DocInput::open(
                bytes,
                &self.segment_id,
                &self.suffix,
            )?),
            None => None,
        };
        Ok(DeleteSegmentView {
            dir,
            sci,
            max_doc: self.max_doc,
            live_docs: self.live_docs.as_ref(),
            fields: &self.postings.fields,
            doc_in,
            search: Default::default(),
        })
    }
}

/// The borrowed view of an [`OpenedDeleteSegment`] the delete resolvers take.
pub(super) struct DeleteSegmentView<'a> {
    pub(super) dir: &'a dyn Directory,
    pub(super) sci: &'a SegmentCommitInfo,
    pub(super) max_doc: usize,
    pub(super) live_docs: Option<&'a FixedBitSet>,
    pub(super) fields: &'a lucene_codecs::blocktree::BlockTreeFields,
    pub(super) doc_in: Option<lucene_codecs::postings::DocInput<'a>>,
    /// The reader this segment's search predicates share.
    pub(super) search: crate::buffered_updates::SegmentScratch,
}

/// One field's resolved NUMERIC doc-values updates for one generation:
/// `(field number, (doc id, value-or-reset) pairs)`.
pub(super) type PerFieldNumericUpdates = (i32, Vec<(i32, Option<i64>)>);

/// One field's resolved BINARY doc-values updates for one generation.
pub(super) type PerFieldBinaryUpdates = (i32, Vec<(i32, Option<Vec<u8>>)>);

/// `IndexWriter.carryOverHardDeletes`: the merged documents of one source
/// that were live when the merge read it (`was_live`, `None` for all) and
/// are deleted in `current`.
pub(super) fn carry_deletes(
    dir: &dyn Directory,
    current: &SegmentCommitInfo,
    doc_id_map: &[i32],
    was_live: Option<&FixedBitSet>,
    carried: &mut Vec<i32>,
) -> Result<()> {
    let liv = dir.open(&deletes::liv_file_name(
        &current.segment_name,
        current.del_gen,
    ))?;
    let now_live = lucene_codecs::live_docs::parse(
        &liv,
        &current.segment_id,
        current.del_gen,
        doc_id_map.len(),
        current.del_count as usize,
    )?;
    for (doc, &merged_doc) in doc_id_map.iter().enumerate() {
        // FBS: `was_live` and `now_live` are the source's live docs, one bit
        // per document, as the doc map has one entry per document.
        if merged_doc >= 0 && was_live.is_none_or(|b| b.get(doc)) && !now_live.get(doc) {
            carried.push(merged_doc);
        }
    }
    Ok(())
}

/// `ReadersAndUpdates.mergingDVUpdates`: the doc-values updates each
/// segment a running merge reads takes after the merge's snapshot, in the
/// order they were written, by the segment's own doc ids. Registered at
/// [`IndexWriter::begin_merge`], taken at [`IndexWriter::finish_merge`],
/// dropped when the merge is abandoned. Shared, not copied, when the
/// configuration is.
#[derive(Default)]
pub(super) struct MergingUpdates {
    by_segment: std::sync::Mutex<std::collections::HashMap<String, SourceUpdates>>,
}

impl IndexingConfig {
    /// The segments buffering doc-values updates for a running merge now.
    #[cfg(test)]
    pub(crate) fn merging_segments_buffering(&self) -> usize {
        self.merging_updates.lock().len()
    }
}

/// One merging segment's buffered updates.
#[derive(Default)]
pub(super) struct SourceUpdates {
    numeric: Vec<PerFieldNumericUpdates>,
    binary: Vec<PerFieldBinaryUpdates>,
}

impl MergingUpdates {
    fn lock(&self) -> std::sync::MutexGuard<'_, std::collections::HashMap<String, SourceUpdates>> {
        // The map holds plain values: a panic elsewhere leaves it usable.
        self.by_segment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// `ReadersAndUpdates.setIsMerging`: start buffering for `segments`.
    pub(super) fn start(&self, segments: &[String]) {
        let mut map = self.lock();
        for name in segments {
            map.insert(name.clone(), SourceUpdates::default());
        }
    }

    /// `ReadersAndUpdates.dropMergingUpdates`: stop buffering for `segments`.
    pub(super) fn stop(&self, segments: &[String]) {
        let mut map = self.lock();
        for name in segments {
            map.remove(name);
        }
    }

    /// `ReadersAndUpdates.addDVUpdate`'s `if (isMerging)` branch: a
    /// generation just written to `segment` is buffered too when a merge
    /// reads it.
    pub(super) fn record(
        &self,
        segment: &str,
        numeric: &[PerFieldNumericUpdates],
        binary: &[PerFieldBinaryUpdates],
    ) {
        let mut map = self.lock();
        let Some(buffered) = map.get_mut(segment) else {
            return;
        };
        for (number, docs) in numeric {
            super::entry_for(&mut buffered.numeric, *number).extend_from_slice(docs);
        }
        for (number, docs) in binary {
            super::entry_for(&mut buffered.binary, *number).extend(docs.iter().cloned());
        }
    }

    /// What `segment` buffered; it stops buffering.
    pub(super) fn take(&self, segment: &str) -> SourceUpdates {
        self.lock().remove(segment).unwrap_or_default()
    }
}

/// The doc values a merge's sources gained while it ran, by the merged
/// segment's documents.
#[derive(Default)]
pub(super) struct CarriedValues {
    numeric: Vec<PerFieldNumericUpdates>,
    binary: Vec<PerFieldBinaryUpdates>,
}

impl CarriedValues {
    /// `IndexWriter.commitMergedDeletesAndUpdates`' doc-values half: one
    /// source's buffered updates, replayed in order through the merge's map
    /// of its documents (`-1` for one the merge dropped). A later update of
    /// a document still wins, as the generation writer keeps the last.
    pub(super) fn add(&mut self, buffered: SourceUpdates, doc_id_map: &[i32]) {
        let merged = |doc: i32| {
            usize::try_from(doc)
                .ok()
                .and_then(|d| doc_id_map.get(d))
                .copied()
                .filter(|&m| m >= 0)
        };
        for (number, docs) in buffered.numeric {
            let slot = super::entry_for(&mut self.numeric, number);
            slot.extend(docs.into_iter().filter_map(|(d, v)| Some((merged(d)?, v))));
        }
        for (number, docs) in buffered.binary {
            let slot = super::entry_for(&mut self.binary, number);
            slot.extend(docs.into_iter().filter_map(|(d, v)| Some((merged(d)?, v))));
        }
    }

    /// Writes them as the merged segment's first update generation.
    pub(super) fn write(
        &self,
        dir: &dyn Directory,
        info: &mut SegmentCommitInfo,
        cfg: &IndexingConfig,
    ) -> Result<()> {
        if self.numeric.is_empty() && self.binary.is_empty() {
            return Ok(());
        }
        cfg.write_doc_values_update_generation(dir, info, &self.numeric, &self.binary)
    }
}

/// What [`resolve_term_span`]'s classifier decides for one term.
pub(super) enum TermSpan {
    /// The term is in the query's span: take its documents.
    Take,
    /// Below the span; keep walking.
    Skip,
    /// Past the span; the dictionary is sorted, so nothing after it can match.
    Stop,
}

/// The shared term-dictionary walk behind `PrefixQuery` and
/// `TermRangeQuery`: from the first term at or after `start`, letting
/// `classify` decide per term whether it contributes documents, is skipped,
/// or ends the walk. Seeking to the span's start and ending the walk early
/// make a prefix or a range cost the matching span rather than the whole
/// field, as `AutomatonQuery`'s `IntersectTermsEnum` does.
pub(super) fn resolve_term_span(
    opened: &DeleteSegmentView<'_>,
    field: &str,
    start: &[u8],
    classify: impl Fn(&[u8]) -> TermSpan,
) -> Result<Vec<i32>> {
    let Some(field_terms) = opened.fields.field(field) else {
        return Ok(Vec::new());
    };
    let mut out = DocUnion::default();
    let mut terms = field_terms.iter();
    let mut on = terms.try_seek_ceil(start)? != lucene_codecs::blocktree::SeekStatus::End;
    while on {
        #[cfg(test)]
        SPAN_TERMS.set(SPAN_TERMS.get().saturating_add(1));
        match terms.term().map_or(TermSpan::Stop, &classify) {
            TermSpan::Take => {
                if let Some(found) = terms.try_seeked_term()? {
                    out.add(term_delete::found_term_doc_ids(
                        field_terms,
                        &found,
                        opened.doc_in.as_ref(),
                        opened.live_docs,
                    )?);
                }
            }
            TermSpan::Skip => {}
            TermSpan::Stop => break,
        }
        on = terms.try_next_term()?.is_some();
    }
    Ok(out.finish())
}

// Terms [`resolve_term_span`] looked at.
#[cfg(test)]
thread_local! {
    pub(super) static SPAN_TERMS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The documents several terms or clauses match, each kept once. Duplicates
/// are dropped as they pile up, so the most held is a small multiple of the
/// distinct documents however far the inputs overlap.
#[derive(Default)]
pub(super) struct DocUnion {
    docs: Vec<i32>,
    /// `docs` is sorted and deduplicated when it grows past this.
    limit: usize,
}

impl DocUnion {
    const MIN_LIMIT: usize = 4096;

    pub(super) fn add(&mut self, docs: Vec<i32>) {
        if self.docs.is_empty() {
            self.docs = docs;
            return;
        }
        self.docs.extend(docs);
        if self.docs.len() > self.limit.max(Self::MIN_LIMIT) {
            self.compact();
            self.limit = self.docs.len().saturating_mul(2);
        }
    }

    #[cfg(test)]
    pub(super) fn held(&self) -> usize {
        self.docs.len()
    }

    fn compact(&mut self) {
        // A stable sort merges the runs the inputs came in.
        self.docs.sort();
        self.docs.dedup();
    }

    /// Every document once, ascending.
    pub(super) fn finish(mut self) -> Vec<i32> {
        self.compact();
        self.docs
    }
}

impl IndexWriter<'_> {
    /// `FrozenBufferedUpdates.applyQueryDeletes`' scorer walk.
    ///
    /// `max_doc_bound` bounds the doc space [`DeleteQuery::MatchAll`] and
    /// [`DeleteQuery::Not`] enumerate. The packet filters all other results
    /// through its pre-sort document limit after resolution.
    fn resolve_delete_query(
        query: &DeleteQuery,
        opened: &DeleteSegmentView<'_>,
        max_doc_bound: usize,
    ) -> Result<Vec<i32>> {
        // FBS: `live` is asked only of docs below `opened.max_doc`, the
        // segment's live-docs length.
        let live = |doc: i32| opened.live_docs.is_none_or(|b| b.get(doc as usize));
        Ok(match query {
            DeleteQuery::Search(q) => q.resolve(opened.dir, opened.sci, &opened.search)?,
            DeleteQuery::Term(term) => term_delete::resolve_term_doc_ids(
                opened.fields,
                opened.doc_in.as_ref(),
                opened.live_docs,
                &term.field,
                &term.bytes,
            )?,
            DeleteQuery::MatchAll => (0..max_doc_bound.min(opened.max_doc) as i32)
                .filter(|&d| live(d))
                .collect(),
            // Every term from the prefix on starts with it until one does not.
            DeleteQuery::Prefix { field, prefix } => {
                resolve_term_span(opened, field, prefix, |t| {
                    if t.starts_with(prefix) {
                        TermSpan::Take
                    } else {
                        TermSpan::Stop
                    }
                })?
            }
            DeleteQuery::TermRange {
                field,
                lower,
                upper,
                include_lower,
                include_upper,
            } => resolve_term_span(opened, field, lower.as_deref().unwrap_or_default(), |t| {
                if !*include_lower && lower.as_deref() == Some(t) {
                    return TermSpan::Skip;
                }
                if let Some(hi) = upper {
                    let above = if *include_upper {
                        t > hi.as_slice()
                    } else {
                        t >= hi.as_slice()
                    };
                    if above {
                        return TermSpan::Stop;
                    }
                }
                TermSpan::Take
            })?,
            DeleteQuery::Any(clauses) => {
                let mut out = DocUnion::default();
                for clause in clauses {
                    out.add(Self::resolve_delete_query(clause, opened, max_doc_bound)?);
                }
                out.finish()
            }
            DeleteQuery::All(clauses) => {
                let mut iter = clauses.iter();
                let Some(first) = iter.next() else {
                    // `BooleanQuery` with no MUST clause matches nothing.
                    return Ok(Vec::new());
                };
                let mut out = Self::resolve_delete_query(first, opened, max_doc_bound)?;
                out.sort_unstable();
                out.dedup();
                for clause in iter {
                    // An empty required clause: no other can add a document.
                    if out.is_empty() {
                        break;
                    }
                    let mut next = Self::resolve_delete_query(clause, opened, max_doc_bound)?;
                    next.sort_unstable();
                    next.dedup();
                    out.retain(|d| next.binary_search(d).is_ok());
                }
                out
            }
            DeleteQuery::Not(inner) => {
                let mut excluded = Self::resolve_delete_query(inner, opened, max_doc_bound)?;
                excluded.sort_unstable();
                excluded.dedup();
                (0..max_doc_bound.min(opened.max_doc) as i32)
                    .filter(|&d| live(d) && excluded.binary_search(&d).is_err())
                    .collect()
            }
        })
    }

    /// The atomic delete-by-term + add-document real Lucene calls
    /// `updateDocument`, committed at once: the term delete is resolved
    /// against every segment `delete_sources` supplies an opened source for
    /// and `doc` is flushed as a brand-new segment
    /// ([`update_document::update_segments`]), then both publish in one
    /// `segments_N` through the same commit tail as
    /// [`IndexWriter::delete_documents_with_sources`] (version above every NRT
    /// snapshot, minimum segment version and soft-delete counts stamped).
    /// Unlike [`IndexWriter::add_document`], this is **not** buffered.
    ///
    /// Live docs in `delete_sources` must be current: a source whose live
    /// docs disagree with the commit's delete count is refused
    /// ([`term_delete::Error::StaleLiveDocs`]).
    ///
    /// The new segment holds stored fields only, so a writer that indexes
    /// anything else is refused ([`Error::StoredOnlyUpdate`]).
    ///
    /// On `Err` nothing is published: the segment list, version and commit id
    /// are unchanged -- unless the error is the deletion policy's own, which
    /// runs once the commit is written, as in Java's `finishCommit`. The segment name this attempt claimed is burned, as
    /// `IndexWriter.newSegmentName()` burns it, and a failed `segments_N`
    /// write still advances the generation (`startCommit`), so a retry never
    /// writes over files the failed attempt may have left.
    #[allow(clippy::too_many_arguments)]
    pub fn update_document_with_sources(
        &mut self,
        delete_sources: &[SegmentDeleteSource],
        field: &str,
        term: &[u8],
        new_doc: Document,
    ) -> Result<&SegmentInfos> {
        self.write_pending_try_changes()?;
        if self.prepared_commit.is_some() {
            return Err(Error::PreparedCommitPending("update_document"));
        }
        self.cfg.check_stored_only()?;
        self.reserve_docs(1)?;
        let new_segment_name = self.new_segment_name();
        let new_segment_id = generate_segment_id(self.segment_infos.counter);

        // `new_segment_name` bumped `segment_infos.counter`, so the commit
        // below carries a counter past the new segment and a fresh writer
        // never hands out its name again.
        let created = CreatedOutputs::new(self.dir);
        let updated_segments = update_document::update_segments(
            &created,
            &self.segment_infos,
            delete_sources,
            field,
            term,
            update_document::NewSegment {
                name: &new_segment_name,
                id: new_segment_id,
                codec_name: &self.cfg.codec_name,
                lucene_version: self.cfg.lucene_version,
                fields: &self.cfg.fields,
                docs: std::slice::from_ref(&new_doc),
                use_compound_file: self.cfg.use_compound_file,
            },
        )
        .map_err(Error::from);
        self.commit_updated_segments(updated_segments, &created)
    }

    /// Deletes every live doc matching `(field, term)` in whichever of this
    /// writer's current segments `delete_sources` supplies an opened source
    /// for -- delegates to
    /// [`term_delete::resolve_and_apply_term_delete`] per matching segment,
    /// then commits the whole updated segment list as one new `segments_N`
    /// generation (same atomicity shape as
    /// [`IndexWriter::update_document`]: either every targeted segment's
    /// `.liv` update lands in the same commit, or -- on the first failure --
    /// nothing commits and this writer's state is unchanged).
    ///
    /// A segment with no matching entry in `delete_sources` is left
    /// untouched (same "caller supplies whatever it has open" scope as
    /// [`update_document::SegmentDeleteSource`]'s own doc comment).
    pub fn delete_documents_with_sources(
        &mut self,
        delete_sources: &[SegmentDeleteSource],
        field: &str,
        term: &[u8],
    ) -> Result<&SegmentInfos> {
        self.write_pending_try_changes()?;
        if self.prepared_commit.is_some() {
            return Err(Error::PreparedCommitPending("delete_documents"));
        }
        let created = CreatedOutputs::new(self.dir);
        let updated_segments = self
            .segment_infos
            .segments
            .iter()
            .map(|sci| {
                match delete_sources
                    .iter()
                    .find(|src| src.segment_name == sci.segment_name)
                {
                    Some(src) => term_delete::resolve_and_apply_term_delete(
                        &created,
                        sci,
                        src.fields,
                        src.doc_in,
                        src.live_docs,
                        src.max_doc,
                        field,
                        term,
                    )
                    .map_err(Error::from),
                    None => Ok(sci.clone()),
                }
            })
            .collect();
        self.commit_updated_segments(updated_segments, &created)
    }

    /// The commit tail of the with-sources update and delete: publishes
    /// `updated_segments` as the next generation, with the version kept above
    /// every NRT snapshot's, the minimum segment version and soft-delete
    /// counts stamped, and the generation advanced on error as on success.
    /// When anything up to the write of `segments_N` failed, the operation's
    /// own files (`created`) are deleted: a retry writes the same live-docs
    /// generations.
    fn commit_updated_segments(
        &mut self,
        updated_segments: Result<Vec<SegmentCommitInfo>>,
        created: &CreatedOutputs<'_>,
    ) -> Result<&SegmentInfos> {
        if let Err(e) = updated_segments.and_then(|s| self.publish_updated_segments(s)) {
            let created: Vec<String> = created.files().iter().cloned().collect();
            let _ = self.deleter.delete_new_files(&created);
            return Err(e);
        }
        self.checkpoint_committed()?;
        Ok(&self.segment_infos)
    }

    fn publish_updated_segments(&mut self, updated_segments: Vec<SegmentCommitInfo>) -> Result<()> {
        let mut new_segment_infos = self.segment_infos.clone();
        // ARITH: `segment_infos::parse` rejects any generation, version or
        // counter outside `-1..=MAX_GENERATION` (`i64::MAX / 2`), and
        // `segment_infos::write` refuses to persist one, so every value this
        // writer can be holding is at most `i64::MAX / 2` -- climbing from
        // there to `i64::MAX` would take 2^62 further commits. See
        // `segment_infos::MAX_GENERATION`.
        #[allow(clippy::arithmetic_side_effects)]
        {
            new_segment_infos.generation += 1;
            new_segment_infos.version += 1;
        }
        // Above every version an NRT snapshot was given, so `getVersion`
        // stays monotonic across snapshots and commits (see `crate::nrt`).
        // Never used with NRT readers, `max_version` is -1 and this is a
        // no-op.
        new_segment_infos.version = new_segment_infos
            .version
            .max(self.nrt.max_version.saturating_add(1));
        new_segment_infos.id = generate_segment_id(new_segment_infos.generation);
        new_segment_infos.segments = updated_segments;
        self.stamp_min_segment_version(&mut new_segment_infos)?;
        self.stamp_soft_delete_counts(&mut new_segment_infos)?;
        // This commits on its own: sync what the commit names first
        // (`startCommit`).
        self.deleter.sync_commit_files(&new_segment_infos)?;
        new_segment_infos.format_version = self.segment_infos_format_version();
        let written = segment_infos::write(&new_segment_infos, self.dir);
        // `updateGeneration` on error as on success (`startCommit`).
        self.segment_infos.generation = new_segment_infos.generation;
        written?;
        self.last_commit_change_count = self.change_count;

        self.segment_infos = new_segment_infos;
        // `finishCommit`: `rollbackSegments =
        // pendingCommit.createBackupSegmentInfos()`. This is the one place a
        // commit becomes durable, so it is the one place the rollback snapshot
        // moves forward.
        self.rollback_segments = self.segment_infos.segments.clone();
        Ok(())
    }
}

/// A flushing buffer's own term deletes, for
/// [`IndexingConfig::build_and_write_segment`] to resolve against the terms it
/// has just inverted, before they are written -- `FreqProxTermsWriter.applyDeletes`,
/// which Java runs during the flush over the in-RAM postings for the same
/// reason: most of a buffer's delete terms (an update issued on another
/// thread, say) match nothing in it, and a miss in memory is a binary search
/// where a miss against the written segment is a term-dictionary seek.
pub(crate) struct FlushDeletes<'a> {
    /// Term -> the buffer position the delete was issued at.
    pub(crate) terms: &'a std::collections::HashMap<std::sync::Arc<Term>, i32>,
    /// Whether a document of the built segment is below a delete's limit
    /// (through the flush's sort map, when it sorted).
    pub(crate) below_limit: &'a dyn Fn(i32, i32) -> bool,
    /// The documents the terms delete; meaningful only once `resolved`.
    pub(crate) deleted: FixedBitSet,
    /// Set when the build resolved `terms` -- only the fast inversion path
    /// does; after any other the caller resolves them against the segment.
    pub(crate) resolved: bool,
}

impl FlushDeletes<'_> {
    /// Resolves the delete terms naming `field` against its postings, sorted
    /// by term bytes as [`crate::inverter::FieldInverter::into_term_postings`]
    /// returns them.
    pub(super) fn resolve_field(&mut self, field: &str, terms: &[TermPostings]) {
        for (term, &limit) in self.terms.iter().filter(|(t, _)| t.field == field) {
            if let Ok(i) = terms.binary_search_by(|p| p.term.as_slice().cmp(&term.bytes)) {
                for &(doc, _) in &terms[i].docs {
                    if (self.below_limit)(doc, limit) {
                        // FBS: a document of the buffer the set was sized for.
                        self.deleted.set(doc as usize);
                    }
                }
            }
        }
    }
}
