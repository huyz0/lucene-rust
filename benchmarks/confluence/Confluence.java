import java.io.*;
import java.net.URLDecoder;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.search.*;
import org.apache.lucene.store.*;
import org.apache.lucene.util.BytesRef;

/**
 * Java side of the Confluence-style bench (see README.md).
 *
 * <pre>
 *   java Confluence index DIR CORPUS SEGMENTS DELETE_PCT   builds DIR from CORPUS/docs.tsv + vec.f32
 *   java Confluence search DIR CORPUS                      reads queries from stdin (protocol in run.py)
 * </pre>
 */
public final class Confluence {
    static final int DIM = 1024;
    static final String[] KEYWORDS = {"id", "type", "space", "page", "parent", "creator"};

    static String dec(String s) { return URLDecoder.decode(s, StandardCharsets.UTF_8); }

    static float[][] vectors(Path p) throws IOException {
        var buf = ByteBuffer.wrap(Files.readAllBytes(p)).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer();
        float[][] v = new float[buf.remaining() / DIM][DIM];
        for (float[] x : v) buf.get(x);
        return v;
    }

    static void index(Path dir, Path corpus, int segments, int deletes) throws IOException {
        var config = new IndexWriterConfig(new StandardAnalyzer()).setOpenMode(IndexWriterConfig.OpenMode.CREATE)
            .setUseCompoundFile(false).setRAMBufferSizeMB(1900);
        if (segments > 1) config.setMergePolicy(NoMergePolicy.INSTANCE);
        long rows = Files.lines(corpus.resolve("docs.tsv")).count();
        long per = segments > 1 ? (rows + segments - 1) / segments : 0;
        long t0 = System.nanoTime(), n = 0;
        try (var d = FSDirectory.open(dir); var w = new IndexWriter(d, config);
             var in = Files.newBufferedReader(corpus.resolve("docs.tsv"));
             var vin = new DataInputStream(new BufferedInputStream(Files.newInputStream(corpus.resolve("vec.f32")), 1 << 20))) {
            byte[] raw = new byte[DIM * 4];
            for (String line; (line = in.readLine()) != null; n++) {
                String[] p = line.split("\t", -1);
                var doc = new Document();
                for (int i = 0; i < KEYWORDS.length; i++) {
                    String v = p[i == 5 ? 8 : i];
                    if (v.isEmpty()) continue;
                    doc.add(new StringField(KEYWORDS[i], v, i == 0 ? Field.Store.YES : Field.Store.NO));
                    if (i > 0) doc.add(new SortedDocValuesField(KEYWORDS[i], new BytesRef(v)));
                }
                for (int[] f : new int[][]{{5}, {6}, {7}}) {
                    String name = f[0] == 5 ? "ancestors" : f[0] == 6 ? "acl" : "labels";
                    if (!p[f[0]].isEmpty()) for (String v : p[f[0]].split(",")) doc.add(new StringField(name, v, Field.Store.NO));
                }
                for (int[] f : new int[][]{{9}, {10}}) {
                    String name = f[0] == 9 ? "created" : "updated";
                    long v = Long.parseLong(p[f[0]]);
                    doc.add(new LongPoint(name, v)); doc.add(new NumericDocValuesField(name, v));
                }
                if (!p[11].isEmpty()) {
                    doc.add(new TextField("title", p[11], Field.Store.NO));
                    doc.add(new SortedDocValuesField("title_kw", new BytesRef(p[11].length() > 200 ? p[11].substring(0, 200) : p[11])));
                }
                doc.add(new TextField("body", p[12], Field.Store.NO));
                vin.readFully(raw);
                float[] v = new float[DIM];
                ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer().get(v);
                doc.add(new KnnFloatVectorField("vec", v, VectorSimilarityFunction.COSINE));
                if (deletes > 0 && n % 100 < deletes) doc.add(new StringField("drop", "y", Field.Store.NO));
                w.addDocument(doc);
                if (per > 0 && (n + 1) % per == 0) w.flush();
            }
            if (segments == 1) w.forceMerge(1);
            if (deletes > 0) w.deleteDocuments(new Term("drop", "y"));
            w.commit();
        }
        try (var d = FSDirectory.open(dir); var r = DirectoryReader.open(d)) {
            System.out.printf(Locale.ROOT, "indexed %d docs (%d live) into %d segments in %.1f s%n", n, r.numDocs(), r.leaves().size(),
                (System.nanoTime() - t0) / 1e9);
        }
    }

