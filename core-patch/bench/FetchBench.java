package org.lucenerust.opensearch;

import java.nio.file.*;
import java.util.*;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.store.*;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.codecs.StoredFieldsReader;
import org.opensearch.index.fieldvisitor.FieldsVisitor;
import org.opensearch.index.mapper.Uid;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.common.xcontent.XContentHelper;
import org.opensearch.common.xcontent.XContentFactory;
import org.opensearch.core.xcontent.ToXContent;
import org.opensearch.core.xcontent.XContentBuilder;

/**
 * Isolated fetch harness: FetchPhase.loadStoredFields as OpenSearch runs it (FieldsVisitor(true),
 * reset, document, postProcess), 100 hits per request, stock Lucene reader vs the plugin's
 * NativeStoredFieldsReader. Args: build <dir> <docs> <docBytes> | run <dir> <variant> <shape> <seconds> [response]
 */
public class FetchBench {
    static long sink;

    public static void main(String[] a) throws Exception {
        if (a[0].equals("build")) { build(Path.of(a[1]), Integer.parseInt(a[2]), Integer.parseInt(a[3])); return; }
        Path dir = Path.of(a[1]);
        String[] variants = a[2].split(",");
        String shape = a[3];
        int rounds = Integer.parseInt(a[4]);
        double cell = Double.parseDouble(a[5]);
        boolean response = a.length > 6 && a[6].equals("response");
        int hits = Integer.getInteger("hits", 100);
        NativeLibrary.load(Path.of("."));
        try (Directory d = FSDirectory.open(dir); DirectoryReader raw = DirectoryReader.open(d)) {
            NativeReaders readers = new NativeReaders();
            long h = readers.acquire(raw).handle();
            if (h <= 0) throw new IllegalStateException("no native handle");
            HANDLE = h;
            ID_FIELD = raw.leaves().get(0).reader().getFieldInfos().fieldInfo("_id").number;
            SOURCE_FIELD = raw.leaves().get(0).reader().getFieldInfos().fieldInfo("_source").number;
            DirectoryReader wrapped = NativeStoredFieldsReader.wrap(raw, readers, new SearchStats(), () -> true);
            int max = raw.maxDoc();
            Random rnd = new Random(42);
            int[][] reqs = new int[4096][];
            for (int r = 0; r < reqs.length; r++) {
                int[] docs = new int[hits];
                if (shape.equals("hot")) {
                    for (int i = 0; i < hits; i++) docs[i] = i;
                } else if (shape.equals("page")) {
                    int start = rnd.nextInt(max - hits);
                    for (int i = 0; i < hits; i++) docs[i] = start + i;
                } else {
                    TreeSet<Integer> s = new TreeSet<>();
                    while (s.size() < hits) s.add(rnd.nextInt(max));
                    int i = 0; for (int x : s) docs[i++] = x;
                }
                reqs[r] = docs;
            }
            FieldsVisitor fv = new FieldsVisitor(true);
            BytesReference[] sources = new BytesReference[hits];
            String[] ids = new String[hits];
            Integer count = Integer.getInteger("count");
            if (count != null) {
                // Instruction counting: one variant, `warm` requests, then exactly `count`
                // requests. Run under `perf stat` at two counts; the difference is the per-request cost.
                String v = variants[0];
                NativeSource.enabled = v.startsWith("nativesrc");
                RELEASE = !v.equals("nativesrc-norelease");
                String base = v.equals("stock") || v.startsWith("core") ? v : "plugin";
                DirectoryReader reader = base.equals("stock") ? raw : wrapped;
                int warm = Integer.getInteger("warm", 100_000);
                int r = 0;
                for (int i = 0; i < warm; i++) request(reader, base, reqs[r++ & 4095], fv, sources, ids, response);
                for (int i = 0; i < count; i++) request(reader, base, reqs[r++ & 4095], fv, sources, ids, response);
                System.out.println("RESULT count variant=" + v + " requests=" + count + " sink " + (sink & 0xff));
                return;
            }
            double[][] res = new double[variants.length][rounds];
            int r = 0;
            for (int round = -2; round < rounds; round++) {
                for (int vi = 0; vi < variants.length; vi++) {
                    String v = variants[vi];
                    NativeSource.enabled = v.startsWith("nativesrc");
                    RELEASE = !v.equals("nativesrc-norelease");
                    String base = v.equals("stock") || v.startsWith("core") ? v : "plugin";
                    DirectoryReader reader = base.equals("stock") ? raw : wrapped;
                    long t0 = System.nanoTime(), end = t0 + (long) (cell * 1e9), now;
                    int n = 0;
                    while ((now = System.nanoTime()) < end) {
                        request(reader, base, reqs[r++ & 4095], fv, sources, ids, response);
                        n++;
                    }
                    if (round >= 0) res[vi][round] = (now - t0) / (double) (n * (long) hits);
                }
            }
            for (int vi = 0; vi < variants.length; vi++) {
                double[] x = res[vi].clone();
                Arrays.sort(x);
                System.out.printf(Locale.ROOT, "RESULT variant=%s shape=%s response=%s median_ns_per_doc=%.0f p25=%.0f p75=%.0f%n",
                    variants[vi], shape, response, x[x.length / 2], x[x.length / 4], x[(3 * x.length) / 4]);
            }
            System.out.println("sink " + (sink & 0xff) + " mapped=" + NativeSource.mapped() + " pooled=" + NativeSource.pooled()
                + " leaked=" + NativeSource.leaked() + " stale=" + NativeSource.stale());
        }
    }

