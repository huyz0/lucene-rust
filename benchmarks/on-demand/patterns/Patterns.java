import java.io.*;
import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.queries.intervals.*;
import org.apache.lucene.queries.spans.*;
import org.apache.lucene.search.*;
import org.apache.lucene.store.*;
import org.apache.lucene.util.BytesRef;

/** Structured OpenSearch-Benchmark-like patterns at the Lucene level. */
public final class Patterns {
    static String dec(String s) { return URLDecoder.decode(s, StandardCharsets.UTF_8); }

    static void build(Path dir, Path rows, int flush, int deletes) throws IOException {
        var config = new IndexWriterConfig(new StandardAnalyzer()).setOpenMode(IndexWriterConfig.OpenMode.CREATE).setUseCompoundFile(false);
        if (flush > 0) config.setMergePolicy(NoMergePolicy.INSTANCE);
        long n = 0;
        try (var d = FSDirectory.open(dir); var w = new IndexWriter(d, config); var in = Files.newBufferedReader(rows)) {
            for (String line; (line = in.readLine()) != null; n++) {
                String[] p = line.split("\t", 5);
                var doc = new Document();
                long ts = Long.parseLong(p[0]), num = Long.parseLong(p[1]);
                doc.add(new LongPoint("ts", ts)); doc.add(new NumericDocValuesField("ts", ts));
                doc.add(new LongPoint("num", num)); doc.add(new NumericDocValuesField("num", num));
                doc.add(new StringField("kw", p[2], Field.Store.NO)); doc.add(new SortedDocValuesField("kw", new BytesRef(p[2])));
                doc.add(new StringField("kw2", p[3], Field.Store.NO)); doc.add(new SortedDocValuesField("kw2", new BytesRef(p[3])));
                doc.add(new TextField("body", p[4], Field.Store.NO));
                if (n % 100 < deletes) doc.add(new StringField("drop", "y", Field.Store.NO));
                w.addDocument(doc);
                if (flush > 0 && (n + 1) % flush == 0) w.flush();
            }
            if (flush == 0) w.forceMerge(1);
            if (deletes > 0) w.deleteDocuments(new Term("drop", "y"));
        }
        try (var d = FSDirectory.open(dir); var r = DirectoryReader.open(d)) {
            System.err.printf("Indexed %d live documents, %d segments%n", r.numDocs(), r.leaves().size());
            for (String f : new String[]{"kw", "kw2", "body"}) {
                var te = MultiTerms.getTerms(r, f).iterator();
                var top = new PriorityQueue<Map.Entry<String, Integer>>(Comparator.comparingInt(Map.Entry::getValue));
                long distinct = 0;
                for (BytesRef t; (t = te.next()) != null; distinct++) {
                    top.add(Map.entry(t.utf8ToString(), te.docFreq()));
                    if (top.size() > 40) top.poll();
                }
                var l = new ArrayList<>(top); l.sort((a, b) -> b.getValue() - a.getValue());
                System.out.print("terms " + f + " " + distinct);
                for (var e : l) System.out.print(" " + java.net.URLEncoder.encode(e.getKey(), StandardCharsets.UTF_8) + ":" + e.getValue());
                System.out.println();
            }
            for (String f : new String[]{"ts", "num"}) {
                long[] v = new long[r.maxDoc()]; int k = 0;
                for (var leaf : r.leaves()) { var dv = DocValues.getNumeric(leaf.reader(), f); for (int doc = dv.nextDoc(); doc != DocIdSetIterator.NO_MORE_DOCS; doc = dv.nextDoc()) v[k++] = dv.longValue(); }
                Arrays.sort(v, 0, k);
                System.out.print("values " + f);
                for (int q = 0; q <= 100; q++) System.out.print(" " + v[Math.min(k - 1, (int) ((long) q * (k - 1) / 100))]);
                System.out.println();
            }
        }
    }

    static SpanQuery span(String field, String word) { return new SpanTermQuery(new Term(field, dec(word))); }
    static SpanQuery near(String field, String words, String slop, String order) { return new SpanNearQuery(Arrays.stream(words.split(",")).map(w -> span(field, w)).toArray(SpanQuery[]::new), Integer.parseInt(slop), order.equals("ordered")); }

