//! OpenSearch 3.9 native sparse engine files (nsparse IDMP version 1).
//! The C++ serializer aligns arrays relative to byte zero of the whole file.
//! The final sixteen bytes are the Java codec footer.
use crate::{Error, Result};
use lucene_store::codec_util::{check_whole_file_footer, FOOTER_LENGTH};

mod quantized;
use quantized::Quantized;

fn invalid() -> Error {
    Error::Corrupted("invalid native sparse index".into())
}

fn require(condition: bool) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(invalid())
    }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(length).ok_or_else(invalid)?;
        let result = self.bytes.get(self.pos..end).ok_or_else(invalid)?;
        self.pos = end;
        Ok(result)
    }

    fn word<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| invalid())
    }

    fn size(&mut self) -> Result<usize> {
        usize::try_from(u64::from_le_bytes(self.word()?)).map_err(|_| invalid())
    }

    fn int(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.word()?) as usize)
    }

    fn float(&mut self) -> Result<f32> {
        let x = f32::from_le_bytes(self.word()?);
        require(x.is_finite())?;
        Ok(x)
    }

    fn align(&mut self, width: usize) -> Result<()> {
        self.pos = self
            .pos
            .checked_next_multiple_of(width)
            .filter(|end| *end <= self.bytes.len())
            .ok_or_else(invalid)?;
        Ok(())
    }

    fn array<const N: usize>(&mut self, count: usize) -> Result<&'a [[u8; N]]> {
        self.align(N)?;
        let raw = self.take(count.checked_mul(N).ok_or_else(invalid)?)?;
        Ok(raw.as_chunks::<N>().0)
    }

    fn ints(&mut self, n: usize) -> Result<Vec<usize>> {
        Ok(self
            .array(n)?
            .iter()
            .map(|b| u32::from_le_bytes(*b) as usize)
            .collect())
    }

    fn header(&mut self) -> Result<([u8; 4], usize)> {
        let name = self.word()?;
        require(self.int()? == 1)?;
        Ok((name, self.int()?))
    }

    fn finish(self) -> Result<()> {
        require(self.pos == self.bytes.len())
    }
}

#[derive(Debug)]
enum Layout {
    Inverted(Vec<Vec<(usize, f32)>>),
    Clustered(Quantized),
}

/// A field's internal vectors and the segment document IDs they map to.
#[derive(Debug)]
pub struct NativeIndex {
    docs: Vec<i32>,
    layout: Layout,
}

impl NativeIndex {
    /// Open a stock-generated .nsparse or .nsparsec payload.
    pub fn open(bytes: &[u8], max_doc: i32) -> Result<Self> {
        let end = bytes.len().checked_sub(FOOTER_LENGTH).ok_or_else(invalid)?;
        check_whole_file_footer(bytes, end)?;
        if end == 0 {
            return Ok(Self {
                docs: Vec::new(),
                layout: Layout::Inverted(Vec::new()),
            });
        }
        Self::payload(&bytes[..end], max_doc)
    }

    fn payload(bytes: &[u8], max_doc: i32) -> Result<Self> {
        let mut input = Cursor::new(bytes);
        require(input.header()? == (*b"IDMP", 0))?;
        let count = input.size()?;
        require(count <= usize::try_from(max_doc).map_err(|_| invalid())?)?;
        let docs: Vec<i32> = input
            .array(count)?
            .iter()
            .map(|b| i32::from_le_bytes(*b))
            .collect();
        require(
            docs.is_empty()
                || (docs[0] >= 0
                    && docs[count.saturating_sub(1)] < max_doc
                    && docs.windows(2).all(|p| p[0] < p[1])),
        )?;
        let (tag, dim) = input.header()?;
        require(dim <= 65536)?;
        let layout = match &tag {
            b"INVT" => Layout::Inverted(read_inverted(&mut input, count, dim)?),
            b"SESQ" | b"DSSQ" => {
                Layout::Clustered(Quantized::read(&mut input, count, dim, tag == *b"DSSQ")?)
            }
            _ => return Err(invalid()),
        };
        input.finish()?;
        Ok(Self { docs, layout })
    }
}

fn read_inverted(
    input: &mut Cursor<'_>,
    count: usize,
    dim: usize,
) -> Result<Vec<Vec<(usize, f32)>>> {
    require(input.size()? == count && input.size()? == dim && input.size()? == 4)?;
    let mut lists = Vec::new();
    for _ in 0..dim {
        let n = input.size()?;
        let ids = input.ints(n)?;
        require(ids.windows(2).all(|p| p[0] < p[1]))?;
        let mut entries = Vec::new();
        for id in ids {
            require(id < count)?;
            entries.push((id, input.float()?));
        }
        lists.push(entries);
    }
    require(input.size()? == dim)?;
    // MaxScore bounds. The exact scorer recomputes from the postings.
    for _ in 0..dim {
        input.float()?;
    }
    Ok(lists)
}

mod build;
pub use build::NativeBuilder;
mod encode;
mod score;
#[cfg(test)]
mod tests;
