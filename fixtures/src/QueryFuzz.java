import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.stream.Stream;
import org.apache.lucene.analysis.TokenStream;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.analysis.tokenattributes.CharTermAttribute;
import org.apache.lucene.analysis.tokenattributes.PositionIncrementAttribute;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.DoublePoint;
import org.apache.lucene.document.DoubleDocValuesField;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.FieldType;
import org.apache.lucene.document.IntPoint;
import org.apache.lucene.document.KnnByteVectorField;
import org.apache.lucene.document.KnnFloatVectorField;
import org.apache.lucene.document.LongPoint;
import org.apache.lucene.document.NumericDocValuesField;
import org.apache.lucene.document.SortedDocValuesField;
import org.apache.lucene.document.SortedNumericDocValuesField;
import org.apache.lucene.document.SortedSetDocValuesField;
import org.apache.lucene.document.StringField;
import org.apache.lucene.document.TextField;
import org.apache.lucene.facet.taxonomy.TaxonomyReader;
import org.apache.lucene.facet.taxonomy.directory.DirectoryTaxonomyReader;
import org.apache.lucene.facet.taxonomy.directory.DirectoryTaxonomyWriter;
import org.apache.lucene.index.ByteVectorValues;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.FloatVectorValues;
import org.apache.lucene.index.IndexOptions;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.index.NoMergePolicy;
import org.apache.lucene.index.Term;
import org.apache.lucene.index.VectorSimilarityFunction;
import org.apache.lucene.queries.intervals.IntervalQuery;
import org.apache.lucene.search.ByteVectorSimilarityQuery;
import org.apache.lucene.search.ConjunctionUtils;
import org.apache.lucene.search.DocIdSetIterator;
import org.apache.lucene.search.FieldDoc;
import org.apache.lucene.search.FloatVectorSimilarityQuery;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.KnnByteVectorQuery;
import org.apache.lucene.search.KnnFloatVectorQuery;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.ScoreMode;
import org.apache.lucene.search.Scorer;
import org.apache.lucene.search.Sort;
import org.apache.lucene.search.SortField;
import org.apache.lucene.search.SortedNumericSelector;
import org.apache.lucene.search.SortedNumericSortField;
import org.apache.lucene.search.SortedSetSelector;
import org.apache.lucene.search.SortedSetSortField;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.search.TopFieldCollectorManager;
import org.apache.lucene.search.TopScoreDocCollectorManager;
import org.apache.lucene.search.TotalHits;
import org.apache.lucene.search.VectorScorer;
import org.apache.lucene.search.Weight;
import org.apache.lucene.store.Directory;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.Bits;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.NumericUtils;

/**
 * Lucene's half of the random query comparison ({@code scripts/query-fuzz.py}): builds an index
 * from the documents the script generated and answers its queries, in the prefix grammar of {@link
 * GenExtendedQueries#parse} with {@link GenSpans#query} ({@code SP spec}) and {@link
 * GenIntervals#source} ({@code IV field spec}), vectors ({@link #vectors}), {@link FuzzJoins}, {@link FuzzGeo} ({@code GQ spec}) and facet
 * ranges ({@link FuzzFacets#range}) added. {@code
 * crates/lucene-search-integration/examples/query_fuzz} is the other half.
 *
 * <p>One request a line on standard input, tab-separated, one answer a line:
 *
 * <pre>
 *   build  documents-file  directory   writes the index
 *   open   directory  similarity       searches it from now on
 *   run    mode  query                 {@code top n threshold}, {@code page n threshold} (the page
 *                                      after the first), {@code count}, {@code sort keys n
 *                                      threshold page}, {@code exact field n vector} (the
 *                                      nearest of the documents the query matches, by a scan),
 *                                      {@link FuzzFacets}'s {@code facet}, {@link FuzzGrouping}'s
 *                                      {@code group}, {@link FuzzGeo}'s {@code nearest}
 * </pre>
 *
 * <p>The documents file has a line per document ({@code D}, then {@code field=value} cells), {@code
 * C} for the children of the next one, indexed with it as a block, {@code S} where a segment ends, {@code X ids} for the deletions made at the end, and {@code O key} first
 * for an index sort.
 */
