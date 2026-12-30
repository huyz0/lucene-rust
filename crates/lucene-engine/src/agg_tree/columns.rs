//! Single-leaf keyword columns and ordered reduction for significant text.
use super::{put_bytes, put_i32, put_u64, AggNode, CompositeAfter, CompositeValues};
use lucene_search::directory_reader::SegmentReader;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

struct Field {
    name: String,
    ords: Vec<u16>,
    keys: Vec<Vec<u8>>,
    // Dictionary statistics in first-document order for match-all.
    frequencies: Vec<(usize, u64)>,
}

// Keep three low-cardinality columns for the lifetime of the immutable reader.
// No query, mask or product buckets are kept.
#[derive(Default)]
pub(crate) struct Columns(
    Mutex<Vec<Arc<Field>>>,
    Mutex<Option<Arc<Field>>>,
    Mutex<Vec<Arc<Lead>>>,
);

impl Columns {
    fn field(&self, r: &SegmentReader, name: &str) -> Option<Arc<Field>> {
        let fields = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(col) = fields.iter().find(|f| f.name == name) {
            return Some(col.clone());
        }
        if fields.len() >= 3 || name.len() > 4096 || r.max_doc > 2_000_000 {
            return None;
        }
        drop(fields);
        let col = Self::load(r, name, false)?;
        let mut fields = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = fields.iter().find(|f| f.name == name) {
            return Some(old.clone());
        }
        if fields.len() < 3 {
            fields.push(col.clone());
        }
        Some(col)
    }

    fn load(r: &SegmentReader, name: &str, sparse: bool) -> Option<Arc<Field>> {
        let mut dv = lucene_search::reader::doc_values::get_sorted_set(r, name).ok()?;
        if !(1..=4096).contains(&dv.value_count()) {
            return None;
        }
        let mut total = 0usize;
        let mut keys = Vec::new();
        for i in 0..dv.value_count() {
            let key = dv.lookup_ord(i).ok()?;
            total = total.checked_add(key.len())?;
            if total > 1048576 {
                return None;
            }
            keys.push(key);
        }
        let mut counts = vec![0_u64; keys.len()];
        let mut order = Vec::new();
        let mut ords = Vec::with_capacity(r.max_doc as usize);
        for doc in 0..r.max_doc {
            if doc & 1023 == 0 {
                lucene_util::memory::checkpoint().ok()?;
                if lucene_util::memory::past_deadline() {
                    return None;
                }
            }
            if !dv.advance_exact(doc).ok()? {
                if !sparse {
                    return None;
                }
                ords.push(u16::MAX);
                continue;
            }
            if dv.doc_value_count() != 1 {
                return None;
            }
            let ord = dv.next_ord().ok()? as usize;
            let n = counts.get_mut(ord)?;
            if *n == 0 {
                order.push(ord)
            }
            *n = n.saturating_add(1);
            ords.push(ord as u16);
        }
        let frequencies = order.into_iter().map(|i| (i, counts[i])).collect();
        let col = Arc::new(Field {
            name: name.to_string(),
            ords,
            keys,
            frequencies,
        });
        Some(col)
    }

    /// Nested children can be sparse. Keep one separate column with a
    /// missing marker, never a cached filter or aggregation result.
    pub(super) fn nested(
        &self,
        r: &SegmentReader,
        seg: &super::OpenSegment<'_>,
        node: &AggNode,
        query: &super::BooleanQuery,
        limit: usize,
    ) -> Option<Vec<u8>> {
        use super::TermsOrder;
        let AggNode::Nested {
            parents,
            children,
            subs,
        } = node
        else {
            return None;
        };
        let [AggNode::Terms {
            field,
            missing: None,
            accepted: None,
            zero_buckets: false,
            shard_size,
            order: TermsOrder::CountDesc,
            subs,
        }] = subs.as_slice()
        else {
            return None;
        };
        let [AggNode::ReverseNested {
            parents: back,
            subs,
        }] = subs.as_slice()
        else {
            return None;
        };
        if !subs.is_empty()
            || back != parents
            || seg.live_docs.is_some()
            || field.len() > 4096
            || !(1..=4_194_304).contains(&r.max_doc)
        {
            return None;
        }
        let col = {
            let entry = self.1.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = entry.as_ref() {
                if c.name != *field {
                    return None;
                }
                c.clone()
            } else {
                drop(entry);
                let c = Self::load(r, field, true)?;
                let mut entry = self.1.lock().unwrap_or_else(|e| e.into_inner());
                if entry.is_none() {
                    *entry = Some(c.clone());
                }
                c
            }
        };
        if col.keys.len().checked_mul(2)?.checked_add(1)? > limit {
            return None;
        }
        let mask = |q: &super::BooleanQuery| {
            super::collector_matches(std::slice::from_ref(seg), q, None).ok()
        };
        let parent = mask(parents)?;
        let child = mask(children)?;
        let selected = if query == parents {
            None
        } else {
            Some(mask(query)?)
        };
        col.blocks(
            parent.get(4..)?,
            child.get(4..)?,
            selected.as_deref().unwrap_or(&parent).get(4..)?,
            *shard_size,
        )
    }

