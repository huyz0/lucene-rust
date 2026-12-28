//! Single-leaf shard collectors. The request follows AGG_SHARD with a kind,
//! then length-prefixed field names and little-endian parameters. An empty
//! reply declines the entire plan before any result has been installed.
use super::{bad, field, put_bytes, put_i32, put_u64, Cursor, DateUnit, Status};
use lucene_search::directory_reader::SegmentReader;
use lucene_search::reader::doc_values::{get_sorted_numeric, get_sorted_set};
use lucene_search::reader::{SortedNumericDocValues, SortedSetDocValues};
use lucene_util::numeric_utils::sortable_long_to_double;
use std::collections::{BTreeMap, HashMap, HashSet};

type Result<T> = std::result::Result<T, Status>;

fn check(i: usize) -> Result<()> {
    if i & 1023 == 0 {
        lucene_util::memory::checkpoint().map_err(|e| crate::memory::exceeded(&e))?;
    }
    Ok(())
}

const MAX_KEY_BYTES: usize = 8 << 20;

fn positive(c: &mut Cursor<'_>, limit: i32) -> Result<usize> {
    let v = c.i32()?;
    if !(1..=limit).contains(&v) {
        return Err(bad("invalid shard collector limit".into()));
    }
    Ok(v as usize)
}

enum Column<'a> {
    Single(Box<lucene_codecs::doc_values::NumericReader<'a>>),
    Other(Box<dyn SortedNumericDocValues + 'a>),
}

struct Numbers<'a>(Column<'a>, bool);
impl<'a> Numbers<'a> {
    fn open(c: &mut Cursor<'_>, r: &'a SegmentReader) -> Result<Self> {
        let name = field(c)?;
        let col = match lucene_aggs::metric_aggs::single_column(r, &name)
            .map_err(crate::clauses::map_search_error)?
        {
            Some(reader) => Column::Single(reader),
            None => Column::Other(
                get_sorted_numeric(r, &name).map_err(crate::clauses::map_search_error)?,
            ),
        };
        match c.u8()? {
            0 => Ok(Self(col, false)),
            1 => Ok(Self(col, true)),
            _ => Err(bad("unknown numeric encoding".into())),
        }
    }
    #[inline]
    fn get(&mut self, doc: i32) -> Result<Option<f64>> {
        let raw = match &mut self.0 {
            Column::Single(reader) => {
                if let Some(value) = reader.dense_value(doc) {
                    value
                } else if let Some(value) = reader
                    .value(doc)
                    .map_err(|e| crate::clauses::map_search_error(e.into()))?
                {
                    value
                } else {
                    return Ok(None);
                }
            }
            Column::Other(col) => {
                if !col
                    .advance_exact(doc)
                    .map_err(crate::clauses::map_search_error)?
                    || col.doc_value_count() != 1
                {
                    return Ok(None);
                }
                col.next_value().map_err(crate::clauses::map_search_error)?
            }
        };
        let v = if self.1 {
            sortable_long_to_double(raw)
        } else {
            raw as f64
        };
        Ok(v.is_finite().then_some(v))
    }
}
fn keywords<'a>(
    c: &mut Cursor<'_>,
    r: &'a SegmentReader,
) -> Result<Box<dyn SortedSetDocValues + 'a>> {
    get_sorted_set(r, &field(c)?).map_err(crate::clauses::map_search_error)
}

fn single(col: &mut dyn SortedSetDocValues, doc: i32) -> Result<Option<i64>> {
    if !col
        .advance_exact(doc)
        .map_err(crate::clauses::map_search_error)?
        || col.doc_value_count() != 1
    {
        return Ok(None);
    }
    col.next_ord()
        .map(Some)
        .map_err(crate::clauses::map_search_error)
}

fn finish_terms(out: &mut Vec<u8>, mut entries: Vec<(Vec<u8>, u64)>, limit: usize) -> Result<()> {
    entries.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    put_u64(out, entries.iter().skip(limit).map(|e| e.1).sum());
    entries.truncate(limit);
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    put_i32(out, entries.len())?;
    for (key, count) in entries {
        put_bytes(out, &key)?;
        put_u64(out, count);
    }
    Ok(())
}

fn terms(c: &mut Cursor<'_>, r: &SegmentReader, docs: &[i32]) -> Result<Vec<u8>> {
    let mut col = keywords(c, r)?;
    let limit = positive(c, 65535)?;
    let mut counts = HashMap::<i64, u64>::new();
    for (i, &doc) in docs.iter().enumerate() {
        check(i)?;
        if col
            .advance_exact(doc)
            .map_err(crate::clauses::map_search_error)?
        {
            for _ in 0..col.doc_value_count() {
                let ord = col.next_ord().map_err(crate::clauses::map_search_error)?;
                let v = counts.entry(ord).or_default();
                *v = v.saturating_add(1);
            }
            if counts.len() > 65535 {
                return Ok(vec![]);
            }
        }
    }
    let mut entries = Vec::new();
    let mut bytes = 0usize;
    for (ord, count) in counts {
        check(entries.len())?;
        let key = col
            .lookup_ord(ord)
            .map_err(crate::clauses::map_search_error)?;
        bytes = bytes.saturating_add(key.len());
        if bytes > MAX_KEY_BYTES {
            return Ok(vec![]);
        }
        entries.push((key, count));
    }
    let mut out = Vec::new();
    put_u64(&mut out, docs.len() as u64);
    finish_terms(&mut out, entries, limit)?;
    Ok(out)
}

