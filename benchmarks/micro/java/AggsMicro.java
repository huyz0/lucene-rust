import java.io.IOException;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Collection;
import java.util.List;
import org.apache.lucene.document.LongPoint;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.DocValues;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.index.NumericDocValues;
import org.apache.lucene.index.OrdinalMap;
import org.apache.lucene.index.SortedDocValues;
import org.apache.lucene.util.LongValues;
import org.apache.lucene.index.SortedSetDocValues;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.BooleanClause;
import org.apache.lucene.search.BooleanQuery;
import org.apache.lucene.search.Collector;
import org.apache.lucene.search.CollectorManager;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.LeafCollector;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.Scorable;
import org.apache.lucene.search.ScoreMode;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.store.Directory;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.PriorityQueue;

/**
 * Java side of the terms-aggregation benchmark pair; the Rust side is {@code
 * benchmarks/rust-runner/src/micro_aggs.rs}, with the same case names. Over the benchmark corpus
 * ({@code benchmarks/.corpus/merged}, one segment: {@code keyword} {@code SORTED}, {@code cat}
 * {@code SORTED_SET}, {@code num} a {@code LongPoint}), the shape the OpenSearch plugin serves
 * natively -- {@code size: 0}, a filter, a {@code terms} aggregation on a keyword field with the
 * default {@code shard_size} of 25 -- behind a dense filter. Lucene has no terms aggregation, so this
 * side is OpenSearch's: the collector {@code GlobalOrdinalsStringTermsAggregator} gives a keyword
 * field without sub-aggregations (its {@code DenseGlobalOrds} strategy: each match's ordinal read
 * with {@code advanceExact}/{@code ordValue} -- through the singleton for a {@code SORTED_SET} of
 * one value per document -- and its count incremented, in the one pass over the matches), then
 * {@code buildAggregations}' top {@code shard_size} by count desc, ordinal asc, through Lucene's
 * {@code PriorityQueue}, the kept terms read by {@code lookupOrd}. The segmented input maps each leaf ordinal through a shared global dictionary. Each case prints a {@code #check} digest of its buckets the report compares
 * first.
 */
public final class AggsMicro {
  static long warmupMs = Long.getLong("warmupMs", 1500);
  static long measureMs = Long.getLong("measureMs", 2000);
  static long sink;
  static final int SHARD_SIZE = 25;

  interface Op {
    long run() throws IOException;
  }

  static void measure(String name, Op op) throws IOException {
    loop(op, warmupMs);
    long start = System.nanoTime();
    long units = loop(op, measureMs);
    long elapsed = System.nanoTime() - start;
    System.out.printf("%s\t%.3f\t%d%n", name, (double) elapsed / units, units);
    System.out.flush();
  }

  static long loop(Op op, long budgetMs) throws IOException {
    long budgetNs = budgetMs * 1_000_000L;
    long units = 0;
    long start = System.nanoTime();
    do {
      units += op.run();
    } while (System.nanoTime() - start < budgetNs);
    if (sink == 0xDEADBEEFL) System.err.print("");
    return units;
  }

  /** Resolve the winning keys against the same ordinals used when counting. */
  static final class Dictionary {
    final SortedSetDocValues[] leaves;
    final OrdinalMap map;

    Dictionary(DirectoryReader reader, String field) throws IOException {
      leaves = new SortedSetDocValues[reader.leaves().size()];
      for (LeafReaderContext ctx : reader.leaves()) {
        leaves[ctx.ord] = DocValues.getSortedSet(ctx.reader(), field);
      }
      map = leaves.length == 1 ? null : OrdinalMap.build(null, leaves, 0.25f);
    }

    BytesRef lookup(long ord) throws IOException {
      if (map == null) return leaves[0].lookupOrd(ord);
      return leaves[map.getFirstSegmentNumber(ord)].lookupOrd(map.getFirstSegmentOrd(ord));
    }
  }

  static final class Counts implements Collector {
    final String field;
    final Dictionary dict;
    final boolean metrics;
    final long[] counts;
    long count, sum;

    Counts(String field, Dictionary dict, boolean metrics) {
      this.field = field;
      this.dict = dict;
      this.metrics = metrics;
      counts = new long[Math.toIntExact(dict.map == null
          ? dict.leaves[0].getValueCount() : dict.map.getValueCount())];
    }

    @Override
    public LeafCollector getLeafCollector(LeafReaderContext ctx) throws IOException {
      SortedSetDocValues local = DocValues.getSortedSet(ctx.reader(), field);
      SortedDocValues single = DocValues.unwrapSingleton(local);
      NumericDocValues numbers = metrics ? DocValues.getNumeric(ctx.reader(), "num") : null;
      LongValues ords = dict.map == null ? null : dict.map.getGlobalOrds(ctx.ord);
      return new LeafCollector() {
        @Override
        public void setScorer(Scorable scorer) {}

        void add(long ord) {
          counts[(int) (ords == null ? ord : ords.get(ord))]++;
        }

        @Override
        public void collect(int doc) throws IOException {
          if (numbers != null && numbers.advanceExact(doc)) {
            count++;
            sum += numbers.longValue();
          }
          if (single != null) {
            if (single.advanceExact(doc)) add(single.ordValue());
          } else if (local.advanceExact(doc)) {
            for (int i = 0; i < local.docValueCount(); i++) add(local.nextOrd());
          }
        }
      };
    }

