//! Dense match-all columns split at the JVM collector boundaries. Each slice
//! folds in document order and returns the usual tree result for shard reduction.
use super::{bad, encode_result, field, AggResult, Cursor, Status};
use lucene_aggs::metric_aggs::{single_column, MetricState, NEED_COUNT, NEED_MIN_MAX, NEED_SUM};
use lucene_search::directory_reader::SegmentReader;
use lucene_util::numeric_utils::sortable_long_to_double;

const WINDOW: usize = 256;
const LIMIT: usize = 4096;

struct Plan {
    field: String,
    double: bool,
    scale: f64,
    average: bool,
    stats: Option<String>,
}

fn partitions(c: &mut Cursor<'_>, max: i32) -> Result<Vec<Vec<usize>>, Status> {
    let count = c.i32()?;
    if !(2..=32).contains(&count) {
        return Err(bad("invalid partition count".into()));
    }
    let mut ranges = Vec::new();
    for _ in 0..count {
        let (lo, hi) = (c.i32()?, c.i32()?);
        if lo < 0 || lo >= hi || hi > max {
            return Err(bad("invalid partition range".into()));
        }
        ranges.push(vec![lo as usize, hi as usize]);
    }
    let mut sorted = ranges.clone();
    sorted.sort_unstable();
    let mut next = 0;
    for part in sorted {
        if part[0] != next {
            return Err(bad("noncontiguous partitions".into()));
        }
        next = part[1];
    }
    if next != max as usize {
        return Err(bad("incomplete partitions".into()));
    }
    Ok(ranges)
}

// After the ranges: operation, field, numeric encoding, multiplier or
// interval and, for a histogram with stats, the integral stats field.
pub(super) fn collect(reader: &SegmentReader, spec: &[u8]) -> Result<Vec<u8>, Status> {
    // Preserve collector partitions and reduction order even when waking
    // worker threads would cost more than folding a small match-all leaf.
    let parallel = u64::try_from(reader.max_doc).unwrap_or(u64::MAX)
        >= lucene_search::slices::SEQUENTIAL_BELOW;
    collect_with(reader, spec, parallel)
}

