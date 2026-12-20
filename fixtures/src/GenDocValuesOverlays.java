import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.BytesRef;

/** Generate Lucene 10.6 incremental doc-values columns and their Java read-back. */
public class GenDocValuesOverlays {
  public static void main(String[] args) throws Exception {
    for (boolean compound : new boolean[] {false, true}) {
      Path path = Path.of(args[0], "dv_overlays", compound ? "compound" : "loose");
      try (var dir = FSDirectory.open(path)) {
        var config = new IndexWriterConfig().setOpenMode(IndexWriterConfig.OpenMode.CREATE)
            .setUseCompoundFile(compound).setMergePolicy(NoMergePolicy.INSTANCE)
            .setMaxDocValuesOverlays(4);
        try (var writer = new IndexWriter(dir, config)) {
          for (int i = 0; i < 12; ++i) {
            Document doc = new Document();
            doc.add(new StringField("id", Integer.toString(i), Field.Store.NO));
            if (i % 3 != 0) {
              doc.add(new NumericDocValuesField("n", i));
              doc.add(new BinaryDocValuesField("b", new BytesRef("base" + i)));
              doc.add(new SortedNumericDocValuesField("s", i));
              doc.add(new SortedNumericDocValuesField("s", i + 100));
            }
            writer.addDocument(doc);
          }
          writer.commit();
          if (!compound) {
            // A reset writes a replacement generation under the sparse updates.
            writer.updateDocValues(new Term("id", "0"), new NumericDocValuesField("n", (Long) null));
            writer.commit();
          }
          for (int[] change : new int[][] {{1, 1014}, {3, 1018}, {1, 1022}}) {
            Term id = new Term("id", Integer.toString(change[0]));
            long value = change[1];
            writer.updateNumericDocValue(id, "n", value);
            writer.updateBinaryDocValue(id, "b", new BytesRef("delta" + value));
            writer.updateSortedNumericDocValue(id, "s", -value);
            writer.updateDocValues(id, new NumericDocValuesField("late", value + 7));
            writer.commit();
          }
        }
        try (var reader = DirectoryReader.open(dir)) {
          var leaf = reader.leaves().getFirst().reader();
          var n = leaf.getNumericDocValues("n");
          var b = leaf.getBinaryDocValues("b");
          var s = leaf.getSortedNumericDocValues("s");
          var late = leaf.getNumericDocValues("late");
          var lines = new ArrayList<String>();
          for (int i = 0; i < leaf.maxDoc(); ++i) {
            String num = n.advanceExact(i) ? Long.toString(n.longValue()) : "-";
            String bin = b.advanceExact(i) ? b.binaryValue().utf8ToString() : "-";
            var values = new ArrayList<String>();
            if (s.advanceExact(i)) {
              int count = s.docValueCount();
              for (int j = 0; j < count; ++j) values.add(Long.toString(s.nextValue()));
            }
            String added = late.advanceExact(i) ? Long.toString(late.longValue()) : "-";
            lines.add(num + "\t" + bin + "\t" + (values.isEmpty() ? "-" : String.join(",", values)) + "\t" + added);
          }
          Files.write(path.resolveSibling(path.getFileName() + ".tsv"), lines);
        }
      }
      Files.deleteIfExists(path.resolve("write.lock"));
    }
  }
}
