import org.apache.lucene.index.*;
import org.apache.lucene.search.*;
import org.apache.lucene.store.MMapDirectory;
import org.apache.lucene.util.BytesRef;

import java.nio.file.*;
import java.util.*;

/**
 * Java Lucene side of the performance gate. Emits the identical TSV schema
 * as {@code benchmarks/rust-runner} so the two can be joined on query id.
 *
 * <p>Two methodology points that decide whether the numbers mean anything:
 * <ul>
 *   <li>The JVM must reach steady state before timing starts, or Java loses by
 *       5-10x on interpreter overhead alone. Warmup iterations are a required
 *       argument, and the count is echoed into the output header.
 *   <li>This must run with {@code --add-modules jdk.incubator.vector}. Lucene
 *       uses the Panama Vector API for its hot loops; without it Java is
 *       handicapped and the comparison flatters the Rust side. The runner
 *       refuses to start if the module is absent rather than silently
 *       producing a misleading number.
 * </ul>
 */
public final class BenchRunner {

    private static final int TOP_N = 50;

    /**
     * Documents the scorer actually produced for the query being measured.
     *
     * Answers a question timing cannot: when this port's per-document costs are
     * *lower* than Lucene's but its queries are slower, the two engines must be
     * visiting different numbers of documents. A count is immune to measurement
     * noise, and it separates "we do more work" from "we are slower" -- very
     * different defects with very different fixes.
     */
    private static long scoredDocs;

    /**
     * Counts {@code collect(doc)} per leaf while changing nothing else.
     *
     * Extends {@link FilterLeafCollector} rather than implementing
     * {@link LeafCollector} directly, specifically so {@code setScorer} is
     * forwarded: that is what carries {@code setMinCompetitiveScore} down to
     * the scorer, and a wrapper that dropped it would silently disable block-max
     * pruning and count a completely different (much larger) number.
     */
    private static final class CountingCollector extends FilterCollector {
        CountingCollector(Collector in) { super(in); }

        @Override
        public LeafCollector getLeafCollector(LeafReaderContext context) throws java.io.IOException {
            return new FilterLeafCollector(super.getLeafCollector(context)) {
                @Override
                public void collect(int doc) throws java.io.IOException {
                    scoredDocs++;
                    in.collect(doc);
                }
            };
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length < 4) {
            System.err.println("usage: BenchRunner <index-dir> <queries.tsv> <warmup_ms> <measure_ms>");
            System.exit(2);
        }
        requireVectorApi();

        Path index = Paths.get(args[0]);
        List<String[]> queries = loadQueries(Paths.get(args[1]));
        // Time-boxed, not count-based -- see the Rust runner for why.
        long warmupMs = Long.parseLong(args[2]);
        long measureMs = Long.parseLong(args[3]);

