import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.apache.lucene.document.Document;
import org.apache.lucene.facet.DrillDownQuery;
import org.apache.lucene.facet.DrillSideways;
import org.apache.lucene.facet.FacetField;
import org.apache.lucene.facet.FacetResult;
import org.apache.lucene.facet.Facets;
import org.apache.lucene.facet.FacetsCollector;
import org.apache.lucene.facet.FacetsCollectorManager;
import org.apache.lucene.facet.FacetsConfig;
import org.apache.lucene.facet.LongValueFacetCounts;
import org.apache.lucene.facet.MultiDoubleValuesSource;
import org.apache.lucene.facet.MultiLongValuesSource;
import org.apache.lucene.facet.StringDocValuesReaderState;
import org.apache.lucene.facet.StringValueFacetCounts;
import org.apache.lucene.facet.range.DoubleRange;
import org.apache.lucene.facet.range.DoubleRangeFacetCounts;
import org.apache.lucene.facet.range.LongRange;
import org.apache.lucene.facet.range.LongRangeFacetCounts;
import org.apache.lucene.facet.sortedset.ConcurrentSortedSetDocValuesFacetCounts;
import org.apache.lucene.facet.sortedset.DefaultSortedSetDocValuesReaderState;
import org.apache.lucene.facet.sortedset.SortedSetDocValuesFacetCounts;
import org.apache.lucene.facet.sortedset.SortedSetDocValuesFacetField;
import org.apache.lucene.facet.taxonomy.AssociationAggregationFunction;
import org.apache.lucene.facet.taxonomy.FastTaxonomyFacetCounts;
import org.apache.lucene.facet.taxonomy.FloatAssociationFacetField;
import org.apache.lucene.facet.taxonomy.IntAssociationFacetField;
import org.apache.lucene.facet.taxonomy.TaxonomyFacetFloatAssociations;
import org.apache.lucene.facet.taxonomy.TaxonomyFacetIntAssociations;
import org.apache.lucene.facet.taxonomy.TaxonomyReader;
import org.apache.lucene.search.DoubleValuesSource;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.LongValuesSource;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.Sort;
import org.apache.lucene.search.TopFieldDocs;

/**
 * {@link QueryFuzz}'s facets. A document's facet cells are {@code fc=dim/path/..} (taxonomy),
 * {@code fs=dim/path/..} (sorted set), {@code fia=dim:label:int} and {@code ffa=dim:label:float}
 * (associations). A mode {@code facet kind args} counts over the query's hits and answers with every
 * call of {@link Facets}, a call that throws as {@code !}:
 *
 * <pre>
 *   taxo                       iassoc sum|max       fassoc sum|max      tscore sum|max
 *   ss | css (concurrent)      long field           str field
 *   lrange field ranges        drange field ranges  each | fast-match-query or not
 *   sideways taxo|state seq|conc|atonce n steps     dim/path;dim/path..
 *   sidesort taxo|state scores n keys steps
 *   sorted scores n keys
 * </pre>
 *
 * A range is {@code lo:hi:1:0}, whether it includes each end last.
 */
final class FuzzFacets {
  private FuzzFacets() {}

  static final ExecutorService EXECUTOR =
      Executors.newFixedThreadPool(
          2,
          r -> {
            Thread t = new Thread(r);
            t.setDaemon(true);
            return t;
          });

  static final FacetsConfig CONFIG = new FacetsConfig();

  static {
    CONFIG.setHierarchical("A", true);
    CONFIG.setMultiValued("A", true);
    CONFIG.setMultiValued("M", true);
    CONFIG.setRequireDimCount("M", true);
    CONFIG.setHierarchical("SA", true);
    CONFIG.setMultiValued("SA", true);
    CONFIG.setMultiValued("SM", true);
    CONFIG.setRequireDimCount("SM", true);
    for (String d : new String[] {"SA", "SB", "SM"}) CONFIG.setIndexFieldName(d, "$ss");
    CONFIG.setIndexFieldName("IA", "$ia");
    CONFIG.setMultiValued("IA", true);
    CONFIG.setIndexFieldName("FA", "$fa");
    CONFIG.setMultiValued("FA", true);
  }