    static final class H { static final java.lang.invoke.MethodHandle CRIT = NativeCall.bindCritical("ffi_jvm_reader_documents",
        java.lang.foreign.FunctionDescriptor.of(java.lang.foreign.ValueLayout.JAVA_INT, java.lang.foreign.ValueLayout.JAVA_LONG,
            java.lang.foreign.ValueLayout.JAVA_INT, java.lang.foreign.ValueLayout.ADDRESS, java.lang.foreign.ValueLayout.JAVA_LONG,
            java.lang.foreign.ValueLayout.JAVA_INT, java.lang.foreign.ValueLayout.ADDRESS, java.lang.foreign.ValueLayout.JAVA_LONG));
    static final java.lang.invoke.MethodHandle PLAIN = NativeCall.bind("ffi_jvm_reader_documents",
        java.lang.foreign.FunctionDescriptor.of(java.lang.foreign.ValueLayout.JAVA_INT, java.lang.foreign.ValueLayout.JAVA_LONG,
            java.lang.foreign.ValueLayout.JAVA_INT, java.lang.foreign.ValueLayout.ADDRESS, java.lang.foreign.ValueLayout.JAVA_LONG,
            java.lang.foreign.ValueLayout.JAVA_INT, java.lang.foreign.ValueLayout.ADDRESS, java.lang.foreign.ValueLayout.JAVA_LONG)); }
    static final org.opensearch.common.util.BigArrays BIG = new org.opensearch.common.util.BigArrays(
        new org.opensearch.common.util.PageCacheRecycler(org.opensearch.common.settings.Settings.EMPTY), null, "request");
    static long HANDLE;
    static int ID_FIELD, SOURCE_FIELD;
    static java.lang.foreign.MemorySegment[] nativeSources = new java.lang.foreign.MemorySegment[4096];