// Each scored hit is two little-endian words. Validate the byte range
// before allocating and retain the collector's checkpoint every 1024 hits.
fn scored_hits(scored: &mut Cursor<'_>, count: usize) -> Result<Vec<(i32, f32)>> {
    let bytes = scored.take(count.saturating_mul(8))?;
    let mut hits = Vec::new();
    for block in bytes.as_chunks::<8>().0.chunks(1024) {
        check(hits.len())?;
        if hits.is_empty() {
            hits.reserve_exact(count);
        }
        hits.extend(block.iter().map(|&[a, b, c, d, e, f, g, h]| {
            (
                i32::from_le_bytes([a, b, c, d]),
                f32::from_le_bytes([e, f, g, h]),
            )
        }));
    }
    Ok(hits)
}

// Sampler and DiversifiedSampler with a single competitive document per key.
// Lower document ids win equal scores. Child collectors visit the winners in doc order.
fn sample(
    c: &mut Cursor<'_>,
    r: &SegmentReader,
    scored: &mut Cursor<'_>,
    diverse: bool,
) -> Result<Vec<u8>> {
    let size = positive(c, 65535)?;
    let mut keys = if diverse { Some(keywords(c, r)?) } else { None };
    let count = scored.i32()?.max(0) as usize;
    let mut hits = if let Some(col) = &mut keys {
        let mut best = HashMap::<i64, (i32, f32)>::new();
        for i in 0..count {
            check(i)?;
            let doc = scored.i32()?;
            let score = f32::from_bits(scored.i32()? as u32);
            let Some(ord) = single(col.as_mut(), doc)? else {
                return Ok(vec![]);
            };
            let winner = best.entry(ord).or_insert((doc, score));
            if score > winner.1 {
                *winner = (doc, score)
            }
            if best.len() > 65535 {
                return Ok(vec![]);
            }
        }
        best.into_values().collect()
    } else {
        scored_hits(scored, count)?
    };
    if hits.len() > size {
        hits.select_nth_unstable_by(size, |a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        hits.truncate(size);
    }
    let mut docs: Vec<_> = hits.into_iter().map(|h| h.0).collect();
    docs.sort_unstable();
    terms(c, r, &docs)
}

fn selected(bits: &[u8], doc: i32) -> bool {
    let d = doc as usize;
    bits[d >> 3] & (1 << (d & 7)) != 0
}

// At most two immutable projections per single-leaf JVM reader. No query,
// live mask, bucket limit, or counts are retained. A refresh drops the index
// with its reader. Other layouts use the streaming collector below.
#[derive(Default)]
pub(crate) struct JoinColumns(std::sync::Mutex<Vec<std::sync::Arc<JoinIndex>>>);

struct JoinIndex {
    fields: Vec<u8>,
    sources: Vec<(i32, u32)>,
    targets: Vec<(i32, u32, u32)>,
    ids: usize,
    terms: usize,
}

impl JoinIndex {
    fn build(fields: &[u8], r: &SegmentReader) -> Result<Option<Self>> {
        let mut c = Cursor::new(fields);
        let mut rel = keywords(&mut c, r)?;
        let mut ids = keywords(&mut c, r)?;
        let from = rel
            .lookup_term(c.bytes()?)
            .map_err(crate::clauses::map_search_error)?;
        let to = rel
            .lookup_term(c.bytes()?)
            .map_err(crate::clauses::map_search_error)?;
        let mut col = keywords(&mut c, r)?;
        if from < 0
            || to < 0
            || from == to
            || !(1..=65535).contains(&col.value_count())
            || !(1..=i64::from(r.max_doc)).contains(&ids.value_count())
        {
            return Ok(None);
        }
        let mut index = Self {
            fields: fields.to_vec(),
            sources: Vec::new(),
            targets: Vec::new(),
            ids: ids.value_count() as usize,
            terms: col.value_count() as usize,
        };
        for doc in 0..r.max_doc {
            check(doc as usize)?;
            let Some(side) = single(rel.as_mut(), doc)? else {
                continue;
            };
            if side != from && side != to {
                continue;
            }
            let Some(id) = single(ids.as_mut(), doc)? else {
                return Ok(None);
            };
            if id as usize >= index.ids {
                return Ok(None);
            }
            if side == from {
                index.sources.push((doc, id as u32));
            } else {
                let Some(ord) = single(col.as_mut(), doc)? else {
                    return Ok(None);
                };
                if ord as usize >= index.terms {
                    return Ok(None);
                }
                index.targets.push((doc, id as u32, ord as u32));
            }
        }
        Ok(Some(index))
    }

    fn collect(
        &self,
        bits: &[u8],
        live: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
        col: &mut dyn SortedSetDocValues,
        limit: usize,
    ) -> Result<Vec<u8>> {
        let mut parents = vec![false; self.ids];
        // FBS: join checks the mask length against max_doc before entering
        // collect, and both lists contain only docs from 0..max_doc.
        for (i, &(doc, id)) in self.sources.iter().enumerate() {
            check(i)?;
            if selected(bits, doc) && live.is_none_or(|mask| mask.get(doc as usize)) {
                parents[id as usize] = true;
            }
        }
        let mut counts = vec![0_u64; self.terms];
        let mut total = 0_u64;
        // FBS: the same max_doc check bounds all target documents.
        for (i, &(doc, id, ord)) in self.targets.iter().enumerate() {
            check(i)?;
            if parents[id as usize] && live.is_none_or(|mask| mask.get(doc as usize)) {
                let n = &mut counts[ord as usize];
                *n = n.saturating_add(1);
                total = total.saturating_add(1);
            }
        }
        let mut entries = Vec::new();
        let mut bytes = 0usize;
        for (ord, n) in counts.into_iter().enumerate() {
            check(entries.len())?;
            if n != 0 {
                let key = col
                    .lookup_ord(ord as i64)
                    .map_err(crate::clauses::map_search_error)?;
                bytes = bytes.saturating_add(key.len());
                if bytes > MAX_KEY_BYTES {
                    return Ok(vec![]);
                }
                entries.push((key, n));
            }
        }
        let mut out = Vec::new();
        put_u64(&mut out, total);
        finish_terms(&mut out, entries, limit)?;
        Ok(out)
    }
}

impl JoinColumns {
    fn index(&self, fields: &[u8], r: &SegmentReader) -> Result<Option<std::sync::Arc<JoinIndex>>> {
        // Limit retained columns to 2 x 2M rows and bounded field names.
        if r.max_doc > 2_000_000 || fields.len() > 4096 {
            return Ok(None);
        }
        let entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = entries.iter().find(|e| e.fields == fields) {
            return Ok(Some(found.clone()));
        }
        if entries.len() >= 2 {
            return Ok(None);
        }
        drop(entries);
        let Some(index) = JoinIndex::build(fields, r)? else {
            return Ok(None);
        };
        let index = std::sync::Arc::new(index);
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(found) = entries.iter().find(|e| e.fields == fields) {
            return Ok(Some(found.clone()));
        }
        if entries.len() < 2 {
            entries.push(index.clone());
        }
        Ok(Some(index))
    }
}

// ParentJoinFieldMapper stores the same parent-id ordinal on both sides.
fn join(
    columns: &JoinColumns,
    c: &mut Cursor<'_>,
    r: &SegmentReader,
    bits: &[u8],
    live: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
) -> Result<Vec<u8>> {
    if let Some(l) = live {
        if l.len() < r.max_doc as usize {
            return Err(bad("short live mask for join".into()));
        }
    }
    let start = c.pos;
    let relation = field(c)?;
    let parent_id = field(c)?;
    let from = c.bytes()?;
    let to = c.bytes()?;
    let terms_start = c.pos;
    let mut col = keywords(c, r)?;
    if let Some(index) = columns.index(&c.buf[start..c.pos], r)? {
        return index.collect(bits, live, col.as_mut(), positive(c, 65535)?);
    }
    c.pos = terms_start;
    let mut parents = HashSet::new();
    let mut docs = Vec::new();
    for (side, key) in [from, to].into_iter().enumerate() {
        let mut rel = get_sorted_set(r, &relation).map_err(crate::clauses::map_search_error)?;
        let mut ids = get_sorted_set(r, &parent_id).map_err(crate::clauses::map_search_error)?;
        let ord = rel
            .lookup_term(key)
            .map_err(crate::clauses::map_search_error)?;
        if ord < 0 {
            break;
        }
        for doc in 0..r.max_doc {
            check(doc as usize)?;
            if (side == 0 && !selected(bits, doc)) || live.is_some_and(|l| !l.get(doc as usize)) {
                continue;
            }
            if single(rel.as_mut(), doc)? != Some(ord) {
                continue;
            }
            let Some(id) = single(ids.as_mut(), doc)? else {
                return Ok(vec![]);
            };
            if side == 0 {
                parents.insert(id);
            } else if parents.contains(&id) {
                docs.push(doc);
            }
        }
    }
    terms(c, r, &docs)
}

#[derive(Clone, Copy, Default)]
struct Moment {
    sum: f64,
    mean: f64,
    m2: f64,
    m3: f64,
    m4: f64,
}
impl Moment {
    fn add(&mut self, x: f64, n: f64) -> f64 {
        self.sum += x;
        if n == 1. {
            self.mean = x;
            return 0.;
        }
        let d = x - self.mean;
        let dn = d / n;
        let t = d * dn * (n - 1.);
        self.mean += dn;
        self.m4 +=
            t * (dn * dn) * (n * n - 3. * n + 3.) + 6. * (dn * dn) * self.m2 - 4. * dn * self.m3;
        self.m3 += t * dn * (n - 2.) - 3. * dn * self.m2;
        self.m2 += t;
        x * n - self.sum
    }
}

fn matrix(
    c: &mut Cursor<'_>,
    r: &SegmentReader,
    docs: impl Iterator<Item = i32>,
) -> Result<Vec<u8>> {
    let mut a = Numbers::open(c, r)?;
    let mut b = Numbers::open(c, r)?;
    let (mut x, mut y) = (Moment::default(), Moment::default());
    let mut count = 0_u64;
    let mut cov = 0.;
    for (i, doc) in docs.enumerate() {
        check(i)?;
        let (Some(ax), Some(by)) = (a.get(doc)?, b.get(doc)?) else {
            return Ok(vec![]);
        };
        count = count.saturating_add(1);
        let n = count as f64;
        let (dx, dy) = (x.add(ax, n), y.add(by, n));
        if count > 1 {
            cov += 1. / (n * (n - 1.)) * dx * dy;
        }
    }
    if count == 0 {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    put_u64(&mut out, count);
    for v in [
        x.sum, y.sum, x.mean, y.mean, x.m2, y.m2, x.m3, y.m3, x.m4, y.m4, cov,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    Ok(out)
}

// The typed Painless expression keyword + separator + (integer % divisor).
fn keys(c: &mut Cursor<'_>, r: &SegmentReader, docs: impl Iterator<Item = i32>) -> Result<Vec<u8>> {
    let mut keys = keywords(c, r)?;
    let mut values = get_sorted_numeric(r, &field(c)?).map_err(crate::clauses::map_search_error)?;
    let sep = c.bytes()?;
    let divisor = positive(c, 65535)? as i64;
    let limit = positive(c, 65535)?;
    let mut counts = HashMap::<(i64, i64), u64>::new();
    for (i, doc) in docs.enumerate() {
        check(i)?;
        let Some(ord) = single(keys.as_mut(), doc)? else {
            return Ok(vec![]);
        };
        if !values
            .advance_exact(doc)
            .map_err(crate::clauses::map_search_error)?
        {
            return Ok(vec![]);
        }
        let num = values
            .next_value()
            .map_err(crate::clauses::map_search_error)?;
        let Some(remainder) = num.checked_rem(divisor) else {
            return Ok(vec![]);
        };
        let count = counts.entry((ord, remainder)).or_default();
        *count = count.saturating_add(1);
        if counts.len() > 65535 {
            return Ok(vec![]);
        }
    }
    let mut entries = HashMap::<Vec<u8>, u64>::new();
    let mut bytes = 0usize;
    for ((ord, num), count) in counts {
        check(entries.len())?;
        let mut key = keys
            .lookup_ord(ord)
            .map_err(crate::clauses::map_search_error)?;
        if std::str::from_utf8(&key).is_err() {
            return Ok(vec![]);
        }
        bytes = bytes
            .saturating_add(key.len())
            .saturating_add(sep.len())
            .saturating_add(20);
        if bytes > MAX_KEY_BYTES {
            return Ok(vec![]);
        }
        key.extend_from_slice(sep);
        key.extend_from_slice(num.to_string().as_bytes());
        let n = entries.entry(key).or_default();
        *n = n.saturating_add(count);
    }
    let mut out = Vec::new();
    finish_terms(&mut out, entries.into_iter().collect(), limit)?;
    Ok(out)
}

#[derive(Clone, Debug)]
struct Cluster {
    center: f64,
    lo: f64,
    hi: f64,
    n: u64,
}
impl Cluster {
    fn new(v: f64) -> Self {
        Self {
            center: v,
            lo: v,
            hi: v,
            n: 1,
        }
    }
    fn add(&mut self, v: f64) {
        self.center = (self.center * self.n as f64 + v) / (self.n as f64 + 1.);
        self.lo = self.lo.min(v);
        self.hi = self.hi.max(v);
        self.n = self.n.saturating_add(1);
    }
}

// OpenSearch BinarySearcher chooses the adjacent probe on an exact midpoint.
fn nearest(groups: &[Cluster], v: f64) -> usize {
    let (mut lo, mut hi) = (0usize, groups.len().saturating_sub(1));
    while lo < hi {
        let mid = lo.midpoint(hi);
        let x = groups[mid].center;
        let next = match x.total_cmp(&v) {
            std::cmp::Ordering::Equal => return mid,
            std::cmp::Ordering::Less => mid.saturating_add(1),
            std::cmp::Ordering::Greater if mid == lo => return mid,
            _ => mid.saturating_sub(1),
        };
        let y = groups[next].center;
        if (y < v) != (x < v) {
            return if (x - v).abs() < (y - v).abs() {
                mid
            } else {
                next
            };
        }
        if next > mid {
            lo = next;
        } else {
            hi = next;
        }
    }
    lo
}

// Partition once for the common strict-distance case. Equal distances
// depend on the order of the probes in BinarySearcher, including repeated
// centers and signed zero. Keep that path for ties and non-finite distances.
fn closest(groups: &[Cluster], v: f64) -> usize {
    let right = groups.partition_point(|g| g.center < v);
    if let Some(pair) = right
        .checked_sub(1)
        .and_then(|left| groups.get(left..=right))
    {
        let a = (v - pair[0].center).abs();
        let b = (pair[1].center - v).abs();
        if a != b && a.is_finite() && b.is_finite() && b != 0.0 {
            return right.saturating_sub(usize::from(a < b));
        }
    }
    nearest(groups, v)
}

fn cluster(values: &mut [f64], size: usize, buffer: usize) -> Vec<Cluster> {
    let (initial, rest) = values.split_at_mut(buffer.min(values.len()));
    initial.sort_unstable_by(f64::total_cmp);
    let width = initial
        .len()
        .div_ceil((size.saturating_mul(3) >> 2).max(1))
        .max(1);
    let mut groups = Vec::new();
    for chunk in initial.chunks(width) {
        let mut group = Cluster::new(chunk[0]);
        for &v in &chunk[1..] {
            group.add(v);
        }
        groups.push(group);
    }
    for &v in rest.iter() {
        let last = groups.len().saturating_sub(1);
        let step = (groups[last].center - groups[0].center) / last as f64;
        let near = closest(&groups, v);
        if (groups[near].center - v).abs() > 2. * step && groups.len() < size {
            groups.insert(
                near.saturating_add(usize::from(v > groups[near].center)),
                Cluster::new(v),
            );
        } else {
            groups[near].add(v);
        }
    }
    groups
}

// A full, single-valued date field can be counted by BKD subtree size.
// Crossings at calendar boundaries still decode the exact millisecond values.
struct DateCells {
    unit: DateUnit,
    current: i64,
    bins: BTreeMap<i64, u64>,
}

impl DateCells {
    fn key(&self, bytes: &[u8]) -> i64 {
        self.unit
            .round_floor(lucene_util::numeric_utils::sortable_bytes_to_long(bytes, 0))
    }
    fn add(&mut self, key: i64, count: u64) {
        let n = self.bins.entry(key).or_default();
        *n = n.saturating_add(count);
    }
}
impl lucene_codecs::points::IntersectVisitor for DateCells {
    fn compare(&mut self, min: &[u8], max: &[u8]) -> lucene_codecs::points::Relation {
        use lucene_codecs::points::Relation;
        self.current = self.key(min);
        if self.current == self.key(max) {
            Relation::CellInsideQuery
        } else {
            Relation::CellCrossesQuery
        }
    }
    fn visit(&mut self, _: i32) {
        self.add(self.current, 1);
    }
    fn visit_inside_count(&mut self, n: i64) {
        self.add(self.current, n as u64);
    }
    fn visit_with_value(&mut self, _: i32, v: &[u8]) {
        self.add(self.key(v), 1);
    }
}

// Keep one field's daily frequencies per reader. Neither the requested interval
// nor the target bucket count is part of this column. Rebucket it for each
// request, including when the requested precision changes between searches.
#[derive(Default)]
pub(crate) struct DateColumn(std::sync::OnceLock<Days>);

struct Days {
    name: String,
    lo: i64,
    hi: i64,
    counts: Vec<(i64, u64)>,
}

impl DateColumn {
    pub(super) fn all(&self, reader: &SegmentReader, spec: &[u8]) -> Result<Option<Vec<u8>>> {
        let mut c = Cursor::new(spec);
        let name = field(&mut c)?;
        if c.u8()? != 0 {
            return Ok(None);
        }
        let target = positive(&mut c, 4096)?;
        if c.remaining() != 0 {
            return Err(bad("trailing date collector input".into()));
        }
        Ok(self.indexed(reader, &name, target))
    }

    fn indexed(&self, reader: &SegmentReader, name: &str, target: usize) -> Option<Vec<u8>> {
        if let Some(days) = self.0.get().filter(|d| d.name == name) {
            if let Some(bytes) = days.rollup(target) {
                return Some(bytes);
            }
        }
        self.read_points(reader, name, target)
    }

    fn read_points(&self, reader: &SegmentReader, name: &str, target: usize) -> Option<Vec<u8>> {
        use lucene_util::numeric_utils::sortable_bytes_to_long;
        let number = reader.field_infos().field_by_name(name)?.number;
        if reader.is_hidden(number) || reader.is_masked(number) {
            return None;
        }
        let points = reader.points_reader().ok()?;
        let info = points.field(number)?;
        if info.num_dims != 1
            || info.bytes_per_dim != 8
            || info.doc_count != reader.max_doc
            || info.point_count != i64::from(reader.max_doc)
        {
            return None;
        }
        let lo = sortable_bytes_to_long(&info.min_packed_value, 0);
        let hi = sortable_bytes_to_long(&info.max_packed_value, 0);
        if lo < -8_640_000_000_000_000 || hi > 8_640_000_000_000_000 {
            return None;
        }
        let level = stable_level(lo, hi, target)?;
        let build_days = level >= 3
            && hi.saturating_sub(lo) < 4095 * 86400000_i64
            && self.0.get().is_none()
            && name.len() <= 4096;
        let mut cells = DateCells {
            unit: if build_days {
                DateUnit::Day
            } else {
                UNITS[level]
            },
            current: 0,
            bins: BTreeMap::new(),
        };
        points.count_points(number, &mut cells).ok()?;
        if cells.bins.values().sum::<u64>() != reader.max_doc as u64 {
            return None;
        }
        if build_days {
            let days = Days {
                name: name.to_owned(),
                lo,
                hi,
                counts: cells.bins.into_iter().collect(),
            };
            let result = days.rollup(target);
            let _ = self.0.set(days);
            return result;
        }
        if cells.bins.len() > target.saturating_mul(INNER[level]).min(65535) {
            return None;
        }
        encode_dates(level, cells.bins).ok()
    }
}

impl Days {
    fn rollup(&self, target: usize) -> Option<Vec<u8>> {
        let level = stable_level(self.lo, self.hi, target)?;
        if level < 3 {
            return None;
        }
        let mut bins = BTreeMap::<i64, u64>::new();
        for &(day, count) in &self.counts {
            let n = bins.entry(UNITS[level].round_floor(day)).or_default();
            *n = n.saturating_add(count);
        }
        if bins.len() > target.saturating_mul(INNER[level]) {
            return None;
        }
        encode_dates(level, bins).ok()
    }
}

const UNITS: [DateUnit; 6] = [
    DateUnit::Second,
    DateUnit::Minute,
    DateUnit::Hour,
    DateUnit::Day,
    DateUnit::Month,
    DateUnit::Year,
];
const INNER: [usize; 6] = [30, 30, 12, 7, 3, 100];

fn max_span(level: usize, target: usize) -> i64 {
    const DURATION: [i64; 6] = [1000, 60000, 3600000, 86400000, 2592000000, 31536000000];
    DURATION[level]
        .saturating_mul(INNER[level] as i64)
        .saturating_mul(target as i64)
}
// The stream rounds each new document at the current precision. Use extrema
// only if even the shortest possible span forces each promotion, and the
// longest cannot force another. Otherwise keep document order.
fn stable_level(lo: i64, hi: i64, target: usize) -> Option<usize> {
    let first = DateUnit::Second.round_floor(lo);
    let last = DateUnit::Second.round_floor(hi);
    for (i, unit) in UNITS.iter().take(5).enumerate() {
        let limit = max_span(i, target);
        if last.saturating_sub(unit.round_floor(lo)) <= limit {
            return Some(i);
        }
        if unit.round_floor(hi).saturating_sub(first) <= limit {
            return None;
        }
    }
    Some(5)
}

fn dates(values: &[f64], target: usize) -> Result<Vec<u8>> {
    let mut idx = 0usize;
    let mut bins = BTreeMap::<i64, u64>::new();
    let (mut low, mut high) = (i64::MAX, i64::MIN);
    for (i, &v) in values.iter().enumerate() {
        check(i)?;
        if v.abs() > 8.64e15 {
            return Ok(vec![]);
        }
        let key = UNITS[idx].round_floor(v as i64);
        let n = bins.entry(key).or_default();
        *n = n.saturating_add(1);
        if *n > 1 {
            continue;
        }
        low = low.min(key);
        high = high.max(key);
        while idx < 5
            && (bins.len() > target.saturating_mul(INNER[idx])
                || high.saturating_sub(low) > max_span(idx, target))
        {
            idx = idx.saturating_add(1);
            for (k, v) in std::mem::take(&mut bins) {
                let count = bins.entry(UNITS[idx].round_floor(k)).or_default();
                *count = count.saturating_add(v);
            }
        }
        if bins.len() > 65535 {
            return Ok(vec![]);
        }
    }
    encode_dates(idx, bins)
}
fn encode_dates(idx: usize, bins: BTreeMap<i64, u64>) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(5usize.saturating_add(bins.len().saturating_mul(16)));
    out.push(idx as u8);
    put_i32(&mut out, bins.len())?;
    for (key, count) in bins {
        out.extend_from_slice(&key.to_le_bytes());
        put_u64(&mut out, count);
    }
    Ok(out)
}

// Kinds: 0 keyword expression, 1 double accumulation, 2 matrix,
// 3 auto date, 4 variable width, 5/6 sample, 7 parent or child scope.
pub(super) fn run(
    spec: &[u8],
    reader: &SegmentReader,
    live: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
    matches: &[u8],
    columns: &JoinColumns,
) -> Result<Vec<u8>> {
    let mut c = Cursor::new(spec);
    let kind = c.u8()?;
    let mut m = Cursor::new(matches);
    if m.i32()? != reader.max_doc {
        return Err(bad("mismatched shard collector leaf".into()));
    }
    let bits = &matches[4..];
    if !matches!(kind, 5 | 6)
        && bits.len() != (reader.max_doc as usize).div_ceil(64).saturating_mul(8)
    {
        return Err(bad("invalid shard match mask".into()));
    }
    let docs = (0..reader.max_doc).filter(|&d| selected(bits, d));
    let result = match kind {
        0 => keys(&mut c, reader, docs)?,
        1 | 3 | 4 => {
            let mut col = Numbers::open(&mut c, reader)?;
            let mut values = Vec::new();
            let mut sum = 0.;
            for (i, doc) in docs.enumerate() {
                check(i)?;
                let Some(v) = col.get(doc)? else {
                    return Ok(vec![]);
                };
                if kind == 1 {
                    sum += v;
                } else {
                    values.push(v);
                }
            }
            if kind == 1 {
                sum.to_le_bytes().to_vec()
            } else if kind == 3 {
                dates(&values, positive(&mut c, 4096)?)?
            } else {
                let size = positive(&mut c, 4096)?;
                let buffer = positive(&mut c, 100000)?;
                let groups = cluster(&mut values, size, buffer);
                let mut out = Vec::new();
                put_i32(&mut out, groups.len())?;
                for g in groups {
                    for v in [g.center, g.lo, g.hi] {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                    put_u64(&mut out, g.n);
                }
                out
            }
        }
        2 => matrix(&mut c, reader, docs)?,
        5 | 6 => sample(&mut c, reader, &mut m, kind == 6)?,
        7 => join(columns, &mut c, reader, bits, live)?,
        _ => return Err(bad("unknown shard collector".into())),
    };
    if !result.is_empty() && c.remaining() != 0 {
        return Err(bad("trailing shard collector input".into()));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scored_hits_preserve_bits_and_check_the_last_record() {
        let mut bytes = Vec::new();
        for doc in 0i32..1025 {
            bytes.extend_from_slice(&doc.to_le_bytes());
            bytes.extend_from_slice(&(-0.0f32).to_le_bytes());
        }
        let mut cursor = Cursor::new(&bytes);
        let hits = scored_hits(&mut cursor, 1025).unwrap();
        assert_eq!(cursor.remaining(), 0);
        for (i, (doc, score)) in hits.into_iter().enumerate() {
            assert_eq!(doc as usize, i);
            assert_eq!(score.to_bits(), (-0.0f32).to_bits());
        }
        bytes.pop();
        assert!(scored_hits(&mut Cursor::new(&bytes), 1025).is_err());
    }

    #[test]
    fn closest_preserves_probe_order_on_midpoints() {
        for len in 1..=32 {
            let groups: Vec<_> = (0..len).map(|i| Cluster::new(f64::from(i) * 4.)).collect();
            for i in -1..=len * 4 {
                let value = f64::from(i);
                assert_eq!(closest(&groups, value), nearest(&groups, value));
            }
        }
    }

    #[test]
    fn moments_and_centroids_keep_document_order() {
        let mut m = Moment::default();
        for x in 1..=4 {
            m.add(x as f64, x as f64);
        }
        assert_eq!((m.mean, m.m2, m.m3, m.m4), (2.5, 5., 0., 10.25));
        let mut huge = Moment::default();
        huge.add(1e200, 1.);
        huge.add(1e200, 2.);
        assert_eq!((huge.m2, huge.m3, huge.m4), (0., 0., 0.));
        let g = cluster(&mut [0., 10., 20., 5.], 4, 3);
        assert_eq!(g.iter().map(|c| c.n).collect::<Vec<_>>(), [2, 1, 1]);
        assert_eq!(nearest(&g, 20.), 2);
        assert_eq!(nearest(&g, -1.), 0);
        let july = 1719792000000_i64;
        let sept = 1727568001000_i64;
        assert_eq!(stable_level(july, sept, 1), None);
        assert_eq!(
            dates(&[july as f64, 1722470400000., sept as f64], 1).unwrap()[0],
            4
        );
        let mut vals = [1., 0., 4., 2., 100., 3.];
        let g = cluster(&mut vals, 4, 4);
        assert_eq!(g.iter().map(|c| c.n).sum::<u64>(), 6);
        assert_eq!(g.last().unwrap().hi, 100.);
        assert!(cluster(&mut [], 4, 4).is_empty());
        assert_eq!(dates(&[0., 86400000.], 1).unwrap()[0], 3);
        assert_eq!(dates(&[0., 86400000. * 365.], 50).unwrap()[0], 4);
    }

    #[test]
    fn single_leaf_shard_results_and_declines() {
        use lucene_index::document::{Document, KeywordField, SortedNumericDocValuesField, Store};
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;
        use lucene_search::directory_reader::DirectoryReader;
        use lucene_util::numeric_utils::double_to_sortable_long;
        let dir = lucene_store::ByteBuffersDirectory::new();
        {
            let mut w = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for i in 0..4 {
                let mut d = Document::new();
                d.add(KeywordField::new(
                    "rel",
                    if i < 2 { "parent" } else { "child" },
                    Store::No,
                ));
                d.add(KeywordField::new(
                    "id",
                    if i % 2 == 0 { "a" } else { "b" },
                    Store::No,
                ));
                d.add(SortedNumericDocValuesField::new("num", i));
                if i != 2 {
                    d.add(lucene_index::document::LongPoint::new("partial", &[i]).unwrap());
                }
                d.add(lucene_index::document::LongPoint::new("far", &[i64::MAX]).unwrap());
                let ts = [0, 86_400_000, 31_536_000_000, 31_536_000_000][i as usize];
                d.add(lucene_index::document::LongPoint::new("when", &[ts]).unwrap());
                d.add(lucene_index::document::LongPoint::new("num", &[i]).unwrap());
                d.add(SortedNumericDocValuesField::new(
                    "v",
                    double_to_sortable_long(i as f64),
                ));
                w.add_fields_document(&d).unwrap();
            }
            w.commit().unwrap();
        }
        let reader = DirectoryReader::open(&dir).unwrap();
        let r = &reader.segment_readers()[0];
        let mut mask = 4_i32.to_le_bytes().to_vec();
        mask.extend_from_slice(&15_u64.to_le_bytes());
        let mut scored = 4_i32.to_le_bytes().to_vec();
        scored.extend_from_slice(&4_i32.to_le_bytes());
        for i in 0i32..4 {
            scored.extend_from_slice(&i.to_le_bytes());
            scored.extend_from_slice(&(i as f32).to_le_bytes());
        }
        fn spec(kind: u8, fields: &[&str], params: &[usize]) -> Vec<u8> {
            let mut out = vec![kind];
            for f in fields {
                put_bytes(&mut out, f.as_bytes()).unwrap();
            }
            for &n in params {
                put_i32(&mut out, n).unwrap();
            }
            out
        }
        assert_eq!(
            DateColumn::default().indexed(r, "num", 1).unwrap(),
            dates(&[0., 1., 2., 3.], 1).unwrap()
        );
        assert!(DateColumn::default().indexed(r, "v", 1).is_none());
        let mut date = spec(3, &["num"], &[]);
        date.push(0);
        put_i32(&mut date, 1).unwrap();
        assert_eq!(
            super::run(&date, r, None, &mask, &JoinColumns::default()).unwrap(),
            dates(&[0., 1., 2., 3.], 1).unwrap()
        );
        let column = DateColumn::default();
        let mut request = spec(3, &["when"], &[]);
        request.push(0);
        put_i32(&mut request, 50).unwrap();
        let year = [0., 86_400_000., 31_536_000_000., 31_536_000_000.];
        assert_eq!(
            column.all(r, &request[1..]).unwrap().unwrap(),
            dates(&year, 50).unwrap()
        );
        assert_eq!(
            column.indexed(r, "when", 100).unwrap(),
            dates(&year, 100).unwrap()
        );
        assert_eq!(
            column.indexed(r, "when", 4096).unwrap(),
            dates(&year, 4096).unwrap()
        );
        // Missing points and out-of-range timestamps cannot stand in for
        // the matching documents' values, even after another column warmed.
        assert!(column.indexed(r, "partial", 1).is_none());
        assert!(column.indexed(r, "far", 1).is_none());
        assert_eq!(
            column.indexed(r, "num", 1).unwrap(),
            dates(&[0., 1., 2., 3.], 1).unwrap()
        );
        let mut invalid = request.clone();
        invalid.push(0);
        assert!(column.all(r, &invalid[1..]).is_err());
        let mut double = spec(3, &["when"], &[]);
        double.push(1);
        assert!(column.all(r, &double[1..]).unwrap().is_none());
        let mut num = spec(1, &["v"], &[]);
        num.push(1);
        let columns = JoinColumns::default();
        let run = |spec: &[u8],
                   r: &SegmentReader,
                   live: Option<&lucene_util::fixed_bit_set::FixedBitSet>,
                   mask: &[u8]| super::run(spec, r, live, mask, &columns);
        let exec = |s: &[u8]| run(s, r, None, &mask).unwrap();
        assert_eq!(exec(&num), 6_f64.to_le_bytes());
        let mut matrix = num.clone();
        matrix[0] = 2;
        put_bytes(&mut matrix, b"num").unwrap();
        matrix.push(0);
        let stats = exec(&matrix);
        assert_eq!(stats.len(), 96);
        assert_eq!(&stats[88..], &5_f64.to_le_bytes());
        num[0] = 3;
        put_i32(&mut num, 2).unwrap();
        assert_eq!(exec(&num)[0], 0);
        num[0] = 4;
        put_i32(&mut num, 2).unwrap();
        assert!(!exec(&num).is_empty());
        let keys = exec(&spec(0, &["id", "num", "-"], &[3, 2]));
        assert_eq!(&keys[..8], &2_u64.to_le_bytes());
        for kind in [5, 6] {
            let mut request = spec(kind, &[], &[2]);
            if kind == 6 {
                put_bytes(&mut request, b"id").unwrap();
            }
            put_bytes(&mut request, b"rel").unwrap();
            put_i32(&mut request, 3).unwrap();
            let out = run(&request, r, None, &scored).unwrap();
            assert_eq!(&out[..8], &2_u64.to_le_bytes());
            assert!(out.windows(5).any(|s| s == b"child"));
            let mut tied = scored.clone();
            for pair in tied[8..].as_chunks_mut::<8>().0 {
                pair[4..].copy_from_slice(&1_f32.to_le_bytes());
            }
            let first = run(&request, r, None, &tied).unwrap();
            assert!(first.windows(6).any(|s| s == b"parent"));
        }
        // An unmapped child field declines the projection. The streaming
        // join still counts the matching documents and returns no terms.
        let missing = spec(7, &["rel", "id", "parent", "child", "absent"], &[2]);
        let result = exec(&missing);
        assert_eq!(&result[..8], &2_u64.to_le_bytes());
        assert_eq!(&result[8..], &[0; 12]);
        let absent = spec(7, &["rel", "id", "missing", "child", "id"], &[2]);
        assert_eq!(exec(&absent), vec![0; 20]);
        let j = spec(7, &["rel", "id", "parent", "child", "id"], &[2]);
        assert_eq!(&exec(&j)[..8], &2_u64.to_le_bytes());
        let mut filtered = mask.clone();
        filtered[4] = 1;
        assert_eq!(
            &run(&j, r, None, &filtered).unwrap()[..8],
            &1_u64.to_le_bytes()
        );
        let reversed = spec(7, &["rel", "id", "child", "parent", "id"], &[1]);
        assert_eq!(&exec(&reversed)[..8], &2_u64.to_le_bytes());
        let other = spec(7, &["rel", "id", "child", "parent", "rel"], &[2]);
        assert_eq!(&exec(&other)[..8], &2_u64.to_le_bytes());
        let mut live = lucene_util::fixed_bit_set::FixedBitSet::new(4);
        let short = lucene_util::fixed_bit_set::FixedBitSet::new(3);
        assert!(run(&j, r, Some(&short), &mask).is_err());
        live.set(0);
        live.set(2);
        assert_eq!(
            &run(&j, r, Some(&live), &mask).unwrap()[..8],
            &1_u64.to_le_bytes()
        );
        assert!(exec(&spec(0, &["absent", "num", "-"], &[1, 2])).is_empty());
        assert!(run(&[99], r, None, &mask).is_err());
        assert!(run(&j, r, None, &mask[..4]).is_err());
        assert!(run(&[1], r, None, &[1, 0, 0, 0]).is_err());
        assert!(run(&spec(5, &[], &[0]), r, None, &scored).is_err());
    }
}
