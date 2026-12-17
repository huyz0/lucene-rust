//! Reading column values into Arrow arrays: for a list of matched documents,
//! or for a window of consecutive documents of one segment.

use std::sync::Arc;

use arrow::array::{ArrayRef, BooleanArray, Float32Array, Int64Array, StringArray, StringBuilder};
use lucene_codecs::doc_values::{NumericReader, SortedNumericReader};
use lucene_search::global_ords::{keyword_column, Ords};

use crate::error::{Error, Result};
use crate::snapshot::Snapshot;
use crate::spec::ColumnKind;

/// Documents per window of a full scan.
pub const WINDOW: usize = 1024;

enum Slot<'s> {
    Unopened,
    Absent,
    Values(Box<NumericReader<'s>>),
    /// A multi-valued field read as its smallest value per document.
    First(Box<SortedNumericReader<'s>>),
}

/// Doc-values readers of a snapshot, opened the first time a segment's column
/// is read.
pub struct Columns<'s> {
    snapshot: &'s Snapshot,
    slots: Vec<Slot<'s>>,
    columns: usize,
    /// Columns a multi-valued field may be read from as its smallest value.
    first_value: Vec<bool>,
}

impl<'s> Columns<'s> {
    /// Readers over `snapshot`; nothing is opened yet.
    pub fn new(snapshot: &'s Snapshot) -> Self {
        let columns = snapshot.spec().columns().len();
        let mut slots = Vec::new();
        slots.resize_with(snapshot.segment_count() * columns, || Slot::Unopened);
        Self {
            snapshot,
            slots,
            columns,
            first_value: vec![false; columns],
        }
    }

    /// Lets `column` read a multi-valued field as its smallest value per
    /// document (a keyword's first term in order) instead of failing. Only
    /// for columns nothing filters on: a filter would see one value of
    /// several.
    pub(crate) fn first_value_of(&mut self, column: usize) {
        if let Some(f) = self.first_value.get_mut(column) {
            *f = true;
        }
    }