  static void add(Document doc, String field, String v) {
    if (field.equals("fc") || field.equals("fs")) {
      int cut = v.indexOf('/');
      String dim = v.substring(0, cut);
      String[] path = v.substring(cut + 1).split("/");
      doc.add(
          field.equals("fc")
              ? new FacetField(dim, path)
              : new SortedSetDocValuesFacetField(dim, path));
      return;
    }
    String[] p = v.split(":");
    doc.add(
        field.equals("fia")
            ? new IntAssociationFacetField(Integer.parseInt(p[2]), p[0], p[1])
            : new FloatAssociationFacetField(Float.parseFloat(p[2]), p[0], p[1]));
  }

  interface Call {
    String get() throws Exception;
  }

  private static void put(StringBuilder out, Call call) {
    String s;
    try {
      s = call.get();
    } catch (NullPointerException e) {
      // SortedSetDocValuesFacetCounts, asked for a hierarchical dim no document has: other dims
      // answer null.
      s = "null";
    } catch (Exception e) {
      s = "!";
    }
    out.append(' ').append(s);
  }

  static String probe(Facets f, boolean ordered, String... dims) throws Exception {
    StringBuilder out = new StringBuilder();
    put(out, () -> GenDrillDown.list(f.getAllDims(3)));
    put(out, () -> GenDrillDown.list(f.getTopDims(2, 2)));
    for (String d : dims) {
      put(out, () -> GenValueFacets.res(f.getTopChildren(2, d), false));
      put(out, () -> GenValueFacets.res(f.getTopChildren(1000, d), false));
      put(out, () -> GenValueFacets.res(f.getAllChildren(d), !ordered));
      FacetResult top = null;
      try {
        top = f.getTopChildren(2, d);
      } catch (Exception e) {
        // The first call answered for it.
      }
      String label =
          top == null || top.labelValues.length == 0 ? "zz" : top.labelValues[0].label;
      put(out, () -> GenValueFacets.num(f.getSpecificValue(d, label)));
      put(out, () -> GenValueFacets.res(f.getTopChildren(3, d, label), false));
      put(out, () -> GenValueFacets.res(f.getAllChildren(d, label), !ordered));
    }
    return out.substring(1);
  }

  static DrillDownQuery drillDown(Query base, String steps) {
    DrillDownQuery q = new DrillDownQuery(CONFIG, base);
    for (String step : steps.split(";")) {
      int cut = step.indexOf('/');
      if (cut < 0) q.add(step);
      else q.add(step.substring(0, cut), step.substring(cut + 1).split("/"));
    }
    return q;
  }

  static String[] dims(String steps) {
    List<String> out = new ArrayList<>();
    for (String step : steps.split(";")) {
      String d = step.split("/")[0];
      if (!out.contains(d)) out.add(d);
    }
    return out.toArray(String[]::new);
  }

  private static AssociationAggregationFunction function(String s) {
    return s.equals("sum") ? AssociationAggregationFunction.SUM : AssociationAggregationFunction.MAX;
  }

  static String run(IndexSearcher s, TaxonomyReader taxo, String mode, Query q) throws Exception {
    int bar = mode.indexOf(" | ");
    Query fast = bar < 0 ? null : QueryFuzz.query(mode.substring(bar + 3));
    String[] m = (bar < 0 ? mode : mode.substring(0, bar)).split(" ");
    switch (m[1]) {
      case "sideways", "sidesort" -> {
        return sideways(s, taxo, m, q);
      }
      case "sorted" -> {
        Sort sort = QueryFuzz.sort(m[4]);
        var r =
            FacetsCollectorManager.search(
                s, q, Integer.parseInt(m[3]), sort, m[2].equals("1"), new FacetsCollectorManager());
        return QueryFuzz.sorted(sort, r.topDocs(), true)
            + " "
            + GenDrillDown.digest(r.facetsCollector());
      }
      default -> {}
    }
    boolean scores = m[1].equals("tscore");
    FacetsCollector fc = s.search(q, new FacetsCollectorManager(scores));
    String digest = GenDrillDown.digest(fc) + " ";
    return digest
        + switch (m[1]) {
          case "taxo" -> probe(new FastTaxonomyFacetCounts(taxo, CONFIG, fc), false, "A", "B", "M", "SB");
          case "iassoc" ->
              probe(new TaxonomyFacetIntAssociations("$ia", taxo, CONFIG, fc, function(m[2])), false, "IA");
          case "fassoc" ->
              probe(
                  new TaxonomyFacetFloatAssociations("$fa", taxo, CONFIG, fc, function(m[2])), false, "FA");
          case "tscore" ->
              probe(
                  new TaxonomyFacetFloatAssociations(
                      taxo, CONFIG, fc, function(m[2]), DoubleValuesSource.SCORES),
                  false,
                  "A",
                  "B",
                  "M");
          case "ss" ->
              probe(new SortedSetDocValuesFacetCounts(state(s), fc), false, "SA", "SB", "SM", "A");
          case "css" ->
              probe(
                  new ConcurrentSortedSetDocValuesFacetCounts(state(s), fc, EXECUTOR),
                  false,
                  "SA",
                  "SB",
                  "SM",
                  "A");
          case "long" -> probe(new LongValueFacetCounts(m[2], fc), false, m[2]);
          case "str" ->
              probe(
                  new StringValueFacetCounts(
                      new StringDocValuesReaderState(s.getIndexReader(), m[2]), fc),
                  false,
                  m[2]);
          case "lrange" -> {
            List<LongRange> ranges = new ArrayList<>();
            for (String r : m[3].split(";")) ranges.add(longRange(r));
            yield probe(
                new LongRangeFacetCounts(m[2], (MultiLongValuesSource) null, fc, fast, ranges.toArray(LongRange[]::new)),
                true,
                m[2]);
          }
          case "drange" -> {
            List<DoubleRange> ranges = new ArrayList<>();
            for (String r : m[3].split(";")) ranges.add(doubleRange(r));
            yield probe(
                new DoubleRangeFacetCounts(m[2], (MultiDoubleValuesSource) null, fc, fast, ranges.toArray(DoubleRange[]::new)),
                true,
                m[2]);
          }
          default -> throw new IllegalArgumentException(mode);
        };
  }