fn collect_with(reader: &SegmentReader, spec: &[u8], parallel: bool) -> Result<Vec<u8>, Status> {
    let mut c = Cursor::new(spec);
    let ranges = partitions(&mut c, reader.max_doc)?;
    let op = c.u8()?;
    let name = field(&mut c)?;
    let kind = c.u8()?;
    let scale = c.f64()?;
    let stats = if op == 2 { Some(field(&mut c)?) } else { None };
    if c.pos() != spec.len() || op > 2 || kind > 1 || !scale.is_finite() || scale <= 0.0 {
        return Err(bad("invalid numeric partition plan".into()));
    }
    let plan = Plan {
        field: name,
        double: kind == 1,
        scale,
        average: op == 0,
        stats,
    };
    // A field some document lacks sends the leaf back to the JVM: decline
    // before any slice reads it, rather than after a pass.
    if !std::iter::once(&plan.field)
        .chain(&plan.stats)
        .all(|f| every_document_has(reader, f))
    {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let results = lucene_search::slices::run_slices_if(parallel, &ranges, |range| {
        plan.fold(reader, range[0] as i32, range[1] as i32)
    });
    // Workers share the request scope. Propagate a sticky cancellation or
    // breaker trip on the calling thread before allowing any Lucene retry.
    lucene_util::memory::checkpoint().map_err(|e| crate::memory::exceeded(&e))?;
    for result in results {
        let Some(result) = result else {
            return Ok(Vec::new());
        };
        encode_result(&result, &mut out)?;
    }
    Ok(out)
}

/// Whether `field`'s doc values (numeric, or sorted-numeric with one value
/// per document) hold a value for every document of the segment, by the
/// field's metadata alone.
fn every_document_has(reader: &SegmentReader, field: &str) -> bool {
    let Some(info) = reader.field_infos().field_by_name(field) else {
        return false;
    };
    let Some((meta, _)) = reader.doc_values_for_field(info.number) else {
        return false;
    };
    match meta.sorted_numeric_entry(info.number) {
        Some(e) => e.addresses.is_none() && e.numeric.is_dense(),
        None => meta
            .numeric_entry(info.number)
            .is_some_and(|e| e.is_dense()),
    }
}

fn dense(
    column: &mut lucene_codecs::doc_values::NumericReader<'_>,
    start: i32,
    values: &mut [i64],
) -> Option<()> {
    let mut mask = [0u64; WINDOW / 64];
    column.fill_window(start, values, &mut mask).ok()?;
    (mask.iter().map(|m| m.count_ones() as usize).sum::<usize>() == values.len()).then_some(())
}

impl Plan {
    fn fold(&self, reader: &SegmentReader, mut lo: i32, hi: i32) -> Option<AggResult> {
        let mut column = single_column(reader, &self.field).ok()??;
        let mut stats = match &self.stats {
            Some(name) => Some(single_column(reader, name).ok()??),
            None => None,
        };
        let mut values = [0; WINDOW];
        let mut sub = [0; WINDOW];
        let mut avg = MetricState::default();
        let mut states = Vec::new();
        let mut outliers: std::collections::HashMap<u64, MetricState> =
            std::collections::HashMap::new();
        while lo < hi {
            lucene_util::memory::checkpoint().ok()?;
            let len = WINDOW.min(hi.checked_sub(lo)? as usize);
            dense(&mut column, lo, &mut values[..len])?;
            if let Some(s) = &mut stats {
                dense(s, lo, &mut sub[..len])?;
            }
            for (&raw, &v) in values[..len].iter().zip(&sub) {
                let value = if self.double {
                    sortable_long_to_double(raw)
                } else {
                    raw as f64
                };
                if self.average {
                    avg.one::<{ NEED_COUNT | NEED_SUM }>(value * self.scale);
                    continue;
                }
                let key = (value / self.scale).floor();
                // Keys `0..LIMIT` by index; any other (negative, -0.0,
                // past the array, NaN) by its bits, as
                // `Double.doubleToLongBits` keys `NumericHistogramAggregator`'s
                // buckets, so no key sends the leaf back to the JVM.
                let state = if !key.is_sign_negative() && key < LIMIT as f64 {
                    let index = key as usize;
                    if index >= states.len() {
                        states.resize(index.checked_add(1)?, MetricState::default());
                    }
                    &mut states[index]
                } else {
                    let bits = if key.is_nan() { f64::NAN } else { key }.to_bits();
                    outliers.entry(bits).or_default()
                };
                if stats.is_some() {
                    state.one::<{ NEED_COUNT | NEED_SUM | NEED_MIN_MAX }>(v as f64);
                } else {
                    state.one::<NEED_COUNT>(0.0);
                }
            }
            lo = lo.checked_add(len as i32)?;
        }
        if self.average {
            return Some(AggResult::Metric(vec![avg]));
        }
        // Every bucket by key ascending as `Double.compare` orders them
        // (`total_cmp` for the one canonical NaN and signed zeros).
        let mut keyed: Vec<(f64, MetricState)> = states
            .into_iter()
            .enumerate()
            .filter(|(_, s)| s.count > 0)
            .map(|(i, s)| (i as f64, s))
            .collect();
        if !outliers.is_empty() {
            keyed.extend(
                outliers
                    .into_iter()
                    .map(|(bits, s)| (f64::from_bits(bits), s)),
            );
            keyed.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        }
        let buckets = keyed.iter().map(|(k, s)| (*k, s.count)).collect();
        let subs = if stats.is_some() {
            vec![AggResult::Metric(
                keyed.into_iter().map(|(_, s)| s).collect(),
            )]
        } else {
            Vec::new()
        };
        Some(AggResult::Histogram {
            buckets: vec![buckets],
            subs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partitions_cover_once_in_collector_order() {
        let read = |v: &[i32]| {
            let b: Vec<_> = v.iter().flat_map(|n| n.to_le_bytes()).collect();
            partitions(&mut Cursor::new(&b), 10)
        };
        assert_eq!(read(&[2, 4, 10, 0, 4]).unwrap(), [vec![4, 10], vec![0, 4]]);
        for v in [
            [2, 0, 3, 4, 10],
            [2, 0, 5, 4, 10],
            [2, -1, 4, 4, 10],
            [2, 0, 4, 4, 9],
            [2, 0, 4, 4, 11],
        ] {
            assert!(read(&v).is_err());
        }
    }

    #[test]
    fn partial_results_and_cancellation() {
        use lucene_index::document::{Document, SortedNumericDocValuesField};
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;
        use lucene_search::directory_reader::DirectoryReader;
        use lucene_util::numeric_utils::double_to_sortable_long;
        let signed = |i: i64| match i % 50 {
            0 => -0.0,
            1 => f64::NAN,
            _ => (i - 300) as f64 * 3.5,
        };
        let dir = lucene_store::ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for i in 0..515 {
                let mut doc = Document::new();
                doc.add(SortedNumericDocValuesField::new(
                    "price",
                    double_to_sortable_long((i % 2) as f64),
                ));
                doc.add(SortedNumericDocValuesField::new("n", i));
                doc.add(SortedNumericDocValuesField::new(
                    "signed",
                    double_to_sortable_long(signed(i)),
                ));
                if i != 257 {
                    doc.add(SortedNumericDocValuesField::new("sparse", i));
                }
                writer.add_fields_document(&doc).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir).unwrap();
        let r = &reader.segment_readers()[0];
        let spec = |op: u8, name: &str| {
            let mut b: Vec<_> = [2i32, 257, 515, 0, 257]
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect();
            b.push(op);
            super::super::put_bytes(&mut b, name.as_bytes()).unwrap();
            b.push(u8::from(name == "price" || name == "signed"));
            b.extend_from_slice(&(if op == 0 { 3.0f64 } else { 1.0f64 }).to_le_bytes());
            if op == 2 {
                super::super::put_bytes(&mut b, b"n").unwrap();
            }
            b
        };
        for op in 0..=2 {
            let plan = spec(op, "price");
            assert_eq!(
                collect_with(r, &plan, true).unwrap(),
                collect_with(r, &plan, false).unwrap()
            );
        }
        let average = spec(0, "price");
        for len in 0..average.len() {
            assert!(collect(r, &average[..len]).is_err());
        }
        assert!(collect(r, &spec(3, "price")).is_err());
        assert!(collect(r, &spec(1, "absent")).unwrap().is_empty());
        // Keys past the dense array, negative, -0.0 and NaN are buckets too,
        // keyed and ordered as `NumericHistogramAggregator` keys them.
        let histogram = |name: &str, interval: f64| {
            let mut b = spec(1, name);
            let end = b.len().checked_sub(8).unwrap();
            b[end..].copy_from_slice(&interval.to_le_bytes());
            let bytes = collect(r, &b).unwrap();
            let mut c = Cursor::new(&bytes);
            let mut parts = Vec::new();
            for _ in 0..2 {
                assert_eq!(c.i32().unwrap(), 1);
                let n = c.i32().unwrap();
                let list: Vec<(u64, i64)> = (0..n)
                    .map(|_| (c.f64().unwrap().to_bits(), c.i64().unwrap()))
                    .collect();
                parts.push(list);
            }
            assert_eq!(c.remaining(), 0);
            parts
        };
        let want = |value: &dyn Fn(i64) -> f64, interval: f64| {
            [(257, 515), (0, 257)]
                .map(|(lo, hi)| {
                    let mut keys: Vec<(f64, i64)> = Vec::new();
                    for i in lo..hi {
                        let k = (value(i) / interval).floor();
                        let k = if k.is_nan() { f64::NAN } else { k };
                        match keys.iter_mut().find(|e| e.0.to_bits() == k.to_bits()) {
                            Some(e) => e.1 += 1,
                            None => keys.push((k, 1)),
                        }
                    }
                    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
                    keys.into_iter()
                        .map(|(k, n)| (k.to_bits(), n))
                        .collect::<Vec<_>>()
                })
                .to_vec()
        };
        assert_eq!(histogram("n", 0.01), want(&|i| i as f64, 0.01));
        assert_eq!(histogram("signed", 7.0), want(&signed, 7.0));
        let simple = collect(r, &spec(1, "price")).unwrap();
        let mut first = Cursor::new(&simple);
        assert_eq!(first.i32().unwrap(), 1);
        assert_eq!(first.i32().unwrap(), 2);
        assert_eq!(first.f64().unwrap(), 0.0);
        assert_eq!(first.i64().unwrap(), 129);
        let bytes = collect(r, &average).unwrap();
        let mut c = Cursor::new(&bytes);
        for (count, sum) in [(258, 387.0), (257, 384.0)] {
            assert_eq!(c.i32().unwrap(), 1);
            assert_eq!(c.i64().unwrap(), count);
            assert_eq!(c.f64().unwrap(), sum);
            for _ in 0..5 {
                c.f64().unwrap();
            }
        }
        assert_eq!(c.remaining(), 0);
        assert!(collect(r, &spec(1, "sparse")).unwrap().is_empty());
        let bytes = collect(r, &spec(2, "price")).unwrap();
        let mut c = Cursor::new(&bytes);
        assert_eq!(c.i32().unwrap(), 1);
        assert_eq!(c.i32().unwrap(), 2);
        for key in [0.0, 1.0] {
            assert_eq!(c.f64().unwrap(), key);
            assert_eq!(c.i64().unwrap(), 129);
        }
        assert_eq!(c.i32().unwrap(), 2);
        assert_eq!(c.i64().unwrap(), 129);
        assert_eq!(c.f64().unwrap(), 129.0 * 386.0);
        let scope = lucene_util::memory::Scope::new("partition", i64::MAX, None);
        scope.cancel();
        let _guard = lucene_util::memory::enter(scope);
        assert!(matches!(collect(r, &average), Err(Status::Cancelled)));
    }
}
