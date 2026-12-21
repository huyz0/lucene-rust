//! The two custom comparator sources in GenSortVal.java.
use std::cmp::Ordering;
use std::sync::{Arc, OnceLock};

use lucene_codecs::doc_values::{BinaryReader, NumericReader};
use lucene_search::top_field::{
    register_comparator_source, CustomSortId, FieldComparator, FieldComparatorSource, LeafCtx,
    LeafFieldComparator, SortValue,
};
use lucene_search::Result;

pub fn ids() -> (CustomSortId, CustomSortId) {
    static IDS: OnceLock<(CustomSortId, CustomSortId)> = OnceLock::new();
    *IDS.get_or_init(|| {
        (
            register_comparator_source(Arc::new(Mod3Source)),
            register_comparator_source(Arc::new(LengthSource)),
        )
    })
}

struct Mod3Source;
struct Mod3(String);
struct Mod3Leaf<'a>(Option<NumericReader<'a>>);

impl FieldComparatorSource for Mod3Source {
    fn new_comparator(&self, field: &str, _n: usize, _r: bool) -> Box<dyn FieldComparator> {
        Box::new(Mod3(field.to_string()))
    }
}

impl FieldComparator for Mod3 {
    fn leaf<'a>(&self, ctx: LeafCtx<'a>) -> Result<Box<dyn LeafFieldComparator + 'a>> {
        let r = ctx.reader;
        let col = r.field_infos().field_by_name(&self.0).and_then(|i| {
            let (meta, data) = r.doc_values_for_field(i.number)?;
            meta.numeric_entry(i.number)
                .map(|e| NumericReader::new(data, e))
        });
        Ok(Box::new(Mod3Leaf(col)))
    }
    fn compare_values(&self, a: &SortValue, b: &SortValue) -> Ordering {
        let (SortValue::Long(a), SortValue::Long(b)) = (a, b) else {
            return Ordering::Equal;
        };
        a.rem_euclid(3).cmp(&b.rem_euclid(3)).then(a.cmp(b))
    }
}

impl LeafFieldComparator for Mod3Leaf<'_> {
    fn value(&mut self, doc: i32, _score: f32) -> Result<SortValue> {
        Ok(SortValue::Long(match self.0.as_mut() {
            Some(c) => c.value(doc)?.unwrap_or(0),
            None => 0,
        }))
    }
}

struct LengthSource;
struct Length(String);
struct LengthLeaf<'a>(Option<BinaryReader<'a>>);

impl FieldComparatorSource for LengthSource {
    fn new_comparator(&self, field: &str, _n: usize, _r: bool) -> Box<dyn FieldComparator> {
        Box::new(Length(field.to_string()))
    }
}

impl FieldComparator for Length {
    fn leaf<'a>(&self, ctx: LeafCtx<'a>) -> Result<Box<dyn LeafFieldComparator + 'a>> {
        let r = ctx.reader;
        let col = r.field_infos().field_by_name(&self.0).and_then(|i| {
            let (meta, data) = r.doc_values_for_field(i.number)?;
            meta.binary_entry(i.number)
                .map(|e| BinaryReader::new(data, e))
        });
        Ok(Box::new(LengthLeaf(col)))
    }
    fn compare_values(&self, a: &SortValue, b: &SortValue) -> Ordering {
        let (SortValue::Bytes(a), SortValue::Bytes(b)) = (a, b) else {
            return Ordering::Equal;
        };
        match (a, b) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(x), Some(y)) => x.len().cmp(&y.len()).then(x.cmp(y)),
        }
    }
    fn values_are_bytes(&self) -> bool {
        true
    }
}

impl LeafFieldComparator for LengthLeaf<'_> {
    fn value(&mut self, doc: i32, _score: f32) -> Result<SortValue> {
        Ok(SortValue::Bytes(match self.0.as_mut() {
            Some(c) => c.value(doc)?.map(<[u8]>::to_vec),
            None => None,
        }))
    }
}
