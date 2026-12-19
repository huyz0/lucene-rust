import java.nio.file.Files;
import java.nio.file.Path;
import org.apache.lucene.document.Document;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.search.Scorable;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.TopScoreDocCollectorManager;
import org.apache.lucene.search.TotalHits;
import org.apache.lucene.store.ByteBuffersDirectory;

/** Feed every candidate, even after the collector publishes a competitive score. */
public class GenTopKCollect {
  static class Source extends Scorable {
    float value;

    @Override
    public float score() {
      return value;
    }
  }

  public static void main(String[] args) throws Exception {
    StringBuilder rows = new StringBuilder();
    try (var dir = new ByteBuffersDirectory()) {
      try (var writer = new IndexWriter(dir, new IndexWriterConfig())) {
        for (int i = 0; i < 16384; i++) writer.addDocument(new Document());
        writer.forceMerge(1);
      }
      try (var reader = DirectoryReader.open(dir)) {
        for (int n : new int[] {9, 10, 11, 999, 1000, 1001, 16384}) {
          for (int k : new int[] {1, 10, 100}) {
            for (int shape = 0; shape < 4; shape++) {
              for (int t : new int[] {0, 1000, Integer.MAX_VALUE}) {
                pages(rows, reader.leaves().get(0), n, k, shape, t);
              }
            }
          }
        }
      }
    }
    Path out = Files.createDirectories(Path.of(args[0], "top_k_collect"));
    Files.writeString(out.resolve("pages.txt"), rows);
  }

  static void pages(StringBuilder rows, LeafReaderContext leaf, int n, int k, int shape, int t)
      throws Exception {
    ScoreDoc after = null;
    for (int page = 0; page < 3; page++) {
      var collector = new TopScoreDocCollectorManager(k, after, t).newCollector();
      var local = collector.getLeafCollector(leaf);
      var scorer = new Source();
      local.setScorer(scorer);
      for (int i = 0; i < n; i++) {
        scorer.value =
            switch (shape) {
              case 0 -> 1;
              case 1 -> i + 1;
              case 2 -> n - i;
              default -> 1 + i * 13 % 17;
            };
        local.collect(i);
      }
      local.finish();
      var td = collector.topDocs();
      rows.append(n).append('/').append(k).append('/').append(shape).append('/')
          .append(t).append('/').append(page).append(' ').append(td.totalHits.value())
          .append(td.totalHits.relation() == TotalHits.Relation.EQUAL_TO ? " eq" : " gte");
      for (var hit : td.scoreDocs) {
        rows.append(' ').append(hit.doc).append(':').append(Float.floatToIntBits(hit.score));
      }
      rows.append('\n');
      if (td.scoreDocs.length == 0) break;
      after = td.scoreDocs[td.scoreDocs.length - 1];
    }
  }
}