    /// A sorted point prefix supports several page sizes and roundings.
    /// Only raw (value, document) pairs are kept, never page results.
    pub(super) fn point_page(
        &self,
        r: &SegmentReader,
        seg: &super::OpenSegment<'_>,
        node: &AggNode,
        limit: usize,
    ) -> Option<Vec<u8>> {
        let AggNode::Composite {
            sources,
            sorted_lead,
            size,
            after: None,
            subs,
        } = node
        else {
            return None;
        };
        let [a, b] = sources.as_slice() else {
            return None;
        };
        if sorted_lead.as_slice() != [true]
            || !subs.is_empty()
            || *size > limit
            || *size == 0
            || *size > 4096
            || a.reverse
            || b.reverse
            || a.missing_bucket
            || b.missing_bucket
            || a.field.len() > 4096
            || b.values != CompositeValues::Keyword
            || !matches!(a.values, CompositeValues::Long | CompositeValues::Date(_))
        {
            return None;
        }
        let points = seg.points?;
        let num = points.field_number(&a.field)?;
        let pf = points.reader.field(num)?;
        if pf.num_dims != 1
            || pf.bytes_per_dim != 8
            || pf.point_count != i64::from(pf.doc_count)
            || pf.doc_count < 1
        {
            return None;
        }
        let col = self.field(r, &b.field)?;
        let prefix = {
            let entries = self.2.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = entries.iter().find(|p| p.name == a.field) {
                entry.clone()
            } else {
                if entries.len() >= 2 {
                    return None;
                }
                drop(entries);
                let mut entry = Lead {
                    name: a.field.clone(),
                    values: Vec::new(),
                    total: pf.doc_count as usize,
                };
                points.reader.intersect(num, &mut entry).ok()?;
                let entry = Arc::new(entry);
                let mut entries = self.2.lock().unwrap_or_else(|e| e.into_inner());
                if entries.len() < 2 && !entries.iter().any(|p| p.name == a.field) {
                    entries.push(entry.clone());
                }
                entry
            }
        };
        prefix.page(&col, *size, &a.values)
    }

