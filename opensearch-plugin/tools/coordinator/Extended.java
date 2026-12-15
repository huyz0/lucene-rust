import com.fasterxml.jackson.core.*;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.analysis.tokenattributes.CharTermAttribute;
import org.apache.lucene.document.LongPoint;
import org.apache.lucene.index.*;
import org.apache.lucene.search.*;

/** Reference runner for the extended fixtures. Empty headers, one body per line. */
final class Extended {
    static final JsonFactory JSON = new JsonFactory().enable(JsonParser.Feature.STRICT_DUPLICATE_DETECTION);
    static final StandardAnalyzer ANALYZER = new StandardAnalyzer();
    static volatile Object sink;
    record Plan(Query query, int from, int size, String metric) {}

    static void need(boolean ok) throws IOException {
        if (!ok) throw new IOException("unexpected benchmark DSL");
    }
    static void next(JsonParser p, JsonToken type) throws IOException { need(p.nextToken() == type); }
    static String text(JsonParser p) throws IOException {
        next(p, JsonToken.VALUE_STRING);
        return p.getText();
    }
    static long number(JsonParser p) throws IOException {
        next(p, JsonToken.VALUE_NUMBER_INT);
        return p.getLongValue();
    }

    static Query query(JsonParser p) throws IOException {
        String kind = p.nextFieldName();
        next(p, JsonToken.START_OBJECT);
        Query result;
        switch (kind) {
            case "term" -> {
                need("bucket".equals(p.nextFieldName()));
                result = new TermQuery(new Term("bucket", text(p)));
            }
            case "match" -> {
                need("body".equals(p.nextFieldName()));
                var builder = new BooleanQuery.Builder();
                try (var stream = ANALYZER.tokenStream("body", text(p))) {
                    var term = stream.addAttribute(CharTermAttribute.class);
                    stream.reset();
                    while (stream.incrementToken()) {
                        builder.add(new TermQuery(new Term("body", term.toString())), BooleanClause.Occur.SHOULD);
                    }
                    stream.end();
                }
                result = builder.build();
            }
            case "range" -> {
                need("price".equals(p.nextFieldName()));
                next(p, JsonToken.START_OBJECT);
                Long lo = null, hi = null;
                while (p.nextToken() != JsonToken.END_OBJECT) {
                    String op = p.currentName();
                    long n = number(p);
                    switch (op) {
                        case "gt", "gte" -> { need(lo == null); lo = op.equals("gt") ? Math.incrementExact(n) : n; }
                        case "lt", "lte" -> { need(hi == null); hi = op.equals("lt") ? Math.decrementExact(n) : n; }
                        default -> throw new IOException(op);
                    }
                }
                need(lo != null && hi != null && lo <= hi);
                result = LongPoint.newRangeQuery("price", lo, hi);
            }
            case "bool" -> {
                var builder = new BooleanQuery.Builder();
                while (p.nextToken() != JsonToken.END_OBJECT) {
                    var occur = BooleanClause.Occur.valueOf(p.currentName().toUpperCase(Locale.ROOT));
                    next(p, JsonToken.START_ARRAY);
                    while (p.nextToken() != JsonToken.END_ARRAY) {
                        need(p.currentToken() == JsonToken.START_OBJECT);
                        builder.add(query(p), occur);
                    }
                }
                next(p, JsonToken.END_OBJECT);
                return builder.build();
            }
            default -> throw new IOException(kind);
        }
        next(p, JsonToken.END_OBJECT);
        next(p, JsonToken.END_OBJECT);
        return result;
    }

    static Plan parse(JsonParser p) throws IOException {
        int from = 0, size = 10;
        String metric = null;
        Query q = null;
        while (p.nextToken() != JsonToken.END_OBJECT) {
            switch (p.currentName()) {
                case "size" -> size = Math.toIntExact(number(p));
                case "from" -> from = Math.toIntExact(number(p));
                case "query" -> { next(p, JsonToken.START_OBJECT); q = query(p); }
                case "aggs" -> {
                    next(p, JsonToken.START_OBJECT);
                    need("metric".equals(p.nextFieldName()));
                    next(p, JsonToken.START_OBJECT);
                    metric = p.nextFieldName();
                    need(Set.of("stats", "avg", "sum").contains(metric));
                    next(p, JsonToken.START_OBJECT);
                    need("field".equals(p.nextFieldName()) && text(p).equals("amount"));
                    for (int i = 0; i < 3; i++) next(p, JsonToken.END_OBJECT);
                }
                default -> throw new IOException("unsupported field");
            }
        }
        need(q != null && size >= 0 && size <= 100 && from >= 0 && from <= 107 - size
            && (size == 0) == (metric != null) && (size != 0 || from == 0));
        return new Plan(q, from, size, metric);
    }