    /**
     * What FetchPhase would do with a core hook that hands the page to the reader: one native call per 32 hits
     * writes the frames, Java takes _id and _source out of them with no StoredFieldVisitor. heap=true: frames
     * written straight into a fresh heap array (critical downcall), sources are BytesArray slices of it.
     * heap=false: frames stay in native memory for the request, the response copies from there.
     */
    static void core(int[] docs, BytesReference[] sources, String[] ids, boolean heap, java.lang.foreign.Arena arena) throws Throwable {
        NativeSearch.prefetchDocuments(HANDLE, 0, docs, 0, docs.length);
        java.lang.foreign.MemorySegment idseg = java.lang.foreign.MemorySegment.ofArray(docs);
        int at = 0;
        while (at < docs.length) {
            int count = Math.min(32, docs.length - at);
            java.lang.foreign.MemorySegment out;
            byte[] arr = null;
            int rc;
            if (heap) {
                arr = new byte[65536];
                out = java.lang.foreign.MemorySegment.ofArray(arr);
                rc = (int) H.CRIT.invokeExact(HANDLE, 0, idseg.asSlice(at * 4L, count * 4L), (long) count, 0, out, 65536L);
            } else {
                out = arena.allocate(65536, 16);
                java.lang.foreign.MemorySegment d = arena.allocate(count * 4L, 4);
                java.lang.foreign.MemorySegment.copy(docs, at, d, java.lang.foreign.ValueLayout.JAVA_INT, 0, count);
                rc = (int) H.PLAIN.invokeExact(HANDLE, 0, d, (long) count, 0, out, 65536L);
            }
            if (rc != 0) throw new IllegalStateException("rc " + rc);
            java.nio.ByteBuffer b = (heap ? java.nio.ByteBuffer.wrap(arr) : out.asByteBuffer()).order(java.nio.ByteOrder.LITTLE_ENDIAN);
            int frames = b.getInt(0);
            if (frames <= 0) throw new IllegalStateException("frames " + frames);
            int pos = 4;
            for (int f = 0; f < frames; f++) {
                int flen = b.getInt(pos);
                int p = pos + 4;
                int nf = b.getInt(p); p += 4;
                int hit = at + f;
                for (int k = 0; k < nf; k++) {
                    int num = b.getInt(p); byte type = b.get(p + 4); p += 5;
                    int len;
                    switch (type) {
                        case 0, 1 -> { len = b.getInt(p); p += 4; }
                        case 2, 4 -> len = 4;
                        case 3, 5 -> len = 8;
                        default -> throw new IllegalStateException("type " + type);
                    }
                    if (num == ID_FIELD) {
                        if (heap) ids[hit] = Uid.decodeId(arr, p, len);
                        else { byte[] tmp = new byte[len]; b.get(p, tmp, 0, len); ids[hit] = Uid.decodeId(tmp, 0, len); }
                    } else if (num == SOURCE_FIELD) {
                        if (heap) sources[hit] = new org.opensearch.core.common.bytes.BytesArray(arr, p, len);
                        else { sources[hit] = null; nativeSources[hit] = out.asSlice(p, len); }
                    }
                    p += len;
                }
                pos += 4 + flen;
            }
            at += frames;
        }
    }

    static void request(DirectoryReader reader, String variant, int[] docs, FieldsVisitor fv, BytesReference[] sources, String[] ids,
                        boolean response) throws Exception {
        LeafReaderContext ctx = reader.leaves().get(0);
        LeafReader leaf = ctx.reader();
        if (variant.startsWith("core")) {
            boolean heap = variant.equals("core");
            try (java.lang.foreign.Arena arena = heap ? null : java.lang.foreign.Arena.ofConfined()) {
                try { core(docs, sources, ids, heap, arena); } catch (Throwable t) { throw new RuntimeException(t); }
                finish(docs, sources, ids, response);
            }
            return;
        }
        boolean plugin = !variant.equals("stock");
        boolean seq = docs[docs.length - 1] - docs[0] == docs.length - 1;
        if (plugin) {
            NativeStoredFieldsReader.fetchStarted(false, false);
            NativeStoredFieldsReader.prefetch(reader, docs, 0, docs.length, () -> false);
        }
        try {
            StoredFields sf;
            if (seq && leaf instanceof org.opensearch.common.lucene.index.SequentialStoredFieldsLeafReader l) {
                StoredFieldsReader s = l.getSequentialStoredFieldsReader();
                for (int i = 0; i < docs.length; i++) {
                    fv.reset();
                    s.document(docs[i], fv);
                    fv.postProcess(n -> null);
                    ids[i] = fv.id(); sources[i] = fv.source();
                }
            } else {
                StoredFields s = seq && leaf instanceof CodecReader cr ? cr.getFieldsReader().getMergeInstance() : leaf.storedFields();
                for (int i = 0; i < docs.length; i++) {
                    fv.reset();
                    s.document(docs[i], fv);
                    fv.postProcess(n -> null);
                    ids[i] = fv.id(); sources[i] = fv.source();
                }
            }
        } finally {
            if (plugin) NativeStoredFieldsReader.fetchEnded();
        }
        finish(docs, sources, ids, response);
        if (plugin && RELEASE) {
            // What the core does once the response holding these hits is written.
            for (int i = 0; i < docs.length; i++) NativeSource.release(sources[i]);
        }
    }

