//! `IndexWriter.addIndexes(Directory...)` and `addIndexes(CodecReader...)`:
//! bring the segments of other indexes into this one.
//!
//! - [`IndexWriter::add_indexes`] (`addIndexes(Directory...)`) copies every
//!   segment of each source's latest commit as it is (`copySegmentAsIs`):
//!   each file under a fresh segment name of this index, the codec files
//!   byte for byte (their headers carry the segment's id and suffix, never
//!   its name, and a compound file's entries are stored without the name),
//!   and a new `.si` naming the renamed files. Deletions, field-infos and
//!   doc-values generations come along.
//! - [`IndexWriter::add_indexes_merged`] (`addIndexes(CodecReader...)` over
//!   each source's segment readers, `DirectoryReader.open(dir).leaves()`)
//!   merges every live document of every source into the segments the merge
//!   policy's `findMerges(CodecReader...)` asks for -- **one**, by default --
//!   through this writer's merge (`SegmentMerger`), so deleted documents are
//!   dropped and the segment is written by this writer's codec.
//!
//! Both first flush this writer (Java's `flush(false, true)`), refuse a
//! source whose segments are not sorted by a
//! sort congruent with this writer's index sort, and refuse a field whose
//! schema conflicts with this writer's (`FieldInfos.verifyFieldInfos`). The
//! added segments are published in this writer's view; the next commit makes
//! them durable, and a rollback drops them. Only [`IndexWriter::add_indexes`]
//! holds each source's `write.lock` while it copies (Java's
//! `acquireWriteLocks`), so it refuses a source a writer has open; Java's `addIndexes(CodecReader...)` reads open
//! readers and locks nothing, so neither does [`IndexWriter::add_indexes_merged`].
//!
//! # What differs from Java
//!
//! - `addIndexes(CodecReader...)` takes directories (their latest commits)
//!   rather than arbitrary `CodecReader`s -- readers live above this crate --
//!   and is carried out as a copy of the sources' segments followed by one
//!   merge of those copies. The merged segment is the same, its diagnostics
//!   saying `addIndexes(CodecReader...)` as Java's do.
//! - `addIndexes(CodecReader...)` reads each source's latest commit unlocked,
//!   as a `DirectoryReader` would, but without a reader's open files: when a
//!   writer commits to the source during the copy and deletes a file the
//!   copy still needs, the copy starts over from the newer commit (as
//!   `FindSegmentsFile` does while opening a reader), where Java's open
//!   reader keeps the older one.
//! - One directory named twice to `addIndexes(Directory...)` is refused by
//!   its second `write.lock` (`LockObtainFailed`); Java's `noDupDirs` refuses
//!   it first, with an `IllegalArgumentException`. Nothing is added either way.
//! - An unsorted source cannot be added to an index-sorted writer by
//!   either method: Java sorts such a reader during the merge
//!   (`MergeState.maybeSortReaders`), which this port's merge does not do.

use std::collections::HashMap;

use lucene_codecs::field_infos::FieldInfo;
use lucene_store::directory::Directory;

use lucene_util::fixed_bit_set::FixedBitSet;

use super::{Error, IndexWriter, Result, SeqNo, WRITE_LOCK_NAME};
use crate::created_outputs::CreatedOutputs;
use crate::segment_info;
use crate::segment_infos::{self, SegmentCommitInfo};

/// `IndexFileNames.stripSegmentName`, re-prefixed: `_3.fdt` of segment `_3`
/// becomes `_9.fdt` of segment `_9`, `_3_1.liv` becomes `_9_1.liv`.
fn rename(file: &str, from: &str, to: &str) -> String {
    match file.strip_prefix(from) {
        Some(rest) if rest.starts_with('.') || rest.starts_with('_') => format!("{to}{rest}"),
        _ => file.to_string(),
    }
}

/// One incoming segment, checked and ready to copy.
struct Incoming<'s> {
    dir: &'s dyn Directory,
    sci: SegmentCommitInfo,
    si: segment_info::SegmentInfo,
    /// `FilterCodecReader.getLiveDocs` of a filtered import.
    live: Option<FixedBitSet>,
}

/// Which documents a filtered import keeps: `keep(source, segment, doc)`.
type Keep<'k> = &'k dyn Fn(usize, usize, i32) -> bool;

/// How [`IndexWriter::copy_segments_in`] treats its sources.
#[derive(Clone, Copy)]
enum Import<'k> {
    /// `addIndexes(Directory...)`: segments as they are, sources locked.
    Copy,
    /// `addIndexes(CodecReader...)`: live documents only, sources unlocked.
    Merge(Option<Keep<'k>>),
}

