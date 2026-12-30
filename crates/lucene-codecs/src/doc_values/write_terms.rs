use super::*;

/// Port of `Lucene90DocValuesConsumer.addTermsDict` (block-LZ4-compressed
/// terms + block-address array) followed by `writeTermsIndex` (a coarser
/// sampled reverse index, sampled every
/// [`TERMS_DICT_REVERSE_INDEX_MASK`]`+1`th ordinal) -- the machinery
/// `SORTED`'s single-valued dictionary and `SORTED_SET`'s multi-valued one
/// share verbatim in real Lucene (`addSortedField`/`addSortedSetField` both
/// end by calling this same method). `terms` must already be sorted
/// ascending with no duplicates (the caller's job -- this port always builds
/// it from a `BTreeSet`/`sort_unstable+dedup` over the field's raw values).
///
/// Writes directly into `meta`/`data`, mirroring
/// [`write_dense_numeric_entry_body`]'s "body only, no leading
/// field-number/type byte" shape -- appends exactly what
/// [`terms_dict::read_term_dict_entry`] expects to read right after a
/// SORTED/SORTED_SET field's ords entry.
pub(super) fn write_terms_dict<T: AsRef<[u8]>>(meta: &mut Vec<u8>, data: &mut DvData, terms: &[T]) {
    let mut writer = TermsDictWriter::new(meta, data, terms.len());
    for term in terms {
        writer.add(term.as_ref());
    }
    writer.write_tail(meta);
}

/// [`write_terms_dict`] one term at a time: it holds a block of terms and
/// the sampled reverse index, not the dictionary.
pub struct TermsDictWriter<'d> {
    data: &'d mut DvData,
    size: usize,
    /// Terms added so far.
    ord: usize,
    start: i64,
    max_length: i32,
    max_block_length: i32,
    block_addresses: Vec<i64>,
    /// `termsDictBuffer`: the block's first term (the preset dictionary)
    /// followed by the rest of the block, prefix-compressed.
    block_buf: Vec<u8>,
    dict_len: usize,
    /// One hash table for the whole field, as Java's `addTermsDict` keeps.
    ht: lz4::FastCompressionHashTable,
    prev: Vec<u8>,
    /// `writeTermsIndex`: a coarser reverse index, one sampled address + a
    /// short disambiguating prefix every `TERMS_DICT_REVERSE_INDEX_MASK + 1`
    /// ordinals.
    index: Vec<u8>,
    index_addresses: Vec<i64>,
    sampled_previous: Vec<u8>,
}

impl<'d> TermsDictWriter<'d> {
    pub(super) fn new(meta: &mut Vec<u8>, data: &'d mut DvData, size: usize) -> Self {
        meta.write_vlong(size as i64);
        meta.write_i32(TERMS_DICT_DIRECT_MONOTONIC_BLOCK_SHIFT as i32);
        Self {
            start: data.len() as i64,
            data,
            size,
            ord: 0,
            max_length: 0,
            max_block_length: 0,
            block_addresses: Vec::new(),
            block_buf: Vec::new(),
            dict_len: 0,
            ht: lz4::FastCompressionHashTable::new(),
            prev: Vec::new(),
            index: Vec::new(),
            index_addresses: Vec::new(),
            sampled_previous: Vec::new(),
        }
    }

    /// The next term, greater than the one before it.
    // ARITH: terms arrive in ascending order with no duplicates (every
    // caller builds them from a `BTreeSet`, a `sort_unstable` + `dedup` or a
    // merge of such lists). That is what makes `term.len() - prefix_len`
    // non-negative (a common prefix never exceeds either operand's length),
    // `suffix_len - 1` safe (distinct sorted terms differ, so a later term
    // has at least one byte past the common prefix), and
    // `&term[..sort_key_len]` in range (`sampled_previous < term` and
    // neither is a prefix of the other in the wrong direction). The two
    // `debug_assert!`s below make `cargo test` exercise both claims rather
    // than leaving them as prose. Everything else is a length or an offset
    // recorded from an earlier `data.len()`.
    #[allow(clippy::arithmetic_side_effects)]
    pub fn add(&mut self, term: &[u8]) {
        let ord = self.ord as i64;
        self.ord += 1;
        self.max_length = self.max_length.max(term.len() as i32);
        if ord & TERMS_DICT_BLOCK_LZ4_MASK == 0 {
            self.end_block();
            self.block_addresses
                .push(self.data.len() as i64 - self.start);
            self.data.write_vint(term.len() as i32);
            self.data.extend_from_slice(term);
            self.block_buf.clear();
            self.block_buf.extend_from_slice(term);
            self.dict_len = term.len();
            self.prev.clear();
            self.prev.extend_from_slice(term);
        } else {
            // Prefix-compressed against its immediate predecessor.
            let prefix_len = common_prefix_len(&self.prev, term);
            debug_assert!(
                prefix_len < term.len(),
                "write_terms_dict requires strictly ascending, deduplicated terms"
            );
            let suffix_len = term.len() - prefix_len;
            let block_buf = &mut self.block_buf;
            block_buf.push((prefix_len.min(15) as u8) | (((suffix_len - 1).min(15) as u8) << 4));
            if prefix_len >= 15 {
                block_buf.write_vint((prefix_len - 15) as i32);
            }
            if suffix_len >= 16 {
                block_buf.write_vint((suffix_len - 16) as i32);
            }
            block_buf.extend_from_slice(&term[prefix_len..]);
            self.prev.truncate(prefix_len);
            self.prev.extend_from_slice(&term[prefix_len..]);
        }

        if ord & TERMS_DICT_REVERSE_INDEX_MASK == 0 {
            self.index_addresses.push(self.index.len() as i64);
            let sort_key_len = if ord == 0 {
                0
            } else {
                common_prefix_len(&self.sampled_previous, term) + 1
            };
            debug_assert!(
                sort_key_len <= term.len(),
                "write_terms_dict requires strictly ascending, deduplicated terms"
            );
            self.index.extend_from_slice(&term[..sort_key_len]);
        } else if ord & TERMS_DICT_REVERSE_INDEX_MASK == TERMS_DICT_REVERSE_INDEX_MASK {
            self.sampled_previous.clear();
            self.sampled_previous.extend_from_slice(term);
        }
    }

