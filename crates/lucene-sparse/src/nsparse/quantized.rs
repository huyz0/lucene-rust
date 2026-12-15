//! Scalar quantization and transposed cluster summaries.
use super::{invalid, require, Cursor, Result};
mod inline;

type Row = Vec<(u16, u8)>;

#[derive(Debug)]
pub(super) struct List {
    pub(super) blocks: Vec<Vec<usize>>,
    pub(super) summaries: Vec<Row>,
}

#[derive(Debug)]
pub(super) struct Quantized {
    pub(super) max: f32,
    pub(super) rows: Vec<Row>,
    pub(super) lists: Vec<List>,
    pub(super) disk: bool,
}

fn offsets_valid(offsets: &[usize], n: usize) -> Result<()> {
    require(
        offsets.first() == Some(&0)
            && offsets.last() == Some(&n)
            && offsets.windows(2).all(|p| p[0] <= p[1]),
    )
}

fn rows(c: &mut Cursor<'_>, offsets: Vec<usize>, dim: usize) -> Result<Vec<Row>> {
    let n = *offsets.last().ok_or_else(invalid)?;
    offsets_valid(&offsets, n)?;
    let tokens = c.array(n)?;
    let values = c.take(n)?;
    let mut result = Vec::new();
    for p in offsets.windows(2) {
        let mut row = Vec::new();
        for (token, &value) in tokens[p[0]..p[1]].iter().zip(&values[p[0]..p[1]]) {
            let token = u16::from_le_bytes(*token);
            require(usize::from(token) < dim)?;
            row.push((token, value));
        }
        result.push(row);
    }
    Ok(result)
}

fn shared(c: &mut Cursor<'_>, count: usize, dim: usize) -> Result<Vec<Row>> {
    require(c.size()? == count)?;
    if count == 0 {
        return Ok(Vec::new());
    }
    require(c.size()? == dim && c.size()? == 1)?;
    let offsets = c
        .array(count.checked_add(1).ok_or_else(invalid)?)?
        .iter()
        .map(|b| usize::try_from(u64::from_le_bytes(*b)).map_err(|_| invalid()))
        .collect::<Result<_>>()?;
    rows(c, offsets, dim)
}

impl Quantized {
    pub(super) fn read(c: &mut Cursor<'_>, count: usize, dim: usize, disk: bool) -> Result<Self> {
        require(c.word()? == [0] && c.float()? == 0.0)?;
        let max = c.float()?;
        require(max > 0.0)?;
        let mut rows = if disk {
            require(c.size()? == count)?;
            Vec::new()
        } else {
            shared(c, count, dim)?
        };
        require(c.size()? == dim)?;
        let mut lists = Vec::new();
        let mut total = 0usize;
        for _ in 0..dim {
            let n = c.size()?;
            require(n <= count)?;
            let docs = c.ints(n)?;
            require(docs.iter().all(|&d| d < count))?;
            let m = c.size()?;
            let offsets = c.ints(m)?;
            let clusters = c.size()?;
            total = total.checked_add(clusters).ok_or_else(invalid)?;
            require(clusters <= count && total <= c.bytes.len() && c.size()? == 1)?;
            let mut blocks = Vec::new();
            if disk || m == 0 {
                require(n == 0 && m == 0 && (disk || clusters == 0))?;
            } else {
                require(m == clusters.checked_add(1).ok_or_else(invalid)?)?;
                offsets_valid(&offsets, n)?;
                for p in offsets.windows(2) {
                    blocks.push(docs[p[0]..p[1]].to_vec());
                }
            }
            let mut summaries = vec![Row::new(); clusters];
            let terms = c.size()?;
            require(terms <= dim)?;
            if terms == 0 {
                require(c.size()? == 0)?;
                c.align(2)?;
            } else {
                let keys = c.array(terms)?;
                let ptr = c.ints(terms.saturating_add(1))?;
                let nnz = c.size()?;
                offsets_valid(&ptr, nnz)?;
                let ids = c.array(nnz)?;
                let values = c.take(nnz)?;
                for (key, p) in keys.iter().zip(ptr.windows(2)) {
                    let term = u16::from_le_bytes(*key);
                    require(usize::from(term) < dim)?;
                    for (id, &value) in ids[p[0]..p[1]].iter().zip(&values[p[0]..p[1]]) {
                        summaries
                            .get_mut(usize::from(u16::from_le_bytes(*id)))
                            .ok_or_else(invalid)?
                            .push((term, value));
                    }
                }
            }
            lists.push(List { blocks, summaries });
        }
        if disk {
            rows = inline::read(c, count, &mut lists, total)?;
        }
        Ok(Self {
            max,
            rows,
            lists,
            disk,
        })
    }
}
