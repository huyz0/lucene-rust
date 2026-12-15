"""Prepare an experiment overlay. Pass the Java package directory and a scratch output directory."""
from pathlib import Path
import sys
src,dest=map(Path,sys.argv[1:])
assert src.resolve()!=dest.resolve()
dest.mkdir(exist_ok=True)

def change(s,a,b):
    assert s.count(a)==1,a
    return s.replace(a,b)

s=(src/'NativeDocumentBatch.java').read_text()
s=change(s,'    private boolean charged;', '''    private boolean charged;
    private static final boolean DIRECT = Boolean.getBoolean("bench.borrow");
    private java.lang.foreign.Arena arena;
    private MemorySegment page;
    private ByteBuffer view;''')
s=change(s,'        CURRENT.remove();','''        NativeDocumentBatch current = CURRENT.get();
        CURRENT.remove();
        if (current != null && current.arena != null) {
            current.arena.close();
        }''')
s=change(s,'ByteBuffer buffer = BUFFER.get().clear();','ByteBuffer buffer = (DIRECT ? view : BUFFER.get()).clear();')
s=change(s,'            MemorySegment bytes = scratch.alloc(FETCH_BATCH_BYTES);','''            if (DIRECT && page == null) {
                arena = java.lang.foreign.Arena.ofConfined();
                page = arena.allocate(FETCH_BATCH_BYTES);
                view = page.asByteBuffer().order(ByteOrder.LITTLE_ENDIAN);
            }
            MemorySegment bytes = DIRECT ? page : scratch.alloc(FETCH_BATCH_BYTES);''')
s=change(s,'            MemorySegment.copy(bytes, ValueLayout.JAVA_BYTE, 0, BUFFER.get().array(), 0, used);',
         '            if (!DIRECT) MemorySegment.copy(bytes, ValueLayout.JAVA_BYTE, 0, BUFFER.get().array(), 0, used);')
(dest/'NativeDocumentBatch.java').write_text(s)

s=(src/'NativeHits.java').read_text()
s=change(s,'    private String searchSorted(','''    private static final class Output {
        final int[] docs = new int[256];
        final long[] values = new long[256];
        final long[] counts = new long[5];
        boolean busy;
    }
    private static final ThreadLocal<Output> OUTPUT = ThreadLocal.withInitial(Output::new);
    private static final boolean REUSE = Boolean.getBoolean("bench.reuse");

    private String searchSorted(''')
a=s.index('        int[] docs = new int[numDocs];',s.index('    private String searchSorted('))
b=s.index('        TotalHits total =',a)
original=s[a:b]
assert original.count('NativeSearch.searchSorted(')==1
s=s[:a]+'''        Output slot = REUSE && fields.length == 1 && numDocs == 256 ? OUTPUT.get() : null;
        if (slot != null && slot.busy) slot = null;
        if (slot != null) slot.busy = true;
        int n;
        FieldDoc[] hits;
        long[] counts;
        try {
            int[] docs = slot == null ? new int[numDocs] : slot.docs;
            long[] values = slot == null ? new long[numDocs * fields.length] : slot.values;
            long[] result = slot == null ? new long[5] : slot.counts;
            byte[][] terms = new byte[1][];
            int rc = NativeSearch.searchSorted(handle, blob, sortBlob, numDocs, countLimit, docs, values, result, terms);
            if (rc != NativeBridge.OK) {
                NativeMemory.check(rc);
                stats.nativeError();
                return FallbackReason.ACCELERATED_ERROR.key();
            }
            n = (int) result[0];
            hits = SortEncoder.hits(fields, n, docs, values, terms[0]);
            counts = slot == null ? result : result.clone();
        } finally {
            if (slot != null) slot.busy = false;
        }
''' +s[b:]
(dest/'NativeHits.java').write_text(s)
