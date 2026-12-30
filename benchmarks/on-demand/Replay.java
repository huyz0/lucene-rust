import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import org.apache.lucene.analysis.tokenattributes.CharTermAttribute;
import org.apache.lucene.analysis.en.EnglishAnalyzer;
import org.apache.lucene.analysis.tokenattributes.PositionIncrementAttribute;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.queries.spans.*;
import org.apache.lucene.search.*;
import org.apache.lucene.store.*;
import org.apache.lucene.util.BytesRef;

/** Index once, then hold one searcher open for the paired trials. */
public final class Replay {
    private static void build(Directory dir, Path body, int flush, int deletes, String mode) throws IOException {
        var analyzer = mode.equals("english") ? new EnglishAnalyzer() : new StandardAnalyzer();
        var config = new IndexWriterConfig(analyzer)
                .setOpenMode(IndexWriterConfig.OpenMode.CREATE).setUseCompoundFile(false);
        if (flush > 0) config.setMergePolicy(NoMergePolicy.INSTANCE);
        try (var writer = new IndexWriter(dir, config);
             var input = Files.newBufferedReader(body)) {
            int i = 0;
            var pairs = new TreeMap<String, Integer>();
            for (String line; (line = input.readLine()) != null; i++) {
                if (i < 500) {
                    try (var tokens = analyzer.tokenStream("body", line)) {
                        var term = tokens.addAttribute(CharTermAttribute.class);
                        var gap = tokens.addAttribute(PositionIncrementAttribute.class);
                        String previous = null;
                        tokens.reset();
                        while (tokens.incrementToken()) {
                            String word = term.toString();
                            if (previous != null && gap.getPositionIncrement() == 1 && previous.matches("[a-z0-9]+") && word.matches("[a-z0-9]+"))
                                pairs.merge(previous + " " + word, 1, Integer::sum);
                            previous = word;
                        }
                        tokens.end();
                    }
                }
                var doc = new Document();
                doc.add(new LongPoint("day", i % 365));
                doc.add(new TextField("body", line, Field.Store.NO));
                if (i % 100 < deletes) doc.add(new StringField("drop", "y", Field.Store.NO));
                writer.addDocument(doc);
                if (flush > 0 && (i + 1) % flush == 0) writer.flush();
            }
            pairs.forEach((pair, freq) -> System.out.println(freq + "\t" + pair));
            if (flush == 0) writer.forceMerge(1);
            if (deletes > 0) writer.deleteDocuments(new Term("drop", "y"));
        }
        try (var reader = DirectoryReader.open(dir)) {
            var terms = MultiTerms.getTerms(reader, "body").iterator();
            for (BytesRef t; (t = terms.next()) != null;)
                System.out.println(terms.docFreq() + "\t" + t.utf8ToString());
            System.err.printf("Indexed %d live documents, %d segments%n", reader.numDocs(), reader.leaves().size());
        }
    }

    private static void run(IndexSearcher searcher, String line) throws IOException {
        String[] parts = line.split(" ");
        int repetitions = Integer.parseInt(parts[0]);
        int top = Integer.parseInt(parts[1]);
        int threshold = Integer.parseInt(parts[2]);
        var builder = new BooleanQuery.Builder();
        int first = parts[3].equals("@permit") ? 5 : parts[3].startsWith("@") ? 4 : 3;
        for (int i = first; i < parts.length; i++)
            builder.add(new TermQuery(new Term("body", parts[i])),
                    parts[3].equals("@and") ? BooleanClause.Occur.MUST : BooleanClause.Occur.SHOULD);
        Query query = switch (parts[3]) {
            case "@phrase" -> new PhraseQuery("body", Arrays.copyOfRange(parts, 4, parts.length));
            case "@permit" -> new BooleanQuery.Builder()
                    .add(builder.build(), BooleanClause.Occur.MUST)
                    .add(new TermQuery(new Term("body", parts[4])), BooleanClause.Occur.FILTER).build();
            case "@range" -> new BooleanQuery.Builder()
                    .add(builder.build(), BooleanClause.Occur.MUST)
                    .add(LongPoint.newRangeQuery("day", 90, 119), BooleanClause.Occur.FILTER).build();
            case "@orrange" -> {
                var b = new BooleanQuery.Builder();
                for (int i = 4; i < parts.length; i++) b.add(new TermQuery(new Term("body", parts[i])), BooleanClause.Occur.SHOULD);
                yield b.add(LongPoint.newRangeQuery("day", 90, 119), BooleanClause.Occur.SHOULD).build();
            }
            case "@andphrase", "@orphrase" -> {
                var occur = parts[3].equals("@andphrase") ? BooleanClause.Occur.MUST : BooleanClause.Occur.SHOULD;
                yield new BooleanQuery.Builder()
                        .add(new TermQuery(new Term("body", parts[4])), occur)
                        .add(new PhraseQuery("body", Arrays.copyOfRange(parts, 5, parts.length)), occur).build();
            }
            case "@andspan", "@orspan" -> {
                var occur = parts[3].equals("@andspan") ? BooleanClause.Occur.MUST : BooleanClause.Occur.SHOULD;
                var a = new SpanTermQuery(new Term("body", parts[5]));
                var near = new SpanQuery[] {
                    new SpanNearQuery(new SpanQuery[] {a, new SpanTermQuery(new Term("body", parts[6]))}, 2, true),
                    new SpanNearQuery(new SpanQuery[] {a, new SpanTermQuery(new Term("body", parts[7]))}, 2, true)};
                yield new BooleanQuery.Builder()
                        .add(new TermQuery(new Term("body", parts[4])), occur)
                        .add(new SpanOrQuery(near), occur).build();
            }
            case "@prefix" -> new PrefixQuery(new Term("body", parts[4]));
            case "@wildcard" -> new WildcardQuery(new Term("body", parts[4]));
            case "@fuzzy" -> new FuzzyQuery(new Term("body", parts[4]), 1);
            default -> builder.build();
        };
        long[] times = new long[repetitions];
        TopDocs hits = null;
        for (int i = 0; i < repetitions; i++) {
            long start = System.nanoTime();
            hits = searcher.search(query, new TopScoreDocCollectorManager(top, threshold));
            times[i] = System.nanoTime() - start;
        }
        var result = new StringBuilder().append(hits.totalHits.value())
                .append(hits.totalHits.relation() == TotalHits.Relation.EQUAL_TO ? " eq" : " gte");
        for (var h : hits.scoreDocs) result.append(' ').append(h.doc).append(':').append(h.score);
        result.append('\t');
        for (long t : times) result.append(' ').append(t);
        System.out.println(result);
    }

    public static void main(String[] args) throws IOException {
        try (var dir = FSDirectory.open(Path.of(args[0]))) {
            if (args.length > 1) {
                build(dir, Path.of(args[1]), Integer.parseInt(args[2]), Integer.parseInt(args[3]), args[4]);
                return;
            }
            try (var reader = DirectoryReader.open(dir);
                 var in = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8))) {
                var searcher = new IndexSearcher(reader);
                searcher.setQueryCache(null);
                for (String line; (line = in.readLine()) != null;) {
                    if (line.equals("@tid")) {
                        System.out.println(Files.readSymbolicLink(Path.of("/proc/thread-self")).getFileName());
                    } else {
                        run(searcher, line);
                    }
                }
            }
        }
    }
}
