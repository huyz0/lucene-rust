//! Version-one nsparse serializer. All alignment except the DSSQ body is
//! relative to the beginning of the ID map, including nested serializers.
use super::{invalid, quantized::List, require, Layout, NativeIndex, Quantized, Result};
use lucene_store::codec_util::write_footer;
use std::collections::BTreeMap;

#[derive(Default)]
struct Output(Vec<u8>);

impl Output {
    fn size(&mut self, n: usize) {
        self.0.extend_from_slice(&(n as u64).to_le_bytes());
    }
    fn int(&mut self, n: usize) -> Result<()> {
        self.0
            .extend_from_slice(&u32::try_from(n).map_err(|_| invalid())?.to_le_bytes());
        Ok(())
    }
    fn float(&mut self, x: f32) {
        self.0.extend_from_slice(&x.to_le_bytes());
    }
    fn short(&mut self, t: u16) {
        self.0.extend_from_slice(&t.to_le_bytes());
    }
    fn align(&mut self, width: usize) -> Result<()> {
        self.0.resize(
            self.0
                .len()
                .checked_next_multiple_of(width)
                .ok_or_else(invalid)?,
            0,
        );
        Ok(())
    }
    fn header(&mut self, tag: &[u8; 4], dim: usize) -> Result<()> {
        self.0.extend_from_slice(tag);
        self.int(1)?;
        self.int(dim)
    }

    fn lists(&mut self, lists: &[List], disk: bool) -> Result<()> {
        self.size(lists.len());
        for list in lists {
            let blocks = if disk { &[][..] } else { &list.blocks[..] };
            let mut offsets = Vec::new();
            let mut n = 0usize;
            for ids in blocks {
                offsets.push(n);
                n = n.checked_add(ids.len()).ok_or_else(invalid)?;
            }
            if !blocks.is_empty() {
                offsets.push(n);
            }
            self.size(n);
            self.align(4)?;
            for &id in blocks.iter().flatten() {
                self.int(id)?;
            }
            self.size(offsets.len());
            self.align(4)?;
            for offset in offsets {
                self.int(offset)?;
            }
            self.size(list.summaries.len());
            self.size(1);
            let mut columns = BTreeMap::<u16, Vec<(u16, u8)>>::new();
            for (i, row) in list.summaries.iter().enumerate() {
                for &(token, value) in row {
                    columns
                        .entry(token)
                        .or_default()
                        .push((u16::try_from(i).map_err(|_| invalid())?, value));
                }
            }
            self.size(columns.len());
            let mut nnz = 0usize;
            if !columns.is_empty() {
                self.align(2)?;
                for &token in columns.keys() {
                    self.short(token);
                }
                self.align(4)?;
                self.int(0)?;
                for col in columns.values() {
                    nnz = nnz.checked_add(col.len()).ok_or_else(invalid)?;
                    self.int(nnz)?;
                }
            }
            self.size(nnz);
            self.align(2)?;
            for &(block, _) in columns.values().flatten() {
                self.short(block);
            }
            self.0.extend(columns.values().flatten().map(|v| v.1));
        }
        Ok(())
    }

    fn vectors(&mut self, q: &Quantized, ids: &[usize], inline: bool) -> Result<()> {
        if inline {
            self.int(ids.len())?;
            for &doc in ids {
                self.int(doc)?;
            }
        } else {
            self.size(ids.len());
            if ids.is_empty() {
                return Ok(());
            }
            self.size(q.lists.len());
            self.size(1);
            self.align(8)?;
        }
        let mut end = 0usize;
        for &id in ids {
            if inline {
                self.int(end)?;
            } else {
                self.size(end);
            }
            end = end.checked_add(q.rows[id].len()).ok_or_else(invalid)?;
        }
        if inline {
            self.int(end)?;
        } else {
            self.size(end);
        }
        for &id in ids {
            for &(term, _) in &q.rows[id] {
                self.short(term);
            }
        }
        for &id in ids {
            self.0.extend(q.rows[id].iter().map(|item| item.1));
        }
        Ok(())
    }

    fn inline(&mut self, q: &Quantized) -> Result<()> {
        const PAGE: usize = 4096;
        self.align(8)?;
        let prefix = self.0.len();
        self.size(0);
        let base = self.0.len();
        let mut directory = Self::default();
        let mut locators = vec![None; q.rows.len()];
        let total = q.lists.iter().map(|list| list.blocks.len()).sum();
        self.int(1)?;
        self.int(0)?;
        self.size(total);
        self.size(PAGE);
        let pad = |out: &mut Self| -> Result<()> {
            let len = out
                .0
                .len()
                .saturating_sub(base)
                .checked_next_multiple_of(PAGE)
                .ok_or_else(invalid)?;
            out.0.resize(base.checked_add(len).ok_or_else(invalid)?, 0);
            Ok(())
        };
        pad(self)?;
        for (term, list) in q.lists.iter().enumerate() {
            for (block, ids) in list.blocks.iter().enumerate() {
                let start = self.0.len();
                self.vectors(q, ids, true)?;
                directory.int(term)?;
                directory.int(block)?;
                directory.size(start.saturating_sub(base));
                directory.size(self.0.len().saturating_sub(start));
                directory.int(ids.len())?;
                directory.int(0)?;
                for (slot, &id) in ids.iter().enumerate() {
                    locators[id].get_or_insert((term, block, slot));
                }
                pad(self)?;
            }
        }
        let start = self.0.len().saturating_sub(base);
        self.0.extend(directory.0);
        self.size(start);
        self.size(total);
        self.size(q.lists.len());
        let len = self.0.len().saturating_sub(base);
        self.0[prefix..base].copy_from_slice(&(len as u64).to_le_bytes());
        self.align(8)?;
        self.size(locators.len());
        let mut remainder = Vec::new();
        for (id, loc) in locators.into_iter().enumerate() {
            let (term, block, slot) = loc.unwrap_or_else(|| {
                let n = remainder.len();
                remainder.push(id);
                (u32::MAX as usize, n, 0)
            });
            self.int(term)?;
            self.int(block)?;
            self.int(slot)?;
        }
        self.vectors(q, &remainder, false)
    }
}

impl NativeIndex {
    /// Serialize an index with the Java footer used in both compound and loose segments.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut out = Output::default();
        if !self.docs.is_empty() {
            out.header(b"IDMP", 0)?;
            out.size(self.docs.len());
            for &id in &self.docs {
                out.int(id as usize)?;
            }
            match &self.layout {
                Layout::Inverted(lists) => {
                    out.header(b"INVT", lists.len())?;
                    out.size(self.docs.len());
                    out.size(lists.len());
                    out.size(4);
                    for list in lists {
                        out.size(list.len());
                        for &(id, _) in list {
                            out.int(id)?;
                        }
                        for &(_, weight) in list {
                            out.float(weight);
                        }
                    }
                    out.size(lists.len());
                    for list in lists {
                        out.float(list.iter().map(|v| v.1).fold(0.0, f32::max));
                    }
                }
                Layout::Clustered(q) => {
                    require(q.rows.len() == self.docs.len())?;
                    out.header(if q.disk { b"DSSQ" } else { b"SESQ" }, q.lists.len())?;
                    out.0.push(0);
                    out.float(0.0);
                    out.float(q.max);
                    if q.disk {
                        out.size(q.rows.len());
                    } else {
                        out.vectors(q, &(0..q.rows.len()).collect::<Vec<_>>(), false)?;
                    }
                    out.lists(&q.lists, q.disk)?;
                    if q.disk {
                        out.inline(q)?;
                    }
                }
            }
        }
        write_footer(&mut out.0);
        Ok(out.0)
    }
}
