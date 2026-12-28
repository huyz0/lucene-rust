import java.io.*;
import java.nio.file.*;
import java.util.*;
import org.apache.lucene.analysis.en.EnglishAnalyzer;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.store.*;

/** Deterministic English-analyzed synthetic pages and a separate thin postings index. */
public final class Tenant {
    static final int[] BPS = {1, 10, 100, 500, 1000, 2000, 5000, 7500, 9000, 9900, 10000};
    static final int[] START = {100, 500, 1500, 3000, 10000};
    static final int[] END = {500, 1500, 3000, 10000, 30000};
    static final String[] TEAMS = {"engineering", "support", "product", "finance", "people"};
    static final String[] TEMPLATE = {"project status and action items", "security review and risk",
        "release notes for the team", "design document and project plan", "incident response and review"};
    static final String[] STOP = {"the", "of", "and", "to", "in", "for", "with", "on"};
    static final int[] ZIPF = new int[65536];
    static {
        for (int i = 0; i < ZIPF.length; i++)
            ZIPF[i] = (int)Math.exp(Math.log(16000) * i / ZIPF.length);
    }

    static void page(StringBuilder b, SplittableRandom rng, int id, int group) {
        int team = rng.nextInt(TEAMS.length);
        int project = team * 40 + rng.nextInt(40);
        int words = rng.nextInt(START[group], END[group]);
        String header = TEMPLATE[rng.nextInt(TEMPLATE.length)];
        b.append(header).append(' ').append(TEAMS[team]).append(" project").append(project).append(' ');
        int remaining = words - header.split(" ").length - 2;
        for (int i = 0; i < remaining; i++) {
            int pool = rng.nextInt(100);
            int rank = ZIPF[rng.nextInt(ZIPF.length)];
            if (pool < 20) b.append(STOP[rank % STOP.length]);
            else if (pool < 55) b.append('g').append(rank);
            else if (pool < 70) b.append('t').append(rank % 500);
            else if (pool < 85) b.append("dept").append(team).append('x').append(rank % 400);
            else if (pool < 99) b.append('p').append(project).append('x').append(rank % 200);
            else b.append("ticket").append(id);
            b.append(' ');
        }
    }

    static void controls(StringBuilder b, int rank, int n, int access, SplittableRandom rng) {
        for (int bp : BPS)
            if (rank < (long)n * bp / 10000) b.append('d').append(bp).append(' ');
        // A occupies [0,40). Each B covers 40%, with a prescribed intersection.
        if (rank < n * 40L / 100) b.append("left0 ");
        for (int overlap : new int[]{0, 16, 30, 40}) {
            if (rank < n * (long)overlap / 100 ||
                    (rank >= n * 40L / 100 && rank < n * (80L - overlap) / 100))
                b.append("right").append(overlap).append(' ');
        }
        for (int pct : new int[]{1, 10, 50, 90})
            if (access < n * (long)pct / 100) b.append("visible").append(pct).append(' ');
        for (int j = 0; j < 8; j++) {
            if (rng.nextInt(100) < 90) b.append("dense").append(j).append(' ');
            if (rng.nextInt(100) < 5) b.append("sparse").append(j).append(' ');
            if (rank < n * 90L / 100) b.append("together").append(j).append(' ');
        }
    }

    static int[] shuffled(int n, SplittableRandom rng) {
        int[] v = new int[n];
        for (int i = 0; i < n; i++) {
            int j = rng.nextInt(i + 1);
            v[i] = v[j];
            v[j] = i;
        }
        return v;
    }

    public static void main(String[] args) throws Exception {
        int n = Integer.parseInt(args[1]);
        boolean pages = args[2].equals("pages");
        var rng = new SplittableRandom(Long.parseLong(args[3]));
        int[] ranks = shuffled(n, rng);
        int[] access = shuffled(n, rng);
        int[] sizes = new int[5];
        try (var dir = FSDirectory.open(Path.of(args[0])); var analyzer = new EnglishAnalyzer()) {
            var config = new IndexWriterConfig(analyzer).setUseCompoundFile(false)
                    .setRAMBufferSizeMB(256).setOpenMode(IndexWriterConfig.OpenMode.CREATE);
            try (var writer = new IndexWriter(dir, config)) {
                var b = new StringBuilder();
                for (int i = 0; i < n; i++) {
                    b.setLength(0);
                    if (pages) {
                        int pct = i % 100;
                        int group = pct < 20 ? 0 : pct < 65 ? 1 : pct < 90 ? 2 : pct < 97 ? 3 : 4;
                        sizes[group]++;
                        page(b, rng, i, group);
                    }
                    controls(b, ranks[i], n, access[i], rng);
                    var doc = new Document();
                    doc.add(new TextField("body", b.toString(), Field.Store.NO));
                    writer.addDocument(doc);
                    if ((i + 1) % (n / 10) == 0) System.err.println(args[2] + " " + (i + 1));
                }
                writer.forceMerge(1);
            }
            try (var reader = DirectoryReader.open(dir)) {
                var terms = MultiTerms.getTerms(reader, "body");
                System.out.println("docs " + reader.numDocs());
                System.out.println("tokens " + terms.getSumTotalTermFreq());
                System.out.println("postings " + terms.getSumDocFreq());
                System.out.println("segments " + reader.leaves().size());
                System.out.println("groups " + Arrays.toString(sizes));
                var it = terms.iterator();
                for (var t = it.next(); t != null; t = it.next()) {
                    String word = t.utf8ToString();
                    if (!word.startsWith("ticket")) System.out.println("df " + word + " " + it.docFreq());
                }
            }
        }
    }
}
