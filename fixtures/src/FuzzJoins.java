import java.io.IOException;
import org.apache.lucene.index.DocValues;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.index.OrdinalMap;
import org.apache.lucene.index.SortedDocValues;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.SortField;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.search.join.BitSetProducer;
import org.apache.lucene.search.join.JoinUtil;
import org.apache.lucene.search.join.ParentChildrenBlockJoinQuery;
import org.apache.lucene.search.join.ParentsChildrenBlockJoinQuery;
import org.apache.lucene.search.join.QueryBitSetProducer;
import org.apache.lucene.search.join.ScoreMode;
import org.apache.lucene.search.join.ToChildBlockJoinQuery;
import org.apache.lucene.search.join.ToParentBlockJoinQuery;
import org.apache.lucene.search.join.ToParentBlockJoinSortField;
import org.apache.lucene.util.packed.PackedInts;

/**
 * {@link QueryFuzz}'s joins. A block's children are {@code kind:child}, its last document {@code
 * kind:parent}.
 *
 * <pre>
 *   TP mode child            ToParentBlockJoinQuery
 *   TC parent                ToChildBlockJoinQuery
 *   PC doc child             ParentChildrenBlockJoinQuery
 *   PCS limit parent child   ParentsChildrenBlockJoinQuery
 *   JT from many to mode q          JoinUtil.createJoinQuery over terms
 *   JN from many to type mode q     ... over numbers
 *   JG mode min max from to         ... over global ordinals of kw
 * </pre>
 */
final class FuzzJoins {
  private FuzzJoins() {}

  static BitSetProducer kind(String kind) {
    return new QueryBitSetProducer(new TermQuery(new Term("kind", kind)));
  }

  private static String next(String[] tok) {
    return tok[GenExtendedQueries.pos++];
  }

  private static int number(String[] tok) {
    return Integer.parseInt(next(tok));
  }

  static OrdinalMap ordinals(IndexSearcher s) throws IOException {
    var leaves = s.getIndexReader().leaves();
    if (leaves.size() < 2) return null;
    SortedDocValues[] values = new SortedDocValues[leaves.size()];
    for (LeafReaderContext leaf : leaves) {
      values[leaf.ord] = DocValues.getSorted(leaf.reader(), "kw");
    }
    return OrdinalMap.build(null, values, PackedInts.DEFAULT);
  }

  static Query query(String op, String[] tok, IndexSearcher s) throws IOException {
    switch (op) {
      case "TP" -> {
        ScoreMode mode = ScoreMode.valueOf(next(tok));
        return new ToParentBlockJoinQuery(GenExtendedQueries.parse(tok), kind("parent"), mode);
      }
      case "TC" -> {
        return new ToChildBlockJoinQuery(GenExtendedQueries.parse(tok), kind("parent"));
      }
      case "PC" -> {
        int doc = number(tok);
        return new ParentChildrenBlockJoinQuery(kind("parent"), GenExtendedQueries.parse(tok), doc);
      }
      case "PCS" -> {
        int limit = number(tok);
        Query parent = GenExtendedQueries.parse(tok);
        Query child = GenExtendedQueries.parse(tok);
        return new ParentsChildrenBlockJoinQuery(kind("parent"), parent, child, limit);
      }
      case "JT" -> {
        String from = next(tok);
        boolean many = next(tok).equals("1");
        String to = next(tok);
        ScoreMode mode = ScoreMode.valueOf(next(tok));
        return JoinUtil.createJoinQuery(from, many, to, GenExtendedQueries.parse(tok), s, mode);
      }
      case "JN" -> {
        String from = next(tok);
        boolean many = next(tok).equals("1");
        String to = next(tok);
        Class<? extends Number> type = next(tok).equals("int") ? Integer.class : Long.class;
        ScoreMode mode = ScoreMode.valueOf(next(tok));
        Query q = GenExtendedQueries.parse(tok);
        return JoinUtil.createJoinQuery(from, many, to, type, q, s, mode);
      }
      case "JG" -> {
        ScoreMode mode = ScoreMode.valueOf(next(tok));
        int min = number(tok);
        int max = number(tok);
        Query from = GenExtendedQueries.parse(tok);
        Query to = GenExtendedQueries.parse(tok);
        return JoinUtil.createJoinQuery("kw", from, to, s, mode, ordinals(s), min, max);
      }
      default -> throw new IllegalArgumentException(op);
    }
  }

  /** {@code field~type~parents~children~missing~missing}, each order {@code asc} or {@code desc}. */
  static SortField sort(String spec) {
    String[] p = spec.split("~");
    SortField.Type type = SortField.Type.valueOf(p[1].toUpperCase(java.util.Locale.ROOT));
    return new ToParentBlockJoinSortField(
        p[0],
        type,
        p[2].equals("desc"),
        p[3].equals("desc"),
        missing(type, p[4]),
        missing(type, p[5]),
        kind("parent"),
        kind("child"));
  }

  private static Object missing(SortField.Type type, String s) {
    if (s.equals("null")) return null;
    return switch (type) {
      case STRING -> s.equals("first") ? SortField.STRING_FIRST : SortField.STRING_LAST;
      case INT -> Integer.valueOf(s);
      case LONG -> Long.valueOf(s);
      default -> Double.valueOf(s);
    };
  }
}