public final class QueryFuzz {
  private QueryFuzz() {}

  /** The tokens {@code word@increment ...}, or {@code word} for the next position. */
  static final class Tokens extends TokenStream {
    private final String[] tokens;
    private int at;
    private final CharTermAttribute term = addAttribute(CharTermAttribute.class);
    private final PositionIncrementAttribute inc = addAttribute(PositionIncrementAttribute.class);

    Tokens(String text) {
      tokens = text.isEmpty() ? new String[0] : text.split(" ");
    }

    @Override
    public boolean incrementToken() {
      if (at == tokens.length) return false;
      clearAttributes();
      String t = tokens[at++];
      int p = t.lastIndexOf('@');
      term.append(p < 0 ? t : t.substring(0, p));
      inc.setPositionIncrement(p < 0 ? 1 : Integer.parseInt(t.substring(p + 1)));
      return true;
    }
  }

  /** Frequencies without positions or norms. */
  static final FieldType FREQS = new FieldType();

  static {
    FREQS.setIndexOptions(IndexOptions.DOCS_AND_FREQS);
    FREQS.setOmitNorms(true);
    FREQS.freeze();
  }

  static float[] floats(String s) {
    return GenExtendedQueries.floats(s);
  }

  static byte[] bytes(String s) {
    String[] p = s.split(",");
    byte[] out = new byte[p.length];
    for (int k = 0; k < p.length; k++) out[k] = Byte.parseByte(p[k]);
    return out;
  }

  /**
   * {@code KQ field k vector filters filter?} (the nearest by the graph) and {@code VQ field
   * similarity vector filters filter?} (every vector at least that similar).
   */
  static Query vectors(String op, String[] tok) {
    String field = tok[GenExtendedQueries.pos++];
    String n = tok[GenExtendedQueries.pos++];
    String target = tok[GenExtendedQueries.pos++];
    boolean filtered = !tok[GenExtendedQueries.pos++].equals("0");
    Query filter = filtered ? GenExtendedQueries.parse(tok) : null;
    boolean floats = field.equals("vec");
    if (op.equals("KQ")) {
      int k = Integer.parseInt(n);
      return floats
          ? new KnnFloatVectorQuery(field, floats(target), k, filter)
          : new KnnByteVectorQuery(field, bytes(target), k, filter);
    }
    float similarity = Float.parseFloat(n);
    return floats
        ? new FloatVectorSimilarityQuery.Adaptive(field, floats(target), similarity, filter)
        : new ByteVectorSimilarityQuery.Adaptive(field, bytes(target), similarity, filter);
  }

  /** The {@code n} nearest of the documents {@code q} matches, every vector scored. */
  static String exact(IndexSearcher searcher, String field, int n, String target, Query q)
      throws IOException {
    Weight weight = searcher.createWeight(searcher.rewrite(q), ScoreMode.COMPLETE_NO_SCORES, 1);
    List<ScoreDoc> hits = new ArrayList<>();
    for (LeafReaderContext leaf : searcher.getIndexReader().leaves()) {
      Scorer scorer = weight.scorer(leaf);
      if (scorer == null) continue;
      VectorScorer vectors;
      if (field.equals("vec")) {
        FloatVectorValues values = leaf.reader().getFloatVectorValues(field);
        vectors = values == null ? null : values.scorer(floats(target));
      } else {
        ByteVectorValues values = leaf.reader().getByteVectorValues(field);
        vectors = values == null ? null : values.scorer(bytes(target));
      }
      if (vectors == null) continue;
      Bits live = leaf.reader().getLiveDocs();
      DocIdSetIterator both =
          ConjunctionUtils.intersectIterators(List.of(scorer.iterator(), vectors.iterator()));
      for (int d = both.nextDoc(); d != DocIdSetIterator.NO_MORE_DOCS; d = both.nextDoc()) {
        if (live == null || live.get(d)) hits.add(new ScoreDoc(leaf.docBase + d, vectors.score()));
      }
    }
    hits.sort(
        Comparator.comparingDouble((ScoreDoc h) -> -h.score).thenComparingInt((ScoreDoc h) -> h.doc));
    StringBuilder out = new StringBuilder(Math.min(n, hits.size()) + " eq");
    for (ScoreDoc h : hits.subList(0, Math.min(n, hits.size()))) {
      out.append(' ').append(h.doc).append(':');
      out.append(Integer.toHexString(Float.floatToRawIntBits(h.score)));
    }
    return out.toString();
  }

