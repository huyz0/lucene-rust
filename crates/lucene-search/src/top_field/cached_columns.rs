//! The segment's decoded copies of the sort columns a per-document read
//! would decode each time ([`SortColumn`]).

use super::*;

/// `column`, or the segment's decoded copy of it when the column is one a
/// per-document read decodes (see [`SortColumn`]).
pub(super) fn cache_ords<'a>(
    seg: &OpenSegment<'a>,
    f: &SortField,
    column: OrdColumn<'a>,
    max_doc: i32,
) -> Result<OrdColumn<'a>> {
    let worth = match &column {
        OrdColumn::Single(r) => !r.has_dense_fast(),
        OrdColumn::Multi(..) => true,
        _ => false,
    };
    let Some(cache) = seg.cache.filter(|_| worth) else {
        return Ok(column);
    };
    // The selector matters only when a document can have several values.
    let key = match &column {
        OrdColumn::Multi(..) => format!("ord\0{:?}\0{:?}", f.field, f.selector),
        _ => format!("ord\0{:?}", f.field),
    };
    let expected = usize::try_from(max_doc)
        .unwrap_or(0)
        .saturating_mul(size_of::<i32>());
    let mut fresh = column.clone();
    let built = cache.sized_sort_column(&key, max_doc, expected, &mut || {
        let mut v = Vec::with_capacity(usize::try_from(max_doc).unwrap_or(0));
        for d in 0..max_doc {
            v.push(fresh.ord(d)?);
        }
        Ok(SortColumn::Ords(v))
    })?;
    Ok(built.map_or(column, OrdColumn::Cached))
}

/// The size of a [`SortColumn::Longs`] over `max_doc` documents.
pub(super) fn longs_bytes(max_doc: i32) -> usize {
    let n = usize::try_from(max_doc).unwrap_or(0);
    n.saturating_add(n.div_ceil(64))
        .saturating_mul(size_of::<i64>())
}

/// [`cache_ords`] for a numeric column.
pub(super) fn cache_longs<'a>(
    seg: &OpenSegment<'a>,
    f: &SortField,
    column: Column<'a>,
    max_doc: i32,
) -> Result<Column<'a>> {
    let worth = match &column {
        Column::Single(r) => !r.has_dense_fast(),
        Column::Multi(..) | Column::Converted(..) => true,
        _ => false,
    };
    let Some(cache) = seg.cache.filter(|_| worth) else {
        return Ok(column);
    };
    let key = match &column {
        // What a sum, an average and a median add up depends on the type.
        Column::Multi(..) => format!(
            "num\0{:?}\0{:?}\0{:?}\0{:?}",
            f.field, f.selector, f.ty, f.convert
        ),
        Column::Converted(..) => format!("num\0{:?}\0{:?}", f.field, f.convert),
        _ => format!("num\0{:?}", f.field),
    };
    let mut fresh = column.clone();
    let built = cache.sized_sort_column(&key, max_doc, longs_bytes(max_doc), &mut || {
        let n = usize::try_from(max_doc).unwrap_or(0);
        let mut values = Vec::with_capacity(n);
        let mut has = FixedBitSet::new(n);
        for d in 0..max_doc {
            match fresh.value(d)? {
                Some(v) => {
                    // FBS: `d < max_doc`, the set's length.
                    has.set(d as usize);
                    values.push(v);
                }
                None => values.push(0),
            }
        }
        Ok(SortColumn::Longs { values, has })
    })?;
    Ok(built.map_or(column, Column::Cached))
}
