"""Compile an isolated fetch variant into the stopped repo-sec template only."""
from pathlib import Path
import subprocess
import sys

root = Path('repo/opensearch-plugin/src/main/java/org/lucenerust/opensearch')
name = 'NativeDocumentBatch.java'
src = (root/name).read_text()
mode, = sys.argv[1:]
assert mode in ('direct-buffer', 'visitor', 'combined', 'baseline')
if mode in ('direct-buffer', 'combined'):
    a = src.index('            if (buffer == null || buffer.capacity() < used)')
    b = src.index('            offset = Integer.BYTES;', a)
    src = src[:a] + src[b:]
    src = src.replace('MemorySegment bytes = scratch.alloc(FETCH_BATCH_BYTES);', '''
            if (buffer == null) {
                buffer = ByteBuffer.allocateDirect(FETCH_BATCH_BYTES).order(ByteOrder.LITTLE_ENDIAN);
            }
            MemorySegment bytes = MemorySegment.ofBuffer(buffer.clear());''')
    assert 'allocateDirect' in src and 'buffer.array()' not in src
out = Path('overlay-' + mode)
out.mkdir(exist_ok=True)
(out/name).write_text(src)
reader = 'NativeStoredFieldsReader.java'
code = (root/reader).read_text()
if mode in ('visitor', 'combined'):
    marker = '    private static StoredFieldDataInput binary('
    code = code.replace(marker, '''    // Only specialize Lucene's default copy to an owned byte array.
    // A wrapper overriding the streaming overload still gets the original path.
    private static final ClassValue<Boolean> COPIES = new ClassValue<>() {
        protected Boolean computeValue(Class<?> type) {
            try {
                return type.getMethod("binaryField", org.apache.lucene.index.FieldInfo.class,
                    StoredFieldDataInput.class).getDeclaringClass() == StoredFieldVisitor.class;
            } catch (ReflectiveOperationException | SecurityException e) {
                return false;
            }
        }
    };

''' + marker)
    original = 'visitor.binaryField(fi, binary(b, b.position(), len));'
    assert code.count(original) == 1 and 'ClassValue<Boolean> COPIES' in code
    code = code.replace(original, '''if (COPIES.get(visitor.getClass())) {
                            byte[] owned = new byte[len];
                            b.get(b.position(), owned, 0, len);
                            visitor.binaryField(fi, owned);
                        } else {
                            visitor.binaryField(fi, binary(b, b.position(), len));
                        }''')
(out/reader).write_text(code)
subprocess.run(['javac','-proc:none','-cp','repo-classes:lib/*:shared/*','-d',str(out),str(out/name),str(out/reader)],check=True)
jar, = Path('repo-sec/plugins/accelerated-search').glob('lucene-rust-*.jar')
subprocess.run(['jar','uf',str(jar),'-C',str(out),'org'],check=True)