    pub(super) fn collect(
        &self,
        r: &SegmentReader,
        node: &AggNode,
        limit: usize,
        mask: Option<&[u8]>,
    ) -> Option<Vec<u8>> {
        match node {
            AggNode::SignificantTerms {
                field,
                numeric: false,
                terms,
                missing_term: None,
                missing: None,
                cells: None,
                text,
                subs,
            } if subs.is_empty() => {
                if let Some(src) = text {
                    if src.dedup || r.max_doc < 16384 {
                        return None;
                    }
                    return analyze(r, src, mask);
                }
                let col = self.field(r, field)?;
                if col.keys.len() > limit {
                    return None;
                }
                let mut out = Vec::new();
                let filtered;
                let entries = if let Some(bits) = mask {
                    // The matches only, in document order, as the collector
                    // sees them: a word of the mask at a time, its set bits
                    // lowest first, so a sparse query costs its matches and
                    // a word test per 64 documents, not a visit per document.
                    let mut order = Vec::new();
                    let mut counts = vec![0_u64; col.keys.len()];
                    for (w, chunk) in bits.chunks(8).enumerate() {
                        if w & 1023 == 0 {
                            lucene_util::memory::checkpoint().ok()?;
                            if lucene_util::memory::past_deadline() {
                                return None;
                            }
                        }
                        let mut word = [0u8; 8];
                        word[..chunk.len()].copy_from_slice(chunk);
                        let mut word = u64::from_le_bytes(word);
                        while word != 0 {
                            // ARITH: `w` < bits.len() / 8 and the bit < 64.
                            #[allow(clippy::arithmetic_side_effects)]
                            let doc = w * 64 + word.trailing_zeros() as usize;
                            word &= word.wrapping_sub(1);
                            let &ord = col.ords.get(doc)?;
                            let n = counts.get_mut(usize::from(ord))?;
                            if *n == 0 {
                                order.push(usize::from(ord))
                            }
                            *n = n.saturating_add(1);
                        }
                    }
                    filtered = order
                        .into_iter()
                        .map(|i| (i, counts[i]))
                        .collect::<Vec<_>>();
                    &filtered
                } else {
                    &col.frequencies
                };
                put_i32(&mut out, 1).ok()?;
                put_u64(&mut out, entries.iter().map(|e| e.1).sum());
                put_i32(&mut out, entries.len()).ok()?;
                for &(i, n) in entries {
                    if *terms {
                        put_bytes(&mut out, &col.keys[i]).ok()?
                    } else {
                        put_u64(&mut out, i as u64)
                    }
                    put_u64(&mut out, n);
                }
                Some(out)
            }
            AggNode::Composite {
                sources,
                size,
                after,
                subs,
                ..
            } if mask.is_none()
                && subs.is_empty()
                && sources.len() == 2
                && sources.iter().all(|s| {
                    !s.reverse && !s.missing_bucket && s.values == CompositeValues::Keyword
                }) =>
            {
                let a = self.field(r, &sources[0].field)?;
                let b = self.field(r, &sources[1].field)?;
                let width = b.keys.len();
                let n = a.keys.len().checked_mul(width)?;
                if n > 65535 || *size > limit {
                    return None;
                }
                let start = match after.as_deref() {
                    None => 0,
                    Some([CompositeAfter::Term(x), CompositeAfter::Term(y)]) => {
                        let pos = a.keys.partition_point(|k| k < x);
                        let extra = if a.keys.get(pos) == Some(x) {
                            b.keys.partition_point(|k| k <= y)
                        } else {
                            0
                        };
                        pos.checked_mul(width)?.checked_add(extra)?
                    }
                    _ => return None,
                };
                let mut counts = vec![0u32; n];
                for (xs, ys) in a.ords.chunks(1024).zip(b.ords.chunks(1024)) {
                    lucene_util::memory::checkpoint().ok()?;
                    if lucene_util::memory::past_deadline() {
                        return None;
                    }
                    // ARITH: field() bounds both columns to 2M rows, load()
                    // validates each dense ordinal, and n <= 65535 above.
                    #[allow(clippy::arithmetic_side_effects)]
                    for (&x, &y) in xs.iter().zip(ys) {
                        counts[usize::from(x) * width + usize::from(y)] += 1;
                    }
                }
                let mut out = vec![0; 4];
                let mut buckets = 0i32;
                for (i, &docs) in counts
                    .iter()
                    .enumerate()
                    .skip(start)
                    .filter(|(_, c)| **c > 0)
                    .take(*size)
                {
                    put_u64(&mut out, u64::from(docs));
                    for key in [
                        &a.keys[i.checked_div(width)?],
                        &b.keys[i.checked_rem(width)?],
                    ] {
                        out.push(3);
                        put_bytes(&mut out, key).ok()?;
                    }
                    buckets = buckets.saturating_add(1);
                }
                out[..4].copy_from_slice(&buckets.to_le_bytes());
                Some(out)
            }
            _ => None,
        }
    }
}