  static LongRange longRange(String r) {
    String[] p = r.split(":");
    return new LongRange(
        r, Long.parseLong(p[0]), p[2].equals("1"), Long.parseLong(p[1]), p[3].equals("1"));
  }

  static DoubleRange doubleRange(String r) {
    String[] p = r.split(":");
    return new DoubleRange(
        r, Double.parseDouble(p[0]), p[2].equals("1"), Double.parseDouble(p[1]), p[3].equals("1"));
  }

  /**
   * {@code FR long|double field range fast query?}: a range's own query over the field's values, over
   * the fast match's documents or all.
   */
  static Query range(String[] tok) {
    boolean longs = tok[GenExtendedQueries.pos++].equals("long");
    String field = tok[GenExtendedQueries.pos++];
    String range = tok[GenExtendedQueries.pos++];
    boolean filtered = !tok[GenExtendedQueries.pos++].equals("0");
    Query fast = filtered ? GenExtendedQueries.parse(tok) : null;
    return longs
        ? longRange(range).getQuery(fast, LongValuesSource.fromLongField(field))
        : doubleRange(range).getQuery(fast, DoubleValuesSource.fromDoubleField(field));
  }

  private static DefaultSortedSetDocValuesReaderState state(IndexSearcher s) throws Exception {
    return new DefaultSortedSetDocValuesReaderState(s.getIndexReader(), "$ss", CONFIG);
  }

  private static String sideways(IndexSearcher s, TaxonomyReader taxo, String[] m, Query q)
      throws Exception {
    boolean sorted = m[1].equals("sidesort");
    boolean atOnce = m[3].equals("atonce");
    DrillSideways ds =
        new DrillSideways(
            s,
            CONFIG,
            m[2].equals("taxo") ? taxo : null,
            m[2].equals("taxo") ? null : state(s),
            m[3].equals("conc") ? EXECUTOR : null) {
          @Override
          protected boolean scoreSubDocsAtOnce() {
            return atOnce;
          }
        };
    int n = Integer.parseInt(m[4]);
    DrillDownQuery dd = drillDown(q, m[m.length - 1]);
    StringBuilder out = new StringBuilder();
    DrillSideways.DrillSidewaysResult r;
    if (sorted) {
      Sort sort = QueryFuzz.sort(m[5]);
      r = ds.search(dd, null, null, n, sort, m[3].equals("1"));
      out.append(QueryFuzz.sorted(sort, (TopFieldDocs) r.hits, true));
    } else {
      r = ds.search(dd, n);
      out.append(QueryFuzz.scored(r.hits));
    }
    out.append(' ').append(GenDrillDown.digest(r.drillDownFacetsCollector));
    out.append(' ').append(GenDrillDown.sideways(r));
    return out.append(' ').append(probe(r.facets, false, dims(m[m.length - 1]))).toString();
  }
}