    fn opened(&mut self, segment: usize, column: usize) -> Result<&mut Slot<'s>> {
        let at = segment * self.columns + column;
        if matches!(self.slots[at], Slot::Unopened) {
            self.slots[at] = self.open(segment, column)?;
        }
        Ok(&mut self.slots[at])
    }

    fn reader(&mut self, segment: usize, column: usize) -> Result<Option<&mut NumericReader<'s>>> {
        let at = segment * self.columns + column;
        if matches!(self.slots[at], Slot::Unopened) {
            self.slots[at] = self.open(segment, column)?;
        }
        match &mut self.slots[at] {
            Slot::Values(r) => Ok(Some(r)),
            Slot::First(_) => Err(Error::unsupported(format!(
                "column `{}` is multi-valued",
                self.snapshot.spec().columns()[column].name
            ))),
            _ => Ok(None),
        }
    }

    fn open(&self, segment: usize, column: usize) -> Result<Slot<'s>> {
        let spec = self.snapshot.spec();
        let col = &spec.columns()[column];
        let leaf = self.snapshot.leaf(segment);
        Ok(match col.kind {
            ColumnKind::Long => {
                let Some(number) = self.snapshot.field_number(segment, column) else {
                    return Ok(Slot::Absent);
                };
                let Some((meta, data)) = leaf.doc_values_for_field(number) else {
                    return Ok(Slot::Absent);
                };
                if let Some(entry) = meta.numeric_entry(number) {
                    return Ok(Slot::Values(Box::new(NumericReader::new(data, entry))));
                }
                // A field written as sorted numeric (what OpenSearch writes
                // for every number and date) with one value per document
                // has the numeric layout under its entry.
                match meta.sorted_numeric_entry(number) {
                    Some(entry) if entry.addresses.is_none() => {
                        Slot::Values(Box::new(NumericReader::new(data, &entry.numeric)))
                    }
                    Some(entry) if self.first_value[column] => {
                        Slot::First(Box::new(SortedNumericReader::new(data, entry)))
                    }
                    Some(_) => {
                        return Err(Error::unsupported(format!(
                            "long column `{}` is multi-valued",
                            col.name
                        )))
                    }
                    None => Slot::Absent,
                }
            }
            ColumnKind::Keyword => match keyword_column(leaf, &col.name)? {
                Some((Ords::Single(r), _, _)) => Slot::Values(r),
                Some((Ords::Multi(r), _, _)) if self.first_value[column] => Slot::First(r),
                Some((Ords::Multi(_), _, _)) => {
                    return Err(Error::unsupported(format!(
                        "keyword column `{}` is multi-valued",
                        col.name
                    )))
                }
                _ => Slot::Absent,
            },
            _ => Slot::Absent,
        })
    }

    /// The values of the doc-values column `column` for the `vals.len()`
    /// documents of `segment` from `start`: `vals[i]` is document
    /// `start + i`'s value (a keyword's ordinal) when bit `i` of `present`
    /// is set. `false` when the segment has no values for the column.
    ///
    /// # Errors
    /// Unreadable doc values.
    pub(crate) fn window_values(
        &mut self,
        segment: usize,
        column: usize,
        start: i32,
        vals: &mut [i64],
        present: &mut [u64],
    ) -> Result<bool> {
        if let Slot::First(r) = self.opened(segment, column)? {
            vals.fill(0);
            present.fill(0);
            let end = start.saturating_add(i32::try_from(vals.len()).unwrap_or(i32::MAX));
            r.for_each_doc(start, end, |doc, values| {
                if let (Some(&v), Ok(i)) = (values.first(), usize::try_from(doc - start)) {
                    vals[i] = v;
                    present[i / 64] |= 1 << (i % 64);
                }
            })
            .map_err(lucene_search::Error::from)?;
            return Ok(true);
        }
        match self.reader(segment, column)? {
            Some(r) => {
                r.fill_window(start, vals, present)
                    .map_err(lucene_search::Error::from)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// The `(min, max)` of each zone of 1024 documents covering `n` documents
    /// of `segment` from `start` (a multiple of 1024), when the column was
    /// written with zone statistics (a dense adaptive array).
    pub(crate) fn zones(
        &mut self,
        segment: usize,
        column: usize,
        start: usize,
        n: usize,
    ) -> Option<Vec<(i64, i64)>> {
        use lucene_codecs::adaptive_zones::ZONE_SIZE;
        if !start.is_multiple_of(ZONE_SIZE) {
            return None;
        }
        let r = self.reader(segment, column).ok()??;
        if !r.has_window_stats() {
            return None;
        }
        let mut out = Vec::with_capacity(n.div_ceil(ZONE_SIZE));
        let mut at = start;
        while at < start + n {
            let (stats, _) = r.window_stats(i32::try_from(at).ok()?).ok()??;
            out.push((stats.min, stats.max));
            at += ZONE_SIZE;
        }
        Some(out)
    }

    /// The columns `projection` names, for the matched documents `docs`
    /// (global doc id, score).
    ///
    /// # Errors
    /// Unreadable doc values or stored fields, or a column that cannot be read.
    pub fn for_docs(
        &mut self,
        projection: &[usize],
        docs: &[(i32, Option<f32>)],
    ) -> Result<Vec<ArrayRef>> {
        let spec = self.snapshot.spec().clone();
        let located: Vec<(usize, i32)> = docs
            .iter()
            .map(|d| self.snapshot.locate(d.0))
            .collect::<Result<_>>()?;
        let stored: Vec<usize> = projection
            .iter()
            .copied()
            .filter(|&c| c < spec.columns().len() && spec.columns()[c].kind == ColumnKind::Key)
            .collect();
        // One stored-fields read per document serves every key column.
        let mut stored_rows: Vec<Vec<Option<String>>> = Vec::new();
        if !stored.is_empty() {
            for &(s, l) in &located {
                stored_rows.push(self.snapshot.stored_strings(s, l, &stored)?);
            }
        }
        let mut out = Vec::with_capacity(projection.len());
        for &c in projection {
            if c == spec.score_index() {
                out.push(Arc::new(Float32Array::from_iter(docs.iter().map(|d| d.1))) as ArrayRef);
                continue;
            }
            let col = spec
                .columns()
                .get(c)
                .ok_or_else(|| Error::unsupported(format!("column {c} is outside the table")))?;
            out.push(match col.kind {
                ColumnKind::Key => {
                    let at = stored.iter().position(|&s| s == c).unwrap_or(0);
                    let mut b = StringBuilder::with_capacity(docs.len(), docs.len() * 12);
                    for row in &stored_rows {
                        b.append_option(row[at].as_deref());
                    }
                    Arc::new(b.finish()) as ArrayRef
                }
                ColumnKind::Long => {
                    let mut vals = Vec::with_capacity(docs.len());
                    for &(s, l) in &located {
                        vals.push(match self.reader(s, c)? {
                            Some(r) => r.value(l).map_err(lucene_search::Error::from)?,
                            None => None,
                        });
                    }
                    Arc::new(Int64Array::from(vals)) as ArrayRef
                }
                ColumnKind::Keyword => {
                    let mut vals: Vec<Option<&str>> = Vec::with_capacity(docs.len());
                    for &(s, l) in &located {
                        let ord = match self.reader(s, c)? {
                            Some(r) => r.value(l).map_err(lucene_search::Error::from)?,
                            None => None,
                        };
                        vals.push(ord.and_then(|o| {
                            usize::try_from(o)
                                .ok()
                                .and_then(|o| self.snapshot.terms(s, c).get(o))
                                .map(String::as_str)
                        }));
                    }
                    Arc::new(StringArray::from(vals)) as ArrayRef
                }
                _ => return Err(unreadable(&col.name)),
            });
        }
        Ok(out)
    }

    /// The columns `projection` names for the `n` documents of `segment` from
    /// `start`, leaving out the deleted ones (`live`, when the segment has
    /// deletions). `_score` is NULL: nothing scored these documents.
    ///
    /// # Errors
    /// As [`Self::for_docs`].
    pub fn for_window(
        &mut self,
        projection: &[usize],
        segment: usize,
        start: i32,
        n: usize,
        live: Option<&BooleanArray>,
    ) -> Result<Vec<ArrayRef>> {
        let spec = self.snapshot.spec().clone();
        let mut out: Vec<ArrayRef> = Vec::with_capacity(projection.len());
        for &c in projection {
            if c == spec.score_index() {
                out.push(Arc::new(Float32Array::from(vec![None; n])) as ArrayRef);
                continue;
            }
            let col = spec
                .columns()
                .get(c)
                .ok_or_else(|| Error::unsupported(format!("column {c} is outside the table")))?;
            let array: ArrayRef = match col.kind {
                ColumnKind::Key => {
                    let mut b = StringBuilder::with_capacity(n, n * 12);
                    for i in 0..n {
                        let local = start.saturating_add(i as i32);
                        let row = self.snapshot.stored_strings(segment, local, &[c])?;
                        b.append_option(row[0].as_deref());
                    }
                    Arc::new(b.finish())
                }
                ColumnKind::Long | ColumnKind::Keyword => {
                    let mut vals = vec![0i64; n];
                    let mut present = vec![0u64; n.div_ceil(64)];
                    let has = match self.reader(segment, c)? {
                        Some(r) => {
                            r.fill_window(start, &mut vals, &mut present)
                                .map_err(lucene_search::Error::from)?;
                            true
                        }
                        None => false,
                    };
                    let is_set = |i: usize| has && present[i / 64] >> (i % 64) & 1 == 1;
                    if col.kind == ColumnKind::Long {
                        Arc::new(Int64Array::from_iter(
                            (0..n).map(|i| is_set(i).then_some(vals[i])),
                        ))
                    } else {
                        let terms = self.snapshot.terms(segment, c);
                        Arc::new(StringArray::from_iter((0..n).map(|i| {
                            if is_set(i) {
                                usize::try_from(vals[i])
                                    .ok()
                                    .and_then(|o| terms.get(o))
                                    .map(String::as_str)
                            } else {
                                None
                            }
                        })))
                    }
                }
                _ => return Err(unreadable(&col.name)),
            };
            out.push(array);
        }
        if let Some(live) = live {
            out = out
                .iter()
                .map(|a| arrow::compute::filter(a, live).map_err(Error::from))
                .collect::<Result<_>>()?;
        }
        Ok(out)
    }
}

fn unreadable(name: &str) -> Error {
    Error::unsupported(format!(
        "column `{name}` is a search column: use it in match_text or knn, it has no values to read"
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::TableSpec;
    use lucene_index::document::{Document, SortedNumericDocValuesField, SortedSetDocValuesField};
    use lucene_index::index_writer::IndexWriter;
    use lucene_index::merge_policy::upgrade::LATEST;
    use lucene_search::directory_reader::DirectoryReader;
    use lucene_store::ByteBuffersDirectory;

    pub(crate) fn multi_value_snapshot() -> Snapshot {
        let dir = ByteBuffersDirectory::new();
        let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
        let mut doc = Document::new();
        doc.add(SortedNumericDocValuesField::new("price", 99));
        doc.add(SortedNumericDocValuesField::new("price", -7));
        doc.add(SortedSetDocValuesField::new("tag", b"red".to_vec()));
        doc.add(SortedSetDocValuesField::new("tag", b"blue".to_vec()));
        writer.add_fields_document(&doc).unwrap();
        writer.commit().unwrap();
        drop(writer);
        let reader = DirectoryReader::open(&dir).unwrap();
        Snapshot::new(
            reader,
            TableSpec::new("items")
                .long("price")
                .keyword("tag")
                .long("missing")
                .text("body"),
        )
        .unwrap()
    }

    #[test]
    fn a_projection_can_request_the_first_value_without_enabling_scalar_filters() {
        let snapshot = multi_value_snapshot();
        let mut columns = Columns::new(&snapshot);
        for (column, name, expected) in [(0, "price", -7), (1, "tag", 0)] {
            assert!(matches!(
                columns.reader(0, column),
                Err(Error::Unsupported(msg)) if msg.contains(name) && msg.contains("multi-valued")
            ));
            columns.first_value_of(column);
            let mut values = [123];
            let mut present = [u64::MAX];
            assert!(columns
                .window_values(0, column, 0, &mut values, &mut present)
                .unwrap());
            assert_eq!(values, [expected]);
            assert_eq!(present, [1]);
            assert!(matches!(
                columns.reader(0, column),
                Err(Error::Unsupported(msg)) if msg.contains(name)
            ));
            assert!(columns.zones(0, column, 0, 1).is_none());
        }
        for missing in [2, 3] {
            assert!(!columns
                .window_values(0, missing, 0, &mut [0], &mut [0])
                .unwrap());
            assert!(columns.zones(0, missing, 1, 1).is_none());
        }
    }
}
