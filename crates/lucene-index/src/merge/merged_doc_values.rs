use lucene_codecs::norms::NormsColumn;
use lucene_codecs::terms_dict::{TermsCursor, TermsDictEntry, BLOCK_SIZE};

use super::*;

/// One merged doc-values field, resolved into exactly the shape
/// [`lucene_codecs::doc_values::write_dense_fields`] takes -- the merged
/// segment's whole `.dvm`/`.dvd`/`.dvs` is one call over a slice of these,
/// which is what a real multi-field `Lucene90DocValuesFormat` segment is.
pub(super) enum MergedDocValuesField<'a> {
    /// Every merged document has a value.
    Numeric(i32, Vec<i64>),
    /// The merged doc ids of the documents that have a value, and their
    /// values -- `SortField.setMissingValue`'s normal case, and the shape a
    /// multi-tier index sort's tiers routinely take.
    SparseNumeric(i32, Vec<i32>, Vec<i64>),
    /// A BINARY field, read when it is written: its values go from the
    /// sources to the file one at a time.
    Binary(i32),
    /// SORTED_NUMERIC, dense or sparse, streamed in merged-doc order into one
    /// flat buffer.
    SortedNumeric(i32, doc_values::SortedNumericColumn),
    /// SORTED and SORTED_SET, dense or sparse, with every document's
    /// ordinals remapped into the merged dictionary, which is walked again
    /// when the field is written: the columns' own `dict` is empty.
    SortedOrds(i32, doc_values::SortedOrdsColumn, OrdinalMap<'a>),
    SortedSetOrds(i32, doc_values::SortedSetOrdsColumn, OrdinalMap<'a>),
}

impl MergedDocValuesField<'_> {
    /// Appends the field to `writer`.
    pub(super) fn write(
        self,
        writer: &mut doc_values::FieldsWriter<'_>,
        sources: &DocValuesSources<'_>,
    ) -> Result<()> {
        use doc_values::DenseField;
        match self {
            Self::Numeric(n, v) => writer.write_field(&DenseField::Numeric(n, &v))?,
            Self::SparseNumeric(n, docs, v) => {
                writer.write_field(&DenseField::NumericColumn(n, &docs, &v))?;
            }
            Self::Binary(n) if writer.streams_binary() => {
                writer.write_binary_with(n, |out| {
                    sources.each_binary(n, |doc, value| out.add(doc, value))
                })?;
            }
            Self::Binary(n) => {
                let mut column = doc_values::BinaryColumn::default();
                sources.each_binary(n, |doc, value| {
                    column.docs.push(doc);
                    column.lengths.push(value.len() as u32);
                    column.bytes.extend_from_slice(value);
                })?;
                writer.write_field(&DenseField::BinaryColumn(n, &column))?;
            }
            Self::SortedNumeric(n, c) => {
                writer.write_field(&DenseField::SortedNumericColumn(n, &c))?;
            }
            Self::SortedOrds(n, c, terms) => {
                let field = DenseField::SortedOrds(n, &c);
                writer.write_ords_with(&field, terms.len(), |out| terms.each(|t| out.add(t)))?;
            }
            Self::SortedSetOrds(n, c, terms) => {
                let field = DenseField::SortedSetOrds(n, &c);
                writer.write_ords_with(&field, terms.len(), |out| terms.each(|t| out.add(t)))?;
            }
        }
        Ok(())
    }
}

/// One kind of doc-values column in every source, by merged field number: the
/// index of each source that contributes one, ascending, with its column.
///
/// A field is listed when any source has a column for it, even one with no
/// live documents: `SegmentMerger` keeps the field schema of every input, so
/// the column must still be written, empty, or a later reader sees
/// incompatible types for one field. Only a source with live documents
/// contributes values.
type ColumnsByField<'a, T> = HashMap<i32, Vec<(usize, &'a T)>>;

fn columns_by_field<'a, T>(
    sources: &'a [MergeSource<'a>],
    per_source_maps: &[HashMap<i32, i32>],
    per_source_live_ids: &[Vec<i32>],
    columns: impl Fn(&'a MergeSource<'a>) -> &'a [T],
    field_number: impl Fn(&T) -> i32,
) -> ColumnsByField<'a, T> {
    let mut by_field: ColumnsByField<'a, T> = HashMap::new();
    for (idx, (source, map)) in sources.iter().zip(per_source_maps).enumerate() {
        let live = per_source_live_ids.get(idx).is_some_and(|l| !l.is_empty());
        for column in columns(source) {
            let Some(&merged_number) = map.get(&field_number(column)) else {
                continue;
            };
            let subs = by_field.entry(merged_number).or_default();
            if live && subs.last().is_none_or(|&(last, _)| last != idx) {
                subs.push((idx, column));
            }
        }
    }
    by_field
}

/// Every doc-values column of a merge's sources, resolved to merged field
/// numbers once, so merging one field costs what that field holds and not
/// the width of the schema.
pub(super) struct DocValuesSources<'a> {
    sources: &'a [MergeSource<'a>],
    order: MergeOrder<'a>,
    numeric: ColumnsByField<'a, SourceNumericDocValues<'a>>,
    binary: ColumnsByField<'a, SourceBinaryDocValues<'a>>,
    sorted: ColumnsByField<'a, SourceSortedDocValues<'a>>,
    sorted_numeric: ColumnsByField<'a, SourceSortedNumericDocValues<'a>>,
    sorted_set: ColumnsByField<'a, SourceSortedSetDocValues<'a>>,
}