    static Query any(String field, String words, String msm) { var b = new BooleanQuery.Builder(); for (String w : words.split(",")) b.add(new TermQuery(new Term(field, dec(w))), BooleanClause.Occur.SHOULD); return b.setMinimumNumberShouldMatch(Integer.parseInt(msm)).build(); }

    static Query clause(String spec) {
        String[] p = spec.split(":");
        switch (p[1]) {
            case "all": return new MatchAllDocsQuery();
            case "term": return new TermQuery(new Term(p[2], dec(p[3])));
            case "phrase": { PhraseQuery.Builder b = new PhraseQuery.Builder(); for (String w : p[3].split(",")) b.add(new Term(p[2], dec(w))); return b.build(); }
            case "sloppy": { PhraseQuery.Builder b = new PhraseQuery.Builder(); for (String w : p[3].split(",")) b.add(new Term(p[2], dec(w))); b.setSlop(Integer.parseInt(p[4])); return b.build(); }
            case "mphrase": { var b = new MultiPhraseQuery.Builder(); for (String slot : p[3].split(",")) b.add(Arrays.stream(slot.split("\\|")).map(w -> new Term(p[2], dec(w))).toArray(Term[]::new)); return b.build(); }
            case "spannear": { var b = new SpanNearQuery.Builder(p[2], p[5].equals("ordered")); for (String w : p[3].split(",")) b.addClause(span(p[2], w)); b.setSlop(Integer.parseInt(p[4])); return b.build(); }
            case "spanor": return new SpanOrQuery(Arrays.stream(p[3].split(",")).map(w -> span(p[2], w)).toArray(SpanQuery[]::new));
            case "spannested": return new SpanOrQuery(Arrays.stream(p[3].split("\\|")).map(g -> near(p[2], g, p[4], p[5])).toArray(SpanQuery[]::new));
            case "ivgap": return new IntervalQuery(p[2], Intervals.maxgaps(Integer.parseInt(p[4]), Intervals.ordered(Arrays.stream(p[3].split(",")).map(w -> Intervals.term(dec(w))).toArray(IntervalsSource[]::new))));
            case "fuzzy": return new FuzzyQuery(new Term(p[2], dec(p[3])), 1);
            case "prefix": return new PrefixQuery(new Term(p[2], dec(p[3])));
            case "syn": { var b = new SynonymQuery.Builder(p[2]); for (String t : p[3].split(",")) b.addTerm(new Term(p[2], dec(t))); return b.build(); }
            case "dmax": return new DisjunctionMaxQuery(Arrays.stream(p[3].split(",")).map(w -> (Query) new TermQuery(new Term(p[2], dec(w)))).toList(), 0);
            case "any": { var b = new BooleanQuery.Builder(); String[] g = p[3].split("\\|"); if (g.length == 1) return any(p[2], p[3], p[4]); for (String x : g) b.add(any(p[2], x, p[4]), BooleanClause.Occur.SHOULD); return b.build(); }
            case "has": return new FieldExistsQuery(p[2]);
            case "range": return LongPoint.newRangeQuery(p[2], Long.parseLong(p[3]), Long.parseLong(p[4]));
            default: throw new IllegalArgumentException(spec);
        }
    }

    static Query query(List<String> specs) {
        if (specs.size() == 1 && specs.get(0).startsWith("must:all")) return new MatchAllDocsQuery();
        var b = new BooleanQuery.Builder();
        for (String s : specs) {
            String occ = s.substring(0, s.indexOf(':'));
            b.add(clause(s), switch (occ) { case "must" -> BooleanClause.Occur.MUST; case "filter" -> BooleanClause.Occur.FILTER; case "should" -> BooleanClause.Occur.SHOULD; default -> BooleanClause.Occur.MUST_NOT; });
        }
        return b.build();
    }

    interface Agg { String run(IndexSearcher s, Query q) throws IOException; }

    static String counts(Map<String, long[]> m, int size, boolean byKey) {
        var l = new ArrayList<>(m.entrySet());
        if (byKey) l.sort(Map.Entry.comparingByKey());
        else l.sort((a, b) -> a.getValue()[0] != b.getValue()[0] ? Long.compare(b.getValue()[0], a.getValue()[0]) : a.getKey().compareTo(b.getKey()));
        var sb = new StringBuilder();
        for (int i = 0; i < Math.min(size, l.size()); i++) sb.append(' ').append(l.get(i).getKey()).append('=').append(l.get(i).getValue()[0]);
        return sb.toString();
    }