  static void add(Document doc, String field, String v) {
    switch (field) {
      case "id" -> doc.add(new StringField(field, v, Field.Store.NO));
      case "body", "title" -> doc.add(new TextField(field, new Tokens(v)));
      case "freq" -> doc.add(new Field(field, new Tokens(v), FREQS));
      case "kw" -> {
        doc.add(new StringField(field, v, Field.Store.NO));
        doc.add(new SortedDocValuesField(field, new BytesRef(v)));
      }
      case "tag" -> {
        doc.add(new StringField(field, v, Field.Store.NO));
        doc.add(new SortedSetDocValuesField(field, new BytesRef(v)));
      }
      case "num" -> {
        doc.add(new LongPoint(field, Long.parseLong(v)));
        doc.add(new NumericDocValuesField(field, Long.parseLong(v)));
      }
      case "mnum" -> {
        doc.add(new LongPoint(field, Long.parseLong(v)));
        doc.add(new SortedNumericDocValuesField(field, Long.parseLong(v)));
      }
      case "i" -> {
        doc.add(new IntPoint(field, Integer.parseInt(v)));
        doc.add(new SortedNumericDocValuesField(field, Integer.parseInt(v)));
      }
      case "d" -> {
        double d = Double.parseDouble(v);
        doc.add(new DoublePoint(field, d));
        doc.add(new SortedNumericDocValuesField(field, NumericUtils.doubleToSortableLong(d)));
      }
      case "sk" -> doc.add(NumericDocValuesField.indexedField(field, Long.parseLong(v)));
      case "vec" -> {
        String[] p = v.split(":");
        doc.add(new KnnFloatVectorField(field, floats(p[1]), VectorSimilarityFunction.valueOf(p[0])));
      }
      case "bvec" -> {
        String[] p = v.split(":");
        doc.add(new KnnByteVectorField(field, bytes(p[1]), VectorSimilarityFunction.valueOf(p[0])));
      }
      case "p2" -> {
        String[] p = v.split(",");
        doc.add(new IntPoint(field, Integer.parseInt(p[0]), Integer.parseInt(p[1])));
      }
      case "kind" -> doc.add(new StringField(field, v, Field.Store.NO));
      case "g2" -> doc.add(new SortedDocValuesField(field, new BytesRef(v)));
      case "dd" -> doc.add(new DoubleDocValuesField(field, Double.parseDouble(v)));
      case "ll", "xy", "g3", "shape", "xs" -> FuzzGeo.add(doc, field, v);
      case "fc", "fs", "fia", "ffa" -> FuzzFacets.add(doc, field, v);
      default -> throw new IllegalArgumentException(field);
    }
  }

  static Path taxonomy(Path index) {
    return index.resolveSibling(index.getFileName() + "-taxo");
  }

  static void clean(Path dir) throws IOException {
    if (Files.exists(dir)) {
      try (Stream<Path> s = Files.walk(dir)) {
        s.sorted(Comparator.reverseOrder()).forEach(p -> p.toFile().delete());
      }
    }
    Files.createDirectories(dir);
  }