/// Which document of which source each merged document is.
#[derive(Clone, Copy)]
pub(super) struct MergeOrder<'a> {
    pub(super) per_source_live_ids: &'a [Vec<i32>],
    pub(super) doc_order: &'a [SourceDoc],
    pub(super) doc_id_maps: &'a [Vec<i32>],
}

/// The documents a column's merge visits.
enum Visit {
    /// Every document of the merged segment.
    All,
    /// These merged documents, ascending; no other has a value.
    Only(Vec<i32>),
}

impl Visit {
    /// An upper bound on the documents with a value.
    fn len(&self, doc_order: &[SourceDoc]) -> usize {
        match self {
            Self::All => doc_order.len(),
            Self::Only(docs) => docs.len(),
        }
    }

    /// Calls `each(merged doc, source, source doc)` in merged-doc order.
    fn each(
        &self,
        doc_order: &[SourceDoc],
        mut each: impl FnMut(i32, usize, i32) -> Result<()>,
    ) -> Result<()> {
        match self {
            Self::All => {
                #[cfg(test)]
                VISITED.with(|v| v.set(v.get().saturating_add(doc_order.len())));
                for (merged, &(source, doc)) in doc_order.iter().enumerate() {
                    each(merged as i32, source as usize, doc)?;
                }
            }
            Self::Only(docs) => {
                #[cfg(test)]
                VISITED.with(|v| v.set(v.get().saturating_add(docs.len())));
                for &merged in docs {
                    let (source, doc) = doc_order[merged as usize];
                    each(merged, source as usize, doc)?;
                }
            }
        }
        Ok(())
    }

    /// [`Self::each`], a run of one source's consecutive documents at a time:
    /// calls `run(first merged doc, source, source docs)`.
    // ARITH: `at < doc_order.len()`, a merged segment's document count, and
    // a run ends inside the list.
    #[allow(clippy::arithmetic_side_effects)]
    fn each_run(
        &self,
        doc_order: &[SourceDoc],
        mut run: impl FnMut(i32, usize, std::ops::Range<i32>) -> Result<()>,
    ) -> Result<()> {
        if let Self::Only(_) = self {
            return self.each(doc_order, |merged, source, doc| {
                run(merged, source, doc..doc.saturating_add(1))
            });
        }
        #[cfg(test)]
        VISITED.with(|v| v.set(v.get().saturating_add(doc_order.len())));
        let mut at = 0;
        while let Some(&(source, first)) = doc_order.get(at) {
            let len = doc_order[at..]
                .iter()
                .take(MAX_BULK_RUN)
                .zip(first..)
                .take_while(|(&(s, d), want)| s == source && d == *want)
                .count();
            run(
                at as i32,
                source as usize,
                first..first.saturating_add(len as i32),
            )?;
            at += len;
        }
        Ok(())
    }
}

/// The shortest run of consecutive documents worth decoding together.
const MIN_BULK_RUN: usize = 32;
/// The longest one: its values are written while still in cache.
const MAX_BULK_RUN: usize = 4096;

#[cfg(test)]
thread_local! {
    /// Documents visited by [`Visit::each`] on this thread.
    pub(super) static VISITED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Visit every document for every column on this thread.
    pub(super) static VISIT_ALL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Where one source's column records which documents have a value.
enum Presence<'a> {
    /// All of them.
    Dense,
    /// `count` documents, listed in an `IndexedDISI` region.
    Sparse {
        region: &'a [u8],
        dense_rank_power: u8,
        count: i64,
    },
}

impl<'a> Presence<'a> {
    fn numeric(data: &'a [u8], entry: &'a doc_values::NumericEntry, count: i64) -> Result<Self> {
        Ok(if entry.is_dense() {
            Self::Dense
        } else if entry.is_empty_field() {
            Self::Sparse {
                region: &[],
                dense_rank_power: entry.dense_rank_power,
                count: 0,
            }
        } else {
            Self::Sparse {
                region: entry.docs_region(data)?,
                dense_rank_power: entry.dense_rank_power,
                count,
            }
        })
    }

    fn sorted_numeric(data: &'a [u8], entry: &'a doc_values::SortedNumericEntry) -> Result<Self> {
        Self::numeric(data, &entry.numeric, i64::from(entry.num_docs_with_field))
    }

    fn binary(data: &'a [u8], entry: &'a doc_values::BinaryEntry) -> Result<Self> {
        Ok(if entry.is_dense() {
            Self::Dense
        } else if entry.is_empty_field() {
            Self::Sparse {
                region: &[],
                dense_rank_power: entry.dense_rank_power,
                count: 0,
            }
        } else {
            Self::Sparse {
                region: entry.docs_region(data)?,
                dense_rank_power: entry.dense_rank_power,
                count: i64::from(entry.num_docs_with_field),
            }
        })
    }

