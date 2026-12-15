/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Set;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.IntPoint;
import org.apache.lucene.document.SortedDocValuesField;
import org.apache.lucene.document.StringField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.FilterDirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.LeafReader;
import org.apache.lucene.index.NoMergePolicy;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.BytesRef;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.util.concurrent.ThreadContext;

/** Run with the Security jars outside the application classpath, as on a node. */
public final class SecureCountBench {
    private SecureCountBench() {}

    private static final class View extends FilterDirectoryReader {
        View(DirectoryReader in, SubReaderWrapper wrapper) throws IOException {
            super(in, wrapper);
        }
        @Override protected DirectoryReader doWrapDirectoryReader(DirectoryReader in) {
            throw new UnsupportedOperationException();
        }
        @Override public CacheHelper getReaderCacheHelper() { return in.getReaderCacheHelper(); }
    }

    private static DirectoryReader secure(DirectoryReader raw, ClassLoader loader, ThreadContext context,
                                          int percent) throws Exception {
        String rules = "org.opensearch.security.privileges.dlsfls.";
        var fls = loader.loadClass(rules + "FieldPrivileges$FlsRule").getDeclaredMethod("of", String[].class);
        fls.setAccessible(true);
        Object fields = fls.invoke(null, (Object) new String[] {"~secret"});
        var config = loader.loadClass(rules + "FieldMasking$Config");
        Object masks = loader.loadClass(rules + "FieldMasking$FieldMaskingRule")
            .getMethod("of", config, String[].class).invoke(null, config.getField("DEFAULT").get(null), new String[] {"private_id"});
        var constructor = loader.loadClass("org.opensearch.security.configuration.DlsFlsFilterLeafReader")
            .getDeclaredConstructors()[0];
        constructor.setAccessible(true);
        Query visible = percent == 100 ? null : IntPoint.newRangeQuery("visibility", 0, percent - 1);
        // Exercise the reader-level DLS path. Search actions can install a query filter instead.
        context.putTransient("_opendistro_security_action_name", "indices:data/read/get");
        return new View(raw, new FilterDirectoryReader.SubReaderWrapper() {
            @Override public LeafReader wrap(LeafReader reader) {
                try {
                    return (LeafReader) constructor.newInstance(reader, fields, visible, null, context,
                        null, null, masks, null, Set.of());
                } catch (ReflectiveOperationException e) {
                    throw new AssertionError(e);
                }
            }
        });
    }

    private static void build(FSDirectory dir) throws Exception {
        if (DirectoryReader.indexExists(dir)) { return; }
        var config = new IndexWriterConfig(new StandardAnalyzer()).setMergePolicy(NoMergePolicy.INSTANCE);
        try (var writer = new IndexWriter(dir, config)) {
            for (int i = 0; i < SparseCountBench.DOCS; i++) {
                var doc = SparseCountBench.document(i);
                doc.add(new IntPoint("visibility", i % 100));
                doc.add(new StringField("secret", "hidden", Field.Store.NO));
                doc.add(new StringField("private_id", "plain", Field.Store.NO));
                doc.add(new SortedDocValuesField("private_id", new BytesRef("plain")));
                writer.addDocument(doc);
                if ((i + 1) % (SparseCountBench.DOCS / SparseCountBench.SEGMENTS) == 0) { writer.commit(); }
            }
        }
    }

    // Warm the shared core cache, then check a field-only role with no DLS bits.
    private static void checkFieldView(FSDirectory dir, ClassLoader loader) throws Exception {
        try (var raw = DirectoryReader.open(dir)) {
            for (String name : new String[] {"secret", "private_id"}) {
                if (TermsDocFreqShortcut.result(raw, name, 10, new int[0][]) == null) {
                    throw new AssertionError("expected unrestricted terms for " + name);
                }
            }
            raw.incRef();
            try (var view = secure(raw, loader, new ThreadContext(Settings.EMPTY), 100)) {
                for (String name : new String[] {"secret", "private_id"}) {
                    if (TermsDocFreqShortcut.result(view, name, 10, new int[0][]) != null) {
                        throw new AssertionError("expected regular aggregation for " + name);
                    }
                }
            }
        }
    }

