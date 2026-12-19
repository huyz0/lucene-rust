import java.nio.file.Path;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import org.apache.lucene.index.CheckIndex;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.store.FSDirectory;

/** The replica has closed, so Java must be able to reopen exactly the committed point. */
public class VerifyReplica {
  public static void main(String[] args) throws Exception {
    String tag = args[1];
    boolean rust = tag.equals("rust");
    Set<String> missing = new HashSet<>();
    if (rust) {
      missing.addAll(Set.of("b", "c", "d"));
    } else {
      for (int i = 0; i < 15; i++) {
        if (i != 3) missing.add(String.format(Locale.ROOT, "k%03d", i));
      }
    }
    try (var dir = FSDirectory.open(Path.of(args[0]));
        var checker = new CheckIndex(dir);
        var reader = DirectoryReader.open(dir)) {
      checker.setLevel(CheckIndex.Level.MIN_LEVEL_FOR_SLOW_CHECKS);
      if (!checker.checkIndex().clean) throw new AssertionError("CheckIndex: " + tag);
      var data = reader.getIndexCommit().getUserData();
      if (reader.getVersion() != Long.parseLong(args[2])
          || !args[2].equals(data.get("__version"))
          || !args[3].equals(data.get("__primaryGen"))) {
        throw new AssertionError("unexpected commit metadata: " + data);
      }
      int maxDoc = rust ? 4 : tag.equals("merged") ? 14 : 15;
      if (reader.numDocs() != missing.size() || reader.maxDoc() != maxDoc) {
        throw new AssertionError("unexpected document count: " + tag);
      }
      for (var context : reader.leaves()) {
        var leaf = context.reader();
        var live = leaf.getLiveDocs();
        var stored = leaf.storedFields();
        var n = leaf.getNumericDocValues("n");
        for (int i = 0; i < leaf.maxDoc(); i++) {
          if (live != null && !live.get(i)) continue;
          var key = stored.document(i).get("id");
          if (!missing.remove(key)) throw new AssertionError("unexpected key " + key);
          int ordinal = rust ? key.charAt(0) - 'a' : Integer.parseInt(key.substring(1));
          if (n == null || !n.advanceExact(i) || n.longValue() != 7L * ordinal) {
            throw new AssertionError("incorrect n for " + key);
          }
        }
      }
      if (!missing.isEmpty()) throw new AssertionError(missing);
      System.out.println("verified replica " + tag);
    }
  }
}