    static boolean RELEASE = true;

    static void finish(int[] docs, BytesReference[] sources, String[] ids, boolean response) throws java.io.IOException {
        if (response) {
            XContentBuilder b = new XContentBuilder(org.opensearch.common.xcontent.XContentType.JSON.xContent(), new org.opensearch.common.io.stream.BytesStreamOutput());
            b.startArray();
            for (int i = 0; i < docs.length; i++) {
                b.startObject().field("_id", ids[i]);
                if (sources[i] != null) XContentHelper.writeRawField("_source", sources[i], b, ToXContent.EMPTY_PARAMS);
                else b.rawField("_source", newStream(nativeSources[i]));
                b.endObject();
            }
            b.endArray();
            sink += BytesReference.bytes(b).length();
        } else {
            for (int i = 0; i < docs.length; i++) sink += (sources[i] != null ? sources[i].length() : nativeSources[i].byteSize()) + ids[i].length();
        }
    }

    static java.io.InputStream newStream(java.lang.foreign.MemorySegment seg) {
        java.nio.ByteBuffer bb = seg.asByteBuffer();
        return new java.io.InputStream() {
            public int read() { return bb.hasRemaining() ? bb.get() & 0xff : -1; }
            public boolean markSupported() { return true; }
            public void mark(int limit) { bb.mark(); }
            public void reset() { bb.reset(); }
            public int read(byte[] dst, int off, int len) {
                if (!bb.hasRemaining()) return -1;
                int n = Math.min(len, bb.remaining()); bb.get(dst, off, n); return n;
            }
        };
    }

    static void build(Path dir, int n, int bytes) throws Exception {
        Random rnd = new Random(7);
        String[] words = new String[300];
        for (int i = 0; i < words.length; i++) {
            StringBuilder w = new StringBuilder();
            int len = 3 + rnd.nextInt(8);
            for (int j = 0; j < len; j++) w.append((char) ('a' + rnd.nextInt(26)));
            words[i] = w.toString();
        }
        IndexWriterConfig c = new IndexWriterConfig();
        c.setRAMBufferSizeMB(256); c.setUseCompoundFile(false); ((TieredMergePolicy) c.getMergePolicy()).setNoCFSRatio(0.0);
        try (Directory d = FSDirectory.open(dir); IndexWriter w = new IndexWriter(d, c)) {
            for (int i = 0; i < n; i++) {
                StringBuilder s = new StringBuilder("{\"@timestamp\":\"2026-12-16T09:").append(i % 60).append(":00Z\",\"host\":\"h")
                    .append(rnd.nextInt(500)).append("\",\"status\":").append(200 + rnd.nextInt(5)).append(",\"message\":\"");
                while (s.length() < bytes - 2) s.append(words[rnd.nextInt(words.length)]).append(' ');
                s.setLength(bytes - 2);
                s.append("\"}");
                Document doc = new Document();
                String id = Base64.getUrlEncoder().withoutPadding().encodeToString(Arrays.copyOf(longBytes(rnd.nextLong(), i), 15));
                BytesRef idb = Uid.encodeId(id);
                doc.add(new StoredField("_id", idb));
                doc.add(new StoredField("_source", new BytesRef(s.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8))));
                w.addDocument(doc);
            }
            w.forceMerge(1);
        }
    }

    static byte[] longBytes(long x, int i) {
        byte[] b = new byte[15];
        for (int k = 0; k < 8; k++) b[k] = (byte) (x >>> (8 * k));
        for (int k = 0; k < 4; k++) b[8 + k] = (byte) (i >>> (8 * k));
        return b;
    }
}