    @Override
    public ScoreMode scoreMode() {
      return ScoreMode.COMPLETE_NO_SCORES;
    }
  }

  /** {@code buildAggregations}: the digest of the top {@code shard_size} buckets. */
  static long buckets(Counts result, boolean check) throws IOException {
    long[] counts = result.counts;
    PriorityQueue<long[]> pq =
        new PriorityQueue<>(SHARD_SIZE) {
          @Override
          protected boolean lessThan(long[] a, long[] b) {
            // Least competitive first: the lower count, then the higher ordinal.
            return a[1] != b[1] ? a[1] < b[1] : a[0] > b[0];
          }
        };
    long total = 0;
    for (int ord = 0; ord < counts.length; ord++) {
      long n = counts[ord];
      if (n == 0) continue;
      total += n;
      pq.insertWithOverflow(new long[] {ord, n});
    }
    long[][] kept = new long[pq.size()][];
    long keptDocs = 0;
    for (int i = 0; i < kept.length; i++) {
      kept[i] = pq.pop();
      keptDocs += kept[i][1];
    }
    Arrays.sort(kept, (a, b) -> Long.compare(a[0], b[0]));
    long h = result.metrics ? result.count * 31 + Double.doubleToRawLongBits(result.sum) : 0;
    h = (h * 31 + total - keptDocs) * 31 + kept.length;
    for (long[] b : kept) {
      BytesRef term = result.dict.lookup(b[0]);
      h = (h * 31 + b[1]) * 31 + term.length;
      if (check) {
        for (int i = 0; i < term.length; i++) {
          h = (h ^ (term.bytes[term.offset + i] & 0xffL)) * 0x100000001b3L;
        }
      }
    }
    return h;
  }

  static long aggregate(IndexSearcher s, Query q, String field, Dictionary dict, boolean metrics, boolean check) throws IOException {
    Counts counts =
        s.search(
            q,
            new CollectorManager<Counts, Counts>() {
              @Override
              public Counts newCollector() {
                return new Counts(field, dict, metrics);
              }

              @Override
              public Counts reduce(Collection<Counts> collectors) {
                if (collectors.size() != 1) throw new AssertionError("expected serial collection");
                return collectors.iterator().next();
              }
            });
    return buckets(counts, check);
  }

  /** One count and sum per leaf, reduced in segment order. */
  static long reduceMetrics(IndexSearcher searcher, Query q) throws IOException {
    int n = searcher.getIndexReader().leaves().size();
    long[] counts = new long[n];
    long[] sums = new long[n];
    searcher.search(q, new Collector() {
      @Override
      public ScoreMode scoreMode() {
        return ScoreMode.COMPLETE_NO_SCORES;
      }

      @Override
      public LeafCollector getLeafCollector(LeafReaderContext ctx) throws IOException {
        NumericDocValues values = DocValues.getNumeric(ctx.reader(), "num");
        return new LeafCollector() {
          @Override
          public void setScorer(Scorable scorer) {}

          @Override
          public void collect(int doc) throws IOException {
            if (values.advanceExact(doc)) {
              counts[ctx.ord]++;
              sums[ctx.ord] += values.longValue();
            }
          }
        };
      }
    });
    return Arrays.stream(counts).sum() * 31 + Double.doubleToRawLongBits(Arrays.stream(sums).sum());
  }

  static Query filter(Query q) {
    return new BooleanQuery.Builder().add(q, BooleanClause.Occur.FILTER).build();
  }

  public static void main(String[] args) throws IOException {
    Path dir = Path.of(args[0]);
    try (Directory d = FSDirectory.open(dir);
        DirectoryReader reader = DirectoryReader.open(d)) {
      IndexSearcher s = new IndexSearcher(reader);
      s.setQueryCache(null);
      String[] names = {"aggs_terms_dense_term", "aggs_terms_mid_term", "aggs_terms_dense_range",
          "aggs_stats_dense_term", "aggs_stats_sparse_term"};
      Query[] queries = {
        filter(new TermQuery(new Term("body", "t0"))),
        filter(new TermQuery(new Term("body", "t5"))),
        filter(LongPoint.newRangeQuery("num", 0, 700_000)),
        filter(new TermQuery(new Term("body", "t0"))),
        filter(new TermQuery(new Term("body", "t2s"))),
      };
      for (String label : List.of("dense", "sparse")) {
        String name = "aggs_reduce_" + label;
        Query query = filter(new TermQuery(new Term("body", label.equals("dense") ? "t0" : "t2s")));
        System.out.printf("#check\t%s\t%016x\t1%n", name, reduceMetrics(s, query));
        measure(name, () -> {
          sink += reduceMetrics(s, query);
          return 1;
        });
      }
      for (String field : List.of("keyword", "cat")) {
        Dictionary dict = new Dictionary(reader, field);
        for (int i = 0; i < names.length; i++) {
          boolean metrics = names[i].startsWith("aggs_stats_");
          String name = names[i] + "_" + field;
          Query q = queries[i];
          System.out.printf("#check\t%s\t%016x\t1%n", name, aggregate(s, q, field, dict, metrics, true));
          measure(
              name,
              () -> {
                sink += aggregate(s, q, field, dict, metrics, false);
                return 1;
              });
        }
      }
    }
  }
}
