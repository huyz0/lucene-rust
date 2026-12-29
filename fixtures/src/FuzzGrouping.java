import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Supplier;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.DoubleValuesSource;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.LongValuesSource;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.Sort;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.search.grouping.AllGroupHeadsCollectorManager;
import org.apache.lucene.search.grouping.AllGroupsCollectorManager;
import org.apache.lucene.search.grouping.DistinctValuesCollector;
import org.apache.lucene.search.grouping.DistinctValuesCollectorManager;
import org.apache.lucene.search.grouping.DoubleRangeFactory;
import org.apache.lucene.search.grouping.DoubleRangeGroupSelector;
import org.apache.lucene.search.grouping.FirstPassGroupingCollectorManager;
import org.apache.lucene.search.grouping.GroupFacetCollector;
import org.apache.lucene.search.grouping.GroupSelector;
import org.apache.lucene.search.grouping.GroupingSearch;
import org.apache.lucene.search.grouping.LongRangeFactory;
import org.apache.lucene.search.grouping.LongRangeGroupSelector;
import org.apache.lucene.search.grouping.SearchGroup;
import org.apache.lucene.search.grouping.TermGroupFacetCollector;
import org.apache.lucene.search.grouping.TermGroupSelector;
import org.apache.lucene.search.grouping.TopGroups;
import org.apache.lucene.search.grouping.TopGroupsCollectorManager;
import org.apache.lucene.util.BytesRef;

/**
 * {@link QueryFuzz}'s grouping: a mode {@code group kind key=value;..} in {@link GenGrouping}'s
 * specs and answers, its sorts {@link QueryFuzz#sort}'s. {@code gs} is a {@code GroupingSearch} by a
 * selector, {@code mgr} the collector managers over one slice or two, {@code block} a {@code
 * GroupingSearch} by blocks, {@code facet} a {@code TermGroupFacetCollector}.
 */
final class FuzzGrouping {
  private FuzzGrouping() {}

  static Sort sort(String s) {
    return switch (s) {
      case "REL" -> Sort.RELEVANCE;
      case "IDX" -> Sort.INDEXORDER;
      default -> QueryFuzz.sort(s);
    };
  }

  static Supplier<GroupSelector<?>> selector(String spec) {
    String[] p = spec.split(":");
    return switch (p[0]) {
      case "term" -> () -> new TermGroupSelector(p[1]);
      case "long" ->
          () ->
              new LongRangeGroupSelector(
                  LongValuesSource.fromLongField(p[1]),
                  new LongRangeFactory(
                      Long.parseLong(p[2]), Long.parseLong(p[3]), Long.parseLong(p[4])));
      case "double" ->
          () ->
              new DoubleRangeGroupSelector(
                  DoubleValuesSource.fromDoubleField(p[1]),
                  new DoubleRangeFactory(
                      Double.parseDouble(p[2]), Double.parseDouble(p[3]), Double.parseDouble(p[4])));
      case "dscore" ->
          () ->
              new DoubleRangeGroupSelector(
                  DoubleValuesSource.SCORES,
                  new DoubleRangeFactory(
                      Double.parseDouble(p[1]), Double.parseDouble(p[2]), Double.parseDouble(p[3])));
      default -> throw new IllegalArgumentException(spec);
    };
  }

  /** {@code s} with its segments in two slices, every other one in each. */
  static IndexSearcher sliced(IndexSearcher s) {
    IndexSearcher out =
        new IndexSearcher(s.getIndexReader(), Runnable::run) {
          @Override
          protected LeafSlice[] slices(List<LeafReaderContext> leaves) {
            List<LeafSlice> slices = new ArrayList<>();
            for (int first = 0; first < Math.min(2, leaves.size()); first++) {
              List<LeafReaderContext> own = new ArrayList<>();
              for (int k = first; k < leaves.size(); k += 2) own.add(leaves.get(k));
              slices.add(GenGrouping.slice(own.toArray(LeafReaderContext[]::new)));
            }
            return slices.toArray(LeafSlice[]::new);
          }
        };
    out.setQueryCache(null);
    out.setSimilarity(s.getSimilarity());
    return out;
  }

  static String run(IndexSearcher s, String kind, String spec, Query q) throws Exception {
    Map<String, String> p = new HashMap<>();
    for (String kv : spec.split(";")) p.put(kv.split("=")[0], kv.split("=")[1]);
    return switch (kind) {
      case "gs" -> groupingSearch(s, p, q);
      case "mgr" -> managers(p.get("sliced").equals("1") ? sliced(s) : s, p, q);
      case "block" -> {
        GroupingSearch g = new GroupingSearch(new TermQuery(new Term("kind", "parent")));
        g.setGroupSort(sort(p.get("gs")));
        g.setSortWithinGroup(sort(p.get("ws")));
        g.setGroupDocsOffset(n(p, "gdo"));
        g.setGroupDocsLimit(n(p, "gdl"));
        IndexSearcher on = p.get("sliced").equals("1") ? sliced(s) : s;
        yield GenGrouping.topGroups(g.search(on, q, n(p, "go"), n(p, "gl")));
      }
      case "facet" -> facet(s, p, q);
      default -> throw new IllegalArgumentException(kind);
    };
  }

