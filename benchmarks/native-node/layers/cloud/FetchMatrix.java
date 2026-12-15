package org.lucenerust.opensearch;

import bench.Meter;
import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Set;
import java.util.SplittableRandom;
import java.util.stream.IntStream;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.index.*;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.BytesRef;

/** Isolated stored-field replay. The secured node separately checks OpenSearch semantics. */
public final class FetchMatrix {
    private static final int N = 2048;

    static byte[] value(int id, int size) {
        byte[] bytes = new byte[size];
        new SplittableRandom(id).nextBytes(bytes);
        return bytes;
    }

    static void create(Path path, int size, int segments) throws Exception {
        try (var dir = FSDirectory.open(path);
             var writer = new IndexWriter(dir, new IndexWriterConfig().setOpenMode(IndexWriterConfig.OpenMode.CREATE)
                 .setMergePolicy(NoMergePolicy.INSTANCE).setRAMBufferSizeMB(256))) {
            for (int i = 0; i < N; ++i) {
                var doc = new Document();
                doc.add(new StoredField("_id", new BytesRef(Integer.toString(i))));
                doc.add(new StoredField("_source", value(i, size)));
                writer.addDocument(doc);
                if ((i + 1) % (N / segments) == 0) writer.flush();
            }
        }
    }

    static int[] ids(String pattern, int hits) {
        return IntStream.range(0, hits).map(i -> switch (pattern) {
            case "sequential" -> i;
            case "scattered" -> (i * 787) % N;
            case "clustered" -> (i / 8) * 16 + i % 8;
            default -> throw new IllegalArgumentException(pattern);
        }).toArray();
    }

    public static void main(String[] args) throws Exception {
        Path root = Path.of(args[0]);
        if (args[1].equals("create")) {
            for (int bytes : new int[]{256,1024,4096,16384,65536}) {
                for (int segments : new int[]{1,8,32}) create(root.resolve(bytes + "-" + segments), bytes, segments);
            }
            return;
        }
        NativeLibrary.load(Path.of("repo-sec/plugins/accelerated-search").toAbsolutePath());
        try (var in = new BufferedReader(new InputStreamReader(System.in))) {
            String line;
            while ((line = in.readLine()) != null) {
                String[] cell = line.split(" ");
                int size = Integer.parseInt(cell[0]), segments = Integer.parseInt(cell[1]);
                int[] docs = ids(cell[2], Integer.parseInt(cell[3]));
                int[] sorted = docs.clone();
                Arrays.sort(sorted);
                boolean lazy = cell[4].equals("id");
                var fields = lazy ? Set.of("_id") : Set.of("_source", "_id");
                var stats = new SearchStats();
                var readers = new NativeReaders();
                try (var dir = FSDirectory.open(root.resolve(size + "-" + segments));
                     var reader = DirectoryReader.open(dir);
                     var wrapped = NativeStoredFieldsReader.wrap(reader, readers, stats, () -> true)) {
                    // Closing the wrapping reader also closes its delegate.
                    if (reader.leaves().size() != segments || readers.acquire(reader).handle() <= 0) throw new AssertionError();
                    var row = Meter.measure(Integer.parseInt(cell[5]), Integer.parseInt(cell[6]), slot -> new Meter.Op() {
                        final StoredFields stored = wrapped.storedFields();
                        boolean checked;

                        public void request() throws Exception {
                            NativeStoredFieldsReader.fetchStarted(false);
                            try {
                                NativeStoredFieldsReader.prefetch(wrapped, docs, 0, docs.length, () -> false);
                                if (lazy && NativeDocumentBatch.LAZY) NativeDocumentBatch.lazySource();
                                for (int id : sorted) {
                                    Document doc = stored.document(id, fields);
                                    var source = doc.getBinaryValue("_source");
                                    if (lazy ? source != null : source.length != size) throw new AssertionError();
                                    if (!checked && (!new BytesRef(Integer.toString(id)).equals(doc.getBinaryValue("_id"))
                                        || (!lazy && !new BytesRef(value(id, size)).equals(source)))) throw new AssertionError(id);
                                }
                                checked = true;
                            } finally {
                                NativeStoredFieldsReader.fetchEnded();
                            }
                        }
                    }, r -> r);
                    if (stats.fetchCount() != Long.parseLong(row.split(",")[7]) * docs.length) throw new AssertionError("fallback");
                    System.out.println("ROW " + row);
                }
            }
        }
    }
}