const PREFIX: usize = 16384;
struct Lead {
    name: String,
    values: Vec<(i64, i32)>,
    total: usize,
}
impl lucene_codecs::points::IntersectVisitor for Lead {
    fn compare(&mut self, _: &[u8], _: &[u8]) -> lucene_codecs::points::Relation {
        use lucene_codecs::points::Relation;
        if self.values.len() >= PREFIX {
            Relation::CellOutsideQuery
        } else {
            Relation::CellCrossesQuery
        }
    }
    fn visit(&mut self, _: i32) {
        self.total = 0;
    }
    fn visit_with_value(&mut self, doc: i32, packed: &[u8]) {
        if self.values.len() < PREFIX {
            if packed.len() != 8 {
                self.total = 0;
                return;
            }
            self.values.push((
                lucene_util::numeric_utils::sortable_bytes_to_long(packed, 0),
                doc,
            ));
        }
    }
}
impl Lead {
    fn page(&self, col: &Field, size: usize, kind: &CompositeValues) -> Option<Vec<u8>> {
        if self.total == 0 || self.values.len() != self.total.min(PREFIX) {
            return None;
        }
        let key = |v| match kind {
            CompositeValues::Date(round) => round.round(v),
            _ => v,
        };
        let mut rest = self.values.as_slice();
        let mut counts = vec![0_u64; col.keys.len()];
        let mut seen = Vec::new();
        let mut out = vec![0; 4];
        let mut buckets = 0_i32;
        while let Some(&(first, _)) = rest.first() {
            let bucket = key(first);
            seen.clear();
            while let Some(&(value, doc)) = rest.first() {
                let k = key(value);
                if k < bucket {
                    return None;
                }
                if k != bucket {
                    break;
                }
                let ord = usize::from(*col.ords.get(doc as usize)?);
                let n = counts.get_mut(ord)?;
                if *n == 0 {
                    seen.push(ord);
                }
                *n = n.saturating_add(1);
                rest = &rest[1..];
            }
            // A partial final bucket cannot supply even one accurate count.
            if rest.is_empty() && self.total > self.values.len() {
                return None;
            }
            seen.sort_unstable();
            for &ord in &seen {
                put_u64(&mut out, std::mem::take(&mut counts[ord]));
                out.push(1);
                out.extend_from_slice(&bucket.to_le_bytes());
                out.push(3);
                put_bytes(&mut out, &col.keys[ord]).ok()?;
                buckets = buckets.saturating_add(1);
                if buckets as usize == size {
                    out[..4].copy_from_slice(&buckets.to_le_bytes());
                    return Some(out);
                }
            }
        }
        out[..4].copy_from_slice(&buckets.to_le_bytes());
        Some(out)
    }
}

impl Field {
    // Only selected parents contribute. A child without the field still
    // contributes to the nested count. Multiple occurrences in a block
    // contribute just once to the reverse count for that key.
    fn blocks(
        &self,
        parents: &[u8],
        children: &[u8],
        selected: &[u8],
        size: usize,
    ) -> Option<Vec<u8>> {
        let mut counts = vec![(0u64, 0u64, None); self.keys.len()];
        let mut total = 0u64;
        let mut start = 0;
        let n = self.ords.len().div_ceil(8);
        let parents = parents.get(..n)?;
        let children = children.get(..n)?;
        let selected = selected.get(..n)?;
        for (i, (&all, &matched)) in parents.iter().zip(selected).enumerate() {
            if i & 1023 == 0 {
                lucene_util::memory::checkpoint().ok()?;
                if lucene_util::memory::past_deadline() {
                    return None;
                }
            }
            if matched & !all != 0 {
                return None;
            }
            let mut bits = all;
            while bits != 0 {
                let offset = bits.trailing_zeros();
                let parent = (i << 3).checked_add(offset as usize)?;
                if matched & (1 << offset) != 0 {
                    for (doc, &ord) in (start..parent).zip(self.ords.get(start..parent)?) {
                        if children[doc >> 3] & (1 << (doc & 7)) == 0 {
                            continue;
                        }
                        total = total.saturating_add(1);
                        if ord == u16::MAX {
                            continue;
                        }
                        let (docs, blocks, last) = counts.get_mut(ord as usize)?;
                        *docs = docs.saturating_add(1);
                        if *last != Some(parent) {
                            *blocks = blocks.saturating_add(1);
                            *last = Some(parent);
                        }
                    }
                }
                start = parent.saturating_add(1);
                bits &= bits.wrapping_sub(1);
            }
        }
        let mut keys: Vec<_> = (0..counts.len()).filter(|&k| counts[k].0 != 0).collect();
        keys.sort_unstable_by_key(|&k| (std::cmp::Reverse(counts[k].0), k));
        let other = keys.iter().skip(size).map(|&k| counts[k].0).sum();
        keys.truncate(size);
        keys.sort_unstable();
        use super::AggResult;
        let reverse = AggResult::Fixed {
            width: 1,
            docs: keys.iter().map(|&k| counts[k].1).collect(),
            subs: vec![],
        };
        let terms = AggResult::Terms {
            buckets: vec![(
                other,
                keys.into_iter()
                    .map(|k| (self.keys[k].clone(), counts[k].0))
                    .collect(),
            )],
            subs: vec![reverse],
        };
        let nested = AggResult::Fixed {
            width: 1,
            docs: vec![total],
            subs: vec![terms],
        };
        let mut out = Vec::new();
        super::encode_result(&nested, &mut out).ok()?;
        Some(out)
    }
}