/// The added segments, in order.
type Copies = Vec<SegmentCommitInfo>;

impl IndexWriter<'_> {
    /// `IndexWriter.addIndexes(Directory...)`: see the module documentation.
    /// Returns the operation's sequence number.
    pub fn add_indexes(&mut self, sources: &[&dyn Directory]) -> Result<SeqNo> {
        self.write_pending_try_changes()?;
        let (added, _) = self.copy_segments_in(sources, Import::Copy)?;
        self.attach_copies(added)?;
        // `addIndexes` ends in `checkpoint()`, which counts as a change even
        // when the sources held no segment.
        self.changed();
        Ok(self.delete_queue.next_sequence_number())
    }

    /// `IndexWriter.addIndexes(CodecReader...)` over every segment of each
    /// source's latest commit: one new segment holding all of their live
    /// documents, or as many as an installed pluggable policy's
    /// `find_merges_for_readers` splits them into. See the module documentation.
    pub fn add_indexes_merged(&mut self, sources: &[&dyn Directory]) -> Result<SeqNo> {
        self.write_pending_try_changes()?;
        self.add_merged(sources, None, None)
    }

    /// [`Self::add_indexes_merged`] over sources whose SORTED_NUMERIC
    /// values, in `remap`'s fields, read through `remap` -- lucene-facet's
    /// `addIndexes(SlowCodecReaderWrapper.wrap(new
    /// OrdinalMappingLeafReader(leaf, ordinalMap, srcConfig)))`, which
    /// `TaxonomyMergeUtils.merge` runs.
    pub fn add_indexes_merged_remapping(
        &mut self,
        sources: &[&dyn Directory],
        remap: crate::merge::SortedNumericRemap,
    ) -> Result<SeqNo> {
        self.write_pending_try_changes()?;
        // The merge orders documents by the index sort's keys before the
        // remap rewrites any value, where Java sorts the wrapped (remapped)
        // reader: refused rather than sorted by the unmapped values.
        if let Some(field) = self
            .cfg
            .index_sort
            .iter()
            .flatten()
            .find_map(|f| remap.fields.contains(&f.field).then(|| f.field.clone()))
        {
            return Err(Error::AddIndexes(format!(
                "cannot remap {field:?}, a field of the index sort"
            )));
        }
        self.add_merged(sources, None, Some(std::sync::Arc::new(remap)))
    }

    /// `IndexWriter.addIndexes(CodecReader...)` over readers that hide some
    /// documents (Java's `FilterCodecReader` overriding `getLiveDocs` /
    /// `numDocs`, as `PKIndexSplitter` and `MultiPassIndexSplitter` do):
    /// [`Self::add_indexes_merged`] keeping only the documents `keep` accepts.
    /// `keep(source, segment, doc)` names the source (its place in `sources`),
    /// the segment (its place in that source's latest commit) and the
    /// segment-local document. `keep` is the reader's whole live set, as a
    /// `FilterCodecReader.getLiveDocs` is: a document the source had deleted
    /// is live again if `keep` accepts it (callers that must respect the
    /// source's deletes say so in `keep`). The rest are deleted in the copy
    /// before the merge, so the merged segment holds exactly the kept ones.
    pub fn add_indexes_filtered(
        &mut self,
        sources: &[&dyn Directory],
        keep: &dyn Fn(usize, usize, i32) -> bool,
    ) -> Result<SeqNo> {
        self.write_pending_try_changes()?;
        self.add_merged(sources, Some(keep), None)
    }

    fn add_merged(
        &mut self,
        sources: &[&dyn Directory],
        keep: Option<Keep<'_>>,
        remap: Option<std::sync::Arc<crate::merge::SortedNumericRemap>>,
    ) -> Result<SeqNo> {
        let (added, groups) = self.copy_segments_in(sources, Import::Merge(keep))?;
        if added.is_empty() {
            return Ok(self.delete_queue.next_sequence_number());
        }
        let mut names = added.iter().map(|s| s.segment_name.clone());
        let groups: Vec<Vec<String>> = groups
            .into_iter()
            .map(|readers| names.by_ref().take(readers).collect())
            .collect();
        let before: Vec<String> = self
            .segment_infos
            .segments
            .iter()
            .map(|s| s.segment_name.clone())
            .collect();
        self.attach_copies(added)?;
        // Published in this writer's view, as `addIndexes` publishes: not a
        // commit of its own.
        let by_caller = std::mem::replace(&mut self.merges_by_caller, true);
        let mut merged = Ok(true);
        for group in &groups {
            merged = self.execute_merge_planned(group, None, remap.clone(), true);
            if !matches!(merged, Ok(true)) {
                break;
            }
        }
        self.merges_by_caller = by_caller;
        match merged {
            Ok(true) => {
                self.changed();
                Ok(self.delete_queue.next_sequence_number())
            }
            // Abandoned: Java's `addIndexes(CodecReader...)` returns without
            // adding anything when its merge is aborted.
            Ok(false) => {
                self.keep_only(&before)?;
                Ok(self.delete_queue.next_sequence_number())
            }
            Err(e) => {
                // Java's `addIndexes(CodecReader...)` publishes its merged
                // segments together, so one failed merge adds nothing.
                let _ = self.keep_only(&before);
                Err(e)
            }
        }
    }

    /// Adds `copies` to this writer's view. On failure they are taken back
    /// out and their files deleted.
    fn attach_copies(&mut self, copies: Copies) -> Result<()> {
        self.segments_replaced();
        let before = self.segment_infos.segments.len();
        self.segment_infos.segments.extend(copies);
        self.prune_segment_versions();
        let live = self.live_infos();
        if let Err(e) = self.deleter.checkpoint(&live, false) {
            let copies = self.segment_infos.segments.split_off(before);
            self.prune_segment_versions();
            let _ = self.delete_segment_files(&copies);
            return Err(e.into());
        }
        Ok(())
    }

    /// `IndexFileDeleter.deleteNewFiles` for every file on disk of `copies`,
    /// by name: their `.si` may be the file that failed to read.
    fn delete_segment_files(&mut self, copies: &[SegmentCommitInfo]) -> Result<()> {
        let mut files = self.dir.list_all()?;
        files.retain(|f| {
            let segment = crate::index_file_deleter::parse_segment_name(f);
            copies.iter().any(|c| c.segment_name == segment)
        });
        Ok(self.deleter.delete_new_files(&files)?)
    }

    /// Takes every segment but `names` out of this writer's view, their
    /// files left to the deleter.
    fn keep_only(&mut self, names: &[String]) -> Result<()> {
        self.segments_replaced();
        self.segment_infos
            .segments
            .retain(|s| names.contains(&s.segment_name));
        self.prune_segment_versions();
        let live = self.live_infos();
        self.deleter.checkpoint(&live, false)?;
        Ok(())
    }

    /// Flushes, checks every source and copies its segments in under fresh
    /// names: their new `SegmentCommitInfo`s (not yet published) and, for a
    /// merging import, how many of them each merge takes. On failure every
    /// file written is deleted.
    fn copy_segments_in(
        &mut self,
        sources: &[&dyn Directory],
        import: Import<'_>,
    ) -> Result<(Copies, Vec<usize>)> {
        if self.prepared_commit.is_some() {
            return Err(Error::PreparedCommitPending("add_indexes"));
        }
        self.flush()?;
        // `acquireWriteLocks`: held until every copy is done.
        let _locks = match import {
            Import::Copy => sources
                .iter()
                .map(|d| d.obtain_lock(WRITE_LOCK_NAME))
                .collect::<std::result::Result<Vec<_>, _>>()?,
            Import::Merge(_) => Vec::new(),
        };
        loop {
            let mut read = Vec::with_capacity(sources.len());
            let created = CreatedOutputs::new(self.dir);
            let e = match self.copy_latest_commits(sources, import, &created, &mut read) {
                Ok(copied) => return Ok(copied),
                Err(e) => e,
            };
            let created: Vec<String> = created.files().iter().cloned().collect();
            let _ = self.deleter.delete_new_files(&created);
            // `FindSegmentsFile`: a failure while a source moved on to a newer
            // commit is that commit's writer deleting what this one named.
            let superseded = sources.iter().zip(&read).any(|(src, generation)| {
                segment_infos::read_latest(*src).is_ok_and(|now| now.generation > *generation)
            });
            if !superseded {
                return Err(e);
            }
        }
    }

    /// One attempt of [`Self::copy_segments_in`] over each source's latest
    /// commit, whose generation goes to `read`.
    fn copy_latest_commits(
        &mut self,
        sources: &[&dyn Directory],
        import: Import<'_>,
        created: &CreatedOutputs<'_>,
        read: &mut Vec<i64>,
    ) -> Result<(Copies, Vec<usize>)> {
        let mut plans = Vec::new();
        let mut total = self.live_doc_total()?;
        // `globalFieldNumberMap.addOrGet` registers each incoming field as
        // it goes, so a later source is checked against an earlier one.
        let mut incoming_fields = HashMap::new();
        let persisted_fields = self.segments_schema()?;
        for (source, src) in sources.iter().enumerate() {
            let infos = segment_infos::read_latest(*src)?;
            read.push(infos.generation);
            for (segment, sci) in infos.segments.into_iter().enumerate() {
                let si = segment_info::parse_for_commit(
                    &src.open(&format!("{}.si", sci.segment_name))?,
                    &sci,
                )?;
                self.check_addable(*src, &sci, &si, &persisted_fields, &mut incoming_fields)?;
                let max_doc = usize::try_from(si.doc_count).unwrap_or(0);
                let live = match import {
                    Import::Merge(Some(keep)) => {
                        let mut live = FixedBitSet::new(max_doc);
                        for (doc, id) in (0..live.len()).zip(0..) {
                            if keep(source, segment, id) {
                                live.set(doc);
                            }
                        }
                        Some(live)
                    }
                    _ => None,
                };
                // `addIndexes(Directory...)` brings every document in,
                // `addIndexes(CodecReader...)` `reader.numDocs()` of them.
                let docs = match (import, &live) {
                    (Import::Copy, _) => i64::from(si.doc_count),
                    (_, Some(live)) => i64::try_from(live.cardinality()).unwrap_or(i64::MAX),
                    (_, None) => i64::from(si.doc_count.saturating_sub(sci.del_count)),
                };
                total = total.saturating_add(docs);
                plans.push(Incoming {
                    dir: *src,
                    sci,
                    si,
                    live,
                });
            }
        }
        let limit = i64::try_from(self.max_docs).unwrap_or(i64::MAX);
        if total > limit {
            return Err(Error::TooManyDocs(self.max_docs));
        }
        let groups = match import {
            Import::Copy => Vec::new(),
            Import::Merge(_) => {
                let max_docs: Vec<i64> = plans.iter().map(|p| i64::from(p.si.doc_count)).collect();
                self.import_groups(&max_docs)?
            }
        };
        if let Import::Merge(_) = import {
            plans.truncate(groups.iter().sum());
        }
        let mut added = Vec::with_capacity(plans.len());
        for plan in plans {
            let copy = self.copy_segment_as_is(created, plan.dir, &plan.sci, plan.si)?;
            added.push(match &plan.live {
                Some(live) => self.set_live_docs(created, copy, live)?,
                None => copy,
            });
        }
        Ok((added, groups))
    }

    /// `mergePolicy.findMerges(readers)`: how many of the incoming segments,
    /// in order, each merge takes. A policy that names no merge adds nothing.
    fn import_groups(&self, max_docs: &[i64]) -> Result<Vec<usize>> {
        if max_docs.is_empty() {
            return Ok(Vec::new());
        }
        let Some(policy) = &self.pluggable_merge_policy else {
            return Ok(vec![max_docs.len()]);
        };
        let groups: Vec<usize> = policy
            .find_merges_for_readers(max_docs)
            .map(|spec| spec.merges.iter().map(|m| m.reader_count).collect())
            .unwrap_or_default();
        let taken = groups.iter().fold(0usize, |a, g| a.saturating_add(*g));
        if taken > max_docs.len() {
            return Err(Error::AddIndexes(format!(
                "the merge policy asked for {taken} readers of {}",
                max_docs.len()
            )));
        }
        Ok(groups.into_iter().filter(|g| *g > 0).collect())
    }

    /// Makes the freshly copied segment's live documents exactly `live`: a
    /// `FilterCodecReader` whose `getLiveDocs` is the filter, so a document
    /// the source had deleted is live again when the filter accepts it.
    fn set_live_docs(
        &self,
        dir: &dyn Directory,
        mut sci: SegmentCommitInfo,
        live: &FixedBitSet,
    ) -> Result<SegmentCommitInfo> {
        if sci.del_gen >= 0 {
            // Start from "everything live"; the next deletes generation is
            // past the copied one, so its file is never overwritten.
            let next = sci.next_write_del_gen();
            dir.delete_file(&crate::deletes::liv_file_name(
                &sci.segment_name,
                sci.del_gen,
            ))?;
            sci.del_gen = -1;
            sci.del_count = 0;
            sci.set_next_write_del_gen(next);
        }
        let max_doc = live.len();
        if live.cardinality() == max_doc {
            return Ok(sci);
        }
        let hidden = (0..max_doc)
            .filter(|&d| !live.get(d))
            .filter_map(|d| i32::try_from(d).ok());
        Ok(crate::deletes::apply_deletes_with_codec(
            dir,
            &sci,
            None,
            max_doc,
            hidden,
            self.cfg.codec.as_deref(),
        )?)
    }

    /// Every document (deleted or not) already in this writer's view.
    fn live_doc_total(&self) -> Result<i64> {
        let mut total = 0i64;
        for sci in self.live_infos().segments {
            let si = segment_info::parse_for_commit(
                &self.dir.open(&format!("{}.si", sci.segment_name))?,
                &sci,
            )?;
            total = total.saturating_add(i64::from(si.doc_count));
        }
        Ok(total)
    }

    /// The index sort and the fields of one incoming segment against this
    /// writer's, its segments' (`persisted_fields`) and the earlier incoming
    /// segments' (`incoming_fields`, which this call extends).
    fn check_addable(
        &mut self,
        src: &dyn Directory,
        sci: &SegmentCommitInfo,
        si: &segment_info::SegmentInfo,
        persisted_fields: &HashMap<String, FieldInfo>,
        incoming_fields: &mut HashMap<String, FieldInfo>,
    ) -> Result<()> {
        if let Some(sort) = &self.cfg.index_sort {
            let congruent = si.index_sort.as_ref().is_some_and(|existing| {
                sort.len() <= existing.len() && sort[..] == existing[..sort.len()]
            });
            if !congruent {
                return Err(Error::IncongruentIndexSort {
                    segment: sci.segment_name.clone(),
                    existing: segment_info::describe_index_sort(si.index_sort.as_deref()),
                    incoming: segment_info::describe_index_sort(Some(sort)),
                });
            }
        }
        // Through the segment's compound file when it has one.
        let mut incoming = super::segment_field_infos(src, sci)?.fields;
        // Java's FieldInfos iterator visits ascending field numbers.
        incoming.sort_by_key(|field| field.number);
        for theirs in &incoming {
            super::explicit::verify_parent_field(self.cfg.parent_field.as_deref(), theirs)
                .map_err(Error::AddIndexes)?;
            // Configured fields retain their declared capabilities, while
            // optional writers determine the effective persisted schema. A
            // matching declaration must not hide a conflicting live segment.
            let persisted = persisted_fields.get(&theirs.name);
            if let Some(persisted) = persisted {
                if let Some(message) = super::explicit::schema_change(persisted, theirs) {
                    return Err(Error::AddIndexes(message));
                }
            }
            let ours = self
                .cfg
                .field_by_name(&theirs.name)
                .or_else(|| self.cfg.explicit_field_numbers.schema(&theirs.name))
                .or(persisted)
                .or_else(|| incoming_fields.get(&theirs.name));
            // `FieldNumbers.verifyFieldInfo`, for every field of every
            // incoming segment, followed by addOrGet's persistent reservation.
            if let Some(ours) = ours {
                if let Some(message) = super::explicit::schema_change(ours, theirs) {
                    return Err(Error::AddIndexes(message));
                }
            } else {
                incoming_fields.insert(theirs.name.clone(), theirs.clone());
            }
            if self.cfg.explicit {
                self.cfg_mut()
                    .explicit_field_numbers
                    .register(theirs, Some(theirs.number))?;
            }
        }
        Ok(())
    }

    /// `IndexWriter.copySegmentAsIs`.
    fn copy_segment_as_is(
        &mut self,
        dir: &dyn Directory,
        src: &dyn Directory,
        sci: &SegmentCommitInfo,
        mut si: segment_info::SegmentInfo,
    ) -> Result<SegmentCommitInfo> {
        let from = sci.segment_name.clone();
        let to = self.new_segment_name();
        let si_name = format!("{from}.si");
        for file in sci.files(&si.files) {
            if file == si_name {
                continue;
            }
            let dest = rename(&file, &from, &to);
            dir.copy_from(src, &file, &dest)?;
        }
        si.files = si.files.iter().map(|f| rename(f, &from, &to)).collect();
        let new_si = format!("{to}.si");
        super::write_file(dir, &new_si, &segment_info::write(&si, ""))?;
        // Not synced: the next commit syncs every file it names that this
        // writer wrote (`IndexWriter.startCommit`).
        let mut added = sci.clone();
        added.segment_name = to.clone();
        added.field_infos_files = sci
            .field_infos_files
            .iter()
            .map(|f| rename(f, &from, &to))
            .collect();
        added.dv_update_files = sci
            .dv_update_files
            .iter()
            .map(|(field, files)| {
                (
                    *field,
                    files.iter().map(|f| rename(f, &from, &to)).collect(),
                )
            })
            .collect();
        // A merged segment's convention: open to every delete buffered from
        // here on (the flush above left none pending).
        added.set_buffered_deletes_gen(-1);
        Ok(added)
    }
}

#[cfg(test)]
mod tests;