        try (org.apache.lucene.store.Directory dir = MMapDirectory.open(index);
             DirectoryReader reader = DirectoryReader.open(dir)) {
            // Small corpora can fit in one flush even without a force merge.
            String layout = System.getenv("BENCH_EXPECT_LAYOUT");
            int leaves = reader.leaves().size();
            if (layout != null && !switch (layout) {
                case "merged" -> leaves == 1;
                case "segmented" -> leaves > 1;
                default -> throw new IllegalArgumentException("Unknown layout " + layout);
            }) {
                throw new IllegalStateException("Expected " + layout + " index, found " + leaves + " leaves");
            }
            IndexSearcher searcher = new IndexSearcher(reader);   // single-threaded, no executor
            // BENCH_NO_QUERY_CACHE: every query runs, none answered from the cache.
            if (System.getenv("BENCH_NO_QUERY_CACHE") != null) searcher.setQueryCache(null);
            searcher.setSimilarity(new org.apache.lucene.search.similarities.BM25Similarity());

            System.out.println("id\thits\ttop1doc\ttop1score\ttopset\tqps\tp50_us\tp95_us\tp99_us\tscored");
            for (String[] q : queries) {
                Query query = build(q);
                Sort sortSpec = q[1].equals("sorted") ? sort(q[4]) : null;

                long w = System.nanoTime();
                do {
                    if (q[1].equals("sorted")) {
                        searcher.search(query, new org.apache.lucene.search.TopFieldCollectorManager(sortSpec, TOP_N, null, 1000));
                    } else if (q[1].equals("dv_sort")) {
                        searcher.search(query, TOP_N, new Sort(new SortField(q[2], SortField.Type.LONG)));
                    } else if (q[1].equals("count")) {
                        countDocs(searcher, query);
                    } else {
                        searcher.search(query, TOP_N);
                    }
                }
                while ((System.nanoTime() - w) / 1_000_000 < warmupMs);

                List<Long> sampleList = new ArrayList<>();
                TopDocs last = null;
                long scoredPerIter = 0;
                long t0 = System.nanoTime();
                do {
                    long s = System.nanoTime();
                    last = q[1].equals("count")
                            ? countDocs(searcher, query)
                            : q[1].equals("sorted")
                            ? searcher.search(query, new org.apache.lucene.search.TopFieldCollectorManager(sortSpec, TOP_N, null, 1000))
                            : q[1].equals("dv_sort")
                            ? searcher.search(
                                    query,
                                    TOP_N,
                                    new Sort(new SortField(q[2], SortField.Type.LONG)))
                            : searcher.search(query, TOP_N);
                    sampleList.add((System.nanoTime() - s) / 1000);
                } while ((System.nanoTime() - t0) / 1_000_000 < measureMs || sampleList.size() < 5);
                double wallSec = (System.nanoTime() - t0) / 1e9;
                // One extra, untimed, instrumented run: the counting wrapper is
                // kept out of the timed loop so it cannot bias the timings.
                {
                    // 1000 is IndexSearcher.TOTAL_HITS_THRESHOLD, what
                    // search(query, n) uses. Integer.MAX_VALUE here would ask
                    // for exact hit counts, which switches OFF block-max
                    // pruning -- the counted run would then execute a
                    // different query from the timed one, and Lucene's count
                    // came out at maxDoc for every term query, which is what
                    // exposed it.
                    TopScoreDocCollectorManager m =
                            new TopScoreDocCollectorManager(TOP_N, 1000);
                    TopScoreDocCollector c = m.newCollector();
                    scoredDocs = 0;
                    searcher.search(query, new CountingCollector(c));
                    scoredPerIter = scoredDocs;
                }
                int iters = sampleList.size();

                long[] samples = new long[sampleList.size()];
                for (int i = 0; i < samples.length; i++) samples[i] = sampleList.get(i);
                Arrays.sort(samples);
                // Set comparison, not ordered: ties may break differently.
                int[] ids = new int[last.scoreDocs.length];
                for (int i = 0; i < ids.length; i++) ids[i] = last.scoreDocs[i].doc;
                Arrays.sort(ids);
                StringJoiner top = new StringJoiner(",");
                for (int id : ids) top.add(Integer.toString(id));
                int top1doc = last.scoreDocs.length > 0 ? last.scoreDocs[0].doc : -1;
                float top1score = last.scoreDocs.length > 0 ? last.scoreDocs[0].score : 0f;
                System.out.printf("%s\t%d\t%d\t%.6f\t%s\t%.1f\t%d\t%d\t%d\t%d%n",
                        q[0], last.scoreDocs.length, top1doc, top1score, top.toString(),
                        iters / wallSec,
                        samples[(int) ((samples.length - 1) * 0.50)],
                        samples[(int) ((samples.length - 1) * 0.95)],
                        samples[(int) ((samples.length - 1) * 0.99)],
                        scoredPerIter);
            }
        }
    }

    /** {@code IndexSearcher.count}, as a one-hit result whose doc id is the count. */
    private static TopDocs countDocs(IndexSearcher searcher, Query query) throws java.io.IOException {
        int n = searcher.count(query);
        return new TopDocs(new org.apache.lucene.search.TotalHits(n, org.apache.lucene.search.TotalHits.Relation.EQUAL_TO),
                new org.apache.lucene.search.ScoreDoc[] { new org.apache.lucene.search.ScoreDoc(n, 0f) });
    }