// For non-deduplicating text each document is independent. Contiguous
// subranges and ordered merging preserve first-seen tie breaking.
fn analyze(
    r: &SegmentReader,
    source: &lucene_aggs::significant_text::TextSource,
    mask: Option<&[u8]>,
) -> Option<Vec<u8>> {
    let number = r.field_infos().field_by_name("_source")?.number;
    let width = (r.max_doc as usize).div_ceil(3);
    let ranges: Vec<_> = (0..r.max_doc as usize)
        .step_by(width)
        .map(|i| vec![i, i.saturating_add(width).min(r.max_doc as usize)])
        .collect();
    let parts = lucene_search::slices::run_slices(&ranges, |range| {
        let mut counts = Ordered::default();
        let mut scratch = Vec::new();
        let mut total = 0u64;
        for doc in range[0]..range[1] {
            if doc & 1023 == 0 {
                lucene_util::memory::checkpoint().ok()?;
                if lucene_util::memory::past_deadline() {
                    return None;
                }
            }
            if mask.is_some_and(|m| m[doc >> 3] & (1 << (doc & 7)) == 0) {
                continue;
            }
            let mut v = lucene_aggs::significant_text::SourceVisitor::new(number);
            r.visit_stored_document(doc as i32, &mut v).ok()?;
            source.terms(v.bytes.as_deref(), None, &mut scratch).ok()?;
            total = total.saturating_add(1);
            for term in scratch.drain(..) {
                counts.add(term, 1)?;
            }
        }
        Some((total, counts))
    });
    let mut merged = Ordered::default();
    let mut subset = 0u64;
    for part in parts {
        let (docs, local) = part?;
        subset = subset.saturating_add(docs);
        for (key, n) in local.items {
            merged.add(key, n)?;
        }
    }
    let mut out = Vec::new();
    put_i32(&mut out, 1).ok()?;
    put_u64(&mut out, subset);
    put_i32(&mut out, merged.items.len()).ok()?;
    for (key, n) in merged.items {
        put_bytes(&mut out, &key).ok()?;
        put_u64(&mut out, n);
    }
    Some(out)
}