  static String build(Path documents, Path out) throws IOException {
    clean(out);
    clean(taxonomy(out));
    List<String> lines = Files.readAllLines(documents);
    IndexWriterConfig cfg = new IndexWriterConfig(new StandardAnalyzer());
    cfg.setUseCompoundFile(false);
    cfg.setMergePolicy(NoMergePolicy.INSTANCE);
    cfg.setRAMBufferSizeMB(256);
    cfg.setMaxBufferedDocs(IndexWriterConfig.DISABLE_AUTO_FLUSH);
    if (!lines.isEmpty() && lines.get(0).startsWith("O\t")) {
      cfg.setIndexSort(sort(lines.remove(0).substring(2)));
    }
    try (Directory dir = FSDirectory.open(out);
        Directory taxo = FSDirectory.open(taxonomy(out));
        IndexWriter w = new IndexWriter(dir, cfg);
        DirectoryTaxonomyWriter tw = new DirectoryTaxonomyWriter(taxo)) {
      List<Document> block = new ArrayList<>();
      for (String line : lines) {
        String[] cells = line.split("\t");
        switch (cells[0]) {
          case "S" -> {
            // Children the cutting down left without a parent.
            if (!block.isEmpty()) w.addDocuments(block);
            block.clear();
            w.commit();
          }
          case "X" -> {
            for (String id : cells[1].split(",")) w.deleteDocuments(new Term("id", id));
          }
          default -> {
            Document doc = new Document();
            for (int k = 1; k < cells.length; k++) {
              int eq = cells[k].indexOf('=');
              add(doc, cells[k].substring(0, eq), cells[k].substring(eq + 1));
            }
            block.add(FuzzFacets.CONFIG.build(tw, doc));
            if (cells[0].equals("D")) {
              if (block.size() == 1) w.addDocument(block.get(0));
              else w.addDocuments(block);
              block.clear();
            }
          }
        }
      }
      if (!block.isEmpty()) w.addDocuments(block);
      tw.commit();
      w.commit();
    }
    return "ok";
  }

  /**
   * {@code score}, {@code doc} or {@code field:type:min|max:asc|desc:first|last},
   * {@link FuzzGeo#sort}'s after {@code geo:} or {@link FuzzJoins#sort}'s after {@code join:}, by
   * commas.
   */
  static Sort sort(String spec) {
    List<SortField> keys = new ArrayList<>();
    for (String k : spec.split(",")) {
      if (k.startsWith("geo:")) {
        keys.add(FuzzGeo.sort(k.substring(4)));
        continue;
      }
      if (k.startsWith("join:")) {
        keys.add(FuzzJoins.sort(k.substring(5)));
        continue;
      }
      if (k.contains(":string:")) {
        String[] p = k.split(":");
        SortedSetSortField f =
            new SortedSetSortField(
                p[0],
                p[3].equals("desc"),
                p[2].equals("max") ? SortedSetSelector.Type.MAX : SortedSetSelector.Type.MIN);
        f.setMissingValue(p[4].equals("last") ? SortField.STRING_LAST : SortField.STRING_FIRST);
        keys.add(f);
      } else {
        keys.add(GenSortedSearch.sort(k).getSort()[0]);
      }
    }
    return new Sort(keys.toArray(SortField[]::new));
  }

  static String total(TopDocs td) {
    return td.totalHits.value()
        + (td.totalHits.relation() == TotalHits.Relation.EQUAL_TO ? " eq" : " gte");
  }

  static String scored(TopDocs td) {
    StringBuilder out = new StringBuilder(total(td));
    for (ScoreDoc sd : td.scoreDocs) {
      out.append(' ').append(sd.doc).append(':');
      out.append(Integer.toHexString(Float.floatToRawIntBits(sd.score)));
    }
    return out.toString();
  }

  static Object value(SortField f, Object v) {
    if (v == null) return "n";
    if (v instanceof BytesRef b) return "s" + b.utf8ToString();
    if (f.getType() == SortField.Type.CUSTOM && !(f instanceof SortedNumericSortField)) {
      return v instanceof Double d ? NumericUtils.doubleToSortableLong(d) : v;
    }
    return GenSortedSearch.comparable(f, v);
  }

  static String sorted(Sort sort, TopDocs td, boolean scores) {
    StringBuilder out = new StringBuilder(total(td));
    for (ScoreDoc sd : td.scoreDocs) {
      out.append(' ').append(sd.doc);
      Object[] values = ((FieldDoc) sd).fields;
      for (int k = 0; k < values.length; k++) {
        out.append(':').append(value(sort.getSort()[k], values[k]));
      }
      if (scores) out.append(':').append(Integer.toHexString(Float.floatToIntBits(sd.score)));
    }
    return out.toString();
  }

  static Query query(String text) {
    String[] tok = text.split(" ");
    GenExtendedQueries.pos = 0;
    Query q = GenExtendedQueries.parse(tok);
    if (GenExtendedQueries.pos != tok.length) throw new IllegalStateException("trailing tokens");
    return q;
  }