    static Query clause(String spec) {
        String[] p = spec.split(":");
        switch (p[1]) {
            case "all": return new MatchAllDocsQuery();
            case "term": return new TermQuery(new Term(p[2], dec(p[3])));
            case "tis": { var l = new ArrayList<BytesRef>(); for (String t : p[3].split(",")) l.add(new BytesRef(dec(t))); return new TermInSetQuery(p[2], l); }
            case "prefix": return new PrefixQuery(new Term(p[2], dec(p[3])));
            case "fuzzy": return new FuzzyQuery(new Term(p[2], dec(p[3])), 2, 0, 50, true);
            case "phrase": { var b = new PhraseQuery.Builder(); b.setSlop(Integer.parseInt(p[3])); for (String t : p[4].split(",")) b.add(new Term(p[2], dec(t))); return b.build(); }
            case "dmxor": {
                var l = new ArrayList<Query>();
                for (String f : p[2].split(",")) { var b = new BooleanQuery.Builder(); for (String t : p[3].split(",")) b.add(new TermQuery(new Term(f, dec(t))), BooleanClause.Occur.SHOULD); l.add(b.build()); }
                return new DisjunctionMaxQuery(l, Float.parseFloat(p[4]));
            }
            default: throw new IllegalArgumentException(spec);
        }
    }

    static BooleanQuery.Builder bool(List<String> specs, boolean filtersOnly) {
        var b = new BooleanQuery.Builder();
        for (String s : specs) {
            String occ = s.substring(0, s.indexOf(':'));
            if (filtersOnly && !occ.equals("filter")) continue;
            b.add(clause(s), switch (occ) { case "must" -> BooleanClause.Occur.MUST; case "filter" -> BooleanClause.Occur.FILTER;
                case "should" -> BooleanClause.Occur.SHOULD; default -> BooleanClause.Occur.MUST_NOT; });
        }
        return b;
    }

    static Query filterOf(List<String> specs) {
        var b = bool(specs, true).build();
        return b.clauses().isEmpty() ? null : b;
    }

    static String hits(TopDocs td) {
        var sb = new StringBuilder(td.totalHits.value() + (td.totalHits.relation() == TotalHits.Relation.EQUAL_TO ? " eq" : " gte"));
        for (var sd : td.scoreDocs) sb.append(' ').append(sd.doc).append(':').append(sd.score);
        return sb.toString();
    }

    interface Run { String run() throws IOException; }