    public static void main(String[] args) throws Exception {
        String mode = args[0];
        Path root = Path.of(args[1]);
        int workers = Integer.parseInt(args[2]);
        int percent = Integer.parseInt(args[3]);
        boolean nativeRun = mode.equals("native") || mode.equals("alloc");
        if (nativeRun) {
            NativeLibrary.load(Path.of("."));
            if (NativeLimits.queryCacheSetBudget(0) != NativeBridge.OK) { throw new AssertionError(); }
        }
        var urls = new ArrayList<URL>();
        try (var jars = Files.newDirectoryStream(Path.of(args[4]), "*.jar")) {
            for (Path jar : jars) { urls.add(jar.toUri().toURL()); }
        }
        try (var loader = new URLClassLoader(urls.toArray(URL[]::new), SecureCountBench.class.getClassLoader());
             var dir = FSDirectory.open(root.resolve("index"))) {
            if (mode.equals("build")) { build(dir); }
            if (mode.equals("verify")) { checkFieldView(dir, loader); return; }
            try (var reader = secure(DirectoryReader.open(dir), loader, new ThreadContext(Settings.EMPTY), percent)) {
                var searcher = new IndexSearcher(reader);
                searcher.setQueryCache(null);
                var leaf = reader.leaves().getFirst().reader();
                var dv = leaf.getSortedDocValues("private_id");
                if (reader.leaves().size() != 16 || leaf.getLiveDocs() == null ||
                    leaf.getFieldInfos().fieldInfo("secret") != null || dv == null ||
                    !dv.advanceExact(0) || dv.lookupOrd(dv.ordValue()).utf8ToString().equals("plain")) {
                    throw new AssertionError("Security view not applied");
                }
                int docs = SparseCountBench.DOCS;
                int visible = docs / 100 * percent + Math.min(percent, docs % 100);
                // Security retains physical numDocs even when getLiveDocs filters documents.
                for (var ctx : reader.leaves()) {
                    var live = ctx.reader().getLiveDocs();
                    for (int i = 0; i < ctx.reader().maxDoc(); i++) {
                        if (live.get(i) != ((ctx.docBase + i) % 100 < percent)) {
                            throw new AssertionError("DLS mismatch at " + (ctx.docBase + i));
                        }
                    }
                }
                var acquired = nativeRun ? new NativeReaders().acquire(reader) : null;
                long handle = nativeRun ? acquired.handle() : 0;
                if (nativeRun && handle <= 0) { System.err.println("Reader fallback: " + acquired.fallbackReason()); }
                var queries = new java.util.LinkedHashMap<String, Query>();
                queries.put("hidden", new TermQuery(new Term("secret", "hidden")));
                queries.put("masked", new TermQuery(new Term("private_id", "plain")));
                queries.put("visible", IntPoint.newRangeQuery("visibility", 0, percent - 1));
                if (nativeRun && handle > 0) {
                    var allDocs = org.apache.lucene.search.MatchAllDocsQuery.INSTANCE;
                    int shortcut = SearchSupport.shortcutTotalHitCount(reader, allDocs, handle);
                    if (shortcut != -1 && shortcut != visible) {
                        throw new AssertionError("match-all shortcut " + shortcut + " vs " + visible);
                    }
                    if (TermsDocFreqShortcut.result(reader, "tag", 10, new int[0][]) != null) {
                        throw new AssertionError("masked terms aggregation must not use physical docFreq");
                    }
                    if (SearchSupport.shortcutTerm(reader, new TermQuery(new Term("tag", "a"))) != null) {
                        throw new AssertionError("masked term must not use physical docFreq");
                    }
                    var all = IntPoint.newRangeQuery("visibility", 0, 99);
                    var encoded = QueryEncoder.encode(all, f -> true);
                    if (SparseCountBench.count(handle, encoded.blob(), new long[3]) != visible) {
                        throw new AssertionError("full range ignored live mask");
                    }
                }
                queries.putAll(SparseCountBench.shapes());
                for (var entry : queries.entrySet()) {
                    String name = entry.getKey();
                    Query query = entry.getValue();
                    Path oracle = root.resolve(percent + "-" + name + ".count");
                    if (mode.equals("build")) {
                        int hits = searcher.count(query);
                        Files.writeString(oracle, Integer.toString(hits));
                        System.out.println(name + " " + hits);
                        continue;
                    }
                    int expected = Integer.parseInt(Files.readString(oracle));
                    var encoded = nativeRun ? QueryEncoder.encode(query, f -> true) : null;
                    byte[] blob = nativeRun ? encoded.blob() : null;
                    boolean accelerated = nativeRun && handle > 0 && blob != null;
                    if (nativeRun && !accelerated) {
                        System.err.println("Java fallback for " + name + " " + encoded.fallbackReason());
                        if (mode.equals("alloc")) { throw new AssertionError("Cannot profile a Java fallback"); }
                    }
                    if (name.equals("hidden") || name.equals("masked") || name.equals("visible")) {
                        int value = accelerated ? SparseCountBench.count(handle, blob, new long[3]) : searcher.count(query);
                        if (value != expected || value != (name.equals("visible") ? visible : 0)) {
                            throw new AssertionError(name + " " + value);
                        }
                    } else if (!name.equals(System.getProperty("search.case", name))) {
                        continue;
                    } else if (mode.equals("alloc")) {
                        SparseCountBench.allocations(workers, handle, name, blob, expected);
                    } else {
                        System.out.println("route," + name + "," + (accelerated ? "native" : "java"));
                        SearchHotBench.measure(name, workers, Integer.getInteger("search.iterations", 512), expected, n -> {
                            long[] result = new long[3];
                            long sum = 0;
                            for (int i = 0; i < n; i++) {
                                int hits = accelerated ? SparseCountBench.count(handle, blob, result) : searcher.count(query);
                                if (hits != expected) { throw new AssertionError(name + " " + hits + " vs " + expected); }
                                sum += hits;
                            }
                            return sum;
                        });
                    }
                }
            }
        }
    }
}
