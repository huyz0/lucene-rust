"""Build temporary batch-output variants in a disposable, isolated sbx checkout.
Run from the checkout root after building the unchanged library. Restores both sources.
"""
from pathlib import Path
import subprocess, shutil, sys

def replace(s, a, b):
    assert s.count(a)==1, a
    return s.replace(a,b)

def engine(s):
    start = s.index('    const WHAT:', s.index('pub fn document_blob_reusing('))
    end = s.index('/// Segment ', start)
    body = s[start:end]
    body = replace(body, '    out.clear();\n','')
    body = replace(body, '    out[..4].copy_from_slice(&count.to_le_bytes());','    out.patch(count);')
    s = s[:start] + '''    out.clear();
    encode_document(h,segment,doc,out)
}

pub trait Output {
    fn extend_from_slice(&mut self, src:&[u8]);
    fn push(&mut self, b:u8) { self.extend_from_slice(&[b]); }
    fn reserve(&mut self, _n:usize) {}
    fn patch(&mut self,n:i32);
}
impl Output for Vec<u8> {
    fn extend_from_slice(&mut self,src:&[u8]) { Vec::extend_from_slice(self,src); }
    fn push(&mut self,b:u8) { Vec::push(self,b); }
    fn reserve(&mut self,n:usize){Vec::reserve(self,n);}
    fn patch(&mut self,n:i32){self[..4].copy_from_slice(&n.to_le_bytes());}
}

pub fn encode_document<T:Output>(h:&JvmReaderHandle,segment:i32,doc:i32,mut out:T)->Result<T,Status>{
''' + body + s[end:]
    s=replace(s,'pub struct Blob {\n    pub out: Vec<u8>,','pub struct Blob<T=Vec<u8>> {\n    pub out: T,')
    s=replace(s,'impl Blob {','impl<T:Output> Blob<T> {')
    return replace(s,'impl StoredFieldVisitor for Blob {','impl<T:Output> StoredFieldVisitor for Blob<T> {')

def bridge(s):
    start=s.index('        let mut blob = Vec::new();',s.index('fn ffi_jvm_reader_documents('))
    end=s.index('        Ok(())',start)
    return s[:start]+'''        use std::mem::MaybeUninit;
        struct Sink<'a> { bytes:&'a mut [MaybeUninit<u8>], used:usize }
        impl lucene_engine::fetch::Output for Sink<'_> {
            fn extend_from_slice(&mut self,src:&[u8]) {
                let end=self.used.saturating_add(src.len());
                if let Some(dst)=self.bytes.get_mut(self.used..end) {
                    for (d,v) in dst.iter_mut().zip(src){d.write(*v);}
                }
                self.used=end;
            }
            fn patch(&mut self,n:i32) {
                if let Some(dst)=self.bytes.get_mut(..4){
                    for (d,v) in dst.iter_mut().zip(n.to_le_bytes()){d.write(v);}
                }
            }
        }
        // SAFETY: existing caller contract guarantees cap exclusive bytes, with no
        // overlap with docs. The output can be uninitialised until each frame commits.
        let dst=unsafe{std::slice::from_raw_parts_mut(out.cast::<MaybeUninit<u8>>(),cap)};
        let mut at=4usize;
        let mut frames=0u32;
        for &doc in docs {
            lucene_util::memory::checkpoint().map_err(|e|lucene_engine::memory::exceeded(&e))?;
            if cap.saturating_sub(at)<8 { break; }
            let (size,bytes)=dst[at..].split_at_mut(4);
            let sink=lucene_engine::fetch::encode_document(&reader,segment,doc,Sink{bytes,used:0})?;
            if sink.used>sink.bytes.len() {break;}
            let len=u32::try_from(sink.used).map_err(|_|FfiStatus::InvalidArgument)?;
            for(d,v) in size.iter_mut().zip(len.to_le_bytes()){d.write(v);}
            at=at.saturating_add(4).saturating_add(sink.used);
            frames=frames.saturating_add(1);
        }
        for (d,v) in dst[..4].iter_mut().zip(frames.to_le_bytes()){d.write(v);}
'''+s[end:]

if __name__ == '__main__':
    if Path.cwd()!=Path('/tmp/hot/repo'):
        sys.exit("use an isolated sbx checkout at /tmp/hot/repo")
    sources=[Path('crates/lucene-engine/src/fetch.rs'),Path('crates/lucene-ffi/src/jvm_fetch.rs')]
    original=[p.read_bytes() for p in sources]
    try:
        for p,src,change in zip(sources,original,[engine,bridge]):
            p.write_text(change(src.decode().replace('\r\n','\n')))
        args=['--release','--locked','-p','lucene-ffi','--no-default-features','--features','crypto,mimalloc']
        subprocess.run(['cargo','build',*args],check=True)
        shutil.copyfile('target/release/liblucene_ffi.so','../sink28.so')
        subprocess.run([sys.executable,'benchmarks/native-node/distributed_probe.py','../sinkalloc28.so'],check=True)
    finally:
        for p,src in zip(sources,original):
            p.write_bytes(src)
