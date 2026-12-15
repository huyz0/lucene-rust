"""Instrument a disposable staged checkout only. Restore sources even when compilation fails."""
from pathlib import Path
import re, json, subprocess, shutil
root = Path('/tmp/hot')
assert Path.cwd() == root / 'repo'
src = Path('crates/lucene-ffi/src')
subprocess.run(['gcc','-O2','-std=c11','-D_POSIX_C_SOURCE=200809L','-fPIC','-c','../probe.c','-o','../probe.o'],check=True)
names = ['unscoped']
original = {}
def enter(m):
    name=m[1]
    names.append(name)
    dump = '\n    crate::prof::dump();' if name == 'ffi_memory_stats' else ''
    return m[0] + dump + '\n    let _profile = crate::prof::Guard::new('+str(len(names)-1)+');'
try:
    for p in sorted(src.rglob('*.rs')):
        data = p.read_bytes()
        body = data.decode()
        if p == src/'lib.rs':
            for needle, call, count in [
                ('lucene_util::memory::on_alloc(layout.size());','prof::alloc(layout.size());',2),
                ('if new_size >= layout.size() {','prof::alloc(new_size);',1),
            ]:
                assert body.count(needle) == count
                body = body.replace(needle,call+'\n            '+needle)
            body += """
mod prof {
    unsafe extern "C" {
        fn attr_enter(id: u32);
        fn attr_exit();
        fn attr_alloc(n: usize);
        fn attr_dump();
    }
    pub struct Guard;
    impl Guard {
        pub fn new(id:u32) -> Self {
            // SAFETY: profiler IDs are checked against the counter table by the builder.
            unsafe { attr_enter(id); }
            Self
        }
    }
    impl Drop for Guard {
        fn drop(&mut self) {
            // SAFETY: one TLS exit for each guard constructed on this thread.
            unsafe { attr_exit(); }
        }
    }
    pub fn alloc(n:usize) {
        // SAFETY: allocation-free value counter, no pointer arguments.
        unsafe { attr_alloc(n); }
    }
    pub fn dump() {
        // SAFETY: snapshots atomic counters into a process-local output file.
        unsafe { attr_dump(); }
    }
}
"""
        body = re.sub(r'(?m)^pub (?:unsafe )?extern "C" fn (ffi_\w+)\([^{};]*\)[^{;]*\{',enter,body)
        if body.encode() != data:
            original[p]=data
            p.write_text(body)
    assert 50 < len(names) < 512 and 'ffi_jvm_reader_documents' in names and 'ffi_memory_stats' in names
    (root/'symbols.json').write_text(json.dumps(names))
    subprocess.run(['cargo','rustc','--locked','--release','-p','lucene-ffi','--no-default-features',
                    '--features','crypto,mimalloc','--lib','--','-Clink-arg=/tmp/hot/probe.o',
                    '-Clink-arg=-Wl,--wrap=memcpy','-Clink-arg=-Wl,--wrap=memmove'],check=True)
    shutil.copyfile('target/release/liblucene_ffi.so',root/'probe32.so')
finally:
    for path, data in original.items():
        path.write_bytes(data)
