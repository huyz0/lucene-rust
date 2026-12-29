use super::*;

/// Where a segment's current NUMERIC and SORTED_NUMERIC columns are.
struct NumericColumns<'d> {
    compound: Option<CompoundReader<'d>>,
    files: Vec<String>,
    infos: lucene_codecs::field_infos::FieldInfos,
}

struct NumericColumn {
    meta: doc_values::DocValuesMeta,
    data: lucene_store::directory::Input,
    number: i32,
}

impl<'d> NumericColumns<'d> {
    fn open(
        dir: &'d dyn Directory,
        sci: &SegmentCommitInfo,
        si: &segment_info::SegmentInfo,
    ) -> Result<Self> {
        let compound = if si.is_compound_file {
            Some(CompoundReader::open(
                dir,
                &sci.segment_name,
                &sci.segment_id,
            )?)
        } else {
            None
        };
        let files = match &compound {
            Some(c) => si
                .files
                .iter()
                .filter(|f| !f.ends_with(".cfs") && !f.ends_with(".cfe"))
                .cloned()
                .chain(c.member_files())
                .collect(),
            None => si.files.clone(),
        };
        let seg_dir = compound.as_ref().map_or(dir, |c| c as &dyn Directory);
        let infos = crate::field_updates::read_current_field_infos(seg_dir, sci, &files)?;
        Ok(NumericColumns {
            compound,
            files,
            infos,
        })
    }

    fn open_column(
        &self,
        dir: &dyn Directory,
        sci: &SegmentCommitInfo,
        name: &str,
    ) -> Result<Option<NumericColumn>> {
        let Some(index) = self.infos.fields.iter().position(|f| {
            f.name == name
                && matches!(
                    f.doc_values_type,
                    DocValuesType::Numeric | DocValuesType::SortedNumeric
                )
        }) else {
            return Ok(None);
        };
        let field = &self.infos.fields[index];
        let per_field = crate::field_updates::per_field_component(
            field,
            &per_field_codec_suffix(DOC_VALUES_FORMAT_NAME),
        );
        let dir = self.compound.as_ref().map_or(dir, |c| c as &dyn Directory);
        let column = crate::field_updates::read_current_column(
            dir,
            sci,
            &self.files,
            &self.infos,
            index,
            &per_field,
        )?;
        Ok(column.map(|(meta, data)| NumericColumn {
            meta,
            data,
            number: field.number,
        }))
    }
}

impl NumericColumn {
    /// A reader that has a value exactly for the documents with one.
    fn reader(&self) -> Option<doc_values::NumericReader<'_>> {
        Some(doc_values::NumericReader::new(
            &self.data,
            presence_entry(&self.meta, self.number)?,
        ))
    }
}

/// The column's values with their documents: a SORTED_NUMERIC column's are
/// all its values, of which a reader finds one for a document with any.
fn presence_entry(
    meta: &doc_values::DocValuesMeta,
    number: i32,
) -> Option<&doc_values::NumericEntry> {
    meta.numeric_entry(number)
        .or_else(|| meta.sorted_numeric_entry(number).map(|e| &e.numeric))
}

/// A merge source's soft-deletes column, for the documents with a value.
pub(super) fn marker_column<'c>(
    infos: &lucene_codecs::field_infos::FieldInfos,
    columns: &'c SourceDocValueColumns,
) -> Option<(&'c [u8], &'c doc_values::NumericEntry, i32)> {
    let number = infos.fields.iter().find(|f| f.soft_deletes_field)?.number;
    let &(_, at) = columns.per_field.iter().find(|(n, _)| *n == number)?;
    let (meta, data) = &columns.columns[at];
    Some((data, presence_entry(meta, number)?, number))
}

/// The soft half of the live docs doc-values updates are applied against:
/// `PendingSoftDeletes` hides a soft-deleted document from every later
/// packet's updates, so none rewrites its values or takes its mark back.
#[derive(Default)]
pub(super) struct SoftMask {
    /// The segment's column, opened for the first match.
    column: Option<Option<NumericColumn>>,
    /// What earlier packets of this apply marked.
    marked: std::collections::HashSet<i32>,
    /// What the current packet did to the marker, in order.
    packet: Vec<(i32, bool)>,
}

impl SoftMask {
    pub(super) fn is_open(&self) -> bool {
        self.column.is_some()
    }

    /// Opens the segment's `soft` column.
    pub(super) fn open(
        &mut self,
        soft: &str,
        dir: &dyn Directory,
        sci: &SegmentCommitInfo,
        si: &segment_info::SegmentInfo,
    ) -> Result<()> {
        let columns = NumericColumns::open(dir, sci, si)?;
        self.column = Some(columns.open_column(dir, sci, soft)?);
        Ok(())
    }

