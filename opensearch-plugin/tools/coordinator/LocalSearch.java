import com.fasterxml.jackson.core.JsonFactory;
import com.fasterxml.jackson.core.JsonParser;
import com.fasterxml.jackson.core.JsonToken;
import java.io.BufferedOutputStream;
import java.io.OutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.LongPoint;
import org.apache.lucene.document.NumericDocValuesField;
import org.apache.lucene.document.TextField;
import org.apache.lucene.search.Query;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.document.StringField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.StoredFieldVisitor;
import org.apache.lucene.index.StoredFields;
import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.search.TotalHits;
import org.apache.lucene.store.FSDirectory;

/** Sequential, warm local shards. Generate once and open exactly these files in both runners. */
public class LocalSearch {
    private static volatile Object sink;
    private static final JsonFactory JSON = new JsonFactory();
    record Request(TermQuery query, int from, int size) {}

    static void require(boolean ok) throws IOException {
        if (!ok) throw new IOException("unsupported fixture request");
    }

    static Request parse(byte[] body) throws IOException {
        return parse(body, 107, 100);
    }

    static Request parse(byte[] body, int limit, int maxSize) throws IOException {
        try (JsonParser p = JSON.createParser(body)) {
            require(p.nextToken() == JsonToken.START_OBJECT);
            int from = 0, size = 10;
            boolean seenFrom = false, seenSize = false;
            TermQuery query = null;
            while (p.nextToken() != JsonToken.END_OBJECT) {
                require(p.currentToken() == JsonToken.FIELD_NAME);
                switch (p.currentName()) {
                    case "size" -> {
                        require(!seenSize && p.nextToken() == JsonToken.VALUE_NUMBER_INT);
                        size = p.getIntValue();
                        seenSize = true;
                    }
                    case "from" -> {
                        require(!seenFrom && p.nextToken() == JsonToken.VALUE_NUMBER_INT);
                        from = p.getIntValue();
                        seenFrom = true;
                    }
                    case "query" -> {
                        require(query == null && p.nextToken() == JsonToken.START_OBJECT);
                        require("term".equals(p.nextFieldName()) && p.nextToken() == JsonToken.START_OBJECT);
                        require("bucket".equals(p.nextFieldName()) && p.nextToken() == JsonToken.VALUE_STRING);
                        Term term = new Term("bucket", p.getText());
                        require(term.bytes().length <= 256);
                        query = new TermQuery(term);
                        require(p.nextToken() == JsonToken.END_OBJECT && p.nextToken() == JsonToken.END_OBJECT);
                    }
                    default -> throw new IOException("unsupported request field");
                }
            }
            require(query != null && p.nextToken() == null && size > 0 && size <= maxSize && from >= 0 && from <= limit - size);
            return new Request(query, from, size);
        }
    }

    static byte[][] bodies(Path root, int k, int from) throws IOException {
        byte[][] requests = new byte[9][];
        for (int i = 0; i <= 8; i++) {
            requests[i] = Files.readAllBytes(root.resolve("request-" + k + "-" + i + "-" + from + ".json"));
        }
        return requests;
    }

    static void build(Path root) throws IOException {
        boolean extended = Files.exists(root.resolve("bool.ndjson"));
        boolean wire = Files.exists(root.resolve("wire-4000.json"));
        for (int s = 0; s < (wire ? 8 : 64); s++) {
            try (var dir = FSDirectory.open(Files.createDirectory(root.resolve("" + s)));
                 var writer = new IndexWriter(dir, new IndexWriterConfig(new org.apache.lucene.analysis.standard.StandardAnalyzer()).setUseCompoundFile(false))) {
                for (int d = 0; d < 4096; d++) {
                    var doc = new Document();
                    int bucket = (d + s + d / (37 + s % 9)) % 8;
                    doc.add(new StringField("bucket", "" + bucket, Field.Store.NO));
                    if (extended) {
                        long price = (d * 17L + s * 23L) % 4096 - 2048;
                        doc.add(new LongPoint("price", price));
                        if (d % 11 != 0) doc.add(new NumericDocValuesField("amount", price));
                        doc.add(new TextField("body", "city" + d % 16 + " region" + (d / 16) % 16, Field.Store.NO));
                    }
                    String source = "{\"id\":\"" + s + "-" + d + "\",\"bucket\":" + bucket
                        + ",\"label\":\"café " + "x".repeat(wire ? 1024 : 64) + "\"}";
                    doc.add(new StoredField("_source", source.getBytes(StandardCharsets.UTF_8)));
                    writer.addDocument(doc);
                }
                writer.forceMerge(1);
            }
        }
    }

    static class Source extends StoredFieldVisitor {
        final OutputStream out;
        Source(OutputStream out) { this.out = out; }
        public Status needsField(FieldInfo field) { return Status.YES; }
        public void binaryField(FieldInfo field, byte[] bytes) throws IOException { out.write(bytes); }
        void ascii(String text) throws IOException { out.write(text.getBytes(StandardCharsets.US_ASCII)); }
    }

