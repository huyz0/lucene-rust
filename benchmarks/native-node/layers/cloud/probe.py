"""Add native counters to a disposable copy with variants.patch already applied.

Run only in a separate profile build. Log one aggregate every 1000 pages of
100 hits, single worker, single segment, ids 0..99. No user data is logged.
"""
from pathlib import Path

assert Path('.disposable-profile').is_file()


def edit(file, pairs):
    path = Path('crates', file)
    source = path.read_text()
    for before, after in pairs:
        assert source.count(before) == 1, before
        source = source.replace(before, after)
    path.write_text(source)


edit('lucene-codecs/src/stored_fields.rs', [
    ('    fn read_chunk_header(&self, doc_id: i32) -> Result<(ChunkHeader, SliceInput<\'d>)> {',
     '''    fn read_chunk_header(&self, doc_id: i32) -> Result<(ChunkHeader, SliceInput<'d>)> {
        let _timer = FetchTimer::new(0);'''),
    ('        let block_start = self.block_start_pointer(block_index)?;\n        self.chunk_header_at',
     '''        let block_start = self.block_start_pointer(block_index)?;
        FETCH.with_borrow_mut(|p| {
            p[1]+=1;
            if p[2]!=block_index as u64+1 {p[3]+=1;}
            p[2]=block_index as u64+1;
        });
        self.chunk_header_at'''),
    ('        if self.compression == Compression::ZstdPaged {\n            compression::decompress_paged(',
     '''        let _timer=FetchTimer::new(4);
        FETCH.with_borrow_mut(|p| p[5]+=1);
        if self.compression == Compression::ZstdPaged {
            compression::decompress_paged('''),
    ('    visit_fields(\n        &mut SliceInput::new(bytes),','''    let _timer=FetchTimer::new(6);
    FETCH.with_borrow_mut(|p| p[7]+=bytes.len() as u64);
    visit_fields(
        &mut SliceInput::new(bytes),'''),
    ('pub fn visit_document(\n    num_stored_fields:', '''pub fn visit_document(
    num_stored_fields:''')
])
with Path('crates/lucene-codecs/src/stored_fields.rs').open('a') as f:
    f.write("""
thread_local! {
    pub static FETCH:std::cell::RefCell<[u64;14]>=const{std::cell::RefCell::new([0;14])};
}
pub struct FetchTimer(usize,std::time::Instant);
impl FetchTimer {
    pub fn new(i:usize)->Self{Self(i,std::time::Instant::now())}
}
impl Drop for FetchTimer {
    fn drop(&mut self){FETCH.with_borrow_mut(|p|p[self.0]+=self.1.elapsed().as_nanos() as u64);}
}
""")
edit('lucene-codecs/src/compression.rs', [
    ('if lz4::decompress_slice(input, dict_length, buffer, 0)? != dict_length {',
     '''crate::stored_fields::FETCH.with_borrow_mut(|p|p[8]+=dict_length as u64);
            if lz4::decompress_slice(input, dict_length, buffer, 0)? != dict_length {'''),
    ('lz4::decompress_slice(input, want, buffer, dict_length)?;',
     '''let decoded=lz4::decompress_slice(input, want, buffer, dict_length)?;
                    crate::stored_fields::FETCH.with_borrow_mut(|p|p[8]+=decoded.saturating_sub(dict_length) as u64);'''),
    ('if lz4::decompress_slice(input, original_length, out, start)? != end {',
     '''crate::stored_fields::FETCH.with_borrow_mut(|p|p[8]+=original_length as u64);
            if lz4::decompress_slice(input, original_length, out, start)? != end {'''),
    ('            dict_ready = true;', '''            crate::stored_fields::FETCH.with_borrow_mut(|p|p[8]+=n as u64);
            dict_ready = true;'''),
    ('            zstd_frame(frame, d, this_len, out)?;', '''            crate::stored_fields::FETCH.with_borrow_mut(|p|p[8]+=this_len as u64);
            zstd_frame(frame, d, this_len, out)?;''')
])
edit('lucene-ffi/src/jvm_fetch.rs', [
    ('        let reader = handle!(handle, "ffi_jvm_reader_documents")?;', '''        use lucene_codecs::stored_fields::{FETCH, FetchTimer};
        let clock=std::time::Instant::now();
        let lookup=FetchTimer::new(9);
        let reader = handle!(handle, "ffi_jvm_reader_documents")?;
        drop(lookup);'''),
    ('                let end = self.used.saturating_add(src.len());', '''                let _timer=FetchTimer::new(10);
                let end = self.used.saturating_add(src.len());'''),
    ('        dst[..4].write_copy_of_slice(&frames.to_le_bytes());', '''        dst[..4].write_copy_of_slice(&frames.to_le_bytes());
        FETCH.with_borrow_mut(|p|{
            p[11]+=clock.elapsed().as_nanos() as u64;
            p[12]+=frames as u64;
            p[13]+=1;
            if p[12]>=100000 {
                eprintln!("FETCH {:?}",p);
                *p=[0;14];
            }
        });''')
])