    /// Drops the soft-deleted documents from `docs`, which ascend.
    pub(super) fn retain_live(&self, docs: &mut Vec<i32>) -> Result<()> {
        if !self.marked.is_empty() {
            docs.retain(|d| !self.marked.contains(d));
        }
        let column = self.column.as_ref().and_then(Option::as_ref);
        let Some(mut values) = column.and_then(NumericColumn::reader) else {
            return Ok(());
        };
        let mut failed = None;
        docs.retain(|&doc| match values.value(doc) {
            Ok(value) => value.is_none(),
            Err(e) => {
                failed.get_or_insert(e);
                false
            }
        });
        failed.map_or(Ok(()), |e| Err(Error::DocValuesRead(e)))
    }

    /// The current packet marks `docs` (or takes the mark back).
    pub(super) fn mark(&mut self, docs: &[i32], on: bool) {
        self.packet.extend(docs.iter().map(|&d| (d, on)));
    }

    /// The next packet sees what this one did.
    pub(super) fn end_packet(&mut self) {
        for (doc, on) in self.packet.drain(..) {
            if on {
                self.marked.insert(doc);
            } else {
                self.marked.remove(&doc);
            }
        }
    }
}

/// Live documents of `sci` with a value in the soft-deletes field `soft`. A
/// compound segment's base files are read through its archive; its `.liv`
/// and update generations live beside it.
///
/// With `retention`, only the soft-deleted documents it no longer keeps are
/// counted -- what a merge would reclaim, the soft half of Java's
/// `MergePolicy.numDeletesToMerge` under `SoftDeletesRetentionMergePolicy`.
pub(super) fn count_soft_deletes(
    dir: &dyn Directory,
    sci: &SegmentCommitInfo,
    soft: &str,
    retention: Option<&SoftDeletesRetention>,
) -> Result<Option<i32>> {
    let si = segment_info::parse_for_commit(&dir.open(&format!("{}.si", sci.segment_name))?, sci)?;
    let columns = NumericColumns::open(dir, sci, &si)?;
    let Some(marker) = columns.open_column(dir, sci, soft)? else {
        return Ok(Some(0));
    };
    let seq_column = match retention {
        Some(r) => columns.open_column(dir, sci, &r.seq_no_field)?,
        None => None,
    };
    let mut seq_values = seq_column.as_ref().and_then(NumericColumn::reader);
    let max_doc = usize::try_from(si.doc_count).unwrap_or(0);
    let live = if sci.del_gen >= 0 {
        Some(lucene_codecs::live_docs::parse(
            &dir.open(&deletes::liv_file_name(&sci.segment_name, sci.del_gen))?,
            &sci.segment_id,
            sci.del_gen,
            max_doc,
            usize::try_from(sci.del_count).unwrap_or(0),
        )?)
    } else {
        None
    };
    let column_err = Error::DocValuesRead;
    let Some(entry) = presence_entry(&marker.meta, marker.number) else {
        return Ok(Some(0));
    };
    let mut marked = entry
        .docs_with_field(&marker.data, max_doc)
        .map_err(column_err)?;
    if let Some(live) = &live {
        marked.and(live);
    }
    let mut count = marked.cardinality();
    if let (Some(retention), Some(seq_nos)) = (retention, seq_values.as_mut()) {
        let mut at = marked.next_set_bit(0);
        while let Some(doc) = at {
            let seq_no = seq_nos
                .value(i32::try_from(doc).unwrap_or(i32::MAX))
                .map_err(column_err)?;
            if seq_no.is_some_and(|s| s >= retention.min_retained_seq_no) {
                count = count.saturating_sub(1);
            }
            at = marked.next_set_bit(doc.saturating_add(1));
        }
    }
    Ok(Some(i32::try_from(count).unwrap_or(i32::MAX)))
}

impl IndexWriter<'_> {
    /// Sets `sci`'s soft-delete count, counting only when its deletes or
    /// doc values changed since the last time.
    pub(super) fn stamp_soft_delete_count(
        &mut self,
        soft: &str,
        sci: &mut SegmentCommitInfo,
    ) -> Result<()> {
        let key = soft_delete_key(sci);
        let counted = self.soft_delete_counts.get(&sci.segment_name);
        if let Some(&(_, count)) = counted.filter(|(k, _)| *k == key) {
            sci.soft_del_count = count;
            return Ok(());
        }
        if let Some(count) = count_soft_deletes(self.dir, sci, soft, None)? {
            sci.soft_del_count = count;
        }
        self.soft_delete_counts
            .insert(sci.segment_name.clone(), (key, sci.soft_del_count));
        Ok(())
    }
}