    static final class Metrics extends SimpleCollector {
        NumericDocValues values;
        long total, count, sum, min = Long.MAX_VALUE, max = Long.MIN_VALUE;
        final boolean stats;
        Metrics(boolean stats) { this.stats = stats; }
        @Override protected void doSetNextReader(LeafReaderContext leaf) throws IOException {
            values = DocValues.getNumeric(leaf.reader(), "amount");
        }
        @Override public ScoreMode scoreMode() { return ScoreMode.COMPLETE_NO_SCORES; }
        @Override public void collect(int doc) throws IOException {
            total++;
            if (!values.advanceExact(doc)) return;
            long value = values.longValue();
            count++;
            sum += value;
            if (stats) {
                min = Math.min(min, value);
                max = Math.max(max, value);
            }
        }
    }

    @SuppressWarnings("deprecation")
    static void execute(IndexSearcher[] engines, int n, Plan p, LocalSearch.Source out) throws IOException {
        if (p.metric == null) {
            LocalSearch.search(engines, n, p.query, p.from, p.size, out);
            return;
        }
        long total = 0, count = 0, sum = 0, min = Long.MAX_VALUE, max = Long.MIN_VALUE;
        for (int s = 0; s < n; s++) {
            var c = new Metrics(p.metric.equals("stats"));
            engines[s].search(p.query, c);
            total += c.total;
            count += c.count;
            sum += c.sum;
            min = Math.min(min, c.min);
            max = Math.max(max, c.max);
        }
        String avg = count == 0 ? "null" : Double.toString((double)sum / count);
        out.ascii("{\"total\":" + total + ",\"hits\":[],\"aggregations\":{\"metric\":{");
        switch (p.metric) {
            case "sum" -> out.ascii("\"value\":" + sum);
            case "avg" -> out.ascii("\"value\":" + avg);
            case "stats" -> out.ascii("\"count\":" + count + ",\"sum\":" + sum +
                ",\"min\":" + (count == 0 ? "null" : Long.toString(min)) +
                ",\"max\":" + (count == 0 ? "null" : Long.toString(max)) + ",\"avg\":" + avg);
        }
        out.ascii("}}}");
        out.out.flush();
    }

    static void batch(byte[] input, IndexSearcher[] engines, int n, LocalSearch.Source output,
                      boolean parseOnly, boolean check) throws IOException {
        boolean header = true;
        int start = 0;
        for (int i = 0; i < input.length; i++) {
            if (input[i] != '\n') continue;
            try (var p = JSON.createParser(input, start, i - start)) {
                next(p, JsonToken.START_OBJECT);
                if (header) next(p, JsonToken.END_OBJECT);
                else {
                    var request = parse(p);
                    if (parseOnly) sink = request;
                    else execute(engines, n, request, output);
                    if (check) output.out.write('\n');
                }
                need(p.nextToken() == null);
            }
            header = !header;
            start = i + 1;
        }
        need(header && start == input.length);
    }

    static void run(Path root, IndexSearcher[] engines, LocalSearch.Source output) throws IOException {
        for (String shape : List.of("bool", "range", "match", "stats", "avg", "sum")) {
            byte[] requests = Files.readAllBytes(root.resolve(shape + ".ndjson"));
            byte[] checks = Files.readAllBytes(root.resolve(shape + "-check.ndjson"));
            for (int i = 0; i < 384; i++) batch(requests, engines, 1, output, false, false);
            for (int n : new int[]{1, 8, 64}) {
                try (var file = new BufferedOutputStream(Files.newOutputStream(root.resolve("java-" + shape + "-" + n + ".json")))) {
                    batch(checks, engines, n, new LocalSearch.Source(file), false, true);
                }
                for (String phase : List.of("stream", "parse")) {
                    boolean parse = phase.equals("parse");
                    if (parse && n != 1) continue;
                    int repeats = parse ? 128 : 2;
                    for (int i = 0; i < 16; i++) batch(requests, engines, n, output, parse, false);
                    for (int i = 0; i < 15; i++) {
                        long start = System.nanoTime();
                        for (int j = 0; j < repeats; j++) batch(requests, engines, n, output, parse, false);
                        long elapsed = System.nanoTime() - start;
                        System.out.println(phase + " " + shape + " " + n + " " + elapsed / (8 * repeats));
                    }
                }
            }
        }
    }
}