  private static int n(Map<String, String> p, String key) {
    return Integer.parseInt(p.get(key));
  }

  private static boolean flag(Map<String, String> p, String key) {
    return p.get(key).equals("1");
  }

  @SuppressWarnings({"unchecked", "rawtypes"})
  private static String groupingSearch(IndexSearcher s, Map<String, String> p, Query q)
      throws Exception {
    GroupingSearch g = new GroupingSearch((Supplier) selector(p.get("sel")));
    g.setGroupSort(sort(p.get("gs")));
    g.setSortWithinGroup(sort(p.get("ws")));
    g.setGroupDocsOffset(n(p, "gdo"));
    g.setGroupDocsLimit(n(p, "gdl"));
    g.setIncludeMaxScore(flag(p, "ms"));
    g.setAllGroups(flag(p, "ag"));
    g.setAllGroupHeads(flag(p, "ah"));
    g.setIgnoreDocsWithoutGroupField(flag(p, "ign"));
    String[] c = p.get("cache").split(":");
    if (c[0].equals("docs")) g.setCaching(Integer.parseInt(c[1]), c[2].equals("1"));
    if (c[0].equals("mb")) g.setCachingInMB(Double.parseDouble(c[1]), c[2].equals("1"));
    TopGroups<?> tg = g.search(s, q, n(p, "go"), n(p, "gl"));
    return GenGrouping.topGroups(tg)
        + " #groups="
        + GenGrouping.sortedVals((Collection) g.getAllMatchingGroups())
        + " #heads="
        + GenGrouping.bits(g.getAllGroupHeads());
  }

  @SuppressWarnings({"unchecked", "rawtypes"})
  private static String managers(IndexSearcher s, Map<String, String> p, Query q) throws Exception {
    Supplier sel = selector(p.get("sel"));
    Sort gs = sort(p.get("gs"));
    Sort ws = sort(p.get("ws"));
    StringBuilder b = new StringBuilder();
    Collection<SearchGroup> first =
        (Collection<SearchGroup>)
            s.search(
                q,
                new FirstPassGroupingCollectorManager(sel, gs, n(p, "go"), n(p, "gl"), flag(p, "ign")));
    b.append("first=").append(GenGrouping.searchGroups((Collection) first));
    if (!first.isEmpty()) {
      TopGroups<?> tg =
          (TopGroups<?>)
              s.search(
                  q,
                  new TopGroupsCollectorManager(
                      sel,
                      first,
                      gs,
                      ws,
                      n(p, "gdo"),
                      n(p, "gdl"),
                      flag(p, "ms"),
                      TopGroups.ScoreMergeMode.valueOf(p.get("smm"))));
      b.append(" #top=").append(GenGrouping.topGroups(tg));
      List<DistinctValuesCollector.GroupCount> distinct =
          (List)
              s.search(
                  q,
                  new DistinctValuesCollectorManager(
                      sel, first, (Supplier<GroupSelector<BytesRef>>) () -> new TermGroupSelector("g2")));
      b.append(" #distinct=");
      for (DistinctValuesCollector.GroupCount gc : distinct) {
        b.append(GenGrouping.val(gc.groupValue));
        b.append('{').append(GenGrouping.sortedVals(gc.uniqueValues)).append('}');
      }
    }
    try {
      Collection<?> all = (Collection<?>) s.search(q, new AllGroupsCollectorManager(sel));
      b.append(" #all=").append(GenGrouping.sortedVals(all));
    } catch (NullPointerException e) {
      b.append(" #all=ERR");
    }
    try {
      AllGroupHeadsCollectorManager.GroupHeadsResult heads =
          (AllGroupHeadsCollectorManager.GroupHeadsResult)
              s.search(q, new AllGroupHeadsCollectorManager(sel, ws));
      int[] h = heads.retrieveGroupHeads().clone();
      java.util.Arrays.sort(h);
      b.append(" #heads=").append(java.util.Arrays.toString(h).replace(" ", ""));
    } catch (NullPointerException e) {
      b.append(" #heads=ERR");
    }
    return b.toString();
  }

  private static String facet(IndexSearcher s, Map<String, String> p, Query q) throws Exception {
    String prefix = p.get("prefix");
    TermGroupFacetCollector c =
        TermGroupFacetCollector.createTermGroupFacetCollector(
            p.get("group"),
            p.get("field"),
            flag(p, "mv"),
            prefix.equals("-") ? null : new BytesRef(prefix),
            128);
    s.search(q, c);
    GroupFacetCollector.GroupedFacetResult res =
        c.mergeSegmentResults(n(p, "size"), n(p, "min"), flag(p, "bycount"));
    StringBuilder b = new StringBuilder();
    b.append("total=").append(res.getTotalCount());
    b.append(" missing=").append(res.getTotalMissingCount());
    for (GroupFacetCollector.FacetEntry e : res.getFacetEntries(n(p, "offset"), n(p, "limit"))) {
      b.append(' ').append(e.value().utf8ToString()).append(':').append(e.count());
    }
    return b.toString();
  }
}