    /// `compressAndGetTermsDictBlockLength`: the first term is LZ4's preset
    /// dictionary, so a suffix repeating bytes of it compresses to a
    /// back-reference exactly where Java's does.
    // ARITH: `block_buf` starts with the `dict_len` bytes of its first term.
    #[allow(clippy::arithmetic_side_effects)]
    fn end_block(&mut self) {
        let body_len = self.block_buf.len() - self.dict_len;
        if body_len > 0 {
            self.data.write_vint(body_len as i32);
            lz4::compress_with_dictionary(
                &self.block_buf,
                0,
                self.dict_len,
                body_len,
                &mut self.data.buf,
                &mut self.ht,
            );
        }
        self.max_block_length = self.max_block_length.max(body_len as i32);
        self.data.settle();
    }

    /// Ends the dictionary. The size written up front must be the number of
    /// terms added: a source that lists fewer or more terms than it
    /// announced is corrupt, and the segment would read past or short of its
    /// dictionary.
    pub(super) fn finish(self, meta: &mut Vec<u8>) -> WriteResult<()> {
        if self.ord != self.size {
            return Err(WriteError::TermsDictSize {
                announced: self.size,
                added: self.ord,
            });
        }
        self.write_tail(meta);
        Ok(())
    }

    // ARITH: offsets recorded from earlier `data.len()`s.
    #[allow(clippy::arithmetic_side_effects)]
    fn write_tail(mut self, meta: &mut Vec<u8>) {
        self.end_block();
        let data = self.data;
        // `DirectMonotonicWriter` flushes each completed block's meta entry as
        // soon as it fills (`DirectMonotonicWriter.flush`), i.e. interleaved
        // with the terms and always finished before `maxLength` is
        // written -- see `read_term_dict_entry`'s read order, which expects this
        // meta array right after `block_shift`, before `max_term_length`.
        let (addr_meta, addr_data) = direct_monotonic::write(
            &self.block_addresses,
            TERMS_DICT_DIRECT_MONOTONIC_BLOCK_SHIFT,
        );
        meta.extend_from_slice(&addr_meta);

        meta.write_i32(self.max_length);
        meta.write_i32(self.max_block_length);
        meta.write_i64(self.start);
        meta.write_i64(data.len() as i64 - self.start);

        let addresses_start = data.len() as i64;
        data.extend_from_slice(&addr_data);
        meta.write_i64(addresses_start);
        meta.write_i64(data.len() as i64 - addresses_start);

        meta.write_i32(TERMS_DICT_REVERSE_INDEX_SHIFT as i32);
        let index_start = data.len() as i64;
        data.extend_from_slice(&self.index);
        self.index_addresses.push(self.index.len() as i64);

        // Same interleaving note as the block-address writer above: its meta
        // entries are already fully flushed by this point, so they can be
        // written now, before `indexOffset`/`indexLength`.
        let (index_addr_meta, index_addr_data) = direct_monotonic::write(
            &self.index_addresses,
            TERMS_DICT_DIRECT_MONOTONIC_BLOCK_SHIFT,
        );
        meta.extend_from_slice(&index_addr_meta);

        meta.write_i64(index_start);
        meta.write_i64(data.len() as i64 - index_start);

        let index_addresses_start = data.len() as i64;
        data.extend_from_slice(&index_addr_data);
        meta.write_i64(index_addresses_start);
        meta.write_i64(data.len() as i64 - index_addresses_start);
    }
}

/// Longest common byte prefix of `a` and `b` (`StringHelper.bytesDifference`,
/// scoped to the "always in order, never equal" case terms-dict callers
/// guarantee -- real Lucene's version also doubles as an out-of-order
/// assertion, not needed here since [`write_terms_dict`]'s caller already
/// sorts+dedups).
fn common_prefix_len(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count()
}
