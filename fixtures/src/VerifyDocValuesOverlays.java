import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.store.FSDirectory;

/** Check Rust's updated and merged copy against the original Java manifests. */
public class VerifyDocValuesOverlays {
  public static void main(String[] args) throws Exception {
    var expected = new ArrayList<String>();
    for (String layout : new String[] {"loose", "compound"}) {
      var lines = Files.readAllLines(Path.of(args[1], layout + ".tsv"));
      if (layout.equals("compound")) {
        lines.set(2, "99\tupdated\t2,102\t-");
      }
      expected.addAll(lines);
    }
    var actual = new ArrayList<String>();
    try (var dir = FSDirectory.open(Path.of(args[0]));
        var reader = DirectoryReader.open(dir)) {
      if (reader.leaves().size() != 1) throw new AssertionError("expected a single merged leaf");
      var leaf = reader.leaves().getFirst().reader();
      var n = leaf.getNumericDocValues("n");
      var b = leaf.getBinaryDocValues("b");
      var s = leaf.getSortedNumericDocValues("s");
      var late = leaf.getNumericDocValues("late");
      for (int i = 0; i < leaf.maxDoc(); ++i) {
        String num = n.advanceExact(i) ? Long.toString(n.longValue()) : "-";
        String bin = b.advanceExact(i) ? b.binaryValue().utf8ToString() : "-";
        var values = new ArrayList<String>();
        if (s.advanceExact(i)) {
          int count = s.docValueCount();
          for (int j = 0; j < count; ++j) values.add(Long.toString(s.nextValue()));
        }
        String added = late.advanceExact(i) ? Long.toString(late.longValue()) : "-";
        actual.add(num + "\t" + bin + "\t" + (values.isEmpty() ? "-" : String.join(",", values)) + "\t" + added);
      }
    }
    Collections.sort(expected);
    Collections.sort(actual);
    if (!actual.equals(expected)) throw new AssertionError("Expected " + expected + ", got " + actual);
    System.out.println("Java verified all four columns in " + actual.size() + " merged documents");
  }
}