    static TopDocs reduce(IndexSearcher[] engines, int n, Query query, int from, int size) throws IOException {
        TopDocs[] shards = new TopDocs[n];
        for (int s = 0; s < n; s++) {
            shards[s] = engines[s].search(query, from + size);
            for (ScoreDoc hit : shards[s].scoreDocs) hit.shardIndex = s;
        }
        return TopDocs.merge(from, size, shards);
    }

    static void search(IndexSearcher[] engines, int n, Query query, int from, int size, Source source) throws IOException {
        serialize(engines, n, query, from, size, source);
        source.out.flush();
    }

    static void serialize(IndexSearcher[] engines, int n, Query query, int from, int size, Source source) throws IOException {
        TopDocs page = reduce(engines, n, query, from, size);
        if (page.totalHits.relation() != TotalHits.Relation.EQUAL_TO) throw new AssertionError();
        source.ascii("{\"total\":" + page.totalHits.value() + ",\"hits\":[");
        StoredFields[] fields = new StoredFields[n];
        for (int i = 0; i < page.scoreDocs.length; i++) {
            var hit = page.scoreDocs[i];
            int s = hit.shardIndex;
            if (fields[s] == null) fields[s] = engines[s].storedFields();
            if (i > 0) source.out.write(',');
            source.ascii("{\"shard\":" + s + ",\"doc\":" + hit.doc + ",\"score\":" + hit.score + ",\"_source\":");
            fields[s].document(hit.doc, source);
            source.out.write('}');
        }
        source.ascii("]}");
    }

    public static void main(String[] args) throws IOException {
        Path root = Path.of(args[0]);
        if (args.length > 1 && args[1].equals("build")) {
            build(root);
            return;
        }
        var dirs = new FSDirectory[64];
        var engines = new IndexSearcher[64];
        for (int i = 0; i < engines.length; i++) {
            dirs[i] = FSDirectory.open(root.resolve("" + i));
            engines[i] = new IndexSearcher(DirectoryReader.open(dirs[i]));
            engines[i].setQueryCache(null);
        }
        var output = new Source(new BufferedOutputStream(new OutputStream() {
            public void write(int b) { sink = b; }
            public void write(byte[] b, int off, int len) { sink = b; }
        }, 8192));
        if (args.length > 1 && args[1].equals("extended")) {
            Extended.run(root, engines, output);
        } else {
            runTerms(root, engines, output);
        }
        for (int i = 0; i < engines.length; i++) {
            engines[i].getIndexReader().close();
            dirs[i].close();
        }
    }

    static void runTerms(Path root, IndexSearcher[] engines, Source output) throws IOException {
        var terms = new TermQuery[9];
        for (int i = 0; i <= 8; i++) terms[i] = new TermQuery(new Term("bucket", "" + i));
        var warm = bodies(root, 10, 0);
        for (int i = 0; i < 12000; i++) {
            search(engines, 1 + i % 8, parse(warm[i % 8]).query(), 0, i % 2 == 0 ? 10 : 100, output);
        }
        for (int n : new int[]{1, 2, 8, 32, 64}) {
            for (int k : new int[]{10, 100}) {
                for (int from : new int[]{0, 7}) {
                    var bodies = bodies(root, k, from);
                    for (int i = 0; i <= 8; i++) {
                        var req = parse(bodies[i]);
                        require(req.equals(new Request(terms[i], from, k)));
                        var file = root.resolve("java-" + n + "-" + k + "-" + i + "-" + from + ".json");
                        try (var out = new BufferedOutputStream(Files.newOutputStream(file), 8192)) {
                            search(engines, n, req.query(), req.from(), req.size(), new Source(out));
                        }
                    }
                }
                var requests = bodies(root, k, 0);
                for (String phase : new String[]{"stream", "full", "reduce", "parse"}) {
                    int count = phase.equals("parse") ? 2048 : 32;
                    for (int batch = -1; batch < 21; batch++) {
                        long start = System.nanoTime();
                        for (int i = 0; i < (batch < 0 ? 256 : count); i++) {
                            switch (phase) {
                                case "stream" -> {
                                    var req = parse(requests[i % 8]);
                                    search(engines, n, req.query(), req.from(), req.size(), output);
                                }
                                case "full" -> search(engines, n, terms[i % 8], 0, k, output);
                                case "reduce" -> sink = reduce(engines, n, terms[i % 8], 0, k);
                                case "parse" -> sink = parse(requests[i % 8]);
                            }
                        }
                        long elapsed = System.nanoTime() - start;
                        if (batch >= 0) System.out.println(phase + " " + n + " " + k + " " + elapsed / count);
                    }
                }
            }
        }
    }
}