#[derive(Default)]
struct Ordered {
    ids: HashMap<Vec<u8>, usize>,
    items: Vec<(Vec<u8>, u64)>,
    bytes: usize,
}
impl Ordered {
    fn add(&mut self, key: Vec<u8>, count: u64) -> Option<()> {
        if let Some(&i) = self.ids.get(&key) {
            let n = &mut self.items[i].1;
            *n = n.saturating_add(count);
        } else {
            self.bytes = self.bytes.checked_add(key.len())?;
            if self.items.len() >= 262144 || self.bytes > 8388608 {
                return None;
            }
            self.ids.insert(key.clone(), self.items.len());
            self.items.push((key, count));
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucene_aggs::bucket_aggs::{CompositeSource, MissingOrder};
    use lucene_index::document::{Document, Field as Stored, KeywordField, Store, StoredValue};

    fn significant(terms: bool) -> AggNode {
        AggNode::SignificantTerms {
            field: "k".into(),
            numeric: false,
            terms,
            missing_term: None,
            missing: None,
            text: None,
            cells: None,
            subs: vec![],
        }
    }
    fn pairs(after: Option<Vec<CompositeAfter>>) -> AggNode {
        AggNode::Composite {
            sources: ["k", "v"]
                .into_iter()
                .map(|f| CompositeSource {
                    field: f.into(),
                    values: CompositeValues::Keyword,
                    reverse: false,
                    missing_bucket: false,
                    missing_order: MissingOrder::Default,
                })
                .collect(),
            size: 2,
            after,
            sorted_lead: vec![false],
            subs: vec![],
        }
    }
    #[test]
    fn text_budget_allows_repeats_but_declines_another_distinct_term() {
        let mut counts = Ordered::default();
        let key = vec![b'a'; 8 << 20];
        counts.add(key.clone(), 2).unwrap();
        counts.add(key, 3).unwrap();
        assert!(counts.add(vec![b'b'], 1).is_none());
        assert_eq!(counts.items.len(), 1);
        assert_eq!(counts.items[0].1, 5);
    }

    #[test]
    fn prefix_pages_finish_the_leading_bucket() {
        use lucene_codecs::points::{IntersectVisitor, Relation};
        let col = Field {
            name: "k".into(),
            ords: vec![1, 0, 0, 1],
            keys: vec![vec![97], vec![98]],
            frequencies: vec![],
        };
        let mut lead = Lead {
            name: "n".into(),
            values: vec![],
            total: 4,
        };
        assert!(matches!(lead.compare(&[], &[]), Relation::CellCrossesQuery));
        for (doc, n) in [(0, -4_i64), (1, -4), (2, -4), (3, 8)] {
            lead.visit_with_value(doc, &(n ^ i64::MIN).to_be_bytes());
        }
        let mut expected = vec![];
        put_i32(&mut expected, 1).unwrap();
        put_u64(&mut expected, 2);
        expected.push(1);
        expected.extend_from_slice(&(-4i64).to_le_bytes());
        expected.push(3);
        put_bytes(&mut expected, b"a").unwrap();
        assert_eq!(
            lead.page(&col, 1, &CompositeValues::Long).unwrap(),
            expected
        );
        assert_eq!(
            &lead.page(&col, 4, &CompositeValues::Long).unwrap()[..4],
            &3i32.to_le_bytes()
        );
        lead.values.reverse();
        assert!(lead.page(&col, 1, &CompositeValues::Long).is_none());
        lead.values.reverse();
        lead.values.resize(PREFIX, (8, 3));
        lead.total = PREFIX + 1;
        assert!(matches!(lead.compare(&[], &[]), Relation::CellOutsideQuery));
        assert!(lead.page(&col, 3, &CompositeValues::Long).is_none());
        assert_eq!(
            lead.page(&col, 1, &CompositeValues::Long).unwrap(),
            expected
        );
        lead.visit(0);
        assert!(lead.page(&col, 1, &CompositeValues::Long).is_none());
    }

    #[test]
    fn child_counts_distinguish_siblings_missing_keys_and_filtered_parents() {
        let col = Field {
            name: "k".into(),
            ords: vec![0, 0, u16::MAX, 1, 0, 1, 0, 0],
            keys: vec![vec![97], vec![98]],
            frequencies: vec![],
        };
        let expected = |all, other, docs, blocks| {
            let mut out = Vec::new();
            put_i32(&mut out, 1).unwrap();
            put_i32(&mut out, 1).unwrap();
            put_u64(&mut out, all);
            put_i32(&mut out, 1).unwrap();
            put_u64(&mut out, other);
            put_i32(&mut out, 1).unwrap();
            put_u64(&mut out, docs);
            put_bytes(&mut out, b"a").unwrap();
            put_i32(&mut out, 1).unwrap();
            put_i32(&mut out, 1).unwrap();
            put_u64(&mut out, blocks);
            out
        };
        assert_eq!(
            col.blocks(&[144], &[111], &[144], 1).unwrap(),
            expected(6, 2, 3, 2)
        );
        assert_eq!(
            col.blocks(&[144], &[111], &[128], 1).unwrap(),
            expected(2, 1, 1, 1)
        );
        assert!(col.blocks(&[144], &[111], &[1], 1).is_none());
        assert!(col.blocks(&[], &[111], &[128], 1).is_none());
    }

    #[test]
    fn composite_counts_include_the_last_partial_window() {
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;
        let dir = lucene_store::ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            let mut d = Document::new();
            d.add(KeywordField::new("k", "a", Store::No));
            d.add(KeywordField::new("v", "b", Store::No));
            for _ in 0..1025 {
                writer.add_fields_document(&d).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = lucene_search::directory_reader::DirectoryReader::open(&dir).unwrap();
        let r = &reader.segment_readers()[0];
        let cols = Columns::default();
        let result = cols.collect(r, &pairs(None), 2, None).unwrap();
        assert_eq!(&result[..4], &1_i32.to_le_bytes());
        assert_eq!(&result[4..12], &1025_u64.to_le_bytes());
        let after = vec![
            CompositeAfter::Term(vec![b'a']),
            CompositeAfter::Term(vec![b'b']),
        ];
        assert_eq!(
            cols.collect(r, &pairs(Some(after)), 2, None).unwrap(),
            [0; 4]
        );
    }

    /// A mask over several words, the last one partial: only its set bits
    /// count, in document order, exactly as a visit of every document would
    /// count them.
    #[test]
    fn masked_counts_walk_only_the_set_bits() {
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;
        const DOCS: usize = 300;
        let key = |d: usize| ["c", "a", "e", "b", "d"][(d * 7 + d / 13) % 5];
        let dir = lucene_store::ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for d in 0..DOCS {
                let mut doc = Document::new();
                doc.add(KeywordField::new("k", key(d), Store::No));
                writer.add_fields_document(&doc).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = lucene_search::directory_reader::DirectoryReader::open(&dir).unwrap();
        let r = &reader.segment_readers()[0];
        let cols = Columns::default();
        for pick in [
            &(|d: usize| d % 3 == 0) as &dyn Fn(usize) -> bool,
            &|d| d == 299 || d == 64 || d == 1,
            &|d| d >= 250,
            &|_| false,
        ] {
            let mut mask = vec![0u8; DOCS.div_ceil(8)];
            let mut order: Vec<&str> = Vec::new();
            let mut counts = HashMap::new();
            for d in (0..DOCS).filter(|&d| pick(d)) {
                mask[d >> 3] |= 1 << (d & 7);
                if !order.contains(&key(d)) {
                    order.push(key(d));
                }
                *counts.entry(key(d)).or_insert(0u64) += 1;
            }
            let mut want = Vec::new();
            put_i32(&mut want, 1).unwrap();
            put_u64(&mut want, counts.values().sum());
            put_i32(&mut want, order.len()).unwrap();
            for k in &order {
                put_bytes(&mut want, k.as_bytes()).unwrap();
                put_u64(&mut want, counts[k]);
            }
            assert_eq!(
                cols.collect(r, &significant(true), 8, Some(&mask)).unwrap(),
                want
            );
        }
    }

    #[test]
    fn columns_apply_each_mask_and_keep_first_seen_order() {
        use lucene_index::index_writer::IndexWriter;
        use lucene_index::merge_policy::upgrade::LATEST;
        let dir = lucene_store::ByteBuffersDirectory::new();
        {
            let mut writer = IndexWriter::open(&dir, Vec::new(), "Lucene104", LATEST).unwrap();
            for (k, v, text) in [
                ("b", "x", "z z a"),
                ("a", "z", "a c"),
                ("b", "x", "z"),
                ("b", "z", "b c"),
            ] {
                let mut d = Document::new();
                d.add(
                    lucene_index::document::LongPoint::new(
                        "number",
                        &[if k == "a" { -1 } else { 2 }],
                    )
                    .unwrap(),
                );
                if v == "x" {
                    d.add(KeywordField::new("child_key", k, Store::No));
                }
                d.add(KeywordField::new("k", k, Store::No));
                d.add(KeywordField::new("v", v, Store::No));
                d.add(Stored::stored(
                    "_source",
                    StoredValue::Binary(format!(r#"{{"body":"{text}"}}"#).into_bytes()),
                ));
                writer.add_fields_document(&d).unwrap();
            }
            writer.commit().unwrap();
        }
        let reader = lucene_search::directory_reader::DirectoryReader::open(&dir).unwrap();
        let r = &reader.segment_readers()[0];
        let cols = Columns::default();
        let mut opened = reader.open_segments().unwrap();
        opened.open_points().unwrap();
        let segments = opened.as_open_segments();
        let seg = &segments[0];
        let mut page = pairs(None);
        assert!(cols.point_page(r, seg, &page, 2).is_none());
        if let AggNode::Composite {
            sources,
            sorted_lead,
            ..
        } = &mut page
        {
            sources[0].field = "number".into();
            sources[0].values = CompositeValues::Long;
            sorted_lead[0] = true;
        }
        let result = cols.point_page(r, seg, &page, 2).unwrap();
        assert_eq!(&result[..4], &2_i32.to_le_bytes());
        assert_eq!(&result[13..21], &(-1_i64).to_le_bytes());
        assert_eq!(result, cols.point_page(r, seg, &page, 2).unwrap());
        use lucene_search::query::{BooleanQuery, Clause, TermQuery};
        let term = |v: &str| BooleanQuery::new().with_must([Clause::Term(TermQuery::new("v", v))]);
        let parents = term("z");
        let nested = AggNode::Nested {
            parents: parents.clone(),
            children: term("x"),
            subs: vec![AggNode::Terms {
                field: "child_key".into(),
                missing: None,
                accepted: None,
                zero_buckets: false,
                shard_size: 1,
                order: super::super::TermsOrder::CountDesc,
                subs: vec![AggNode::ReverseNested {
                    parents: parents.clone(),
                    subs: vec![],
                }],
            }],
        };
        let result = cols.nested(r, seg, &nested, &parents, 8).unwrap();
        assert_eq!(&result[8..16], &2_u64.to_le_bytes());
        assert_eq!(&result[result.len() - 8..], &2_u64.to_le_bytes());
        assert!(cols.nested(r, seg, &nested, &term("x"), 8).is_none());
        assert!(cols.nested(r, seg, &nested, &parents, 1).is_none());
        assert!(cols.field(r, "child_key").is_none());
        let expected = |n, items: &[(&[u8], u64)]| {
            let mut out = Vec::new();
            put_i32(&mut out, 1).unwrap();
            put_u64(&mut out, n);
            put_i32(&mut out, items.len()).unwrap();
            for &(key, count) in items {
                put_bytes(&mut out, key).unwrap();
                put_u64(&mut out, count);
            }
            out
        };
        assert_eq!(
            cols.collect(r, &significant(true), 2, None).unwrap(),
            expected(4, &[(b"b", 3), (b"a", 1)])
        );
        assert_eq!(
            cols.collect(r, &significant(true), 2, Some(&[14])).unwrap(),
            expected(3, &[(b"a", 1), (b"b", 2)])
        );
        assert!(cols.collect(r, &significant(true), 1, None).is_none());
        assert!(cols.field(r, "unmapped").is_none());
        assert!(cols.field(r, &"x".repeat(4097)).is_none());
        let raw = cols.collect(r, &significant(false), 2, Some(&[5])).unwrap();
        assert_eq!(&raw[16..24], &1_u64.to_le_bytes());
        assert_eq!(&raw[24..], &2_u64.to_le_bytes());
        let mut first = Vec::new();
        put_i32(&mut first, 2).unwrap();
        for (n, x, y) in [(1, b"a", b"z"), (2, b"b", b"x")] {
            put_u64(&mut first, n);
            for key in [x, y] {
                first.push(3);
                put_bytes(&mut first, key).unwrap()
            }
        }
        assert_eq!(cols.collect(r, &pairs(None), 2, None).unwrap(), first);
        let page = |x: &[u8], y: &[u8]| {
            pairs(Some(vec![
                CompositeAfter::Term(x.to_vec()),
                CompositeAfter::Term(y.to_vec()),
            ]))
        };
        let last = cols.collect(r, &page(b"b", b"x"), 2, None).unwrap();
        assert_eq!(&last[..4], &1_i32.to_le_bytes());
        assert_eq!(last.last(), Some(&b'z'));
        assert_eq!(
            cols.collect(r, &page(b"bb", b"x"), 2, None).unwrap(),
            [0; 4]
        );
        assert!(cols.collect(r, &pairs(None), 1, None).is_none());
        assert!(cols.collect(r, &pairs(None), 2, Some(&[15])).is_none());
        let src = lucene_aggs::significant_text::TextSource {
            source_fields: vec!["body".into()],
            field: "body".into(),
            dedup: false,
            analyzer: Arc::new(
                lucene_analysis::factory::CustomAnalyzer::builder()
                    .with_tokenizer("whitespace", &[])
                    .unwrap()
                    .build()
                    .unwrap(),
            ),
        };
        assert_eq!(
            analyze(r, &src, None).unwrap(),
            expected(4, &[(b"z", 2), (b"a", 2), (b"c", 2), (b"b", 1)])
        );
        assert_eq!(
            analyze(r, &src, Some(&[6])).unwrap(),
            expected(2, &[(b"a", 1), (b"c", 1), (b"z", 1)])
        );
    }
}