    private static Query build(String[] f) {
        String kind = f[1], field = f[2];
        switch (kind) {
            case "term":
                return new TermQuery(new Term(field, f[3]));
            case "and":
            case "or":
            case "or_maxscore": {
                BooleanClause.Occur occur =
                        kind.equals("and") ? BooleanClause.Occur.MUST : BooleanClause.Occur.SHOULD;
                BooleanQuery.Builder b = new BooleanQuery.Builder();
                for (int i = 3; i < f.length; i++) b.add(new TermQuery(new Term(field, f[i])), occur);
                return b.build();
            }
            // Further query kinds.
            case "points":
                return org.apache.lucene.document.LongPoint.newRangeQuery(
                        field, Long.parseLong(f[3]), Long.parseLong(f[4]));
            case "dv_sort":
                // Same shape as the Rust side: a numeric doc-values range,
                // ranked by that field ascending.
                return org.apache.lucene.document.NumericDocValuesField.newSlowRangeQuery(
                        field, Long.parseLong(f[3]), Long.parseLong(f[4]));
            case "fuzzy":
                // maxEdits 2, prefixLength 0, transpositions on -- the Rust
                // side's settings, and Lucene's own defaults except maxEdits.
                return new org.apache.lucene.search.FuzzyQuery(
                        new Term(field, f[3]), 2, 0, 1024, true);
            case "regexp":
                return new org.apache.lucene.search.RegexpQuery(new Term(field, f[3]));
            case "prefix":
                return new org.apache.lucene.search.PrefixQuery(new Term(field, f[3]));
            case "wildcard":
                return new org.apache.lucene.search.WildcardQuery(new Term(field, f[3]));
            case "phrase": {
                PhraseQuery.Builder b = new PhraseQuery.Builder();
                for (int i = 3; i < f.length; i++) b.add(new Term(field, f[i]));
                return b.build();
            }
            // A mixed boolean in GenMixedBooleanScoring's S-expression grammar.
            case "sexpr":
            case "sorted":
            case "count":
                return Sexpr.parse(field, new Sexpr(f[3]));
            default:
                throw new IllegalArgumentException("unknown query kind: " + kind);
        }
    }

    /** GenSortedSearch's sort grammar; see the Rust runner's `sexpr::sort`. */
    static Sort sort(String s) {
        List<SortField> fields = new ArrayList<>();
        for (String k : s.split(",")) {
            if (k.equals("score")) { fields.add(SortField.FIELD_SCORE); continue; }
            if (k.equals("doc")) { fields.add(SortField.FIELD_DOC); continue; }
            String[] p = k.split(":");
            if (p[1].equals("string")) {
                org.apache.lucene.search.SortedSetSortField f = new org.apache.lucene.search.SortedSetSortField(
                        p[0], p[3].equals("desc"),
                        p[2].equals("max") ? org.apache.lucene.search.SortedSetSelector.Type.MAX
                                : org.apache.lucene.search.SortedSetSelector.Type.MIN);
                f.setMissingValue(p[4].equals("last") ? SortField.STRING_LAST : SortField.STRING_FIRST);
                fields.add(f);
                continue;
            }
            SortField.Type type = SortField.Type.valueOf(p[1].toUpperCase());
            boolean reverse = p[3].equals("desc");
            org.apache.lucene.search.SortedNumericSortField f = new org.apache.lucene.search.SortedNumericSortField(
                    p[0], type, reverse,
                    p[2].equals("max") ? org.apache.lucene.search.SortedNumericSelector.Type.MAX
                            : org.apache.lucene.search.SortedNumericSelector.Type.MIN);
            if (!p[4].equals("none")) {
                boolean high = p[4].equals("last") != reverse;
                f.setMissingValue(switch (type) {
                    case LONG -> high ? Long.MAX_VALUE : Long.MIN_VALUE;
                    case INT -> high ? Integer.MAX_VALUE : Integer.MIN_VALUE;
                    case DOUBLE -> high ? Double.POSITIVE_INFINITY : Double.NEGATIVE_INFINITY;
                    case FLOAT -> high ? Float.POSITIVE_INFINITY : Float.NEGATIVE_INFINITY;
                    default -> throw new IllegalArgumentException(k);
                });
            }
            fields.add(f);
        }
        return new Sort(fields.toArray(new SortField[0]));
    }

    private static List<String[]> loadQueries(Path p) throws Exception {
        List<String[]> out = new ArrayList<>();
        for (String line : Files.readAllLines(p)) {
            if (line.isBlank() || line.startsWith("#")) continue;
            out.add(line.split("\t"));
        }
        return out;
    }