    public static void main(String[] args) throws Exception {
        if (args[0].equals("index")) { index(Path.of(args[1]), Path.of(args[2]), Integer.parseInt(args[3]), Integer.parseInt(args[4])); return; }
        float[][] qv = vectors(Path.of(args[2]).resolve("qvec.f32"));
        try (var dir = MMapDirectory.open(Path.of(args[1])); var reader = DirectoryReader.open(dir);
             var in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8))) {
            var searcher = new IndexSearcher(reader);
            searcher.setQueryCache(null);
            for (String line; (line = in.readLine()) != null;) {
                String[] parts = line.split(" \\| ");
                String[] head = parts[0].trim().split("\\s+");
                int count = Integer.parseInt(head[0]), top = Integer.parseInt(head[1]);
                int threshold = (int) Math.min(Long.parseLong(head[2]), Integer.MAX_VALUE);
                List<String> specs = Arrays.asList(head).subList(3, head.length);
                String[] m = (parts.length > 1 ? parts[1].trim() : "score").split("\\s+");
                Run r;
                switch (m[0]) {
                    case "score": { Query q = bool(specs, false).build();
                        r = () -> hits(searcher.search(q, new TopScoreDocCollectorManager(top, threshold))); break; }
                    case "count": { Query q = bool(specs, false).build(); r = () -> searcher.count(q) + " eq"; break; }
                    case "sort": { Query q = bool(specs, false).build();
                        var type = m[1].endsWith("_kw") ? SortField.Type.STRING : SortField.Type.LONG;
                        var sort = new Sort(new SortField(m[1], type, m[2].equals("desc")));
                        r = () -> { var td = searcher.search(q, new TopFieldCollectorManager(sort, top, null, threshold));
                            var sb = new StringBuilder(td.totalHits.value() + (td.totalHits.relation() == TotalHits.Relation.EQUAL_TO ? " eq" : " gte"));
                            for (var sd : td.scoreDocs) sb.append(' ').append(sd.doc);
                            return sb.toString(); };
                        break; }
                    case "terms": { Query q = bool(specs, false).build(); String f = m[1]; int size = Integer.parseInt(m[2]);
                        r = () -> {
                            var counts = new HashMap<String, long[]>();
                            searcher.search(q, new CollectorManager<Collector, Void>() {
                                public Collector newCollector() { return new SimpleCollector() {
                                    SortedDocValues dv; long[] c;
                                    protected void doSetNextReader(LeafReaderContext ctx) throws IOException { flush(); dv = DocValues.getSorted(ctx.reader(), f); c = new long[dv.getValueCount()]; }
                                    void flush() throws IOException { if (dv == null) return; for (int o = 0; o < c.length; o++) if (c[o] > 0) counts.computeIfAbsent(dv.lookupOrd(o).utf8ToString(), k -> new long[1])[0] += c[o]; dv = null; }
                                    public void collect(int doc) throws IOException { if (dv.advanceExact(doc)) c[dv.ordValue()]++; }
                                    public void finish() throws IOException { flush(); }
                                    public ScoreMode scoreMode() { return ScoreMode.COMPLETE_NO_SCORES; } }; }
                                public Void reduce(Collection<Collector> c) { return null; } });
                            var l = new ArrayList<>(counts.entrySet());
                            l.sort((a, b) -> a.getValue()[0] != b.getValue()[0] ? Long.compare(b.getValue()[0], a.getValue()[0]) : a.getKey().compareTo(b.getKey()));
                            var sb = new StringBuilder("agg");
                            for (int i = 0; i < Math.min(size, l.size()); i++) sb.append(' ').append(l.get(i).getKey()).append('=').append(l.get(i).getValue()[0]);
                            return sb.toString(); };
                        break; }
                    case "knn": { int k = Integer.parseInt(m[1]), cand = Integer.parseInt(m[2]); float[] v = qv[Integer.parseInt(m[3])];
                        Query filter = filterOf(specs);
                        r = () -> {
                            // OpenSearch's lucene engine: KnnFloatVectorQuery(max(k, ef_search)) cut to k
                            TopDocs td = searcher.search(new KnnFloatVectorQuery("vec", v, cand, filter), cand);
                            return hits(new TopDocs(td.totalHits, Arrays.copyOf(td.scoreDocs, Math.min(k, td.scoreDocs.length)))); };
                        break; }
                    case "hybrid": { int k = Integer.parseInt(m[1]), cand = Integer.parseInt(m[2]); float[] v = qv[Integer.parseInt(m[3])];
                        Query filter = filterOf(specs);
                        var text = new BooleanQuery.Builder();
                        for (String s : specs) if (!s.startsWith("filter:")) text.add(clause(s), BooleanClause.Occur.SHOULD);
                        Query textQ = text.build();
                        r = () -> {
                            var b = new BooleanQuery.Builder();
                            b.add(textQ, BooleanClause.Occur.SHOULD);
                            b.add(new KnnFloatVectorQuery("vec", v, cand, filter), BooleanClause.Occur.SHOULD);
                            if (filter != null) b.add(filter, BooleanClause.Occur.FILTER);
                            b.setMinimumNumberShouldMatch(1);
                            return hits(searcher.search(b.build(), new TopScoreDocCollectorManager(top, threshold))); };
                        break; }
                    default: throw new IllegalArgumentException(m[0]);
                }
                long[] ns = new long[count];
                String out = null;
                for (int i = 0; i < count; i++) { long t0 = System.nanoTime(); out = r.run(); ns[i] = System.nanoTime() - t0; }
                var sb = new StringBuilder(out).append('\t');
                for (long x : ns) sb.append(' ').append(x);
                System.out.println(sb);
                System.out.flush();
            }
        }
    }
}
