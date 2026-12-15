//! DSSQ block directory and forward vectors. A doc can appear in many lists.
//! Retain its vector once, checking duplicate copies and the reverse directory.
use super::{invalid, require, rows, shared, Cursor, List, Result, Row};

pub(super) fn read(
    c: &mut Cursor<'_>,
    count: usize,
    lists: &mut [List],
    total: usize,
) -> Result<Vec<Row>> {
    c.align(8)?;
    let length = c.size()?;
    let body = c.take(length)?;
    let mut data = Cursor::new(body);
    require(data.int()? == 1)?;
    data.take(4)?;
    require(data.size()? == total)?;
    let page = data.size()?;
    require(page >= 8 && page.is_power_of_two())?;
    data.align(page)?;
    let dim = lists.len();
    let mut trailer = Cursor::new(
        body.get(length.checked_sub(24).ok_or_else(invalid)?..)
            .ok_or_else(invalid)?,
    );
    let start = trailer.size()?;
    require(trailer.size()? == total && trailer.size()? == dim)?;
    let mut dir = Cursor::new(
        body.get(start..length.saturating_sub(24))
            .ok_or_else(invalid)?,
    );
    let mut vectors = vec![None; count];
    for (token, list) in lists.iter_mut().enumerate() {
        for block in 0..list.summaries.len() {
            require(dir.int()? == token && dir.int()? == block && dir.size()? == data.pos)?;
            let mut payload = Cursor::new(data.take(dir.size()?)?);
            let n = payload.int()?;
            require(dir.int()? == n && dir.int()? == 0 && n <= count)?;
            let docs = payload.ints(n)?;
            let offsets = payload.ints(n.checked_add(1).ok_or_else(invalid)?)?;
            for (&doc, row) in docs.iter().zip(rows(&mut payload, offsets, dim)?) {
                let slot = vectors.get_mut(doc).ok_or_else(invalid)?;
                if let Some(prev) = slot {
                    require(*prev == row)?;
                } else {
                    *slot = Some(row);
                }
            }
            payload.finish()?;
            list.blocks.push(docs);
            data.align(page)?;
        }
    }
    dir.finish()?;
    require(data.pos == start)?;
    c.align(8)?;
    require(c.size()? == count)?;
    let mut missing = 0usize;
    for (doc, row) in vectors.iter().enumerate() {
        let token = c.int()?;
        let block = c.int()?;
        let slot = c.int()?;
        if token == u32::MAX as usize {
            require(row.is_none() && block == missing && slot == 0)?;
            missing = missing.saturating_add(1);
        } else {
            require(
                lists
                    .get(token)
                    .and_then(|list| list.blocks.get(block))
                    .and_then(|docs| docs.get(slot))
                    == Some(&doc),
            )?;
        }
    }
    let mut tail = shared(c, missing, dim)?.into_iter();
    vectors
        .into_iter()
        .map(|row| row.or_else(|| tail.next()).ok_or_else(invalid))
        .collect()
}