    /** Fail loudly rather than quietly benchmarking a handicapped Lucene. */
    private static void requireVectorApi() {
        if (ModuleLayer.boot().findModule("jdk.incubator.vector").isEmpty()) {
            System.err.println("BenchRunner: jdk.incubator.vector is not present. Lucene's hot "
                    + "loops use the Panama Vector API; without it this measures a handicapped "
                    + "Lucene and overstates the Rust side. Re-run with "
                    + "--add-modules jdk.incubator.vector.");
            System.exit(3);
        }
    }

    /** GenMixedBooleanScoring's grammar, with the field from the query file. */
    static final class Sexpr {
        final List<String> toks = new ArrayList<>();
        int at;

        Sexpr(String s) {
            for (String t : s.replace("(", " ( ").replace(")", " ) ").trim().split("\\s+")) {
                toks.add(t);
            }
        }

        String next() { return toks.get(at++); }

        String peek() { return toks.get(at); }

        void expect(String t) {
            String got = next();
            if (!got.equals(t)) throw new IllegalArgumentException("expected " + t + ", got " + got);
        }

        static Query parse(String field, Sexpr t) {
            t.expect("(");
            String op = t.next();
            Query q;
            switch (op) {
                case "t" -> {
                    // `(t word)` searches the query's field; `(t title:word)` another one.
                    String w = t.next();
                    int c = w.indexOf(':');
                    q = new TermQuery(c < 0 ? new Term(field, w) : new Term(w.substring(0, c), w.substring(c + 1)));
                }
                case "r" -> {
                    String f = t.next();
                    q = org.apache.lucene.document.LongPoint.newRangeQuery(f, Long.parseLong(t.next()), Long.parseLong(t.next()));
                }
                case "all" -> q = new org.apache.lucene.search.MatchAllDocsQuery();
                case "pre" -> q = new org.apache.lucene.search.PrefixQuery(new Term(field, t.next()));
                case "wc" -> q = new org.apache.lucene.search.WildcardQuery(new Term(field, t.next()));
                case "re" -> q = new org.apache.lucene.search.RegexpQuery(new Term(field, t.next()));
                case "ts" -> {
                    List<org.apache.lucene.util.BytesRef> terms = new ArrayList<>();
                    while (!t.peek().equals(")")) terms.add(new org.apache.lucene.util.BytesRef(t.next()));
                    q = new org.apache.lucene.search.TermInSetQuery(field, terms);
                }
                case "p", "ps" -> {
                    int slop = op.equals("ps") ? Integer.parseInt(t.next()) : 0;
                    List<String> words = new ArrayList<>();
                    while (!t.peek().equals(")")) words.add(t.next());
                    q = new org.apache.lucene.search.PhraseQuery(slop, field, words.toArray(new String[0]));
                }
                case "boost" -> {
                    float f = Float.parseFloat(t.next());
                    q = new org.apache.lucene.search.BoostQuery(parse(field, t), f);
                }
                case "const" -> q = new org.apache.lucene.search.ConstantScoreQuery(parse(field, t));
                case "dismax" -> {
                    float tie = Float.parseFloat(t.next());
                    List<Query> ds = new ArrayList<>();
                    while (t.peek().equals("(")) ds.add(parse(field, t));
                    q = new org.apache.lucene.search.DisjunctionMaxQuery(ds, tie);
                }
                case "b" -> {
                    BooleanQuery.Builder b = new BooleanQuery.Builder();
                    b.setMinimumNumberShouldMatch(Integer.parseInt(t.next()));
                    while (t.peek().equals("(")) {
                        t.expect("(");
                        BooleanClause.Occur occur = switch (t.next()) {
                            case "+" -> BooleanClause.Occur.MUST;
                            case "#" -> BooleanClause.Occur.FILTER;
                            case "?" -> BooleanClause.Occur.SHOULD;
                            case "-" -> BooleanClause.Occur.MUST_NOT;
                            default -> throw new IllegalArgumentException("bad occur");
                        };
                        b.add(parse(field, t), occur);
                        t.expect(")");
                    }
                    q = b.build();
                }
                default -> throw new IllegalArgumentException("unknown op " + op);
            }
            t.expect(")");
            return q;
        }
    }
}
