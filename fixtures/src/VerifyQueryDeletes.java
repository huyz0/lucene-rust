import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.search.*;
import org.apache.lucene.store.*;

public class VerifyQueryDeletes {
    private static void add(IndexWriter writer, int base) throws Exception {
        String[] bodies = {"blue red", "red blue", "red blue green", "red white blue"};
        for (int i = 0; i < bodies.length; i++) {
            Document doc = new Document();
            doc.add(new StringField("id", Integer.toString(base + i), Field.Store.YES));
            doc.add(new TextField("body", bodies[i], Field.Store.NO));
            doc.add(new StringField("tag", i == 3 ? "alpha" : "alps", Field.Store.NO));
            doc.add(new LongPoint("p", i));
            doc.add(new NumericDocValuesField("dv", i));
            writer.addDocument(doc);
        }
    }

    private static List<Integer> ids(Directory dir) throws Exception {
        try (DirectoryReader reader = DirectoryReader.open(dir)) {
            var docs = new IndexSearcher(reader).search(new MatchAllDocsQuery(), 12);
            var fields = reader.storedFields();
            List<Integer> ids = new ArrayList<>();
            for (ScoreDoc hit : docs.scoreDocs) {
                ids.add(Integer.valueOf(fields.document(hit.doc).get("id")));
            }
            ids.sort(null);
            return ids;
        }
    }

    public static void main(String[] args) throws Exception {
        Map<String, Query> cases = Map.of(
            "point", LongPoint.newRangeQuery("p", 0, 1),
            "dv", NumericDocValuesField.newSlowRangeQuery("dv", 2, 3),
            "all", NumericDocValuesField.newSlowRangeQuery("dv", Long.MIN_VALUE, Long.MAX_VALUE),
            "none", NumericDocValuesField.newSlowRangeQuery("dv", 3, 2),
            "phrase", new PhraseQuery("body", "red", "blue"),
            "wildcard", new WildcardQuery(new Term("tag", "al?h*")));
        for (var entry : cases.entrySet()) {
            try (var expected = new ByteBuffersDirectory();
                 var actual = FSDirectory.open(Path.of(args[0], entry.getKey()));
                 var analyzer = new StandardAnalyzer()) {
                var config = new IndexWriterConfig(analyzer);
                if (entry.getKey().equals("dv")) {
                    config.setIndexSort(new Sort(new SortField("dv", SortField.Type.LONG, true)));
                }
                try (var writer = new IndexWriter(expected, config)) {
                    add(writer, 0);
                    writer.commit();
                    add(writer, 4);
                    writer.deleteDocuments(entry.getValue());
                    add(writer, 8);
                }
                var wanted = ids(expected);
                var found = ids(actual);
                if (!wanted.equals(found)) {
                    throw new AssertionError(entry.getKey() + " expected " + wanted + " got " + found);
                }
                System.out.println("  ok    " + entry.getKey() + " delete " + found);
            }
        }
    }
}