    static Agg agg(String[] a) {
        switch (a[0]) {
            case "terms": { String f = a[1]; int size = Integer.parseInt(a[2]);
                return (s, q) -> {
                    var m = new HashMap<String, long[]>();
                    s.search(q, new CollectorManager<Collector, Void>() {
                        public Collector newCollector() { return new SimpleCollector() {
                            SortedDocValues dv; long[] c;
                            protected void doSetNextReader(LeafReaderContext ctx) throws IOException { flush(); dv = DocValues.getSorted(ctx.reader(), f); c = new long[dv.getValueCount()]; }
                            void flush() throws IOException { if (dv == null) return; for (int o = 0; o < c.length; o++) if (c[o] > 0) m.computeIfAbsent(dv.lookupOrd(o).utf8ToString(), k -> new long[1])[0] += c[o]; dv = null; }
                            public void collect(int doc) throws IOException { if (dv.advanceExact(doc)) c[dv.ordValue()]++; }
                            public void finish() throws IOException { flush(); }
                            public ScoreMode scoreMode() { return ScoreMode.COMPLETE_NO_SCORES; } }; }
                        public Void reduce(Collection<Collector> c) { return null; } });
                    return counts(m, size, false); }; }
            case "datehist": { String f = a[1]; long iv = Long.parseLong(a[2]); boolean stats = a.length > 3;
                return (s, q) -> {
                    var m = new HashMap<Long, long[]>();
                    s.search(q, new CollectorManager<Collector, Void>() {
                        public Collector newCollector() { return new SimpleCollector() {
                            NumericDocValues dv, sv;
                            protected void doSetNextReader(LeafReaderContext ctx) throws IOException { dv = DocValues.getNumeric(ctx.reader(), f); sv = stats ? DocValues.getNumeric(ctx.reader(), a[3]) : null; }
                            public void collect(int doc) throws IOException { if (dv.advanceExact(doc)) { long[] b = m.computeIfAbsent(Math.floorDiv(dv.longValue(), iv) * iv, k -> new long[4]); b[0]++; if (sv != null && sv.advanceExact(doc)) { long v = sv.longValue(); if (b[1]++ == 0) { b[2] = v; b[3] = v; } b[2] = Math.min(b[2], v); b[3] = Math.max(b[3], v); } } }
                            public ScoreMode scoreMode() { return ScoreMode.COMPLETE_NO_SCORES; } }; }
                        public Void reduce(Collection<Collector> c) { return null; } });
                    var keys = new ArrayList<>(m.keySet()); Collections.sort(keys);
                    var sb = new StringBuilder();
                    for (long k : keys) { long[] b = m.get(k); sb.append(' ').append(k).append('=').append(b[0]); if (stats) sb.append('/').append(b[2]).append('/').append(b[3]); }
                    return sb.toString(); }; }
            case "range": { String f = a[1]; long[] bounds = Arrays.stream(a, 2, a.length).mapToLong(Long::parseLong).toArray();
                return (s, q) -> {
                    long[] c = new long[bounds.length + 1];
                    s.search(q, new CollectorManager<Collector, Void>() {
                        public Collector newCollector() { return new SimpleCollector() {
                            NumericDocValues dv;
                            protected void doSetNextReader(LeafReaderContext ctx) throws IOException { dv = DocValues.getNumeric(ctx.reader(), f); }
                            public void collect(int doc) throws IOException { if (dv.advanceExact(doc)) { long v = dv.longValue(); int i = 0; while (i < bounds.length && v >= bounds[i]) i++; c[i]++; } }
                            public ScoreMode scoreMode() { return ScoreMode.COMPLETE_NO_SCORES; } }; }
                        public Void reduce(Collection<Collector> cs) { return null; } });
                    var sb = new StringBuilder(); for (long x : c) sb.append(' ').append(x); return sb.toString(); }; }
            case "stats": { String f = a[1];
                return (s, q) -> {
                    long[] st = {0, Long.MAX_VALUE, Long.MIN_VALUE, 0};
                    s.search(q, new CollectorManager<Collector, Void>() {
                        public Collector newCollector() { return new SimpleCollector() {
                            NumericDocValues dv;
                            protected void doSetNextReader(LeafReaderContext ctx) throws IOException { dv = DocValues.getNumeric(ctx.reader(), f); }
                            public void collect(int doc) throws IOException { if (dv.advanceExact(doc)) { long v = dv.longValue(); st[0]++; st[1] = Math.min(st[1], v); st[2] = Math.max(st[2], v); st[3] += v; } }
                            public ScoreMode scoreMode() { return ScoreMode.COMPLETE_NO_SCORES; } }; }
                        public Void reduce(Collection<Collector> cs) { return null; } });
                    return " " + st[0] + " " + st[1] + " " + st[2] + " " + st[3]; }; }
            default: throw new IllegalArgumentException(a[0]);
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 1) { build(Path.of(args[0]), Path.of(args[1]), Integer.parseInt(args[2]), Integer.parseInt(args[3])); return; }
        try (var dir = MMapDirectory.open(Path.of(args[0])); var reader = DirectoryReader.open(dir);
             var in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8))) {
            var searcher = new IndexSearcher(reader);
            searcher.setQueryCache(null);
            for (String line; (line = in.readLine()) != null;) {
                String[] parts = line.split(" \\| ");
                String[] head = parts[0].trim().split("\\s+");
                int count = Integer.parseInt(head[0]), top = Integer.parseInt(head[1]);
                long limit = Long.parseLong(head[2]);
                int threshold = (int) Math.min(limit, Integer.MAX_VALUE);
                Query q = query(Arrays.asList(head).subList(3, head.length));
                String mode = parts.length > 1 ? parts[1].trim() : "score";
                String[] m = mode.split("\\s+");
                long[] ns = new long[count];
                String out = null;
                if (m[0].equals("score")) {
                    // A fresh manager per search, as each request builds one: a
                    // manager's MaxScoreAccumulator keeps the last search's bar.
                    TopDocs td = null;
                    for (int i = 0; i < count; i++) { long t0 = System.nanoTime(); td = searcher.search(q, new TopScoreDocCollectorManager(top, threshold)); ns[i] = System.nanoTime() - t0; }
                    var sb = new StringBuilder(td.totalHits.value() + (td.totalHits.relation() == TotalHits.Relation.EQUAL_TO ? " eq" : " gte"));
                    for (var sd : td.scoreDocs) sb.append(' ').append(sd.doc).append(':').append(sd.score);
                    out = sb.toString();
                } else if (m[0].equals("sort")) {
                    var type = m[1].startsWith("kw") ? SortField.Type.STRING : SortField.Type.LONG;
                    var sort = new Sort(new SortField(m[1], type, m[2].equals("desc")));
                    FieldDoc after = null;
                    if (m.length > 3) { var first = searcher.search(q, new TopFieldCollectorManager(sort, top, null, threshold)); after = (FieldDoc) first.scoreDocs[first.scoreDocs.length - 1]; }
                    TopFieldDocs td = null;
                    for (int i = 0; i < count; i++) { long t0 = System.nanoTime(); td = searcher.search(q, new TopFieldCollectorManager(sort, top, after, threshold)); ns[i] = System.nanoTime() - t0; }
                    var sb = new StringBuilder(td.totalHits.value() + (td.totalHits.relation() == TotalHits.Relation.EQUAL_TO ? " eq" : " gte"));
                    for (var sd : td.scoreDocs) sb.append(' ').append(sd.doc);
                    out = sb.toString();
                } else if (m[0].equals("count")) {
                    int c = 0;
                    for (int i = 0; i < count; i++) { long t0 = System.nanoTime(); c = searcher.count(q); ns[i] = System.nanoTime() - t0; }
                    out = c + " eq";
                } else {
                    Agg agg = agg(Arrays.copyOfRange(m, 1, m.length));
                    for (int i = 0; i < count; i++) { long t0 = System.nanoTime(); out = agg.run(searcher, q); ns[i] = System.nanoTime() - t0; }
                    out = "agg" + out;
                }
                var sb = new StringBuilder(out).append('\t');
                for (long x : ns) sb.append(' ').append(x);
                System.out.println(sb);
                System.out.flush();
            }
        }
    }
}