    fn norms(data: &'a [u8], entry: &'a norms::NormsEntry) -> Result<Self> {
        Ok(if entry.is_dense() {
            Self::Dense
        } else if entry.is_empty_field() {
            Self::Sparse {
                region: &[],
                dense_rank_power: entry.dense_rank_power,
                count: 0,
            }
        } else {
            Self::Sparse {
                region: norms::sparse_region(data, entry)?,
                dense_rank_power: entry.dense_rank_power,
                count: i64::from(entry.num_docs_with_field),
            }
        })
    }

    fn sorted_set(data: &'a [u8], entry: &'a SortedSetEntry) -> Result<Self> {
        match &entry.kind {
            SortedSetKind::Single(e) => Self::numeric(data, &e.ords, e.ords.num_values),
            SortedSetKind::Multi { ords, .. } => Self::sorted_numeric(data, ords),
        }
    }
}

impl<'a> MergeOrder<'a> {
    /// The merged documents a column of these subs can have a value for:
    /// listed when at most half of the segment's do, since reading a list
    /// costs what the column holds and asking every document costs the
    /// segment.
    fn visit<T>(
        &self,
        subs: &[(usize, &'a T)],
        presence: impl Fn(&'a T) -> Result<Presence<'a>>,
    ) -> Result<Visit> {
        let mut present: Vec<(usize, Presence<'a>)> = Vec::with_capacity(subs.len());
        let mut total = 0usize;
        for &(idx, column) in subs {
            let p = presence(column)?;
            total = total.saturating_add(match &p {
                Presence::Dense => self.per_source_live_ids[idx].len(),
                Presence::Sparse { count, .. } => usize::try_from(*count).unwrap_or(usize::MAX),
            });
            present.push((idx, p));
        }
        #[cfg(test)]
        if VISIT_ALL.get() {
            return Ok(Visit::All);
        }
        if total > self.doc_order.len() / 2 {
            return Ok(Visit::All);
        }
        let mut docs: Vec<i32> = Vec::with_capacity(total);
        for (idx, p) in present {
            let map = &self.doc_id_maps[idx];
            match p {
                Presence::Dense => docs.extend(map.iter().copied().filter(|&m| m >= 0)),
                Presence::Sparse { count: 0, .. } => {}
                Presence::Sparse {
                    region,
                    dense_rank_power,
                    ..
                } => {
                    let max_doc = i32::try_from(map.len()).unwrap_or(i32::MAX);
                    let own = lucene_codecs::indexed_disi::decode_doc_ids_below(
                        region,
                        dense_rank_power,
                        max_doc,
                    )
                    .map_err(doc_values::Error::from)?;
                    docs.extend(
                        own.into_iter()
                            .filter_map(|d| map.get(d as usize).copied())
                            .filter(|&m| m >= 0),
                    );
                }
            }
        }
        // An index sort interleaves the sources.
        if !docs.is_sorted() {
            docs.sort_unstable();
        }
        Ok(Visit::Only(docs))
    }
}

impl<'a> DocValuesSources<'a> {
    pub(super) fn new(
        sources: &'a [MergeSource<'a>],
        per_source_maps: &[HashMap<i32, i32>],
        order: MergeOrder<'a>,
    ) -> Self {
        macro_rules! columns {
            ($field:ident) => {
                columns_by_field(
                    sources,
                    per_source_maps,
                    order.per_source_live_ids,
                    |s| s.$field,
                    |f| f.entry.field_number,
                )
            };
        }
        Self {
            sources,
            order,
            numeric: columns!(numeric_doc_values),
            binary: columns!(binary_doc_values),
            sorted: columns!(sorted_doc_values),
            sorted_numeric: columns!(sorted_numeric_doc_values),
            sorted_set: columns!(sorted_set_doc_values),
        }
    }

    /// Every merged field number some source has doc-values data of any kind
    /// for, ascending: the fields [`Self::merge_field`] gives a column.
    pub(super) fn field_numbers(&self) -> Vec<i32> {
        let mut numbers: Vec<i32> = (self.numeric.keys())
            .chain(self.binary.keys())
            .chain(self.sorted.keys())
            .chain(self.sorted_numeric.keys())
            .chain(self.sorted_set.keys())
            .copied()
            .collect();
        numbers.sort_unstable();
        numbers
    }

    /// `field_number`'s columns, merged.
    pub(super) fn merge_field(
        &self,
        field_number: i32,
        merged_fields: &[FieldInfo],
        remap: Option<&SortedNumericRemap>,
    ) -> Result<Vec<MergedDocValuesField<'a>>> {
        let mut merged = Vec::new();
        if let Some(subs) = self.numeric.get(&field_number) {
            merged.push(self.merge_numeric(field_number, subs)?);
        }
        if self.binary.contains_key(&field_number) {
            merged.push(MergedDocValuesField::Binary(field_number));
        }
        if let Some(subs) = self.sorted.get(&field_number) {
            merged.push(self.merge_sorted(field_number, subs)?);
        }
        if let Some(subs) = self.sorted_numeric.get(&field_number) {
            let remap = remap.filter(|r| {
                merged_fields
                    .iter()
                    .find(|f| f.number == field_number)
                    .is_some_and(|f| r.fields.contains(&f.name))
            });
            merged.push(self.merge_sorted_numeric(field_number, subs, remap)?);
        }
        if let Some(subs) = self.sorted_set.get(&field_number) {
            merged.push(self.merge_sorted_set(field_number, subs)?);
        }
        Ok(merged)
    }

    /// `subs` with one slot per source, `None` for a source that is not a
    /// sub.
    fn per_source<T, R>(
        &self,
        subs: &[(usize, &'a T)],
        mut reader: impl FnMut(&'a T) -> R,
    ) -> Vec<Option<R>> {
        let mut out: Vec<Option<R>> = self.sources.iter().map(|_| None).collect();
        for &(idx, column) in subs {
            out[idx] = Some(reader(column));
        }
        out
    }

    /// `DocValuesConsumer.mergeNumericField`, in `doc_order` -- so an
    /// index-sorted merge's columns follow the merged segment's physical
    /// order, not the sources'.
    ///
    /// A source with no NUMERIC column for the field is simply **not a sub**
    /// (`getMergedNumericDocValues`): each of its documents comes out with no
    /// value, as `SortField.setMissingValue` models. A field added to the
    /// schema after some segments were flushed needs that, and so does a
    /// doc-values **update** of a field whose base flush wrote no column. It
    /// hides no caller error: [`check_format_coverage`] refuses a merge whose
    /// caller never opened a format a source's `.si` lists, and
    /// `IndexWriter::execute_merge` asserts that every entry an opened `.dvm`
    /// declares reaches the merge.
    ///
    /// A field for which **no** merged document has a value is still written,
    /// as `writeValues`' all-missing column (`docsWithFieldOffset = -2`).
    /// Omitting it would zero the field's `DocValuesType` in the merged
    /// `.fnm`, which for an **index-sort tier** leaves a segment whose `.si`
    /// claims an order no reader can re-derive: `CheckIndex.testSort` fails,
    /// and `execute_merge` could never merge the segment again
    /// (`MergeSortColumnMissing`).
    fn merge_numeric(
        &self,
        field_number: i32,
        subs: &[(usize, &'a SourceNumericDocValues<'a>)],
    ) -> Result<MergedDocValuesField<'a>> {
        // One forward cursor per source: `doc_order` visits each source's
        // documents in ascending order (`build_doc_id_maps` is monotone
        // within a source).
        let mut readers = self.per_source(subs, |e| {
            (
                doc_values::NumericReader::new(e.data, &e.entry),
                e.entry.field_number,
            )
        });
        let visit = self.order.visit(subs, |e| {
            Presence::numeric(e.data, &e.entry, e.entry.num_values)
        })?;
        // Dense until the first document without a value: every earlier one
        // has its own at `values[doc]`. From there on `sparse` names the
        // documents that have one.
        let (mut values, mut sparse): (Vec<i64>, Option<Vec<i32>>) = match &visit {
            Visit::All => (Vec::with_capacity(self.order.doc_order.len()), None),
            Visit::Only(docs) => (
                Vec::with_capacity(docs.len()),
                Some(Vec::with_capacity(docs.len())),
            ),
        };
        let floor = |src_idx: usize, number: i32, doc: i32, v: i64| match self.sources[src_idx]
            .numeric_floor
        {
            Some(floor) => floor.apply(number, doc, v),
            None => v,
        };
        let mut present = [0u64; MAX_BULK_RUN / 64];
        visit.each_run(self.order.doc_order, |merged_doc, src_idx, docs| {
            let pruned = self.sources[src_idx].pruned_field;
            let mut reader = readers[src_idx].as_mut();
            if let (None, None, Some((reader, number))) = (&sparse, pruned, reader.as_mut()) {
                if docs.len() >= MIN_BULK_RUN {
                    let at = values.len();
                    values.resize(at.saturating_add(docs.len()), 0);
                    reader.fill_window(docs.start, &mut values[at..], &mut present)?;
                    let found: usize = present[..docs.len().div_ceil(64)]
                        .iter()
                        .map(|w| w.count_ones() as usize)
                        .sum();
                    if found == docs.len() {
                        if self.sources[src_idx].numeric_floor.is_some() {
                            for (v, doc) in values[at..].iter_mut().zip(docs) {
                                *v = floor(src_idx, *number, doc, *v);
                            }
                        }
                        return Ok(());
                    }
                    // Some have no value: one at a time after all.
                    values.truncate(at);
                }
            }
            for (doc, merged_doc) in docs.zip(merged_doc..) {
                let value = match reader.as_mut() {
                    Some((reader, number)) => reader
                        .value(doc)?
                        .filter(|_| !pruned.is_some_and(|p| p.drops(*number, doc)))
                        .map(|v| floor(src_idx, *number, doc, v)),
                    None => None,
                };
                match value {
                    Some(value) => {
                        values.push(value);
                        if let Some(docs) = sparse.as_mut() {
                            docs.push(merged_doc);
                        }
                    }
                    None if sparse.is_none() => {
                        let mut docs = Vec::with_capacity(self.order.doc_order.len());
                        docs.extend(0..merged_doc);
                        sparse = Some(docs);
                    }
                    None => {}
                }
            }
            Ok(())
        })?;
        Ok(match sparse {
            Some(docs) => MergedDocValuesField::SparseNumeric(field_number, docs, values),
            None => MergedDocValuesField::Numeric(field_number, values),
        })
    }

    /// `DocValuesConsumer.mergeBinaryField`. A document with no value (its
    /// source has no column, or the column skips it) is missing from the
    /// merged column, which is then written sparsely.
    fn each_binary(&self, field_number: i32, mut add: impl FnMut(i32, &[u8])) -> Result<()> {
        let Some(subs) = self.binary.get(&field_number) else {
            return Ok(());
        };
        let mut readers =
            self.per_source(subs, |e| doc_values::BinaryReader::new(e.data, &e.entry));
        let visit = self
            .order
            .visit(subs, |e| Presence::binary(e.data, &e.entry))?;
        visit.each(self.order.doc_order, |merged_doc, src_idx, doc_id| {
            let Some(reader) = readers[src_idx].as_mut() else {
                return Ok(());
            };
            if let Some(value) = reader.value_ref(doc_id)? {
                add(merged_doc, value);
            }
            Ok(())
        })
    }

    /// The merged dictionary of subs whose dictionaries `dict` finds and
    /// whose per-document ordinals `reader` reads: `mergeSortedField` and
    /// `mergeSortedSetField`'s shared first half.
    fn ordinal_map<T>(
        &self,
        subs: &[(usize, &'a T)],
        visit: &Visit,
        dict: impl Fn(&'a T) -> SourceDict<'a>,
        reader: impl Fn(&'a T) -> SortedSetOrdsReader<'a>,
    ) -> Result<OrdinalMap<'a>> {
        let mut dicts: Vec<Option<SourceDict<'a>>> = self.sources.iter().map(|_| None).collect();
        let mut live: Vec<Option<FixedBitSet>> = self.sources.iter().map(|_| None).collect();
        // The documents to read in each source with deletions, when only a
        // few have a value.
        let mut listed: HashMap<usize, Vec<i32>> = HashMap::new();
        if let Visit::Only(docs) = visit {
            for &merged in docs {
                let (place, doc) = self.order.doc_order[merged as usize];
                let source = place as usize;
                if self.sources[source].live_docs.is_some() {
                    listed.entry(source).or_default().push(doc);
                }
            }
        }
        for &(idx, column) in subs {
            let terms = dict(column);
            let docs: &[i32] = match visit {
                Visit::All => &self.order.per_source_live_ids[idx],
                Visit::Only(_) => listed.get(&idx).map_or(&[], Vec::as_slice),
            };
            let mut reader = reader(column);
            live[idx] = live_ords(&self.sources[idx], docs, terms.size(), |doc, out| {
                reader.ords(doc, out)
            })?;
            dicts[idx] = Some(terms);
        }
        OrdinalMap::build(dicts, live)
    }

    /// `DocValuesConsumer.mergeSortedField`: an [`OrdinalMap`] over the
    /// sources' dictionaries, then each document's ordinal remapped through
    /// it. No term bytes are copied per document and no dictionary is rebuilt
    /// by sorting.
    fn merge_sorted(
        &self,
        merged_field_number: i32,
        subs: &[(usize, &'a SourceSortedDocValues<'a>)],
    ) -> Result<MergedDocValuesField<'a>> {
        let ords = |e: &'a SourceSortedDocValues<'a>| {
            doc_values::NumericReader::new(e.data, &e.entry.ords)
        };
        let visit = self.order.visit(subs, |e| {
            Presence::numeric(e.data, &e.entry.ords, e.entry.ords.num_values)
        })?;
        let map = self.ordinal_map(
            subs,
            &visit,
            |e| SourceDict {
                data: e.data,
                entry: &e.entry.terms,
            },
            |e| SortedSetOrdsReader::Single(Box::new(ords(e))),
        )?;
        let mut readers = self.per_source(subs, ords);
        let mut column = doc_values::SortedOrdsColumn::default();
        let most = visit.len(self.order.doc_order);
        column.docs.reserve_exact(most);
        column.ords.reserve_exact(most);
        visit.each(self.order.doc_order, |merged_doc, src_idx, doc_id| {
            let Some(reader) = readers[src_idx].as_mut() else {
                return Ok(());
            };
            if let Some(ord) = reader.value(doc_id)? {
                let global =
                    map.global(src_idx, ord)
                        .ok_or(Error::SortedDocValuesFieldMissingInSource {
                            merged_field_number,
                        })?;
                column.docs.push(merged_doc);
                column.ords.push(global);
            }
            Ok(())
        })?;
        Ok(MergedDocValuesField::SortedOrds(
            merged_field_number,
            column,
            map,
        ))
    }

    /// `DocValuesConsumer.mergeSortedNumericField`. A document is missing
    /// when its source has no column or the column gives it no values.
    /// `remap` rewrites each document's values.
    fn merge_sorted_numeric(
        &self,
        merged_field_number: i32,
        subs: &[(usize, &'a SourceSortedNumericDocValues<'a>)],
        remap: Option<&SortedNumericRemap>,
    ) -> Result<MergedDocValuesField<'a>> {
        let mut readers = self.per_source(subs, |e| {
            doc_values::SortedNumericReader::new(e.data, &e.entry)
        });
        let visit = self
            .order
            .visit(subs, |e| Presence::sorted_numeric(e.data, &e.entry))?;
        let mut scratch: Vec<i64> = Vec::new();
        let mut column = doc_values::SortedNumericColumn::default();
        let most = visit.len(self.order.doc_order);
        column.docs.reserve_exact(most);
        column.counts.reserve_exact(most);
        column.values.reserve(most);
        visit.each(self.order.doc_order, |merged_doc, src_idx, doc_id| {
            let Some(reader) = readers[src_idx].as_mut() else {
                return Ok(());
            };
            reader.values(doc_id, &mut scratch)?;
            if let Some(r) = remap {
                r.apply(&mut scratch)?;
            }
            if !scratch.is_empty() {
                column.docs.push(merged_doc);
                column.counts.push(scratch.len() as u32);
                column.values.extend_from_slice(&scratch);
            }
            Ok(())
        })?;
        Ok(MergedDocValuesField::SortedNumeric(
            merged_field_number,
            column,
        ))
    }

    /// `DocValuesConsumer.mergeSortedSetField`: as [`Self::merge_sorted`],
    /// for each of a document's ordinals. A source's per-document ordinals
    /// are ascending and unique, and the map is monotonic, so the remapped
    /// ones are too.
    fn merge_sorted_set(
        &self,
        merged_field_number: i32,
        subs: &[(usize, &'a SourceSortedSetDocValues<'a>)],
    ) -> Result<MergedDocValuesField<'a>> {
        let ords = |e: &'a SourceSortedSetDocValues<'a>| SortedSetOrdsReader::new(e.data, &e.entry);
        let visit = self
            .order
            .visit(subs, |e| Presence::sorted_set(e.data, &e.entry))?;
        let map = self.ordinal_map(
            subs,
            &visit,
            |e| SourceDict {
                data: e.data,
                entry: sorted_set_terms(&e.entry),
            },
            ords,
        )?;
        let mut readers = self.per_source(subs, ords);
        let mut scratch: Vec<i64> = Vec::new();
        let mut column = doc_values::SortedSetOrdsColumn::default();
        let most = visit.len(self.order.doc_order);
        column.docs.reserve_exact(most);
        column.counts.reserve_exact(most);
        column.ords.reserve(most);
        visit.each(self.order.doc_order, |merged_doc, src_idx, doc_id| {
            let Some(reader) = readers[src_idx].as_mut() else {
                return Ok(());
            };
            reader.ords(doc_id, &mut scratch)?;
            if scratch.is_empty() {
                return Ok(());
            }
            for &ord in &scratch {
                column.ords.push(map.global(src_idx, ord).ok_or(
                    Error::SortedSetDocValuesFieldMissingInSource {
                        merged_field_number,
                    },
                )?);
            }
            column.docs.push(merged_doc);
            column.counts.push(scratch.len() as u32);
            Ok(())
        })?;
        Ok(MergedDocValuesField::SortedSetOrds(
            merged_field_number,
            column,
            map,
        ))
    }
}

/// How many doc-values columns a merge builds at once.
pub(super) const DOC_VALUES_MERGE_WINDOW: usize = 4;

/// One source's term dictionary, still in its `.dvd`.
#[derive(Clone, Copy)]
pub(super) struct SourceDict<'a> {
    pub(super) data: &'a [u8],
    pub(super) entry: &'a TermsDictEntry,
}

impl<'a> SourceDict<'a> {
    /// How many terms it has. A block of them costs at least a byte, which
    /// bounds the count the file claims; a term alone may cost less.
    fn size(&self) -> usize {
        let blocks = usize::try_from(self.entry.terms_data_length).unwrap_or(0);
        let most = blocks
            .min(self.data.len())
            .saturating_mul(BLOCK_SIZE as usize);
        usize::try_from(self.entry.terms_dict_size).map_or(0, |size| size.min(most))
    }

    fn terms(&self) -> Result<TermsCursor<'a>> {
        Ok(TermsCursor::open(self.data, self.entry)?)
    }
}

/// `OrdinalMap`: the merged dictionary of several sources' sorted, unique
/// dictionaries, and each source's ordinal -> merged-ordinal map.
///
/// Java's walks the sources' `TermsEnum`s through a priority queue ordered by
/// current term, handing out the next global ordinal each time the smallest
/// term changes; this is that walk. As in Java the merged dictionary itself
/// is not kept: [`Self::each`] reads its terms again from the sources. A
/// source with no column (`None`) contributes nothing and gets an empty map.
pub(super) struct OrdinalMap<'a> {
    dicts: Vec<Option<SourceDict<'a>>>,
    /// `firstSegments`: the first source that has each merged term.
    first_source: Vec<u32>,
    /// `segment_to_global[source][ord]`; [`NO_GLOBAL_ORD`] for a term no live
    /// document of the source uses.
    segment_to_global: Vec<Vec<i64>>,
}

/// The `segment_to_global` entry of a term the merged dictionary leaves out.
const NO_GLOBAL_ORD: i64 = -1;

impl<'a> OrdinalMap<'a> {
    /// `OrdinalMap.build` over `dicts`, each restricted to its
    /// `live_ords` when it has one -- `mergeSortedField`/`mergeSortedSetField`
    /// hand a source with deletions over as a `BitsFilteredTermsEnum` of the
    /// ordinals its live documents use, so a term only deleted documents
    /// carried leaves the merged dictionary (Java's `CheckIndex` refuses a
    /// dictionary with a term no document uses).
    pub(super) fn build(
        dicts: Vec<Option<SourceDict<'a>>>,
        live_ords: Vec<Option<FixedBitSet>>,
    ) -> Result<Self> {
        use std::cmp::Reverse;
        use std::collections::binary_heap::{BinaryHeap, PeekMut};
        let mut segment_to_global: Vec<Vec<i64>> = dicts
            .iter()
            .map(|d| Vec::with_capacity(d.as_ref().map_or(0, SourceDict::size)))
            .collect();
        let mut cursors: Vec<Option<TermsCursor<'a>>> = dicts
            .iter()
            .map(|d| d.as_ref().map(SourceDict::terms).transpose())
            .collect::<Result<_>>()?;
        // (current term, source), smallest term first.
        let mut queue: BinaryHeap<Reverse<(Vec<u8>, usize)>> = BinaryHeap::new();
        for (source, cursor) in cursors.iter_mut().enumerate() {
            if let Some(term) = cursor.as_mut().map_or(Ok(None), TermsCursor::next_term)? {
                queue.push(Reverse((term.to_vec(), source)));
            }
        }
        let mut first_source: Vec<u32> = Vec::new();
        let mut last: Vec<u8> = Vec::new();
        while let Some(mut top) = queue.peek_mut() {
            let Reverse((term, source)) = &mut *top;
            let source = *source;
            let ord = segment_to_global[source].len();
            let live = live_ords
                .get(source)
                .and_then(Option::as_ref)
                .is_none_or(|live| ord < live.len() && live.get(ord));
            segment_to_global[source].push(if live {
                if first_source.is_empty() || last != *term {
                    first_source.push(source as u32);
                    last.clear();
                    last.extend_from_slice(term);
                }
                (first_source.len() as i64).saturating_sub(1)
            } else {
                NO_GLOBAL_ORD
            });
            let next = cursors[source]
                .as_mut()
                .map_or(Ok(None), TermsCursor::next_term)?;
            match next {
                Some(next) => {
                    term.clear();
                    term.extend_from_slice(next);
                }
                None => {
                    PeekMut::pop(top);
                }
            }
        }
        Ok(Self {
            dicts,
            first_source,
            segment_to_global,
        })
    }