  static String run(IndexSearcher searcher, TaxonomyReader taxo, String mode, String text)
      throws Exception {
    Query q = query(text);
    String[] m = mode.split(" ");
    if (m[0].equals("facet")) return FuzzFacets.run(searcher, taxo, mode, q);
    if (m[0].equals("group")) return FuzzGrouping.run(searcher, m[1], m[2], q);
    if (m[0].equals("nearest")) return FuzzGeo.nearest(searcher, m);
    if (m[0].equals("count")) return searcher.count(q) + " eq";
    if (m[0].equals("exact")) return exact(searcher, m[1], Integer.parseInt(m[2]), m[3], q);
    int from = m[0].equals("sort") ? 2 : 1;
    int n = Integer.parseInt(m[from]);
    int threshold = Integer.parseInt(m[from + 1]);
    if (!m[0].equals("sort")) {
      TopDocs td = searcher.search(q, new TopScoreDocCollectorManager(n, threshold));
      if (m[0].equals("page")) {
        if (td.scoreDocs.length == 0) return "0 eq";
        ScoreDoc last = td.scoreDocs[td.scoreDocs.length - 1];
        td = searcher.search(q, new TopScoreDocCollectorManager(n, last, threshold));
      }
      return scored(td);
    }
    Sort sort = sort(m[1]);
    TopDocs td = searcher.search(q, new TopFieldCollectorManager(sort, n, null, threshold));
    if (!m[4].equals("first")) {
      if (td.scoreDocs.length == 0) return "0 eq";
      FieldDoc last = (FieldDoc) td.scoreDocs[td.scoreDocs.length - 1];
      if (m[4].equals("values")) last = new FieldDoc(Integer.MAX_VALUE, Float.NaN, last.fields);
      td = searcher.search(q, new TopFieldCollectorManager(sort, n, last, threshold));
    }
    return sorted(sort, td, false);
  }

  /** What is open: the joins of a query search it too. */
  private static IndexSearcher searcher;

  public static void main(String[] args) throws IOException {
    GenExtendedQueries.more =
        (op, tok) -> {
          try {
            return switch (op) {
              case "SP" -> GenSpans.query(tok[GenExtendedQueries.pos++]);
              case "IV" ->
                  new IntervalQuery(
                      tok[GenExtendedQueries.pos++],
                      GenIntervals.source(tok[GenExtendedQueries.pos++]));
              case "KQ", "VQ" -> vectors(op, tok);
              case "GQ" -> FuzzGeo.query(tok[GenExtendedQueries.pos++]);
              case "FR" -> FuzzFacets.range(tok);
              case "TP", "TC", "PC", "PCS", "JT", "JN", "JG" -> FuzzJoins.query(op, tok, searcher);
              default -> throw new IllegalArgumentException(op);
            };
          } catch (IOException e) {
            throw new RuntimeException(e);
          }
        };
    BufferedReader in =
        new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
    PrintStream out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
    Directory dir = null;
    DirectoryReader reader = null;
    Directory taxoDir = null;
    TaxonomyReader taxo = null;
    for (String line; (line = in.readLine()) != null; ) {
      String[] c = line.split("\t", 3);
      String answer;
      try {
        switch (c[0]) {
          case "build" -> answer = build(Path.of(c[1]), Path.of(c[2]));
          case "open" -> {
            if (reader != null) {
              reader.close();
              dir.close();
              taxo.close();
              taxoDir.close();
            }
            taxoDir = FSDirectory.open(taxonomy(Path.of(c[1])));
            taxo = new DirectoryTaxonomyReader(taxoDir);
            dir = FSDirectory.open(Path.of(c[1]));
            reader = DirectoryReader.open(dir);
            searcher = new IndexSearcher(reader);
            searcher.setQueryCache(null);
            searcher.setSimilarity(GenExtendedQueries.sims().get(c[2]));
            answer = "ok " + reader.leaves().size() + " " + reader.numDocs();
          }
          case "run" -> answer = run(searcher, taxo, c[1], c[2]);
          default -> throw new IllegalArgumentException(line);
        }
      } catch (Exception | StackOverflowError | AssertionError e) {
        answer = "!" + e.toString().replaceAll("\\s+", " ");
      }
      out.println(answer);
      out.flush();
    }
  }
}