    /// How many terms the merged dictionary has.
    pub(super) fn len(&self) -> usize {
        self.first_source.len()
    }

    /// Calls `visit` with every term of the merged dictionary, in order.
    pub(super) fn each(&self, mut visit: impl FnMut(&[u8])) -> Result<()> {
        // Each source's terms with their merged ordinals, both in order.
        let mut cursors: Vec<_> = self
            .dicts
            .iter()
            .zip(&self.segment_to_global)
            .map(|(dict, globals)| {
                let cursor = dict.as_ref().map(SourceDict::terms).transpose()?;
                Ok((cursor, globals.iter()))
            })
            .collect::<Result<_>>()?;
        for (global, &source) in self.first_source.iter().enumerate() {
            let (Some(cursor), globals) = &mut cursors[source as usize] else {
                continue;
            };
            for &at in globals.by_ref() {
                let term = cursor.next_term()?;
                if at == global as i64 {
                    if let Some(term) = term {
                        visit(term);
                    }
                    break;
                }
            }
        }
        Ok(())
    }

    /// `getGlobalOrds(source).get(ord)`; an ordinal outside the source's
    /// dictionary is a corrupt source.
    fn global(&self, source: usize, ord: i64) -> Option<i64> {
        usize::try_from(ord)
            .ok()
            .and_then(|o| self.segment_to_global[source].get(o).copied())
            .filter(|&g| g != NO_GLOBAL_ORD)
    }
}

/// The ordinals `source`'s live documents use, for [`OrdinalMap::build`] --
/// `None` when the source has no deletions, as Java hands such a source's
/// terms over unfiltered. `ords` writes one document's ordinals.
pub(super) fn live_ords(
    source: &MergeSource,
    live_ids: &[i32],
    value_count: usize,
    mut ords: impl FnMut(i32, &mut Vec<i64>) -> Result<()>,
) -> Result<Option<FixedBitSet>> {
    if source.live_docs.is_none() {
        return Ok(None);
    }
    let mut used = FixedBitSet::new(value_count);
    let mut scratch = Vec::new();
    for &doc in live_ids {
        scratch.clear();
        ords(doc, &mut scratch)?;
        for &ord in &scratch {
            // An ordinal outside the dictionary stays unset here and is
            // reported by the merge's own lookup.
            if let Ok(ord) = usize::try_from(ord) {
                if ord < value_count {
                    // FBS: `ord < value_count`, the bitset's length.
                    used.set(ord);
                }
            }
        }
    }
    Ok(Some(used))
}

/// Resolves one live doc's SORTED_SET ordinals for `doc_id`, regardless of
/// whether `entry.kind` collapsed to [`SortedSetKind::Single`] (one ordinal
/// or none) or stayed [`SortedSetKind::Multi`] (zero or more via the same
/// [`SortedNumericEntry`] layout [`doc_values::sorted_numeric_values`]
/// already decodes). Kept for tests and single lookups; a merge holds a
/// [`SortedSetOrdsReader`].
#[cfg(test)]
pub(super) fn sorted_set_doc_ordinals(
    data: &[u8],
    entry: &SortedSetEntry,
    doc_id: i32,
) -> Result<Vec<i64>> {
    match &entry.kind {
        SortedSetKind::Single(sorted) => Ok(doc_values::sorted_ord(data, sorted, doc_id)?
            .into_iter()
            .collect()),
        SortedSetKind::Multi { ords, .. } => {
            Ok(doc_values::sorted_numeric_values(data, ords, doc_id)?)
        }
    }
}

/// A forward cursor over one source's SORTED_SET ordinals, whichever of
/// [`SortedSetKind`]'s two shapes it was written in.
pub(super) enum SortedSetOrdsReader<'a> {
    Single(Box<doc_values::NumericReader<'a>>),
    Multi(Box<doc_values::SortedNumericReader<'a>>),
}

impl<'a> SortedSetOrdsReader<'a> {
    fn new(data: &'a [u8], entry: &'a SortedSetEntry) -> Self {
        match &entry.kind {
            SortedSetKind::Single(sorted) => {
                Self::Single(Box::new(doc_values::NumericReader::new(data, &sorted.ords)))
            }
            SortedSetKind::Multi { ords, .. } => {
                Self::Multi(Box::new(doc_values::SortedNumericReader::new(data, ords)))
            }
        }
    }

    fn ords(&mut self, doc: i32, out: &mut Vec<i64>) -> Result<()> {
        match self {
            Self::Single(reader) => {
                out.clear();
                out.extend(reader.value(doc)?);
            }
            Self::Multi(reader) => reader.values(doc, out)?,
        }
        Ok(())
    }
}

/// Where a SORTED_SET field's term dictionary is.
pub(super) fn sorted_set_terms(entry: &SortedSetEntry) -> &TermsDictEntry {
    match &entry.kind {
        SortedSetKind::Single(sorted) => &sorted.terms,
        SortedSetKind::Multi { terms, .. } => terms,
    }
}

/// Same shape and same rules as [`DocValuesSources::merge_numeric`], for norms --
/// **every** norms field the sources declare, not one.
///
/// Returns one `(merged field number, column)` pair per field, in
/// ascending merged-field-number order so a merged `.nvm`'s entry order is a
/// function of the schema rather than of which source happened to be first.
///
/// Every field goes into one `.nvm`/`.nvd` pair through `norms::write_fields`,
/// as `Lucene90NormsConsumer` gets one `addNormsField` call per field.
///
/// Which fields get a column, and what a document with no norm becomes, are
/// both Java's:
///
/// ```java
/// for (FieldInfo mergeFieldInfo : mergeState.mergeFieldInfos) {
///   if (mergeFieldInfo.hasNorms()) {
///     mergeNormsField(mergeFieldInfo, mergeState);
///   }
/// }
/// ```
///
/// -- the candidate list comes from the **merged** field infos
/// (`hasNorms() == !omitNorms && indexOptions != NONE`), not from which
/// sources happen to carry norms files, and `mergeNormsField` then merges
/// only the sources whose own `FieldInfo` says `hasNorms()`:
/// a source that never declared the field, and a document inside a source
/// whose norm column simply has no entry for it, both contribute *nothing*
/// and appear as a gap in the merged column, which is written sparse.
///
/// A segment whose documents do not all carry the field has a sparse column,
/// and merging two segments that disagree about a field is the ordinary case
/// for a schema that grew, so neither is an error.
pub(super) fn merge_norms(
    sources: &[MergeSource],
    merged_fields: &[FieldInfo],
    per_source_maps: &[HashMap<i32, i32>],
    order: MergeOrder<'_>,
) -> Result<Vec<(i32, NormsColumn)>> {
    let by_field = columns_by_field(
        sources,
        per_source_maps,
        order.per_source_live_ids,
        |s| s.norms,
        |f: &SourceNorms| f.entry.field_number,
    );
    merged_fields
        .iter()
        .filter(|f| !f.omit_norms && f.index_options != IndexOptions::None)
        .map(|f| {
            let subs = by_field.get(&f.number).map_or(&[][..], Vec::as_slice);
            // `NormsConsumer.mergeNormsField` keeps one iterator per source:
            // a source that never declared the field adds none.
            let mut readers: Vec<Option<norms::NormsReader<'_>>> =
                sources.iter().map(|_| None).collect();
            for &(idx, source) in subs {
                readers[idx] = Some(norms::NormsReader::new(source.data, &source.entry));
            }
            let visit = order.visit(subs, |e| Presence::norms(e.data, &e.entry))?;
            let mut column = NormsColumn::with_capacity(visit.len(order.doc_order));
            visit.each(order.doc_order, |merged_doc, src_idx, doc_id| {
                if let Some(reader) = readers[src_idx].as_mut() {
                    if let Some(norm) = reader.value(doc_id)? {
                        column.push(merged_doc, norm);
                    }
                }
                Ok(())
            })?;
            Ok((f.number, column))
        })
        .collect()
}
