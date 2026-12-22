/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.junit.After;
import org.junit.Assert;
import org.junit.Before;
import org.junit.BeforeClass;
import org.junit.Test;
import org.apache.lucene.document.Document;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.IntPoint;
import org.apache.lucene.document.LatLonPoint;
import org.apache.lucene.document.LongPoint;
import org.apache.lucene.document.StringField;
import org.apache.lucene.document.TextField;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexWriterConfig;
import org.apache.lucene.index.Term;
import org.apache.lucene.search.BooleanClause.Occur;
import org.apache.lucene.search.BooleanQuery;
import org.apache.lucene.search.BoostQuery;
import org.apache.lucene.search.ConstantScoreQuery;
import org.apache.lucene.search.DisjunctionMaxQuery;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.search.MatchAllDocsQuery;
import org.apache.lucene.search.PhraseQuery;
import org.apache.lucene.search.Query;
import org.apache.lucene.search.TermQuery;
import org.apache.lucene.search.TopDocs;
import org.apache.lucene.search.FieldDoc;
import org.apache.lucene.search.ScoreDoc;
import org.apache.lucene.search.Sort;
import org.apache.lucene.search.SortField;
import org.apache.lucene.search.TopFieldCollectorManager;
import org.apache.lucene.search.TopFieldDocs;
import org.apache.lucene.search.TotalHits;
import org.apache.lucene.search.WildcardQuery;
import org.apache.lucene.search.PrefixQuery;
import org.apache.lucene.search.TermInSetQuery;
import org.apache.lucene.search.TermRangeQuery;
import org.apache.lucene.index.MultiReader;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.store.FSDirectory;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;
import java.util.stream.Stream;

/**
 * The JVM half of the plugin's tests: loads the real {@code liblucene_ffi.so} through {@link
 * NativeLibrary} and checks the whole native path -- {@link QueryEncoder}, {@link NativeReaders},
 * {@link NativeBridge}'s downcalls and their marshalling -- against Lucene's own {@link IndexSearcher} on the same
 * reader.
 *
 * <ul>
 *   <li>NRT readers straight from an {@link IndexWriter}, with deletions that exist only in memory
 *       -- the reader OpenSearch actually searches -- across refreshes, merges and reuse;
 *   <li>every Java-written multi-segment fixture index under {@code fixtures/data};
 *   <li>the bridge's error paths: bad handles, bad blobs, short and null arrays;
 *   <li>lifecycle: closing a Java reader closes its native reader.
 * </ul>
 *
 * <p>Top hits must agree on doc IDs and on scores to within 1e-5 (a doc-ID swap is accepted only
 * between two hits whose scores tie to that tolerance); counts must agree exactly.
 */
public final class NativeSelfTest {
    private static int checks;
    private static int bitExact;
    private static int scored;
    private static int sortedChecks;
    private static int trackedPages;
    private static int sortedMinScoreChecks;
    private static int terminateChecks;
    private static int minScoreChecks;
    private static int termRangesCompared;
    /** Queries holding a points range of another width than 8 bytes, or a point set. */
    private static int pointsCompared;

    /** Whether a non-8-byte {@link PointRangeQuery} or a {@link PointInSetQuery} is among {@code q}'s leaves. */
    private static boolean holdsPoints(Query q) {
        boolean[] found = new boolean[1];
        q.visit(new org.apache.lucene.search.QueryVisitor() {
            @Override
            public void visitLeaf(Query query) {
                found[0] |= query instanceof org.apache.lucene.search.PointRangeQuery pr && pr.getBytesPerDim() != Long.BYTES;
                found[0] |= query instanceof org.apache.lucene.search.PointInSetQuery;
            }

            @Override
            public org.apache.lucene.search.QueryVisitor getSubVisitor(Occur occur, Query parent) {
                return this;
            }
        });
        return found[0];
    }

    /** Whether a {@link TermRangeQuery} is among {@code q}'s leaves (inside its rewrite's wrapper). */
    private static boolean holdsTermRange(Query q) {
        boolean[] found = new boolean[1];
        q.visit(new org.apache.lucene.search.QueryVisitor() {
            @Override
            public void consumeTermsMatching(Query query, String field, java.util.function.Supplier<org.apache.lucene.util.automaton.ByteRunAutomaton> automaton) {
                found[0] |= query instanceof TermRangeQuery;
            }

            @Override
            public org.apache.lucene.search.QueryVisitor getSubVisitor(Occur occur, Query parent) {
                return this;
            }
        });
        return found[0];
    }
    private static int aggChecks;
    private static int termsChecks;
    private static int geoEncoded;
    /** Whether {@link #randomSort} may draw {@code _geo_distance} keys (the geo index is being searched). */
    private static boolean geoSorts;
    private static int geoSortPages;

    private static final Path FIXTURES = Path.of(System.getProperty("accelerated.fixtures", "fixtures/data"));
    private static final List<String> FAILED = new ArrayList<>();
    private int failuresBefore;

    @BeforeClass
    public static void loadNative() throws Exception {
        NativeLibrary.load(Path.of("."));
        check(NativeBridge.abiVersion() == NativeBridge.EXPECTED_ABI_VERSION, "ABI handshake");
        // The node's Lucene, as the plugin tells the library at start: behaviour that differs between releases
        // (compound subword types, Thai stop words, join score precision, ...) is then the one this Lucene has.
        org.apache.lucene.util.Version host = org.apache.lucene.util.Version.LATEST;
        check(NativeAnalysis.setHostLucene(host.major, host.minor, host.bugfix) == NativeBridge.OK, "host Lucene version");
        assertNoFailuresSince(0);
    }

    @Before
    public void remember() {
        failuresBefore = FAILED.size();
    }

    @After
    public void noCheckFailed() {
        assertNoFailuresSince(failuresBefore);
    }

    private static void assertNoFailuresSince(int from) {
        if (FAILED.size() > from) {
            List<String> mine = FAILED.subList(from, FAILED.size());
            Assert.fail(mine.size() + " check(s) failed: " + String.join("; ", mine.subList(0, Math.min(10, mine.size()))));
        }
    }

    private static void checkAreaEncoded(Map<String, int[]> encoded, int min, String what) {
        for (var e : encoded.entrySet()) {
            check(e.getValue()[0] >= min, what + " " + e.getKey() + " queries encoded and compared: " + e.getValue()[0]);
        }
    }

    @Test
    public void realtimeAndCcr() throws Exception {
        realtimePrimary();
        ccrFollower();
        stockCcrFollower();
        sparseCodec();
        jsNames();
    }

    @Test
    public void analysis() throws Exception {
        NativeSelfTestAnalysis.run(new Random(23), (ok, what) -> check(ok, what));
        check(NativeSelfTestAnalysis.described >= 48, "analyzers described: " + NativeSelfTestAnalysis.described);
        System.out.printf(
            "NativeSelfTest: %d analyzers described, %d texts analyzed in Rust and compared%n",
            NativeSelfTestAnalysis.described,
            NativeSelfTestAnalysis.compared
        );
    }

    /** The bridge's error paths, the encoder matrix, NRT readers, soft deletes and geo, with the counts they must reach. */
    @Test
    public void encoderMatrixAndReaders() throws Exception {
        bridgeErrorPaths();
        encoderMatrix();
        nrtReaders(new Random(42));
        pointSetsMatchingNothing(new Random(43));
        softDeletes(new Random(7));
        geo(new Random(13));
        System.out.printf("NativeSelfTest: %d geo queries encoded and compared; %d sorted pages with a _geo_distance key%n", geoEncoded, geoSortPages);
        check(trackedPages >= 20, "sorted pages tracking the max score: " + trackedPages);
        check(sortedMinScoreChecks >= 20, "sorted pages behind min_score: " + sortedMinScoreChecks);
        check(aggChecks >= 100, "queries aggregated natively: " + aggChecks);
        check(termsChecks >= 300, "terms aggregations compared: " + termsChecks);
        check(terminateChecks >= 100, "terminate_after searches compared: " + terminateChecks);
        check(minScoreChecks >= 100, "min_score searches compared: " + minScoreChecks);
        check(termRangesCompared >= 50, "queries holding a term range compared: " + termRangesCompared);
        check(pointsCompared >= 50, "queries holding an int, float or ip range or a point set compared: " + pointsCompared);
        check(geoEncoded >= 600, "geo queries encoded and compared: " + geoEncoded);
        check(geoSortPages >= 300, "sorted pages with a _geo_distance key compared: " + geoSortPages);
        System.out.printf("NativeSelfTest: %d of %d compared scores bit-exact; %d sorted pages compared%n", bitExact, scored, sortedChecks);
    }

    /**
     * A directory only Java can read (a searchable snapshot's), read natively through the range
     * upcall ({@code JvmSources}): the native path against Lucene on the same reader, with deletes,
     * several segments, and the binding released and made again.
     */
    @Test
    public void jvmSourcedReaders() throws Exception {
        try (var dir = new org.apache.lucene.store.ByteBuffersDirectory()) {
            checkJvmSource(dir);
        }
        Path path = Files.createTempDirectory("mapped-source");
        // Small mapping chunks force multi-chunk ranges through the buffered fallback.
        try (var dir = new org.apache.lucene.store.MMapDirectory(path, 1024)) {
            checkJvmSource(dir);
        } finally {
            org.apache.lucene.util.IOUtils.rm(path);
        }
    }

    private static void checkJvmSource(org.apache.lucene.store.Directory d) throws Exception {
        Random r = new Random(53);
        List<String> fields = List.of("body", "tag");
        try (IndexWriter w = new IndexWriter(d, new IndexWriterConfig(new StandardAnalyzer()))) {
            for (int i = 0; i < 3000; i++) {
                w.addDocument(doc(r, i));
                if (i % 1000 == 999) {
                    w.commit();
                }
            }
            for (int i = 0; i < 50; i++) {
                w.deleteDocuments(new Term("id", Integer.toString(r.nextInt(3000))));
            }
        }
        java.util.function.Function<org.apache.lucene.store.Directory, java.nio.file.Path> paths = dir -> org.lucenerust.opensearch.store.JvmSources
            .key(org.apache.lucene.store.FilterDirectory.unwrap(dir));
        NativeReaders readers = new NativeReaders(c -> false, java.util.Set.of(), paths);
        for (int round = 0; round < 2; round++) {
            // Round 1 reopens on the binding round 0 made.
            try (DirectoryReader reader = DirectoryReader.open(d)) {
                List<Query> queries = new ArrayList<>();
                for (int q = 0; q < 60; q++) {
                    queries.add(randomQuery(r, fields, 0));
                }
                compare("jvm-sourced round " + round + " (" + reader.leaves().size() + " segments)", reader, readers, queries);
            }
            check(readers.openCount() == 0, "jvm-sourced: native readers closed with the Java reader");
        }
        check(org.lucenerust.opensearch.store.JvmSources.bound() == 1, "jvm-sourced: one binding per directory");
        org.lucenerust.opensearch.store.JvmSources.release(d);
        check(org.lucenerust.opensearch.store.JvmSources.bound() == 0, "jvm-sourced: release unbinds");
        check(
            org.lucenerust.opensearch.store.JvmSources.key(d) == null,
            "jvm-sourced: a released directory is never bound again"
        );
    }

    @Test
    public void nrtReadersAlone() throws Exception {
        nrtReaders(new Random(42));
        pointSetsMatchingNothing(new Random(43));
    }

    @Test
    public void extendedQueries() throws Exception {
        NativeSelfTestExtended.run(new Random(17), (ok, what) -> check(ok, what), NativeSelfTest::compare);
        checkAreaEncoded(NativeSelfTestExtended.ENCODED, 100, "extended");
        check(NativeSelfTestExtended.ENCODED.size() == 5, "extended shapes compared: " + NativeSelfTestExtended.ENCODED.keySet());
    }

    @Test
    public void security() throws Exception {
        NativeSelfTestSecurity.run(new Random(47), (ok, what) -> check(ok, what), NativeSelfTest::compare);
        check(NativeSelfTestSecurity.compared >= 120, "security view queries compared: " + NativeSelfTestSecurity.compared);
    }

    @Test
    public void leafQueries() throws Exception {
        NativeSelfTestLeaves.run(new Random(23), (ok, what) -> check(ok, what), NativeSelfTest::compare);
        for (var e : NativeSelfTestLeaves.ENCODED.entrySet()) {
            check(e.getValue()[0] >= (e.getKey().equals("term_states") ? 6 : 50), "leaf " + e.getKey() + " queries encoded and compared: " + e.getValue()[0]);
        }
        check(NativeSelfTestLeaves.ENCODED.size() == NativeSelfTestLeaves.SHAPES, "leaf shapes compared: " + NativeSelfTestLeaves.ENCODED.keySet());
    }

    @Test
    public void similarities() throws Exception {
        NativeSelfTestSimilarity.run(new Random(29), (ok, what) -> check(ok, what), NativeSelfTest::compare);
        check(NativeSelfTestSimilarity.COMPARED.size() == 9, "similarities compared: " + NativeSelfTestSimilarity.COMPARED.keySet());
    }

    @Test
    public void knn() throws Exception {
        NativeSelfTestKnn.run(new Random(31), (ok, what) -> check(ok, what), NativeSelfTest::compare);
        check(NativeSelfTestKnn.encoded >= 300 && NativeSelfTestKnn.topCompared >= 90, "knn queries compared: " + NativeSelfTestKnn.encoded + " encoded, " + NativeSelfTestKnn.topCompared + " whole-reader");
    }

    @Test
    public void tensor() throws Exception {
        NativeSelfTestTensor.run(new Random(37), (ok, what) -> check(ok, what), NativeSelfTest::compare);
        check(NativeSelfTestTensor.encoded >= 150, "max_sim queries compared: " + NativeSelfTestTensor.encoded);
    }

    @Test
    public void patternText() throws Exception {
        NativeSelfTestPatternText.run(new Random(41), (ok, what) -> check(ok, what), NativeSelfTest::compare);
        check(NativeSelfTestPatternText.encoded >= 300, "pattern_text phrases compared: " + NativeSelfTestPatternText.encoded);
    }

    @Test
    public void substring() throws Exception {
        NativeSelfTestSubstring.run(new Random(43), (ok, what) -> check(ok, what), NativeSelfTest::compare);
        check(NativeSelfTestSubstring.encoded >= 150, "compact_wildcard queries compared: " + NativeSelfTestSubstring.encoded);
    }

    @Test
    public void storedFieldsAndPointDocValues() throws Exception {
        storedFields(new Random(11));
        pointDocValues(new Random(12));
    }

    @Test
    public void fixtureIndexesServedNatively() throws Exception {
        int compared = 0;
        int bwc = 0;
        int bwcCompared = 0;
        for (Path fixture : fixtureIndexes(FIXTURES)) {
            boolean old = fixture.getParent().getFileName().toString().startsWith("bwc");
            boolean ok;
            try {
                ok = fixture(fixture);
            } catch (org.apache.lucene.index.IndexFormatTooNewException e) {
                // Written by a newer Lucene than the node runs (the fixtures follow the Rust pin).
                System.out.println("fixture " + fixture.getFileName() + ": newer than the node's Lucene, skipped");
                continue;
            }
            compared += ok ? 1 : 0;
            bwc += old ? 1 : 0;
            bwcCompared += old && ok ? 1 : 0;
            // Every index an older Lucene 9.x/10.x wrote opens natively.
            check(old == false || ok, "backward-codecs fixture served natively: " + fixture);
        }
        // Indexes with a completion field (Completion104, and the formats of 9.0-10.3)
        // are read natively; their fixtures sit one level down.
        int completion = 0;
        List<Path> completionIndexes = new ArrayList<>(List.of(FIXTURES.resolve("completion_query").resolve("index")));
        try (Stream<Path> versions = Files.list(FIXTURES.resolve("bwc-completion"))) {
            versions.sorted().forEach(v -> completionIndexes.add(v.resolve("index")));
        }
        for (Path index : completionIndexes) {
            check(fixture(index), "completion fixture served natively: " + index);
            completion++;
        }
        check(completion >= 6, "completion fixtures found: " + completion);
        // A regression that stopped fixtures opening natively would otherwise pass silently.
        check(compared >= 20, "fixtures compared natively: " + compared);
        check(bwc >= 17, "backward-codecs fixtures found: " + bwc);
        System.out.printf("NativeSelfTest: %d of %d backward-codecs fixture indexes compared natively%n", bwcCompared, bwc);
    }

    /** Which realtime indices RealtimePrimaryFilter sends to their primaries. */
    private static void realtimePrimary() {
        record Case(boolean realtime, int replicas, String type, boolean remote, boolean primary) {}
        Case[] cases = {
            new Case(true, 1, "SEGMENT", false, true),
            new Case(true, 1, "SEGMENT", true, true),
            new Case(true, 1, "DOCUMENT", false, false),
            new Case(true, 0, "SEGMENT", false, false),
            new Case(false, 1, "SEGMENT", false, false) };
        for (Case c : cases) {
            org.opensearch.common.settings.Settings settings = org.opensearch.common.settings.Settings.builder()
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_VERSION_CREATED, org.opensearch.Version.CURRENT)
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_NUMBER_OF_SHARDS, 1)
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_NUMBER_OF_REPLICAS, c.replicas())
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_REPLICATION_TYPE, c.type())
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_REMOTE_STORE_ENABLED, c.remote())
                .put(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.REALTIME_SEARCH.getKey(), c.realtime())
                .build();
            org.opensearch.cluster.metadata.IndexMetadata index = org.opensearch.cluster.metadata.IndexMetadata.builder("rt")
                .settings(settings)
                .build();
            check(RealtimePrimaryFilter.segmentCopies(index) == c.primary(), "realtime primary routing: " + c);
        }
    }

    /** The names a js script may read a field by: a field a script reads is always among them. */
    private static void jsNames() {
        java.util.function.BiConsumer<String, List<String>> has = (source, want) -> {
            java.util.Set<String> names = org.lucenerust.opensearch.js.JsScripts.names(source);
            check(names.containsAll(want), "js names of " + source + ": " + names + " lack some of " + want);
        };
        has.accept("doc['likes'].value + _score", List.of("likes", "_score"));
        has.accept("`${doc['likes'].value}:${doc[\"my-field\"].value}`", List.of("likes", "my-field"));
        has.accept("/\"/.test(doc['tag'].value) ? doc['a.b'].value : 0", List.of("tag", "a.b"));
        has.accept("// doc['x']\ndoc['y'].value", List.of("y"));
        has.accept("doc['it\\'s'].value", List.of("it's"));
        has.accept("doc['\\x61'].value + doc['\\u0062'].value + doc['\\u{63}'].value", List.of("a", "b", "c"));
        StringBuilder many = new StringBuilder();
        for (int i = 0; i < 300; i++) {
            many.append("doc['f").append(i).append("'].value + ");
        }
        many.append("_score");
        has.accept(many.toString(), List.of("f299", "_score"));
    }

    /**
     * A cross-cluster replication follower keeps its leader's settings, the accelerated engine's
     * included, and is served by replication's own engine: this plugin offers it none, masks no
     * derived source and routes no search for it, whatever the inherited settings ask.
     */
    private static void ccrFollower() {
        String follower = "index.plugins.replication.follower.leader_index";
        record Case(Boolean engine, boolean realtime, boolean follows, boolean rust) {}
        Case[] cases = {
            new Case(true, false, false, true),
            new Case(null, true, false, true),
            new Case(true, false, true, false),
            new Case(true, true, true, false),
            new Case(null, false, true, false),
            new Case(false, false, false, false) };
        for (Case c : cases) {
            org.opensearch.common.settings.Settings.Builder b = org.opensearch.common.settings.Settings.builder()
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_VERSION_CREATED, org.opensearch.Version.CURRENT)
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_NUMBER_OF_SHARDS, 1)
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_NUMBER_OF_REPLICAS, 1)
                .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_REPLICATION_TYPE, "SEGMENT")
                .put(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.REALTIME_SEARCH.getKey(), c.realtime());
            if (c.engine() != null) {
                b.put(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.ENGINE_ENABLED.getKey(), c.engine());
            }
            if (c.follows()) {
                b.put(follower, "leader-cluster:docs");
            }
            org.opensearch.common.settings.Settings settings = b.build();
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.openSearchEngine(settings) != c.rust(), "ccr follower: engine offered: " + c);
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servedByRust(settings) == c.rust(), "ccr follower: served by Rust: " + c);
            org.opensearch.cluster.metadata.IndexMetadata index = org.opensearch.cluster.metadata.IndexMetadata.builder("f")
                .settings(settings)
                .build();
            check(RealtimePrimaryFilter.segmentCopies(index) == (c.realtime() && c.rust()), "ccr follower: realtime primary routing: " + c);
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servesFollower(settings) == false, "ccr follower: not delegated: " + c);
        }
        // With plugins.replication.follower.engine: delegate, replication leaves followers to this plugin.
        org.lucenerust.opensearch.engine.AcceleratedEngineSupport.readFollowerEngine(
            org.opensearch.common.settings.Settings.builder().put(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.CCR_FOLLOWER_ENGINE, "delegate").build()
        );
        try {
            for (Case c : cases) {
                org.opensearch.common.settings.Settings.Builder b = org.opensearch.common.settings.Settings.builder()
                    .put(org.opensearch.cluster.metadata.IndexMetadata.SETTING_VERSION_CREATED, org.opensearch.Version.CURRENT);
                if (c.engine() != null) {
                    b.put(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.ENGINE_ENABLED.getKey(), c.engine());
                }
                if (c.follows()) {
                    b.put(follower, "leader-cluster:docs");
                }
                org.opensearch.common.settings.Settings settings = b.build();
                boolean rust = c.engine() != Boolean.FALSE;
                check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servedByRust(settings) == rust, "ccr follower delegated: served: " + c);
                check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servesFollower(settings) == c.follows(), "ccr follower delegated: engine: " + c);
            }
        } finally {
            org.lucenerust.opensearch.engine.AcceleratedEngineSupport.readFollowerEngine(org.opensearch.common.settings.Settings.EMPTY);
        }
    }

    private static void stockCcrFollower() {
        var follower = org.opensearch.common.settings.Settings.builder()
            .put("index.plugins.replication.follower.leader_index", "leader-cluster:docs")
            .build();
        var requested = org.opensearch.common.settings.Settings.builder().put(follower)
            .put("index.engine.accelerated", true).build();
        var enabled = org.opensearch.common.settings.Settings.builder()
            .put("indices.engine.accelerated.ccr_followers", true).build();
        check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.usesStockFollowerFactory(requested) == false, "stock CCR off by default");
        check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.useOpenSearchEngineForIndex(requested), "stock CCR uses Java by default");
        var lean = org.opensearch.common.settings.Settings.builder().put(requested)
            .put("index.seq_no.index_options", "doc_values_only").build();
        try {
            org.lucenerust.opensearch.engine.AcceleratedEngineSupport.useOpenSearchEngineForIndex(lean);
            throw new AssertionError("stock CCR may not fall back to Java with doc-values-only sequence numbers");
        } catch (IllegalArgumentException expected) {
            check(expected.getMessage().contains("requires the accelerated follower engine"), "stock CCR rejects incompatible Java fallback");
        }
        org.lucenerust.opensearch.engine.AcceleratedEngineSupport.readFollowerEngine(enabled);
        try {
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.useOpenSearchEngineForIndex(lean) == false, "stock CCR opts lean sequence numbers into acceleration");
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.usesStockFollowerFactory(requested), "stock CCR opted-in factory");
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servedByRust(requested), "stock CCR opted-in mapping");
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servesFollower(requested) == false, "stock CCR keeps engine SPI slot");
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servedByRust(follower) == false, "stock CCR implicit engine stays Java");
            var disabled = org.opensearch.common.settings.Settings.builder().put(follower).put("index.engine.accelerated", false).build();
            check(org.lucenerust.opensearch.engine.AcceleratedEngineSupport.servedByRust(disabled) == false, "stock CCR explicit Java stays Java");
        } finally {
            org.lucenerust.opensearch.engine.AcceleratedEngineSupport.readFollowerEngine(org.opensearch.common.settings.Settings.EMPTY);
        }
    }

    /**
     * The codec OpenSearch's engine writes an {@code index.sparse} index with: every flushed and
     * merged segment gets {@code .sit}/{@code .sip}, with terms only for a field at or over its
     * threshold, and the segments read back under {@code Sparse10010Codec}.
     */
    private static void sparseCodec() throws IOException {
        org.apache.lucene.document.FieldType vector = new org.apache.lucene.document.FieldType();
        vector.setDocValuesType(org.apache.lucene.index.DocValuesType.BINARY);
        vector.putAttribute("sparse_vector_field", "true");
        vector.putAttribute("approximate_threshold", "20");
        vector.putAttribute("cluster_ratio", "0.1");
        vector.freeze();
        Path dir = Files.createTempDirectory("sparse-codec");
        org.apache.lucene.index.IndexWriterConfig config = new org.apache.lucene.index.IndexWriterConfig()
            .setCodec(new org.lucenerust.opensearch.sparse.SparseCodec(org.apache.lucene.codecs.Codec.getDefault()))
            .setUseCompoundFile(false)
            .setMergePolicy(org.apache.lucene.index.NoMergePolicy.INSTANCE);
        Map<String, Long> sizes = new HashMap<>();
        try (
            org.apache.lucene.store.Directory d = org.apache.lucene.store.FSDirectory.open(dir);
            org.apache.lucene.index.IndexWriter w = new org.apache.lucene.index.IndexWriter(d, config)
        ) {
            // Segment _0: 30 docs, over the threshold; _1: 5 docs, under it.
            for (int[] seg : new int[][] { { 0, 30 }, { 30, 35 } }) {
                for (int i = seg[0]; i < seg[1]; i++) {
                    java.nio.ByteBuffer b = java.nio.ByteBuffer.allocate(16);
                    b.putInt(i % 4).putFloat(0.5f + i / 40f).putInt(100 + i).putFloat(1.0f);
                    org.apache.lucene.document.Document doc = new org.apache.lucene.document.Document();
                    doc.add(new org.apache.lucene.document.Field("emb", b.array(), vector));
                    doc.add(new org.apache.lucene.document.NumericDocValuesField("n", i));
                    doc.add(new org.apache.lucene.document.StringField("id", "d" + i, org.apache.lucene.document.Field.Store.NO));
                    w.addDocument(doc);
                }
                w.commit();
            }
            for (String f : d.listAll()) {
                sizes.put(f, d.fileLength(f));
            }
            check(sizes.containsKey("_0.sit") && sizes.containsKey("_0.sip"), "flushed sparse segment has .sit/.sip: " + sizes.keySet());
            check(sizes.containsKey("_1.sit") && sizes.containsKey("_1.sip"), "segment under the threshold has .sit/.sip: " + sizes.keySet());
            check(sizes.getOrDefault("_0.sip", 0L) > sizes.getOrDefault("_1.sip", 0L), "clustered segment's postings are written: " + sizes);
            // A doc values update generation leaves the segment's clustered postings alone.
            w.updateNumericDocValue(new org.apache.lucene.index.Term("id", "d3"), "n", -1);
            w.commit();
            List<String> generations = Arrays.stream(d.listAll()).filter(f -> f.endsWith(".sit") && f.indexOf('_', 1) > 0).toList();
            check(generations.isEmpty(), "doc values updates write no .sit: " + generations);
            w.getConfig().setMergePolicy(new org.apache.lucene.index.TieredMergePolicy());
            w.forceMerge(1);
            w.commit();
            Set<String> files = Set.of(d.listAll());
            check(files.contains("_2.sit") && files.contains("_2.sip"), "merged sparse segment has .sit/.sip: " + files);
            try (org.apache.lucene.index.DirectoryReader r = org.apache.lucene.index.DirectoryReader.open(d)) {
                org.apache.lucene.index.SegmentInfos infos = org.apache.lucene.index.SegmentInfos.readLatestCommit(d);
                check(infos.size() == 1 && infos.info(0).info.getCodec().getName().equals("Sparse10010Codec"), "merged segment records Sparse10010Codec");
                org.apache.lucene.index.BinaryDocValues v = r.leaves().get(0).reader().getBinaryDocValues("emb");
                int n = 0;
                while (v.nextDoc() != org.apache.lucene.search.DocIdSetIterator.NO_MORE_DOCS) {
                    n++;
                }
                check(n == 35, "sparse forward index reads back: " + n);
            }
        } finally {
            org.apache.lucene.util.IOUtils.rm(dir);
        }
    }

    static void check(boolean ok, String what) {
        checks++;
        if (ok == false) {
            FAILED.add(what);
            System.out.println("FAIL: " + what);
        }
    }

    // --- The bridge's error paths ----------------------------------------------------------

    private static void bridgeErrorPaths() throws IOException {
        int[] docs = new int[4];
        float[] scores = new float[4];
        long[] counts = new long[3];
        byte[] blob = QueryEncoder.encode(new TermQuery(new Term("f", "t")), f -> true).blob();
        int rc = NativeSearch.search(12345L, blob, 4, Long.MAX_VALUE, docs, scores, counts);
        check(rc == NativeBridge.INVALID_HANDLE, "search on a fabricated handle -> INVALID_HANDLE, got " + rc);
        check(NativeBridge.lastError().contains("unknown"), "lastError names the bad handle: " + NativeBridge.lastError());
        check(NativeSearch.closeReader(0) == NativeBridge.INVALID_HANDLE, "closing handle 0");
        // Marshalling failures are status codes, never exceptions.
        check(NativeSearch.search(1, null, 4, Long.MAX_VALUE, docs, scores, counts) == 10, "null query blob -> InvalidArgument");
        // A refusal made in Java reports through the same last-error slot as the native code's.
        check(NativeBridge.lastError().contains("query is null"), "lastError names the Java-side refusal: " + NativeBridge.lastError());
        check(NativeSearch.search(1, blob, -1, Long.MAX_VALUE, docs, scores, counts) == 10, "negative topN -> InvalidArgument");
        check(NativeSearch.search(1, blob, 8, Long.MAX_VALUE, docs, scores, counts) == 8, "short output arrays -> BufferTooSmall");
        check(NativeSearch.search(1, blob, 4, Long.MAX_VALUE, null, scores, counts) == 10, "null output array -> InvalidArgument");
        long[] counts4 = new long[4];
        byte[] f = { 'f' };
        rc = NativeSearch.searchDocFreq(12345L, blob, 4, 4, f, f, docs, scores, counts4);
        check(rc == NativeBridge.INVALID_HANDLE, "searchDocFreq on a fabricated handle -> INVALID_HANDLE, got " + rc);
        check(NativeSearch.searchDocFreq(1, blob, 4, 4, null, f, docs, scores, counts4) == 10, "searchDocFreq null field -> InvalidArgument");
        check(NativeSearch.searchDocFreq(1, blob, 4, 4, f, null, docs, scores, counts4) == 10, "searchDocFreq null term -> InvalidArgument");
        check(NativeSearch.openReader(null, new byte[0], 1, 0, new int[0], null, new long[1]) == 10, "null path -> InvalidArgument");
        check(
            NativeSearch.openReader(new byte[] { '/' }, new byte[0], 1, 0, new int[2], new long[1][], new long[1]) == 10,
            "liveDocs shorter than maxDocs -> InvalidArgument"
        );
        byte[] sort = SortEncoder.encode(new Sort(SortField.FIELD_SCORE), null).blob();
        long[] values = new long[4];
        long[] counts5 = new long[5];
        byte[][] out = new byte[1][];
        check(NativeSearch.searchSorted(1, blob, null, 4, 0, docs, values, counts5, out) == 10, "null sort blob -> InvalidArgument");
        check(NativeSearch.searchSorted(1, blob, sort, 8, 0, docs, values, counts5, out) == 8, "short sorted outputs -> BufferTooSmall");
        check(NativeSearch.searchSorted(1, blob, sort, 4, 0, docs, values, new long[4], out) == 10, "short sorted counts -> InvalidArgument");
        check(NativeSearch.searchSorted(12345L, blob, sort, 4, 0, docs, values, counts5, out) == NativeBridge.INVALID_HANDLE, "sorted search on a fabricated handle");
        check(out[0] == null, "a failed call hands back nothing");
        check(NativeSearch.aggregate(1, blob, new byte[0], new long[1], new double[6], null, 0, new long[2], null) == 10, "null aggregate terms slot -> InvalidArgument");
        check(NativeSearch.aggregateTree(1, blob, new byte[0], new byte[0][]) == 10, "empty aggregateTree out -> InvalidArgument");
        boolean[] lent = new boolean[1];
        check(NativeSearch.document(12345L, 0, 0, 0, bytes -> lent[0] = true) == NativeBridge.INVALID_HANDLE && lent[0] == false, "document on a fabricated handle");
        check(NativeSearch.document(12345L, 0, 0, 0, null) == 10, "null document reader -> InvalidArgument");
        check(NativeSearch.derivedSource(12345L, 0, 0, bytes -> lent[0] = true) == NativeBridge.INVALID_HANDLE && lent[0] == false, "lent _source on a fabricated handle");
        check(NativeSearch.countTerminates(1, blob, null, new long[1]) == 10, "null count spec -> InvalidArgument");
        check(NativeSearch.docFreq(12345L, f, f, new long[1]) == NativeBridge.INVALID_HANDLE, "docFreq on a fabricated handle");
        check(NativeWriter.writerApply(12345L, new byte[2], 5) == 10, "writerApply past the array -> InvalidArgument");
        check(NativeWriter.writerApply(12345L, null, -1) == 10, "null op -> InvalidArgument");
        check(NativeWriter.writerCommitGenerations(12345L, new long[4], null) == 10, "null outLen -> InvalidArgument");
        check(NativeWriter.writerStats(12345L, new long[NativeWriter.STAT_COUNT]) == NativeBridge.INVALID_HANDLE, "writer stats on a fabricated handle");
    }

    // --- QueryEncoder --------------------------------------------------------------------

    private static void encoderMatrix() throws Exception {
        Query t = new TermQuery(new Term("body", "a"));
        check(QueryEncoder.encode(t, f -> true).blob() != null, "TermQuery encodes");
        check(QueryEncoder.encode(new BoostQuery(t, 1f), f -> true).blob() != null, "unit BoostQuery encodes");
        check(QueryEncoder.encode(new BoostQuery(t, 2f), f -> true).blob() != null, "boosted encodes");
        check(QueryEncoder.encode(new ConstantScoreQuery(t), f -> true).blob() != null, "constant score encodes");
        Query wrappedWildcard = new ConstantScoreQuery(new WildcardQuery(new Term("body", "a*b")));
        check(
            QueryEncoder.encode(wrappedWildcard, f -> true).blob() != null,
            "a wildcard under a constant score encodes"
        );
        check("field_similarity".equals(QueryEncoder.encode(t, f -> false).fallbackReason()), "rejected field falls back");
        check(QueryEncoder.encode(MatchAllDocsQuery.INSTANCE, f -> true).blob() != null, "match_all encodes");
        Query phrase = new BooleanQuery.Builder().add(t, Occur.MUST).add(new PhraseQuery("body", "a", "b"), Occur.SHOULD).build();
        check(QueryEncoder.encode(phrase, f -> true).blob() != null, "a phrase clause encodes");
        Query gap = new PhraseQuery.Builder().add(new Term("body", "a"), 0).add(new Term("body", "b"), 2).build();
        check(QueryEncoder.encode(gap, f -> true).blob() != null, "a phrase with a gap encodes");
        Query negative = new BooleanQuery.Builder().add(t, Occur.MUST_NOT).build();
        check(QueryEncoder.encode(negative, f -> true).blob() != null, "pure negative encodes (and matches nothing)");
        Query t2 = new TermQuery(new Term("body", "b"));
        check(QueryEncoder.isFast(t) && QueryEncoder.isFast(new ConstantScoreQuery(t)), "terms are fast");
        check(QueryEncoder.isFast(new BooleanQuery.Builder().add(t, Occur.SHOULD).add(t2, Occur.SHOULD).build()), "disjunction is fast");
        check(QueryEncoder.isFast(new BooleanQuery.Builder().add(t, Occur.MUST).add(t2, Occur.FILTER).build()), "conjunction is fast");
        // Every encodable shape is measured at least as fast as Lucene.
        check(QueryEncoder.isFast(new BooleanQuery.Builder().add(t, Occur.MUST).add(t2, Occur.SHOULD).build()), "mixed is fast");
        check(QueryEncoder.isFast(new BooleanQuery.Builder().add(t, Occur.MUST).add(t2, Occur.MUST_NOT).build()), "must_not is fast");
        check(QueryEncoder.isFast(new BoostQuery(t, 2f)), "boost is fast");
        check(
            QueryEncoder.isFast(new BooleanQuery.Builder().add(t, Occur.SHOULD).add(t2, Occur.SHOULD).setMinimumNumberShouldMatch(2).build()),
            "msm 2 is fast"
        );
        check(QueryEncoder.isFast(new DisjunctionMaxQuery(List.of(t, t2), 0.3f)), "dismax is fast");
        check(QueryEncoder.encode(new BooleanQuery.Builder().build(), f -> true).blob() != null, "empty encodes (and matches nothing)");
        check(
            "query_NativeSelfTest".equals(QueryEncoder.encode(new Query() {
                @Override
                public String toString(String field) {
                    return "unknown";
                }

                @Override
                public void visit(org.apache.lucene.search.QueryVisitor visitor) {}

                @Override
                public boolean equals(Object o) {
                    return this == o;
                }

                @Override
                public int hashCode() {
                    return 1;
                }
            }, f -> true).fallbackReason()),
            "an unsupported root reports query_, not clause_"
        );
        check(
            QueryEncoder.encode(new IndexSearcher(new MultiReader()).rewrite(new WildcardQuery(new Term("body", "a\\*b"))), f -> true).blob() != null,
            "an escaped wildcard encodes (its automaton)"
        );
        check(QueryEncoder.encode(IntPoint.newRangeQuery("i", 1, 5), f -> true).blob() != null, "a 4-byte points range encodes");
        check(QueryEncoder.encode(IntPoint.newSetQuery("i", 1, 5, 9), f -> true).blob() != null, "an int point set encodes");
        check(QueryEncoder.encode(LongPoint.newSetQuery("n"), f -> true).blob() != null, "an empty point set encodes");
        check(QueryEncoder.encode(LongPoint.newRangeQuery("n", 1, 5), f -> true).blob() != null, "a long range encodes");
        // A range with doc values is one node (kind 48) after the tree tag; any other
        // IndexOrDocValuesQuery is its index side.
        byte[] both = QueryEncoder.encode(
            new org.apache.lucene.search.IndexOrDocValuesQuery(
                LongPoint.newRangeQuery("n", 1, 5),
                org.apache.lucene.document.SortedNumericDocValuesField.newSlowRangeQuery("n", 1, 5)
            ),
            f -> true
        ).blob();
        check(both != null && both[1] == 48, "a long range with doc values encodes as one node");
        byte[] other = QueryEncoder.encode(
            new org.apache.lucene.search.IndexOrDocValuesQuery(
                LongPoint.newRangeQuery("n", 1, 5),
                org.apache.lucene.document.SortedNumericDocValuesField.newSlowRangeQuery("n", 1, 6)
            ),
            f -> true
        ).blob();
        check(other != null && other[1] == 11, "a range whose sides differ encodes its index side");
        // Query_string's [a TO b] and a keyword range, under the searcher's rewrite.
        IndexSearcher empty = new IndexSearcher(new MultiReader());
        check(
            QueryEncoder.encode(empty.rewrite(TermRangeQuery.newStringRange("tag", "a", "m", true, false)), f -> true).blob() != null,
            "a term range encodes"
        );
        check(
            QueryEncoder.encode(empty.rewrite(TermRangeQuery.newStringRange("tag", null, null, false, false)), f -> true).blob() != null,
            "an open term range encodes"
        );
        check(SortEncoder.encode(new Sort(SortField.FIELD_SCORE, SortField.FIELD_DOC), null).blob() != null, "score, doc sort encodes");
        check(
            SortEncoder.encode(new Sort(new org.apache.lucene.search.SortedSetSortField("k", false)), null).blob() != null,
            "a keyword sort encodes"
        );
        check(
            SortEncoder.encode(
                new Sort(new org.apache.lucene.search.SortedSetSortField("k", false, org.apache.lucene.search.SortedSetSelector.Type.MIDDLE_MIN)),
                null
            ).fallbackReason().startsWith("sort_"),
            "a keyword sort by a middle value falls back"
        );
        check(
            "search_after_type".equals(
                SortEncoder.encode(new Sort(new org.apache.lucene.search.SortedSetSortField("k", false)), new FieldDoc(1, 0f, new Object[] { "x" }))
                    .fallbackReason()
            ),
            "a keyword search_after that is not a BytesRef falls back"
        );
        check(
            SortEncoder.encode(new Sort(new org.apache.lucene.search.SortedSetSortField("k", false)), new FieldDoc(1, 0f, new Object[] { null }))
                .blob() != null,
            "a missing keyword search_after value encodes"
        );
        check(
            SortEncoder.encode(new Sort(new SortField("n", SortField.Type.LONG)), null).fallbackReason().startsWith("sort_"),
            "a plain numeric SortField falls back"
        );
        check(
            "search_after_fields".equals(SortEncoder.encode(new Sort(SortField.FIELD_DOC), new FieldDoc(1, 0f, new Object[0])).fallbackReason()),
            "search_after with the wrong arity falls back"
        );
        // The native decoder's depth bound: 128 levels encode, a 129th falls back by name.
        Query deep = new TermQuery(new Term("body", "t"));
        for (int i = 0; i < 100; i++) {
            deep = new BooleanQuery.Builder().add(deep, Occur.MUST).build();
        }
        check(QueryEncoder.encode(deep, f -> true).blob() != null, "100 nested booleans encode");
        for (int i = 0; i < 40; i++) {
            deep = new BooleanQuery.Builder().add(deep, Occur.MUST).build();
        }
        check(
            "query_too_deep".equals(QueryEncoder.encode(deep, f -> true).fallbackReason()),
            "140 nested booleans fall back as query_too_deep, not a native error"
        );
    }

    // --- differential ---------------------------------------------------------------------

    private static final String[] WORDS = ("alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron "
        + "pi rho sigma tau upsilon phi chi psi omega").split(" ");

    private static String word(Random r) {
        // Zipf-ish: low indices are common, so both rare and dense postings occur.
        return WORDS[(int) Math.min(WORDS.length - 1, Math.floor(Math.pow(r.nextDouble(), 2.2) * WORDS.length))];
    }

    private static Query randomQuery(Random r, List<String> fields, int depth) {
        String field = fields.get(r.nextInt(fields.size()));
        if (depth > 1 || r.nextInt(4) == 0) {
            Query t = new TermQuery(new Term(field, word(r)));
            return switch (r.nextInt(13)) {
                case 0 -> new ConstantScoreQuery(t);
                case 1 -> new BoostQuery(t, r.nextInt(4) * 0.75f);
                case 2 -> new DisjunctionMaxQuery(
                    List.of(t, new TermQuery(new Term(field, word(r))), new BoostQuery(new TermQuery(new Term(field, word(r))), 1.5f)),
                    r.nextInt(3) * 0.25f
                );
                case 3 -> r.nextInt(3) == 0 ? MatchAllDocsQuery.INSTANCE : t;
                // Phrases need positions: `body` only (`tag` is a keyword).
                case 4 -> new PhraseQuery(r.nextInt(3) == 0 ? r.nextInt(3) : 0, "body", word(r), word(r));
                case 5 -> switch (r.nextInt(4)) {
                    case 0 -> new PhraseQuery("body", word(r), word(r), word(r));
                    // A stopword removed between terms leaves a gap in the positions.
                    case 1 -> {
                        PhraseQuery.Builder b = new PhraseQuery.Builder().setSlop(r.nextInt(3) == 0 ? r.nextInt(3) : 0);
                        int pos = r.nextInt(2);
                        for (int i = 0, n = 2 + r.nextInt(3); i < n; i++) {
                            b.add(new Term("body", word(r)), pos);
                            pos += 1 + (r.nextInt(3) == 0 ? 1 + r.nextInt(2) : 0);
                        }
                        yield b.build();
                    }
                    case 2 -> {
                        org.apache.lucene.search.MultiPhraseQuery.Builder b = new org.apache.lucene.search.MultiPhraseQuery.Builder().setSlop(r.nextInt(3));
                        b.add(new Term[] { new Term("body", word(r)), new Term("body", word(r)) });
                        b.add(new Term[] { new Term("body", word(r)) }, 1 + r.nextInt(2));
                        yield b.build();
                    }
                    default -> t;
                };
                // The multi-term family, rewritten by the searcher to its constant-score wrapper.
                case 8 -> {
                    long a = r.nextInt(400), b = a + r.nextInt(200);
                    yield LongPoint.newRangeQuery("n", a, b);
                }
                case 6 -> new PrefixQuery(new Term(field, word(r).substring(0, 1 + r.nextInt(2))));
                case 7 -> r.nextInt(2) == 0
                    ? new WildcardQuery(new Term(field, word(r).charAt(0) + "?" + "*"))
                    : new TermInSetQuery(field, List.of(new BytesRef(word(r)), new BytesRef(word(r)), new BytesRef(word(r))));
                // `range`, `term` and `terms` on the other numeric widths and
                // `ip`: points boxes and point sets (OpenSearch 3.9.0 upgrade).
                case 10 -> switch (r.nextInt(7)) {
                    case 0 -> IntPoint.newRangeQuery("si", r.nextInt(50) - 5, r.nextInt(60));
                    case 1 -> org.apache.lucene.document.FloatPoint.newRangeQuery("sf", (float) r.nextGaussian(), (float) r.nextGaussian() + 1f);
                    case 2 -> {
                        int a = r.nextInt(256), b = a + r.nextInt(64);
                        yield org.apache.lucene.document.InetAddressPoint.newRangeQuery("ip", ip(a), ip(b));
                    }
                    case 3 -> IntPoint.newExactQuery("si", r.nextInt(50));
                    case 4 -> {
                        // A range on an index-sorted shard's sort field: encoded as its fallback.
                        long a = r.nextInt(200) - 100, b = a + r.nextInt(80);
                        yield new org.apache.lucene.search.IndexSortSortedNumericDocValuesRangeQuery("sl", a, b, LongPoint.newRangeQuery("sl", a, b));
                    }
                    case 5 -> {
                        // A long range on a field with doc values, as OpenSearch builds it: one
                        // node, either side per segment.
                        long a = r.nextInt(200) - 100, b = a + r.nextInt(80);
                        yield new org.apache.lucene.search.IndexOrDocValuesQuery(
                            LongPoint.newRangeQuery("sl", a, b),
                            org.apache.lucene.document.SortedNumericDocValuesField.newSlowRangeQuery("sl", a, b)
                        );
                    }
                    default -> new BoostQuery(IntPoint.newRangeQuery("si", 10, 20), 2f);
                };
                case 11 -> switch (r.nextInt(3)) {
                    case 0 -> IntPoint.newSetQuery("si", r.nextInt(50), r.nextInt(50), r.nextInt(50));
                    case 1 -> LongPoint.newSetQuery("n", r.nextInt(400), r.nextInt(400), r.nextInt(400), r.nextInt(400));
                    default -> org.apache.lucene.document.InetAddressPoint.newSetQuery("ip", ip(r.nextInt(300)), ip(r.nextInt(300)));
                };
                // A term range, either end open or exclusive (query_string's {a TO *]).
                case 9 -> {
                    String a = r.nextInt(5) == 0 ? null : word(r), b = r.nextInt(5) == 0 ? null : word(r);
                    yield TermRangeQuery.newStringRange(field, a, b, r.nextBoolean(), r.nextBoolean());
                }
                // Stacked tokens (hunspell, synonyms, keyword_repeat): one
                // pseudo-term, boosts in (0, 1].
                case 12 -> {
                    org.apache.lucene.search.SynonymQuery.Builder s = new org.apache.lucene.search.SynonymQuery.Builder(field);
                    for (int i = r.nextInt(4); i >= 0; i--) {
                        s.addTerm(new Term(field, word(r)), r.nextBoolean() ? 1f : 0.25f + r.nextInt(3) * 0.25f);
                    }
                    yield s.build();
                }
                default -> t;
            };
        }
        BooleanQuery.Builder b = new BooleanQuery.Builder();
        int n = 1 + r.nextInt(4);
        int shoulds = 0;
        for (int i = 0; i < n; i++) {
            Occur occur = Occur.values()[r.nextInt(8) < 5 ? 2 : r.nextInt(4)];
            shoulds += occur == Occur.SHOULD ? 1 : 0;
            b.add(randomQuery(r, fields, depth + 1), occur);
        }
        if (shoulds > 1 && r.nextInt(3) == 0) {
            b.setMinimumNumberShouldMatch(1 + r.nextInt(shoulds));
        }
        Query q = b.build();
        return r.nextInt(8) == 0 ? new BoostQuery(new ConstantScoreQuery(q), r.nextInt(3)) : q;
    }

    /** 10.0.{@code v / 256}.{@code v % 256}, for the {@code ip} field. */
    private static java.net.InetAddress ip(int v) {
        try {
            return java.net.InetAddress.getByAddress(new byte[] { 10, 0, (byte) (v >> 8), (byte) v });
        } catch (java.net.UnknownHostException e) {
            throw new AssertionError(e);
        }
    }

    /** A searcher without an executor over {@code searcher}'s reader, under its similarity. */
    private static IndexSearcher sequential(IndexSearcher searcher) {
        IndexSearcher s = new IndexSearcher(searcher.getIndexReader());
        s.setSimilarity(searcher.getSimilarity());
        return s;
    }

    /** Compares the native path with Lucene for {@code queries} on {@code reader}. */

    private static void compare(String where, DirectoryReader reader, NativeReaders readers, List<Query> queries) throws Exception {
        compare(where, reader, readers, queries, null);
    }

    /**
     * {@link #compare} under the searcher similarity {@code similarity} (null: the default), each
     * blob behind the table {@link SimilarityEncoder} records for it.
     */
    static void compare(
        String where,
        DirectoryReader reader,
        NativeReaders readers,
        List<Query> queries,
        org.apache.lucene.search.similarities.Similarity similarity
    ) throws Exception {
        IndexSearcher searcher = new IndexSearcher(reader);
        if (similarity != null) {
            searcher.setSimilarity(similarity);
        }
        NativeReaders.Acquired acquired = readers.acquire(reader);
        check(acquired.handle() != 0, where + ": native reader opens (" + acquired.fallbackReason() + ")");
        if (acquired.handle() == 0) {
            return;
        }
        for (Query query : queries) {
            Query rewritten = searcher.rewrite(query);
            SimilarityEncoder similarities = new SimilarityEncoder(searcher.getSimilarity());
            QueryEncoder.Encoded encoded = QueryEncoder.encode(rewritten, similarity == null ? f -> true : similarities);
            if (encoded.blob() == null) {
                continue;
            }
            QueryEncoder.Encoded enc = new QueryEncoder.Encoded(similarities.prefix(encoded.blob()), null, encoded.fast());
            termRangesCompared += holdsTermRange(rewritten) ? 1 : 0;
            pointsCompared += holdsPoints(rewritten) ? 1 : 0;
            // size: 0 -- no collector, so the count takes its own path (bounds, then counting).
            long[] zero = new long[3];
            long exactCount = searcher.count(rewritten);
            for (long limit : new long[] { Long.MAX_VALUE, 1, Math.max(1, exactCount / 2), Math.max(1, exactCount) }) {
                check(NativeSearch.search(acquired.handle(), enc.blob(), 0, limit, new int[0], new float[0], zero) == NativeBridge.OK, where + ": size 0");
                boolean ok0 = zero[2] == 0 ? zero[1] == exactCount : exactCount > limit && zero[1] > limit && zero[1] <= exactCount;
                check(ok0 && zero[0] == 0, where + ": " + rewritten + " size 0 limit " + limit + " gave " + zero[1] + (zero[2] == 1 ? "+" : "") + ", exact " + exactCount);
            }
            compareSorted(where, searcher, acquired.handle(), rewritten, enc.blob(), new Random(where.hashCode() * 31L + rewritten.hashCode()));
            compareTerminateAfter(where, searcher, acquired.handle(), rewritten, enc.blob(), new Random(where.hashCode() * 17L + rewritten.hashCode()));
            compareMinScore(where, searcher, acquired.handle(), rewritten, enc.blob());
            compareAggs(where + ": " + rewritten, searcher, acquired.handle(), rewritten, enc.blob());
            compareTerms(where + ": " + rewritten, searcher, acquired.handle(), rewritten, enc.blob());
            Term shortcut = SearchSupport.shortcutTerm(reader, rewritten);
            if (shortcut != null) {
                // The term shortcut's one call: the document frequency, and the hits a search with
                // the same limit finds.
                byte[] field = shortcut.field().getBytes(java.nio.charset.StandardCharsets.UTF_8);
                byte[] term = java.util.Arrays.copyOfRange(shortcut.bytes().bytes, shortcut.bytes().offset, shortcut.bytes().offset + shortcut.bytes().length);
                for (int topN : new int[] { 0, 3 }) {
                    int[] d1 = new int[topN], d2 = new int[topN];
                    float[] s1 = new float[topN], s2 = new float[topN];
                    long[] c1 = new long[4], c2 = new long[3];
                    String what = where + ": " + rewritten + " searchDocFreq top" + topN;
                    check(NativeSearch.searchDocFreq(acquired.handle(), enc.blob(), topN, topN, field, term, d1, s1, c1) == NativeBridge.OK, what);
                    NativeSearch.ScorePage page = new NativeSearch.ScorePage();
                    check(NativeSearch.scorePage(acquired.handle(), enc.blob(), topN, topN, shortcut, page) == NativeBridge.OK, what);
                    check(java.util.Arrays.equals(page.counts, c1), what + ": score page counts");
                    check((page.hits == null ? 0 : page.hits.length) == c1[0], what + ": score page size");
                    for (int i = 0; i < c1[0]; i++) {
                        check(page.hits[i].doc == d1[i] && Float.floatToRawIntBits(page.hits[i].score) == Float.floatToRawIntBits(s1[i]),
                            what + ": score page hit " + i);
                    }
                    check(c1[3] == reader.docFreq(shortcut), what + ": docFreq " + c1[3] + " vs " + reader.docFreq(shortcut));
                    if (topN > 0) {
                        check(NativeSearch.search(acquired.handle(), enc.blob(), topN, topN, d2, s2, c2) == NativeBridge.OK, what + ": search");
                        check(
                            c1[0] == c2[0] && c1[1] == c2[1] && c1[2] == c2[2] && java.util.Arrays.equals(d1, d2) && java.util.Arrays.equals(s1, s2),
                            what + ": differs from search"
                        );
                    } else {
                        check(c1[0] == 0 && c1[1] == 0 && c1[2] == 0, what + ": searched at size 0");
                    }
                }
            }
            for (int topN : new int[] { 10, 3 }) {
                TopDocs want = searcher.search(rewritten, topN);
                int[] docs = new int[topN];
                float[] scores = new float[topN];
                long[] counts = new long[3];
                int rc = NativeSearch.search(acquired.handle(), enc.blob(), topN, Long.MAX_VALUE, docs, scores, counts);
                NativeSearch.ScorePage direct = new NativeSearch.ScorePage();
                int pageStatus = NativeSearch.scorePage(acquired.handle(), enc.blob(), topN, Long.MAX_VALUE, null, direct);
                check(pageStatus == rc, where + ": score page status");
                if (rc == NativeBridge.OK && pageStatus == NativeBridge.OK) {
                    check(direct.hits.length == counts[0] && direct.counts[1] == counts[1] && direct.counts[2] == counts[2],
                        where + ": score page totals");
                    for (int i = 0; i < direct.hits.length; i++) {
                        check(direct.hits[i].doc == docs[i] && Float.floatToRawIntBits(direct.hits[i].score) == Float.floatToRawIntBits(scores[i]),
                            where + ": plain score page hit " + i);
                    }
                }
                String what = where + ": " + rewritten + " top" + topN;
                check(rc == NativeBridge.OK, what + ": native search status " + rc + " " + NativeBridge.lastError());
                if (rc != NativeBridge.OK) {
                    continue;
                }
                long exact = searcher.count(rewritten);
                check(counts[1] == exact && counts[2] == 0, what + ": count " + counts[1] + " vs " + exact);
                // Lucene's totalHitsThreshold: exact below the limit, a lower bound >= limit at it.
                long limit = exact > 0 ? 1 + new Random(exact).nextLong(exact) : 1;
                long[] limited = new long[3];
                check(NativeSearch.search(acquired.handle(), enc.blob(), topN, limit, docs, scores, limited) == NativeBridge.OK, what + ": limited");
                // Exact up to the limit (Lucene switches to GTE only past it);
                // above it either exact, or a lower bound that itself exceeds
                // the limit.
                boolean ok = limited[2] == 0 ? limited[1] == exact : exact > limit && limited[1] > limit && limited[1] <= exact;
                check(ok, what + ": limit " + limit + " gave " + limited[1] + (limited[2] == 1 ? "+" : "") + ", exact " + exact);
                check(counts[0] == want.scoreDocs.length, what + ": hits " + counts[0] + " vs " + want.scoreDocs.length);
                for (int i = 0; i < Math.min(counts[0], want.scoreDocs.length); i++) {
                    float w = want.scoreDocs[i].score;
                    boolean close = Math.abs(scores[i] - w) <= 1e-5f * Math.max(1f, Math.abs(w));
                    boolean sameDoc = docs[i] == want.scoreDocs[i].doc;
                    scored++;
                    bitExact += sameDoc && Float.floatToIntBits(scores[i]) == Float.floatToIntBits(w) ? 1 : 0;
                    boolean tieSwap = sameDoc == false && close && isTie(want, i, docs[i]);
                    check(
                        close && (sameDoc || tieSwap),
                        what + ": hit " + i + " native (" + docs[i] + ", " + scores[i] + ") lucene (" + want.scoreDocs[i].doc + ", " + w + ")"
                    );
                }
            }
        }
    }

    /** The metric fields and how each reads its stored longs ({@link NativeAggregations}' kinds). */
    private static final String[] AGG_FIELDS = { "sl", "si", "sd", "sf", "missing" };
    private static final byte[] AGG_KINDS = {
        NativeAggregations.LONG,
        NativeAggregations.LONG,
        NativeAggregations.DOUBLE,
        NativeAggregations.FLOAT,
        NativeAggregations.LONG };

    /**
     * {@code NativeSearch.aggregate} against the loop OpenSearch's metric aggregators run (as in
     * {@code fixtures/src/GenMetricAggs.java}): every value of every live match, summed with {@code
     * CompensatedSum}, {@code Math.min}/{@code Math.max} over the values and over each document's
     * first and last. Bit for bit.
     */
    private static void compareAggs(String what, IndexSearcher searcher, long handle, Query query, byte[] blob) throws Exception {
        // Only where the fields are numeric (a fixture may use the names for other doc values).
        for (org.apache.lucene.index.LeafReaderContext leaf : searcher.getIndexReader().leaves()) {
            for (String f : AGG_FIELDS) {
                org.apache.lucene.index.FieldInfo info = leaf.reader().getFieldInfos().fieldInfo(f);
                if (info != null
                    && info.getDocValuesType() != org.apache.lucene.index.DocValuesType.NUMERIC
                    && info.getDocValuesType() != org.apache.lucene.index.DocValuesType.SORTED_NUMERIC) {
                    return;
                }
            }
        }
        NativeAggregations.Plan plan = new NativeAggregations.Plan(
            java.util.stream.IntStream.range(0, AGG_FIELDS.length)
                .mapToObj(i -> (Object) new NativeAggregations.Metric("m" + i, NativeAggregations.Kind.STATS, AGG_FIELDS[i], AGG_KINDS[i], null, null, NativeAggregations.DOC_VALUES, 31, 0.0, 0.0))
                .toList()
        );
        long[] counts = new long[AGG_FIELDS.length];
        double[] values = new double[AGG_FIELDS.length * NativeAggregations.VALUES];
        int rc = NativeSearch.aggregate(handle, blob, plan.blob(new int[0][]), counts, values, new byte[1][], -1, new long[2], null);
        check(rc == NativeBridge.OK, what + ": aggregate status " + rc + " " + NativeBridge.lastError());
        // A count with nowhere to put it: refused after the native call, whose results (the terms
        // buffer included) must still be released -- a status, not a throw or a leak.
        int unusable = NativeSearch.aggregate(handle, blob, plan.blob(new int[0][]), new long[counts.length], new double[values.length], new byte[1][], Long.MAX_VALUE, null, null);
        check(unusable == NativeBridge.OK || unusable == NativeBridge.INVALID_ARGUMENT, what + ": a null outTotal is a status, got " + unusable);
        if (rc != NativeBridge.OK) {
            return;
        }
        // Counted, with room for every segment: each segment's live match count, as Lucene's
        // own scorer iterates it (what replays a concurrent count's early termination).
        java.util.List<org.apache.lucene.index.LeafReaderContext> leaves = searcher.getIndexReader().leaves();
        long[] perSegment = new long[leaves.size()];
        long[] counted = new long[] { -1, 0, 0 };
        int crc = NativeSearch.aggregate(handle, blob, plan.blob(new int[0][]), new long[counts.length], new double[values.length], new byte[1][], Long.MAX_VALUE, counted, perSegment);
        check(crc == NativeBridge.OK, what + ": counted aggregate status " + crc + " " + NativeBridge.lastError());
        if (crc == NativeBridge.OK && counted[2] == 1) {
            try {
                org.apache.lucene.search.Weight w = searcher.createWeight(searcher.rewrite(query), org.apache.lucene.search.ScoreMode.COMPLETE_NO_SCORES, 1f);
                long sum = 0;
                for (int i = 0; i < leaves.size(); i++) {
                    long n = 0;
                    org.apache.lucene.search.Scorer sc = w.scorer(leaves.get(i));
                    org.apache.lucene.util.Bits live = leaves.get(i).reader().getLiveDocs();
                    if (sc != null) {
                        org.apache.lucene.search.DocIdSetIterator it = sc.iterator();
                        for (int d = it.nextDoc(); d != org.apache.lucene.search.DocIdSetIterator.NO_MORE_DOCS; d = it.nextDoc()) {
                            if (live == null || live.get(d)) {
                                n++;
                            }
                        }
                    }
                    check(perSegment[i] == n, what + ": segment " + i + " counted " + perSegment[i] + ", Lucene iterates " + n);
                    sum += n;
                }
                check(counted[0] == sum, what + ": total " + counted[0] + " vs the segments' " + sum);
                // The plugin's replay of a concurrent count's early termination
                // from those counts answers as the native replay that searches
                // again, for every limit, which-segments- iterate pattern and
                // slicing (one slice in reverse order included).
                int m = leaves.size();
                int[] all = java.util.stream.IntStream.range(0, m).toArray();
                int[] reversed = java.util.stream.IntStream.range(0, m).map(i -> m - 1 - i).toArray();
                int[][][] slicings = { { all }, java.util.Arrays.stream(all).mapToObj(i -> new int[] { i }).toArray(int[][]::new), { reversed } };
                // The limits where the answer can change: at and past every running sum of the
                // segments' counts, in either order, and the ends.
                java.util.TreeSet<Long> limits = new java.util.TreeSet<>(java.util.List.of(1L, sum, sum + 1));
                long fwd = 0, back = 0;
                for (int i = 0; i < m; i++) {
                    fwd += perSegment[i];
                    back += perSegment[m - 1 - i];
                    limits.add(fwd);
                    limits.add(fwd + 1);
                    limits.add(back);
                }
                for (long limit : limits) {
                    if (limit < 1 || limit > Integer.MAX_VALUE) {
                        continue;
                    }
                    int n = (int) limit;
                    for (int pattern = 0; pattern < 3; pattern += 2) {
                        boolean[] iterate = new boolean[m];
                        for (int i = 0; i < m; i++) {
                            iterate[i] = pattern == 0 || (pattern == 2 && i % 2 == 0);
                        }
                        for (int[][] slices : slicings) {
                            java.io.ByteArrayOutputStream spec = new java.io.ByteArrayOutputStream();
                            NativeAggregations.writeInt(spec, n);
                            NativeAggregations.writeInt(spec, m);
                            for (boolean it : iterate) {
                                spec.write(it ? 1 : 0);
                            }
                            NativeAggregations.writeSlices(spec, slices);
                            long[] out = new long[1];
                            int trc = NativeSearch.countTerminates(handle, blob, spec.toByteArray(), out);
                            check(trc == NativeBridge.OK, what + ": countTerminates status " + trc);
                            boolean replay = SegmentQueryCache.replayCountTerminated(slices, leaves, iterate, perSegment, n);
                            check(replay == (out[0] != 0), what + ": replayed terminated_early " + replay + " at n " + n + ", native " + out[0]);
                        }
                    }
                }
            } catch (java.io.IOException e) {
                check(false, what + ": " + e);
            }
        }
        long[] wantCounts = new long[AGG_FIELDS.length];
        double[] want = new double[values.length];
        for (int k = 0; k < AGG_FIELDS.length; k++) {
            want[k * NativeAggregations.VALUES + 2] = Double.POSITIVE_INFINITY;
            want[k * NativeAggregations.VALUES + 3] = Double.NEGATIVE_INFINITY;
            want[k * NativeAggregations.VALUES + 4] = Double.POSITIVE_INFINITY;
            want[k * NativeAggregations.VALUES + 5] = Double.NEGATIVE_INFINITY;
        }
        searcher.search(query, new org.apache.lucene.search.CollectorManager<org.apache.lucene.search.SimpleCollector, Void>() {
            @Override
            public org.apache.lucene.search.SimpleCollector newCollector() {
                return new org.apache.lucene.search.SimpleCollector() {
                    final org.apache.lucene.index.SortedNumericDocValues[] dvs = new org.apache.lucene.index.SortedNumericDocValues[AGG_FIELDS.length];

                    @Override
                    protected void doSetNextReader(org.apache.lucene.index.LeafReaderContext context) throws java.io.IOException {
                        for (int k = 0; k < AGG_FIELDS.length; k++) {
                            dvs[k] = org.apache.lucene.index.DocValues.getSortedNumeric(context.reader(), AGG_FIELDS[k]);
                        }
                    }

                    @Override
                    public void collect(int doc) throws java.io.IOException {
                        for (int k = 0; k < AGG_FIELDS.length; k++) {
                            if (dvs[k].advanceExact(doc) == false) {
                                continue;
                            }
                            int at = k * NativeAggregations.VALUES;
                            int n = dvs[k].docValueCount();
                            wantCounts[k] += n;
                            double first = 0, last = 0;
                            for (int j = 0; j < n; j++) {
                                long raw = dvs[k].nextValue();
                                double v = switch (AGG_KINDS[k]) {
                                    case NativeAggregations.DOUBLE -> org.apache.lucene.util.NumericUtils.sortableLongToDouble(raw);
                                    case NativeAggregations.FLOAT -> org.apache.lucene.util.NumericUtils.sortableIntToFloat((int) raw);
                                    default -> (double) raw;
                                };
                                first = j == 0 ? v : first;
                                last = v;
                                // CompensatedSum.add
                                if (Double.isFinite(v) == false) {
                                    want[at] = v + want[at];
                                }
                                if (Double.isFinite(want[at])) {
                                    double corrected = v + want[at + 1];
                                    double updated = want[at] + corrected;
                                    want[at + 1] = corrected - (updated - want[at]);
                                    want[at] = updated;
                                }
                                want[at + 2] = Math.min(want[at + 2], v);
                                want[at + 3] = Math.max(want[at + 3], v);
                            }
                            want[at + 4] = Math.min(want[at + 4], first);
                            want[at + 5] = Math.max(want[at + 5], last);
                        }
                    }

                    @Override
                    public org.apache.lucene.search.ScoreMode scoreMode() {
                        return org.apache.lucene.search.ScoreMode.COMPLETE_NO_SCORES;
                    }
                };
            }

            @Override
            public Void reduce(java.util.Collection<org.apache.lucene.search.SimpleCollector> collectors) {
                return null;
            }
        });
        boolean same = Arrays.equals(counts, wantCounts);
        for (int i = 0; i < values.length && same; i++) {
            // doubleToLongBits: a NaN the sum makes by arithmetic has whichever
            // bits HotSpot's operand order and the CPU give; OpenSearch
            // serialises it canonically, and the native sum is canonical.
            same = Double.doubleToLongBits(values[i]) == Double.doubleToLongBits(want[i]);
        }
        check(same, what + ": aggregations native " + Arrays.toString(counts) + Arrays.toString(values) + " lucene " + Arrays.toString(wantCounts) + Arrays.toString(want));
        aggChecks++;
    }

    /**
     * {@code NativeSearch.aggregate}'s {@code terms} results against the shard's {@code terms} steps on Lucene: every live match
     * counted once per distinct term, the top {@code shard_size} by count desc then term, the rest
     * summed, the kept by term.
     */
    private static void compareTerms(String what, IndexSearcher searcher, long handle, Query query, byte[] blob) throws Exception {
        fields: for (String field : new String[] { "kt", "kw", "kx" }) {
            for (org.apache.lucene.index.LeafReaderContext leaf : searcher.getIndexReader().leaves()) {
                org.apache.lucene.index.FieldInfo info = leaf.reader().getFieldInfos().fieldInfo(field);
                if (info != null
                    && info.getDocValuesType() != org.apache.lucene.index.DocValuesType.SORTED_SET
                    && info.getDocValuesType() != org.apache.lucene.index.DocValuesType.SORTED) {
                    continue fields;
                }
            }
            // Buckets are told apart and ranked by the stored value, as OpenSearch's global ordinals
            // do, and listed by what the reader shows for it: a masked field's value is its mask.
            java.util.TreeMap<BytesRef, Long> counts = new java.util.TreeMap<>();
            java.util.Map<BytesRef, BytesRef> shown = new java.util.HashMap<>();
            searcher.search(query, new org.apache.lucene.search.CollectorManager<org.apache.lucene.search.SimpleCollector, Void>() {
                @Override
                public org.apache.lucene.search.SimpleCollector newCollector() {
                    return new org.apache.lucene.search.SimpleCollector() {
                        org.apache.lucene.index.SortedSetDocValues dv;
                        org.apache.lucene.index.SortedSetDocValues stored;

                        @Override
                        protected void doSetNextReader(org.apache.lucene.index.LeafReaderContext context) throws java.io.IOException {
                            dv = org.apache.lucene.index.DocValues.getSortedSet(context.reader(), field);
                            stored = org.apache.lucene.index.DocValues.getSortedSet(
                                org.apache.lucene.index.FilterLeafReader.unwrap(context.reader()),
                                field
                            );
                        }

                        @Override
                        public void collect(int doc) throws java.io.IOException {
                            if (dv.advanceExact(doc)) {
                                for (int i = 0; i < dv.docValueCount(); i++) {
                                    long ord = dv.nextOrd();
                                    BytesRef raw = BytesRef.deepCopyOf(stored.lookupOrd(ord));
                                    counts.merge(raw, 1L, Long::sum);
                                    shown.putIfAbsent(raw, BytesRef.deepCopyOf(dv.lookupOrd(ord)));
                                }
                            }
                        }

                        @Override
                        public org.apache.lucene.search.ScoreMode scoreMode() {
                            return org.apache.lucene.search.ScoreMode.COMPLETE_NO_SCORES;
                        }
                    };
                }

                @Override
                public Void reduce(java.util.Collection<org.apache.lucene.search.SimpleCollector> collectors) {
                    return null;
                }
            });
            for (int shardSize : new int[] { 1, 3, 1000 }) {
                List<java.util.Map.Entry<BytesRef, Long>> ranked = new ArrayList<>(counts.entrySet());
                ranked.sort((a, b) -> a.getValue().equals(b.getValue()) ? a.getKey().compareTo(b.getKey()) : Long.compare(b.getValue(), a.getValue()));
                long wantOther = 0;
                java.util.TreeMap<BytesRef, Long> kept = new java.util.TreeMap<>();
                for (int i = 0; i < ranked.size(); i++) {
                    if (i < shardSize) {
                        kept.put(shown.get(ranked.get(i).getKey()), ranked.get(i).getValue());
                    } else {
                        wantOther += ranked.get(i).getValue();
                    }
                }
                NativeAggregations.Terms spec = new NativeAggregations.Terms(
                    "t",
                    field,
                    org.opensearch.search.DocValueFormat.RAW,
                    null,
                    org.opensearch.search.aggregations.BucketOrder.compound(
                        org.opensearch.search.aggregations.BucketOrder.count(false),
                        org.opensearch.search.aggregations.BucketOrder.key(true)
                    ),
                    new org.opensearch.search.aggregations.bucket.terms.TermsAggregator.BucketCountThresholds(1, 0, Math.min(10, shardSize), shardSize),
                    false
                );
                byte[][] out = new byte[1][];
                NativeAggregations.Plan plan = new NativeAggregations.Plan(List.of(spec));
                int rc = NativeSearch.aggregate(handle, blob, plan.blob(new int[0][]), new long[0], new double[0], out, -1, new long[2], null);
                check(rc == NativeBridge.OK, what + ": terms status " + rc + " " + NativeBridge.lastError());
                if (rc != NativeBridge.OK) {
                    continue;
                }
                org.opensearch.search.aggregations.bucket.terms.StringTerms got = spec.read(
                    java.nio.ByteBuffer.wrap(out[0]).order(java.nio.ByteOrder.LITTLE_ENDIAN)
                );
                java.util.TreeMap<BytesRef, Long> gotKept = new java.util.TreeMap<>();
                for (org.opensearch.search.aggregations.bucket.terms.StringTerms.Bucket b : got.getBuckets()) {
                    // The self-test terms are ASCII, so the key's string is its bytes.
                    gotKept.put(new BytesRef(b.getKeyAsString()), b.getDocCount());
                }
                check(
                    gotKept.equals(kept) && got.getSumOfOtherDocCounts() == wantOther,
                    what + ": terms " + field + " shard_size " + shardSize + " native " + gotKept + " other " + got.getSumOfOtherDocCounts() + " lucene " + kept + " other " + wantOther
                );
                termsChecks++;
            }
        }
    }

    /** A random sort of one to three keys over the self-test documents' sort fields. */
    private static Sort randomSort(Random r) {
        List<SortField> keys = new ArrayList<>();
        for (int i = 0, n = 1 + r.nextInt(3); i < n; i++) {
            boolean reverse = r.nextBoolean();
            var sel = r.nextBoolean() ? org.apache.lucene.search.SortedNumericSelector.Type.MIN : org.apache.lucene.search.SortedNumericSelector.Type.MAX;
            var ssel = r.nextBoolean() ? org.apache.lucene.search.SortedSetSelector.Type.MIN : org.apache.lucene.search.SortedSetSelector.Type.MAX;
            SortField f = switch (r.nextInt(geoSorts ? 12 : 9)) {
                case 9 -> org.apache.lucene.document.LatLonDocValuesField.newDistanceSort("loc", lat(r), lon(r));
                case 10, 11 -> openSearchGeoSort(r, reverse);
                case 6 -> new org.apache.lucene.search.SortedSetSortField("kt", reverse, ssel);
                case 7 -> new org.apache.lucene.search.SortedSetSortField("kw", reverse, ssel);
                case 8 -> new org.apache.lucene.search.SortedSetSortField("kx", reverse, ssel);
                case 0 -> reverse ? new SortField(null, SortField.Type.SCORE, true) : SortField.FIELD_SCORE;
                case 1 -> SortField.FIELD_DOC;
                case 2 -> new org.apache.lucene.search.SortedNumericSortField("sl", SortField.Type.LONG, reverse, sel);
                case 3 -> new org.apache.lucene.search.SortedNumericSortField("si", SortField.Type.INT, reverse, sel);
                case 4 -> new org.apache.lucene.search.SortedNumericSortField("sd", SortField.Type.DOUBLE, reverse, sel);
                default -> new org.apache.lucene.search.SortedNumericSortField("sf", SortField.Type.FLOAT, reverse, sel);
            };
            if (f instanceof org.apache.lucene.search.SortedNumericSortField sn && r.nextBoolean()) {
                boolean high = r.nextBoolean();
                sn.setMissingValue(switch (sn.getNumericType()) {
                    case LONG -> high ? Long.MAX_VALUE : Long.MIN_VALUE;
                    case INT -> high ? Integer.MAX_VALUE : Integer.MIN_VALUE;
                    case DOUBLE -> high ? Double.POSITIVE_INFINITY : Double.NEGATIVE_INFINITY;
                    default -> high ? Float.POSITIVE_INFINITY : Float.NEGATIVE_INFINITY;
                });
            }
            if (f instanceof org.apache.lucene.search.SortedSetSortField ss && r.nextInt(3) != 0) {
                ss.setMissingValue(r.nextBoolean() ? SortField.STRING_LAST : SortField.STRING_FIRST);
            }
            keys.add(f);
        }
        return new Sort(keys.toArray(new SortField[0]));
    }

    /**
     * The native sorted search against {@code TopFieldCollectorManager}: hits and their sort
     * values exactly, the total exactly when Lucene's is exact (and past the threshold when it is
     * a lower bound), then the next page after the last hit.
     */
    private static void compareSorted(String where, IndexSearcher searcher, long handle, Query query, byte[] blob, Random r) throws Exception {
        for (int s = 0; s < 2; s++) {
            Sort sort = randomSort(r);
            int topN = r.nextBoolean() ? 10 : 3;
            int threshold = r.nextBoolean() ? Integer.MAX_VALUE : 1 + r.nextInt(50);
            FieldDoc after = null;
            // track_scores behind another key: Lucene's collector beside a max-score collector.
            boolean track = sort.getSort()[0].getType() != SortField.Type.SCORE && r.nextInt(3) == 0;
            // min_score behind the sort: OpenSearch's MinimumScoreCollector around the collectors.
            TopDocs best = r.nextInt(3) == 0 ? searcher.search(query, 1) : null;
            Float min = best != null && best.scoreDocs.length > 0 ? best.scoreDocs[0].score * (r.nextBoolean() ? 0.5f : 1f) : null;
            byte[] queryBlob = min == null ? blob : QueryEncoder.withMinScore(blob, min);
            for (int page = 0; page < 2; page++) {
                float[] wantMax = {Float.NEGATIVE_INFINITY};
                TopFieldDocs want = min != null ? searchMinScore(searcher, query, sort, topN, after, threshold, track, wantMax, min)
                    : track ? searchTracked(searcher, query, sort, topN, after, threshold, wantMax)
                    : searcher.search(query, new TopFieldCollectorManager(sort, topN, after, threshold));
                SortEncoder.Encoded enc = SortEncoder.encode(sort, after, track);
                String what = where + ": " + query + " sorted " + sort + " top" + topN + " threshold " + threshold + " page " + page
                    + (track ? " tracking the max score" : "") + (min != null ? " min_score " + min : "");
                if (Arrays.stream(sort.getSort()).anyMatch(k -> SortEncoder.type(k) == SortEncoder.GEO)) {
                    geoSortPages++;
                }
                check(enc.blob() != null, what + ": sort encodes (" + enc.fallbackReason() + ")");
                if (enc.blob() == null) {
                    return;
                }
                SortField[] keys = sort.getSort();
                int[] docs = new int[topN];
                long[] values = new long[topN * keys.length];
                long[] counts = new long[5];
                byte[][] terms = new byte[1][];
                long limit = threshold == Integer.MAX_VALUE ? Long.MAX_VALUE : threshold;
                int rc = NativeSearch.searchSorted(handle, queryBlob, enc.blob(), topN, limit, docs, values, counts, terms);
                check(rc == NativeBridge.OK, what + ": status " + rc + " " + NativeBridge.lastError());
                if (rc != NativeBridge.OK) {
                    return;
                }
                if (min != null) {
                    sortedMinScoreChecks++;
                }
                boolean same = counts[0] == want.scoreDocs.length;
                FieldDoc[] got = SortEncoder.hits(keys, (int) counts[0], docs, values, terms[0]);
                check(SortEncoder.hasTerms(keys) == (terms[0] != null), what + ": terms come back exactly for keyword keys");
                for (int i = 0; same && i < counts[0]; i++) {
                    FieldDoc w = (FieldDoc) want.scoreDocs[i];
                    same = got[i].doc == w.doc && Arrays.equals(got[i].fields, w.fields);
                }
                sortedChecks++;
                check(same, what + ": native " + Arrays.toString(Arrays.copyOf(docs, (int) counts[0])) + " lucene " + Arrays.toString(Arrays.stream(want.scoreDocs).mapToInt(d -> d.doc).toArray())
                    + (same ? "" : "; values native " + sortValues(got) + " lucene " + sortValues(want.scoreDocs)));
                boolean exact = want.totalHits.relation() == TotalHits.Relation.EQUAL_TO;
                check(
                    // Tracked, nothing is skipped on either side: the same count, bound or not.
                    track ? counts[1] == want.totalHits.value() && (counts[2] == 1) == !exact
                        : exact ? counts[2] == 0 && counts[1] == want.totalHits.value() : counts[2] == 1 && counts[1] > threshold,
                    what + ": total " + counts[1] + (counts[2] == 1 ? "+" : "") + " vs " + want.totalHits
                );
                if (track) {
                    float gotMax = Float.intBitsToFloat((int) counts[3]);
                    float luceneMax = Float.isInfinite(wantMax[0]) ? Float.NaN : wantMax[0];
                    check(Float.floatToIntBits(gotMax) == Float.floatToIntBits(luceneMax), what + ": max score " + gotMax + " vs " + luceneMax);
                    trackedPages++;
                }
                if (want.scoreDocs.length == 0) {
                    break;
                }
                after = (FieldDoc) want.scoreDocs[want.scoreDocs.length - 1];
            }
        }
    }

    /** Each hit's sort values, for a failure message (a score shown with its bits). */
    private static String sortValues(ScoreDoc[] hits) {
        StringBuilder b = new StringBuilder("[");
        for (ScoreDoc h : hits) {
            b.append(b.length() > 1 ? ", " : "").append(h.doc).append('=');
            Object[] fields = h instanceof FieldDoc f ? f.fields : new Object[0];
            b.append(Arrays.toString(Arrays.stream(fields).map(v -> v instanceof Float x ? x + "/" + Integer.toHexString(Float.floatToIntBits(x)) : String.valueOf(v)).toArray()));
        }
        return b.append(']').toString();
    }

    /** OpenSearch's EarlyTerminatingCollector(EMPTY_COLLECTOR, n, true): throws past n. */
    private static final class Early implements org.apache.lucene.search.Collector {
        static final class Stop extends RuntimeException {
            Stop() {
                super(null, null, false, false);
            }
        }

        final int max;
        int collected;
        boolean terminated;

        Early(int max) {
            this.max = max;
        }

        @Override
        public org.apache.lucene.search.LeafCollector getLeafCollector(org.apache.lucene.index.LeafReaderContext context) {
            if (collected >= max) {
                terminated = true;
                throw new Stop();
            }
            return new org.apache.lucene.search.LeafCollector() {
                @Override
                public void setScorer(org.apache.lucene.search.Scorable scorer) {}

                @Override
                public void collect(int doc) {
                    if (++collected > max) {
                        terminated = true;
                        throw new Stop();
                    }
                }
            };
        }

        @Override
        public org.apache.lucene.search.ScoreMode scoreMode() {
            return org.apache.lucene.search.ScoreMode.COMPLETE_NO_SCORES;
        }
    }

    /**
     * terminate_after as the plugin runs it natively -- a search Lucene collects document by
     * document (the score among the keys, or track_scores; a query AcceleratedQueryPhaseSearcher
     * .rangeCollected passes) -- against Lucene's sequential search behind OpenSearch's
     * terminating collector: hits, the total, whether it stopped early, the tracked max score.
     */
    @SuppressWarnings("deprecation")
    private static void compareTerminateAfter(String where, IndexSearcher searcher, long handle, Query query, byte[] blob, Random r)
        throws Exception {
        if (SearchEligibility.rangeCollected(query)) {
            return;
        }
        int[] ns = { 1, 2, 3, 7, 20, 100, 1000 };
        for (int s = 0; s < 2; s++) {
            Sort sort;
            boolean track = false;
            do {
                sort = r.nextInt(3) == 0 ? new Sort(SortField.FIELD_SCORE) : randomSort(r);
            } while (Arrays.stream(sort.getSort()).noneMatch(f -> f.getType() == SortField.Type.SCORE) && (track = r.nextBoolean()) == false);
            int n = ns[r.nextInt(ns.length)];
            int topN = r.nextBoolean() ? 10 : 3;
            org.apache.lucene.search.TopFieldCollector top = new TopFieldCollectorManager(sort, topN, null, Integer.MAX_VALUE).newCollector();
            float[] wantMax = { Float.NEGATIVE_INFINITY };
            Early early = new Early(n);
            org.apache.lucene.search.Collector c = track
                ? org.apache.lucene.search.MultiCollector.wrap(early, top, new MaxScore(wantMax))
                : org.apache.lucene.search.MultiCollector.wrap(early, top);
            try {
                sequential(searcher).search(query, c);
            } catch (Early.Stop e) {
                // terminated
            }
            TopFieldDocs want = top.topDocs();
            SortEncoder.Encoded enc = SortEncoder.encode(sort, null, track, new int[0][], n, false);
            String what = where + ": " + query + " sorted " + sort + " terminate_after " + n + (track ? " tracking the max score" : "");
            check(enc.blob() != null, what + ": sort encodes (" + enc.fallbackReason() + ")");
            if (enc.blob() == null) {
                return;
            }
            SortField[] keys = sort.getSort();
            int[] docs = new int[topN];
            long[] values = new long[topN * keys.length];
            long[] counts = new long[5];
            byte[][] terms = new byte[1][];
            int rc = NativeSearch.searchSorted(handle, blob, enc.blob(), topN, Long.MAX_VALUE, docs, values, counts, terms);
            check(rc == NativeBridge.OK, what + ": status " + rc + " " + NativeBridge.lastError());
            if (rc != NativeBridge.OK) {
                return;
            }
            FieldDoc[] got = SortEncoder.hits(keys, (int) counts[0], docs, values, terms[0]);
            boolean same = counts[0] == want.scoreDocs.length;
            for (int i = 0; same && i < counts[0]; i++) {
                FieldDoc w = (FieldDoc) want.scoreDocs[i];
                same = got[i].doc == w.doc && Arrays.equals(got[i].fields, w.fields);
            }
            terminateChecks++;
            check(same, what + ": native " + Arrays.toString(Arrays.copyOf(docs, (int) counts[0])) + " lucene " + Arrays.toString(Arrays.stream(want.scoreDocs).mapToInt(d -> d.doc).toArray()));
            check(counts[1] == want.totalHits.value() && counts[2] == 0, what + ": total " + counts[1] + " vs " + want.totalHits);
            check((counts[4] != 0) == early.terminated, what + ": terminated " + counts[4] + " vs " + early.terminated);
            if (track) {
                float gotMax = Float.intBitsToFloat((int) counts[3]);
                float luceneMax = Float.isInfinite(wantMax[0]) ? Float.NaN : wantMax[0];
                check(Float.floatToIntBits(gotMax) == Float.floatToIntBits(luceneMax), what + ": max score " + gotMax + " vs " + luceneMax);
            }
        }
    }

    /** OpenSearch's MinimumScoreCollector. */
    private static final class MinScore extends org.apache.lucene.search.FilterCollector {
        final float min;

        MinScore(org.apache.lucene.search.Collector in, float min) {
            super(in);
            this.min = min;
        }

        @Override
        public org.apache.lucene.search.LeafCollector getLeafCollector(org.apache.lucene.index.LeafReaderContext context)
            throws java.io.IOException {
            return new org.apache.lucene.search.FilterLeafCollector(super.getLeafCollector(context)) {
                org.apache.lucene.search.Scorable scorer;

                @Override
                public void setScorer(org.apache.lucene.search.Scorable scorer) throws java.io.IOException {
                    this.scorer = scorer;
                    in.setScorer(scorer);
                }

                @Override
                public void collect(int doc) throws java.io.IOException {
                    if (scorer.score() >= min) {
                        in.collect(doc);
                    }
                }
            };
        }

        @Override
        public void setWeight(org.apache.lucene.search.Weight weight) {
            // MinimumScoreCollector passes no weight on.
        }

        @Override
        public org.apache.lucene.search.ScoreMode scoreMode() {
            return in.scoreMode() == org.apache.lucene.search.ScoreMode.TOP_SCORES
                ? org.apache.lucene.search.ScoreMode.TOP_SCORES
                : org.apache.lucene.search.ScoreMode.COMPLETE;
        }
    }

    /**
     * min_score as the plugin runs it natively (by score): the top hits and the exact total of
     * the documents scoring at least the minimum, and the size-0 count, against Lucene's
     * TopScoreDocCollector and TotalHitCountCollector behind OpenSearch's MinimumScoreCollector.
     */
    @SuppressWarnings("deprecation")
    private static void compareMinScore(String where, IndexSearcher searcher, long handle, Query query, byte[] blob) throws Exception {
        TopDocs top = searcher.search(query, 5);
        if (top.scoreDocs.length == 0) {
            return;
        }
        IndexSearcher sequential = sequential(searcher);
        for (float min : new float[] { top.scoreDocs[0].score * 0.5f, top.scoreDocs[top.scoreDocs.length - 1].score }) {
            org.apache.lucene.search.TopScoreDocCollector tc = new org.apache.lucene.search.TopScoreDocCollectorManager(10, null, Integer.MAX_VALUE)
                .newCollector();
            sequential.search(query, new MinScore(tc, min));
            TopDocs want = tc.topDocs();
            byte[] withMin = QueryEncoder.withMinScore(blob, min);
            int[] docs = new int[10];
            float[] scores = new float[10];
            long[] counts = new long[3];
            int rc = NativeSearch.search(handle, withMin, 10, Long.MAX_VALUE, docs, scores, counts);
            String what = where + ": " + query + " min_score " + min;
            check(rc == NativeBridge.OK, what + ": status " + rc + " " + NativeBridge.lastError());
            if (rc != NativeBridge.OK) {
                return;
            }
            boolean same = counts[0] == want.scoreDocs.length;
            for (int i = 0; same && i < counts[0]; i++) {
                same = docs[i] == want.scoreDocs[i].doc && Float.floatToIntBits(scores[i]) == Float.floatToIntBits(want.scoreDocs[i].score);
            }
            minScoreChecks++;
            check(same, what + ": native " + Arrays.toString(Arrays.copyOf(docs, (int) counts[0])) + " lucene "
                + Arrays.toString(Arrays.stream(want.scoreDocs).mapToInt(d -> d.doc).toArray()));
            check(counts[1] == want.totalHits.value() && counts[2] == 0, what + ": total " + counts[1] + " vs " + want.totalHits);
            org.apache.lucene.search.TotalHitCountCollector count = new org.apache.lucene.search.TotalHitCountCollector();
            sequential.search(query, new MinScore(count, min));
            long[] zero = new long[3];
            rc = NativeSearch.search(handle, withMin, 0, Long.MAX_VALUE, new int[0], new float[0], zero);
            check(rc == NativeBridge.OK && zero[1] == count.getTotalHits() && zero[2] == 0,
                what + ": size 0 count " + zero[1] + " vs " + count.getTotalHits());
        }
    }

    /** OpenSearch's MaxScoreCollector. */
    private static final class MaxScore extends org.apache.lucene.search.SimpleCollector {
        private final float[] max;
        private org.apache.lucene.search.Scorable scorer;

        MaxScore(float[] max) {
            this.max = max;
        }

        @Override
        public void setScorer(org.apache.lucene.search.Scorable scorer) {
            this.scorer = scorer;
        }

        @Override
        public void collect(int doc) throws java.io.IOException {
            max[0] = Math.max(max[0], scorer.score());
        }

        @Override
        public org.apache.lucene.search.ScoreMode scoreMode() {
            return org.apache.lucene.search.ScoreMode.COMPLETE;
        }
    }

    /** What OpenSearch runs for track_scores behind another key: a MultiCollector of the two. */
    private static TopFieldDocs searchTracked(IndexSearcher searcher, Query query, Sort sort, int topN, FieldDoc after, int threshold, float[] max)
        throws Exception {
        TopFieldCollectorManager tfcm = new TopFieldCollectorManager(sort, topN, after, threshold);
        return searcher.search(query, new org.apache.lucene.search.CollectorManager<org.apache.lucene.search.Collector, TopFieldDocs>() {
            @Override
            public org.apache.lucene.search.Collector newCollector() throws java.io.IOException {
                return org.apache.lucene.search.MultiCollector.wrap(tfcm.newCollector(), new MaxScore(max));
            }

            @Override
            public TopFieldDocs reduce(java.util.Collection<org.apache.lucene.search.Collector> cs) throws java.io.IOException {
                List<org.apache.lucene.search.TopFieldCollector> tops = new ArrayList<>();
                for (org.apache.lucene.search.Collector c : cs) {
                    for (org.apache.lucene.search.Collector sub : ((org.apache.lucene.search.MultiCollector) c).getCollectors()) {
                        if (sub instanceof org.apache.lucene.search.TopFieldCollector t) {
                            tops.add(t);
                        }
                    }
                }
                return tfcm.reduce(tops);
            }
        });
    }

    /**
     * A sorted search behind OpenSearch's MinimumScoreCollector, one collector over the whole
     * reader as the native search's one slice: the TopFieldCollector (beside a MaxScoreCollector
     * when tracking) sees only the matches scoring at least {@code min}.
     */
    @SuppressWarnings("deprecation")
    private static TopFieldDocs searchMinScore(
        IndexSearcher searcher,
        Query query,
        Sort sort,
        int topN,
        FieldDoc after,
        int threshold,
        boolean track,
        float[] max,
        float min
    ) throws Exception {
        org.apache.lucene.search.TopFieldCollector top = new TopFieldCollectorManager(sort, topN, after, threshold).newCollector();
        org.apache.lucene.search.Collector inner = track ? org.apache.lucene.search.MultiCollector.wrap(top, new MaxScore(max)) : top;
        sequential(searcher).search(query, new MinScore(inner, min));
        return top.topDocs();
    }

    /** True when {@code doc} is one of the Lucene hits whose score ties hit {@code i}'s. */
    private static boolean isTie(TopDocs td, int i, int doc) {
        float s = td.scoreDocs[i].score;
        for (var hit : td.scoreDocs) {
            if (hit.doc == doc && Math.abs(hit.score - s) <= 1e-5f * Math.max(1f, s)) {
                return true;
            }
        }
        return false;
    }

    /**
     * The reader OpenSearch searches: NRT from the writer, deletions applied but not written. Checked
     * after each of several rounds of adds, deletes and updates, with each refresh reusing the
     * previous native reader, and a forced merge at the end.
     */
    private static void nrtReaders(Random r) throws Exception {
        Path dir = Files.createTempDirectory("accelerated-search-selftest");
        NativeReaders readers = new NativeReaders();
        List<String> fields = List.of("body", "tag");
        try (FSDirectory d = FSDirectory.open(dir); IndexWriter w = new IndexWriter(d, new IndexWriterConfig(new StandardAnalyzer()))) {
            DirectoryReader reader = null;
            int id = 0;
            for (int round = 0; round < 6; round++) {
                for (int i = 0; i < 400 + r.nextInt(400); i++, id++) {
                    w.addDocument(doc(r, id));
                }
                for (int i = 0; i < 40; i++) {
                    w.deleteDocuments(new Term("id", Integer.toString(r.nextInt(id))));
                }
                w.updateDocument(new Term("id", Integer.toString(r.nextInt(id))), doc(r, r.nextInt(id)));
                if (round == 5) {
                    w.forceMerge(1);
                }
                DirectoryReader next = reader == null ? DirectoryReader.open(w) : DirectoryReader.openIfChanged(reader, w);
                if (next != null) {
                    if (reader != null) {
                        reader.close();
                    }
                    reader = next;
                }
                List<Query> queries = new ArrayList<>();
                for (int q = 0; q < 60; q++) {
                    queries.add(randomQuery(r, fields, 0));
                }
                compare("nrt round " + round + " (" + reader.leaves().size() + " segments, " + reader.numDeletedDocs() + " deleted)", reader, readers, queries);
            }
            long openBefore = readers.openCount();
            reader.close();
            check(readers.openCount() == openBefore - 1, "closing the Java reader closes its native reader");
            check(readers.openCount() == 0, "no native readers left open: " + readers.openCount());
        }
        try (Stream<Path> s = Files.walk(dir)) {
            s.sorted(Comparator.reverseOrder()).forEach(p -> p.toFile().delete());
        }
    }

    /**
     * Doc values read a document at a time natively ({@code NativeDocValues}), as a derived
     * {@code _source} and {@code docvalue_fields} read them, against Lucene's: values, ordinals,
     * terms, the calls with no document, and the hand-over to the segment's iterator for a scan.
     */
    private static void pointDocValues(Random r) throws Exception {
        Path dir = Files.createTempDirectory("accelerated-search-selftest-dv");
        NativeReaders readers = new NativeReaders();
        SearchStats stats = new SearchStats();
        try (FSDirectory d = FSDirectory.open(dir); IndexWriter w = new IndexWriter(d, new IndexWriterConfig(new StandardAnalyzer()))) {
            for (int i = 0; i < 2000; i++) {
                Document doc = new Document();
                doc.add(new StringField("id", Integer.toString(i), Field.Store.YES));
                int n = r.nextInt(4);
                for (int j = 0; j < n; j++) {
                    doc.add(new org.apache.lucene.document.SortedNumericDocValuesField("num", r.nextLong() >> r.nextInt(60)));
                }
                if (r.nextInt(5) > 0) {
                    doc.add(new org.apache.lucene.document.SortedNumericDocValuesField("one", r.nextInt(1000)));
                }
                int t = r.nextInt(4);
                for (int j = 0; j < t; j++) {
                    doc.add(new org.apache.lucene.document.SortedSetDocValuesField("kw", new BytesRef("k" + r.nextInt(300))));
                }
                if (r.nextInt(5) > 0) {
                    doc.add(new org.apache.lucene.document.SortedSetDocValuesField("single", new BytesRef("s" + r.nextInt(50))));
                }
                w.addDocument(doc);
                if (i % 700 == 699) {
                    w.commit();
                }
            }
            w.commit();
            try (DirectoryReader lucene = DirectoryReader.open(d)) {
                check(readers.acquire(lucene).handle() != 0, "point doc values: a native handle");
                DirectoryReader wrapped = NativeStoredFieldsReader.wrap(lucene, readers, stats, () -> true, true);
                for (int leaf = 0; leaf < lucene.leaves().size(); leaf++) {
                    org.apache.lucene.index.LeafReader want = lucene.leaves().get(leaf).reader();
                    org.apache.lucene.index.LeafReader got = wrapped.leaves().get(leaf).reader();
                    int max = want.maxDoc();
                    for (int n = 0; n < 300; n++) {
                        int doc = r.nextInt(max);
                        for (String f : new String[] { "num", "one" }) {
                            org.apache.lucene.index.SortedNumericDocValues a = want.getSortedNumericDocValues(f);
                            org.apache.lucene.index.SortedNumericDocValues b = got.getSortedNumericDocValues(f);
                            check(b instanceof NativeDocValues.Numbers, "point doc values: " + f + " read natively");
                            boolean ha = a.advanceExact(doc), hb = b.advanceExact(doc);
                            check(ha == hb && b.docID() == doc, "point doc values: " + f + " doc " + doc + " has values");
                            if (ha && hb) {
                                check(a.docValueCount() == b.docValueCount(), "point doc values: " + f + " count");
                                for (int i = 0; i < a.docValueCount(); i++) {
                                    check(a.nextValue() == b.nextValue(), "point doc values: " + f + " doc " + doc + " value " + i);
                                }
                            }
                        }
                        for (String f : new String[] { "kw", "single" }) {
                            org.apache.lucene.index.SortedSetDocValues a = want.getSortedSetDocValues(f);
                            org.apache.lucene.index.SortedSetDocValues b = got.getSortedSetDocValues(f);
                            check(b instanceof NativeDocValues.Terms, "point doc values: " + f + " read natively");
                            boolean ha = a.advanceExact(doc), hb = b.advanceExact(doc);
                            check(ha == hb, "point doc values: " + f + " doc " + doc + " has values");
                            if (ha && hb) {
                                check(a.docValueCount() == b.docValueCount(), "point doc values: " + f + " count");
                                for (int i = 0; i < a.docValueCount(); i++) {
                                    long oa = a.nextOrd(), ob = b.nextOrd();
                                    check(oa == ob, "point doc values: " + f + " doc " + doc + " ord " + i);
                                    check(a.lookupOrd(oa).equals(b.lookupOrd(ob)), "point doc values: " + f + " term " + i);
                                }
                            }
                            long other = r.nextInt((int) a.getValueCount());
                            check(a.lookupOrd(other).equals(b.lookupOrd(other)), "point doc values: " + f + " lookupOrd of another ordinal");
                            check(a.getValueCount() == b.getValueCount(), "point doc values: " + f + " value count");
                            BytesRef key = BytesRef.deepCopyOf(a.lookupOrd(other));
                            check(a.lookupTerm(key) == b.lookupTerm(key), "point doc values: " + f + " lookupTerm");
                        }
                    }
                    // A scan: point reads, then nextDoc and advance hand over to the segment's iterator.
                    for (String f : new String[] { "num", "one" }) {
                        org.apache.lucene.index.SortedNumericDocValues a = want.getSortedNumericDocValues(f);
                        org.apache.lucene.index.SortedNumericDocValues b = got.getSortedNumericDocValues(f);
                        int doc = 0;
                        for (int step = 0; step < 400 && doc < max; step++) {
                            int how = r.nextInt(3);
                            int da, db;
                            if (how == 0) {
                                da = a.advanceExact(doc) ? doc : -2;
                                db = b.advanceExact(doc) ? doc : -2;
                            } else if (how == 1) {
                                da = a.nextDoc();
                                db = b.nextDoc();
                            } else {
                                int target = Math.max(a.docID(), doc) + 1 + r.nextInt(5);
                                da = a.advance(target);
                                db = b.advance(target);
                            }
                            check(da == db && a.docID() == b.docID(), "point doc values scan: " + f + " step " + step + ": " + da + " vs " + db);
                            if (a.docID() == org.apache.lucene.search.DocIdSetIterator.NO_MORE_DOCS) {
                                break;
                            }
                            if (da >= 0) {
                                check(a.docValueCount() == b.docValueCount(), "point doc values scan: count");
                                for (int i = 0; i < a.docValueCount(); i++) {
                                    check(a.nextValue() == b.nextValue(), "point doc values scan: value");
                                }
                            }
                            doc = a.docID() + 1 + r.nextInt(3);
                        }
                    }
                }
                check(stats.docValuesCount() > 0, "point doc values read natively: " + stats.docValuesCount());
                // Outside a fetch phase and a derived-source index, Lucene's own iterators.
                DirectoryReader plain = NativeStoredFieldsReader.wrap(lucene, readers, stats, () -> true, false);
                org.apache.lucene.index.LeafReader leaf0 = plain.leaves().get(0).reader();
                check(leaf0.getSortedNumericDocValues("num") instanceof NativeDocValues.Numbers == false, "plain index: Lucene's doc values");
                NativeStoredFieldsReader.fetchStarted(true, false);
                try {
                    check(leaf0.getSortedSetDocValues("kw") instanceof NativeDocValues.Terms, "fetch phase: native doc values");
                    check(NativeStoredFieldsReader.vectorsDropped(), "a fetch phase dropping vectors");
                    // A fetch phase run inside another (inner hits, top hits) has its own filter.
                    NativeStoredFieldsReader.fetchStarted(false, false);
                    check(NativeStoredFieldsReader.vectorsDropped() == false, "an inner fetch phase keeping vectors");
                    NativeStoredFieldsReader.fetchEnded();
                    check(NativeStoredFieldsReader.vectorsDropped(), "the outer fetch phase again");
                } finally {
                    NativeStoredFieldsReader.fetchEnded();
                }
                check(NativeStoredFieldsReader.vectorsDropped() == false, "outside a fetch phase, vectors are read");
                check(leaf0.getSortedSetDocValues("missing") == null, "an absent field has none");
                check(leaf0.getSortedSetDocValues("num") == null, "a field of another doc-values type has none");
            }
            readers.closeAll();
        }
        try (Stream<Path> s = Files.walk(dir)) {
            s.sorted(Comparator.reverseOrder()).forEach(p -> p.toFile().delete());
        }
    }

    /**
     * A Lucene-written index with every stored type, read through {@link
     * NativeStoredFieldsReader} (random access and the sequential reader) and by Lucene with the same
     * visitors -- everything, a {@code NO} on some fields (the last included), a {@code STOP} midway --
     * every visit recorded and compared call for call.
     */
    private static void storedFields(Random r) throws Exception {
        Path dir = Files.createTempDirectory("accelerated-search-selftest-stored");
        NativeReaders readers = new NativeReaders();
        SearchStats stats = new SearchStats();
        try (FSDirectory d = FSDirectory.open(dir); IndexWriter w = new IndexWriter(d, new IndexWriterConfig(new StandardAnalyzer()))) {
            for (int i = 0; i < 3000; i++) {
                Document doc = new Document();
                doc.add(new StringField("id", Integer.toString(i), Field.Store.YES));
                // Now and then a value past the native document's deferral size (1 MiB), which
                // the replay reads on its own when the visitor wants it.
                boolean big = i % 499 == 7;
                doc.add(new org.apache.lucene.document.StoredField("_source", randomBytes(r, big ? (1 << 20) + r.nextInt(1 << 21) : r.nextInt(400))));
                if (r.nextBoolean()) {
                    doc.add(new org.apache.lucene.document.StoredField("i", r.nextInt()));
                }
                doc.add(new org.apache.lucene.document.StoredField("l", r.nextLong()));
                doc.add(new org.apache.lucene.document.StoredField("f", r.nextFloat() - 0.5f));
                doc.add(new org.apache.lucene.document.StoredField("d", r.nextGaussian()));
                doc.add(new org.apache.lucene.document.StoredField("s", big ? "\u00e9t".repeat(400_000 + r.nextInt(1000)) : "t" + r.nextInt(100) + "\u00e9"));
                w.addDocument(doc);
                if (i % 1000 == 999) {
                    w.commit();
                }
            }
            w.commit();
            try (DirectoryReader lucene = DirectoryReader.open(d)) {
                long storedHandle = readers.acquire(lucene).handle();
                check(storedHandle != 0, "stored fields: a native handle");
                // A lent document holds its bytes for the call only: a view kept past it fails
                // instead of reading the freed buffer.
                java.lang.foreign.MemorySegment[] kept = new java.lang.foreign.MemorySegment[1];
                int lentRc = NativeSearch.document(storedHandle, 0, 0, 0, bytes -> {
                    kept[0] = bytes;
                    check(bytes.byteSize() > 4 && bytes.get(java.lang.foreign.ValueLayout.JAVA_INT_UNALIGNED, 0) > 0, "a lent document holds fields");
                });
                check(lentRc == NativeBridge.OK && kept[0] != null, "lent document: " + lentRc);
                int[] fullFields = new int[2];
                long[] fullSize = new long[1];
                check(NativeSearch.document(storedHandle, 0, 1, 0, bytes -> {
                    fullFields[0] = bytes.get(java.lang.foreign.ValueLayout.JAVA_INT_UNALIGNED, 0);
                    fullSize[0] = bytes.byteSize();
                }) == NativeBridge.OK, "a document with its _source");
                check(NativeSearch.document(storedHandle, 0, 1, NativeCall.SKIP_SOURCE, bytes -> {
                    fullFields[1] = bytes.get(java.lang.foreign.ValueLayout.JAVA_INT_UNALIGNED, 0);
                    check(bytes.byteSize() < fullSize[0], "a document without its _source is smaller");
                }) == NativeBridge.OK, "a document without its _source");
                check(fullFields[1] == fullFields[0] - 1, "skipping _source leaves out exactly that field: " + fullFields[0] + " vs " + fullFields[1]);
                for (boolean wanted : new boolean[] { true, false }) {
                    DirectoryReader wrapped = NativeStoredFieldsReader.wrap(lucene, readers, new SearchStats(), () -> true, false);
                    java.util.List<String> seen = new java.util.ArrayList<>();
                    class Names extends org.apache.lucene.index.StoredFieldVisitor implements NativeStoredFieldsReader.SourceNeed {
                        @Override
                        public Status needsField(org.apache.lucene.index.FieldInfo field) {
                            seen.add(field.name);
                            return Status.NO;
                        }

                        @Override
                        public boolean sourceWanted() {
                            return wanted;
                        }
                    }
                    wrapped.storedFields().document(1, new Names());
                    check(seen.contains("_source") == wanted, "a visitor that " + (wanted ? "wants" : "does not want") + " _source: " + seen);
                    check(seen.contains("id") && seen.contains("l"), "the other fields still arrive: " + seen);
                }
                try {
                    kept[0].get(java.lang.foreign.ValueLayout.JAVA_BYTE, 0);
                    check(false, "a lent document read after its call");
                } catch (IllegalStateException expected) {
                    // closed with the call
                }
                DirectoryReader wrapped = NativeStoredFieldsReader.wrap(lucene, readers, stats, () -> true);
                String[] skip = { "l", "s" };
                for (int leaf = 0; leaf < lucene.leaves().size(); leaf++) {
                    org.apache.lucene.index.LeafReader want = lucene.leaves().get(leaf).reader();
                    org.apache.lucene.index.LeafReader got = wrapped.leaves().get(leaf).reader();
                    org.apache.lucene.index.StoredFields wantFields = want.storedFields();
                    org.apache.lucene.index.StoredFields gotFields = got.storedFields();
                    org.apache.lucene.codecs.StoredFieldsReader sequential =
                        ((org.opensearch.common.lucene.index.SequentialStoredFieldsLeafReader) got).getSequentialStoredFieldsReader();
                    java.util.TreeSet<Integer> docs = new java.util.TreeSet<>();
                    for (int doc = 0; doc < want.maxDoc(); doc += 1 + r.nextInt(7)) {
                        docs.add(doc);
                    }
                    for (int doc = 0; doc < want.maxDoc(); doc++) {
                        if ((leaf * 1000 + doc) % 499 == 7) {
                            docs.add(doc); // every document with deferred values
                        }
                    }
                    for (int doc : docs) {
                        for (int mode = 0; mode < 4; mode++) {
                            int stopAfter = mode == 2 ? 1 + r.nextInt(5) : Integer.MAX_VALUE;
                            String[] no = mode == 1 ? skip : mode == 3 ? new String[] { "_source" } : new String[0];
                            Recorder a = new Recorder(no, stopAfter);
                            Recorder b = new Recorder(no, stopAfter);
                            Recorder c = new Recorder(no, stopAfter);
                            wantFields.document(doc, a);
                            gotFields.document(doc, b);
                            sequential.document(doc, c);
                            check(a.log.equals(b.log), "stored fields leaf " + leaf + " doc " + doc + " mode " + mode + ": " + firstDiff(b.log, a.log));
                            check(a.log.equals(c.log), "stored fields (sequential) leaf " + leaf + " doc " + doc + " mode " + mode);
                        }
                    }
                }
                check(stats.fetchCount() > 1000, "stored fields read natively: " + stats.fetchCount());
                check(stats.sequentialFetchCount() > 300, "through the sequential reader: " + stats.sequentialFetchCount());
                check(stats.fetchLuceneCount() == 0, "no document fell back to Lucene: " + stats.fetchLuceneCount());
                // A derived-source index's leaf replays the document it read last: the same
                // document again (one read per rebuilt stored field, then the hit's own), another
                // in between, and a read from another thread all match Lucene's.
                DirectoryReader derived = NativeStoredFieldsReader.wrap(lucene, readers, stats, () -> true, true);
                for (int leaf = 0; leaf < lucene.leaves().size(); leaf++) {
                    org.apache.lucene.index.LeafReader want = lucene.leaves().get(leaf).reader();
                    org.apache.lucene.index.LeafReader got = derived.leaves().get(leaf).reader();
                    int max = want.maxDoc();
                    for (int n = 0; n < 200; n++) {
                        int doc = r.nextInt(max);
                        int[] order = { doc, doc, r.nextInt(max), doc };
                        for (int i = 0; i < order.length; i++) {
                            String[] no = i == 1 ? skip : new String[0];
                            Recorder a = new Recorder(no, i == 3 ? 2 : Integer.MAX_VALUE);
                            Recorder b = new Recorder(no, i == 3 ? 2 : Integer.MAX_VALUE);
                            want.storedFields().document(order[i], a);
                            got.storedFields().document(order[i], b);
                            check(a.log.equals(b.log), "derived source leaf " + leaf + " doc " + order[i] + ": " + firstDiff(b.log, a.log));
                        }
                        // The document this thread read last, asked for by another thread.
                        Recorder a = new Recorder(new String[0], Integer.MAX_VALUE);
                        Recorder b = new Recorder(new String[0], Integer.MAX_VALUE);
                        want.storedFields().document(doc, a);
                        java.util.concurrent.atomic.AtomicReference<Throwable> failed = new java.util.concurrent.atomic.AtomicReference<>();
                        Thread t = new Thread(() -> {
                            try {
                                got.storedFields().document(doc, b);
                            } catch (Throwable e) {
                                failed.set(e);
                            }
                        });
                        t.start();
                        t.join();
                        check(failed.get() == null, "derived source, another thread, doc " + doc + ": " + failed.get());
                        check(a.log.equals(b.log), "derived source, another thread, doc " + doc);
                    }
                }
                // Disabled, every document is Lucene's.
                DirectoryReader off = NativeStoredFieldsReader.wrap(lucene, readers, stats, () -> false);
                Recorder x = new Recorder(new String[0], Integer.MAX_VALUE);
                off.leaves().get(0).reader().storedFields().document(0, x);
                check(stats.fetchLuceneCount() == 1 && x.log.isEmpty() == false, "disabled: read by Lucene");
                // No native handle for a reader no search opened: Lucene reads it.
                long before = stats.fetchLuceneCount();
                try (DirectoryReader other = DirectoryReader.open(d)) {
                    DirectoryReader unopened = NativeStoredFieldsReader.wrap(other, readers, stats, () -> true);
                    unopened.leaves().get(0).reader().storedFields().document(0, new Recorder(new String[0], Integer.MAX_VALUE));
                    check(stats.fetchLuceneCount() == before + 1, "a reader without a native handle: read by Lucene");
                }
            }
            readers.closeAll();
        }
        try (Stream<Path> s = Files.walk(dir)) {
            s.sorted(Comparator.reverseOrder()).forEach(p -> p.toFile().delete());
        }
    }

    /** The first entry where two visit logs part, for a failure message. */
    private static String firstDiff(List<String> got, List<String> want) {
        for (int i = 0; i < Math.max(got.size(), want.size()); i++) {
            String g = i < got.size() ? got.get(i) : "<end>";
            String w = i < want.size() ? want.get(i) : "<end>";
            if (g.equals(w) == false) {
                return "at " + i + ": " + (g.length() > 120 ? g.substring(0, 120) : g) + " vs " + (w.length() > 120 ? w.substring(0, 120) : w);
            }
        }
        return "equal";
    }

    private static byte[] randomBytes(Random r, int n) {
        byte[] b = new byte[n];
        r.nextBytes(b);
        return b;
    }

    /** Every visit, in order, as text; {@code NO} for the named fields, {@code STOP} after {@code stopAfter} fields. */
    private static final class Recorder extends org.apache.lucene.index.StoredFieldVisitor {
        final List<String> log = new ArrayList<>();
        private final List<String> no;
        private int left;

        Recorder(String[] no, int stopAfter) {
            this.no = List.of(no);
            this.left = stopAfter;
        }

        @Override
        public Status needsField(org.apache.lucene.index.FieldInfo fi) {
            log.add("needs " + (fi == null ? null : fi.name));
            if (left-- <= 0) {
                return Status.STOP;
            }
            return no.contains(fi.name) ? Status.NO : Status.YES;
        }

        @Override
        public void binaryField(org.apache.lucene.index.FieldInfo fi, byte[] value) {
            log.add(fi.name + "=" + Arrays.toString(value));
        }

        @Override
        public void stringField(org.apache.lucene.index.FieldInfo fi, String value) {
            log.add(fi.name + "=" + value);
        }

        @Override
        public void intField(org.apache.lucene.index.FieldInfo fi, int value) {
            log.add(fi.name + "=i" + value);
        }

        @Override
        public void longField(org.apache.lucene.index.FieldInfo fi, long value) {
            log.add(fi.name + "=l" + value);
        }

        @Override
        public void floatField(org.apache.lucene.index.FieldInfo fi, float value) {
            log.add(fi.name + "=f" + Float.floatToRawIntBits(value));
        }

        @Override
        public void doubleField(org.apache.lucene.index.FieldInfo fi, double value) {
            log.add(fi.name + "=d" + Double.doubleToRawLongBits(value));
        }
    }

    /**
     * A point set whose bounds overlap a segment's values but that matches none of them still has
     * a scorer in Lucene (PointInSetQuery returns null only for disjoint bounds), so a boolean
     * keeps it among its minimum-should-match clauses: WANDScorer rounds the optional sum to a
     * float before ConjunctionScorer adds the required clause. Dropping the clause instead turns
     * the optional clauses into required ones, one double sum, and the score can move an ulp.
     * Segments of ids [0, 62), [62, 184) and [184, 700), and sets of {27, 61, 184, 353}: the middle
     * segment holds none of them.
     */
    private static void pointSetsMatchingNothing(Random r) throws Exception {
        Path dir = Files.createTempDirectory("accelerated-search-selftest-pointsets");
        NativeReaders readers = new NativeReaders();
        IndexWriterConfig cfg = new IndexWriterConfig(new StandardAnalyzer()).setMergePolicy(org.apache.lucene.index.NoMergePolicy.INSTANCE);
        try (FSDirectory d = FSDirectory.open(dir); IndexWriter w = new IndexWriter(d, cfg)) {
            for (int id = 0; id < 700; id++) {
                w.addDocument(doc(r, id));
                if (id == 61 || id == 183) {
                    w.flush();
                }
            }
            try (DirectoryReader reader = DirectoryReader.open(w)) {
                check(reader.leaves().size() == 3, "point sets: three segments, not " + reader.leaves().size());
                List<Query> queries = new ArrayList<>();
                for (int q = 0; q < 120; q++) {
                    org.apache.lucene.search.BooleanQuery.Builder b = new org.apache.lucene.search.BooleanQuery.Builder();
                    b.add(new TermQuery(new Term("tag", word(r))), org.apache.lucene.search.BooleanClause.Occur.SHOULD);
                    b.add(LongPoint.newSetQuery("n", 27, 61, 184, 353), org.apache.lucene.search.BooleanClause.Occur.SHOULD);
                    b.add(new TermQuery(new Term("body", word(r))), org.apache.lucene.search.BooleanClause.Occur.SHOULD);
                    if (r.nextBoolean()) {
                        b.add(new TermQuery(new Term("body", word(r))), org.apache.lucene.search.BooleanClause.Occur.SHOULD);
                    }
                    b.add(new TermQuery(new Term("body", word(r))), org.apache.lucene.search.BooleanClause.Occur.MUST);
                    b.setMinimumNumberShouldMatch(2);
                    queries.add(b.build());
                }
                compare("point sets matching nothing in a segment", reader, readers, queries);
            }
        }
        try (Stream<Path> s = Files.walk(dir)) {
            s.sorted(Comparator.reverseOrder()).forEach(p -> p.toFile().delete());
        }
    }

    /**
     * OpenSearch's reader shape: soft deletes through {@link SoftDeletesDirectoryReaderWrapper}, with
     * one middle segment soft-deleted entirely -- the wrapper drops such a leaf, so the native reader
     * must be built from the leaves the searcher actually sees, not from the writer's segment list.
     */
    private static void softDeletes(Random r) throws Exception {
        Path dir = Files.createTempDirectory("accelerated-search-softdeletes");
        NativeReaders readers = new NativeReaders();
        String soft = "__soft_deletes";
        IndexWriterConfig cfg = new IndexWriterConfig(new StandardAnalyzer()).setSoftDeletesField(soft)
            .setMergePolicy(org.apache.lucene.index.NoMergePolicy.INSTANCE);
        try (FSDirectory d = FSDirectory.open(dir); IndexWriter w = new IndexWriter(d, cfg)) {
            int id = 0;
            for (int seg = 0; seg < 3; seg++) {
                for (int i = 0; i < 300; i++, id++) {
                    Document doc = doc(r, id);
                    doc.add(new StringField("seg", Integer.toString(seg), Field.Store.NO));
                    w.addDocument(doc);
                }
                w.flush();
            }
            // Soft-delete every document of the middle segment, and a scattering elsewhere.
            w.softUpdateDocuments(new Term("seg", "1"), List.of(), new org.apache.lucene.document.NumericDocValuesField(soft, 1));
            for (int i = 0; i < 30; i++) {
                w.softUpdateDocument(new Term("id", Integer.toString(r.nextInt(300))), doc(r, 10_000 + i), new org.apache.lucene.document.NumericDocValuesField(soft, 1));
            }
            try (DirectoryReader reader = new org.apache.lucene.index.SoftDeletesDirectoryReaderWrapper(DirectoryReader.open(w), soft)) {
                check(reader.leaves().size() == 3, "soft deletes: a fully deleted middle segment is dropped (" + reader.leaves().size() + " leaves of 4)");
                List<Query> queries = new ArrayList<>();
                for (int q = 0; q < 60; q++) {
                    queries.add(randomQuery(r, List.of("body", "tag"), 0));
                }
                compare("soft deletes (" + reader.leaves().size() + " leaves, " + reader.numDeletedDocs() + " deleted)", reader, readers, queries);
            }
            check(readers.openCount() == 0 && readers.cachedCount() == 0, "soft deletes: native reader released");
        }
        try (Stream<Path> s = Files.walk(dir)) {
            s.sorted(Comparator.reverseOrder()).forEach(p -> p.toFile().delete());
        }
    }

    // --- geo ----------------------------------------------------------------------

    /**
     * The geo queries OpenSearch builds for {@code geo_point} and {@code geo_shape} fields (and the
     * rest of what {@link GeoEncoder} encodes), compared with Lucene on an index of points and
     * shapes that reach the poles and the antimeridian: as roots, wrapped as OpenSearch wraps them
     * ({@code IndexOrDocValuesQuery}, {@code constant_score}, a boost), and as filters beside a text
     * clause -- including repeated and near-identical ones, so that the native query cache (a merged
     * segment of more than 10,000 documents) both serves and tells apart cached geo sets.
     */
    private static void geo(Random r) throws Exception {
        geoSorts = true;
        Random sr = new Random(3);
        check(
            SortEncoder.encode(new Sort(openSearchGeoSort(sr, false, org.opensearch.common.geo.GeoDistance.PLANE)), null).blob() != null,
            "a PLANE _geo_distance encodes"
        );
        check(SortEncoder.encode(new Sort(openSearchGeoSort(sr, true)), null).blob() != null, "an ARC _geo_distance encodes");
        check(
            SortEncoder.encode(new Sort(openSearchGeoSort(sr, false)), new FieldDoc(1, 0f, new Object[] { 12.5 })).blob() != null,
            "OpenSearch's _geo_distance takes search_after"
        );
        Path dir = Files.createTempDirectory("accelerated-search-selftest-geo");
        NativeReaders readers = new NativeReaders();
        try (FSDirectory d = FSDirectory.open(dir); IndexWriter w = new IndexWriter(d, new IndexWriterConfig(new StandardAnalyzer()))) {
            DirectoryReader reader = null;
            int id = 0;
            for (int round = 0; round < 4; round++) {
                for (int i = 0; i < 3000 + r.nextInt(800); i++, id++) {
                    w.addDocument(geoDoc(r, id));
                }
                for (int i = 0; i < 60; i++) {
                    w.deleteDocuments(new Term("id", Integer.toString(r.nextInt(id))));
                }
                if (round == 3) {
                    w.forceMerge(1);
                }
                DirectoryReader next = reader == null ? DirectoryReader.open(w) : DirectoryReader.openIfChanged(reader, w);
                if (next != null) {
                    if (reader != null) {
                        reader.close();
                    }
                    reader = next;
                }
                List<Query> queries = new ArrayList<>();
                for (int q = 0; q < 70; q++) {
                    Query g = randomGeoQuery(r);
                    queries.add(g);
                    // OpenSearch's wrappings, and the query as a filter beside a scored clause.
                    switch (r.nextInt(4)) {
                        case 0 -> queries.add(new ConstantScoreQuery(g));
                        case 1 -> queries.add(new BoostQuery(g, 2.5f));
                        default -> queries.add(
                            new BooleanQuery.Builder().add(new TermQuery(new Term("body", word(r))), Occur.MUST).add(g, Occur.FILTER).build()
                        );
                    }
                }
                // Equal queries built apart (one cached set serves both), and near-identical
                // ones (each must get its own set).
                for (int q = 0; q < 6; q++) {
                    double lat = r.nextDouble() * 120 - 60, lon = r.nextDouble() * 340 - 170, m = 50_000 + r.nextInt(2_000_000);
                    for (int k = 0; k < 6; k++) {
                        double radius = k % 2 == 0 ? m : m * 1.5;
                        queries.add(
                            new BooleanQuery.Builder().add(new TermQuery(new Term("body", WORDS[k % 3])), Occur.SHOULD)
                                .add(LatLonPoint.newDistanceQuery("loc", lat, lon, radius), Occur.FILTER)
                                .build()
                        );
                    }
                }
                int before = geoEncoded;
                for (Query q : queries) {
                    if (QueryEncoder.encode(new IndexSearcher(reader).rewrite(q), f -> true).blob() != null) {
                        geoEncoded++;
                    } else {
                        check(false, "geo query does not encode: " + q + " (" + QueryEncoder.encode(new IndexSearcher(reader).rewrite(q), f -> true).fallbackReason() + ")");
                    }
                }
                compare("geo round " + round + " (" + reader.leaves().size() + " segments, " + reader.numDeletedDocs() + " deleted)", reader, readers, queries);
                check(geoEncoded - before == queries.size(), "every geo query encodes");
            }
            reader.close();
            check(readers.openCount() == 0, "geo: no native readers left open");
            geoSorts = false;
        }
        try (Stream<Path> s = Files.walk(dir)) {
            s.sorted(Comparator.reverseOrder()).forEach(p -> p.toFile().delete());
        }
    }

    /** The units a {@code _geo_distance} sort may report in. */
    private static final org.opensearch.common.unit.DistanceUnit[] UNITS = {
        org.opensearch.common.unit.DistanceUnit.METERS,
        org.opensearch.common.unit.DistanceUnit.KILOMETERS,
        org.opensearch.common.unit.DistanceUnit.MILES,
        org.opensearch.common.unit.DistanceUnit.NAUTICALMILES,
        org.opensearch.common.unit.DistanceUnit.INCH };

    /**
     * OpenSearch's own {@code _geo_distance} key on {@code loc}: the comparator source {@code
     * GeoDistanceSortBuilder.build} makes when it does not hand the sort to Lucene (several origins,
     * a mode, a unit, descending), from the builder's own private {@code comparatorSource} -- the
     * very class the encoder recognises -- over the real {@code LatLonPointIndexFieldData}.
     */
    private static SortField openSearchGeoSort(Random r, boolean reverse) {
        return openSearchGeoSort(r, reverse, org.opensearch.common.geo.GeoDistance.ARC);
    }

    private static SortField openSearchGeoSort(Random r, boolean reverse, org.opensearch.common.geo.GeoDistance distance) {
        org.opensearch.common.geo.GeoPoint[] origins = new org.opensearch.common.geo.GeoPoint[1 + r.nextInt(3)];
        for (int i = 0; i < origins.length; i++) {
            origins[i] = new org.opensearch.common.geo.GeoPoint(lat(r), lon(r));
        }
        var b = new org.opensearch.search.sort.GeoDistanceSortBuilder("loc", origins);
        b.geoDistance(distance);
        b.unit(UNITS[r.nextInt(UNITS.length)]);
        org.opensearch.search.MultiValueMode mode = org.opensearch.search.MultiValueMode.values()[r.nextInt(5)];
        try {
            var m = org.opensearch.search.sort.GeoDistanceSortBuilder.class.getDeclaredMethod(
                "comparatorSource",
                org.opensearch.common.geo.GeoPoint[].class,
                org.opensearch.search.MultiValueMode.class,
                org.opensearch.index.fielddata.IndexGeoPointFieldData.class,
                org.opensearch.index.fielddata.IndexFieldData.XFieldComparatorSource.Nested.class
            );
            m.setAccessible(true);
            var data = new org.opensearch.index.fielddata.plain.AbstractLatLonPointIndexFieldData.LatLonPointIndexFieldData(
                "loc",
                org.opensearch.search.aggregations.support.CoreValuesSourceType.GEOPOINT
            );
            var source = (org.apache.lucene.search.FieldComparatorSource) m.invoke(b, origins, mode, data, null);
            return new SortField("loc", source, reverse);
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }

    /** A latitude, often at or next to a pole. */
    private static double lat(Random r) {
        return switch (r.nextInt(10)) {
            case 0 -> r.nextBoolean() ? 90 : -90;
            case 1 -> (r.nextBoolean() ? 1 : -1) * (90 - r.nextDouble() * 1e-3);
            default -> r.nextDouble() * 180 - 90;
        };
    }

    /** A longitude, often at or next to the antimeridian. */
    private static double lon(Random r) {
        return switch (r.nextInt(10)) {
            case 0 -> r.nextBoolean() ? 180 : -180;
            case 1 -> (r.nextBoolean() ? 1 : -1) * (180 - r.nextDouble() * 1e-2);
            default -> r.nextDouble() * 360 - 180;
        };
    }

    /** {@link #doc} plus zero to three {@code loc} points and a {@code shape}, as a geo_point and a geo_shape field index them. */
    private static Document geoDoc(Random r, int id) {
        Document d = doc(r, id);
        for (int i = 0, n = r.nextInt(8) == 0 ? 0 : 1 + (r.nextInt(4) == 0 ? r.nextInt(3) : 0); i < n; i++) {
            double la = lat(r), lo = lon(r);
            d.add(new LatLonPoint("loc", la, lo));
            d.add(new org.apache.lucene.document.LatLonDocValuesField("loc", la, lo));
        }
        if (r.nextInt(6) != 0) {
            try {
                org.apache.lucene.document.Field[] fields = switch (r.nextInt(4)) {
                    case 0 -> org.apache.lucene.document.LatLonShape.createIndexableFields("shape", lat(r), lon(r));
                    case 1 -> org.apache.lucene.document.LatLonShape.createIndexableFields("shape", randomLine(r));
                    default -> org.apache.lucene.document.LatLonShape.createIndexableFields("shape", randomPolygon(r, r.nextInt(3) == 0));
                };
                for (org.apache.lucene.document.Field f : fields) {
                    d.add(f);
                }
            } catch (IllegalArgumentException e) {
                // A polygon the tessellator refuses: no shape for this document.
            }
        }
        return d;
    }

    private static org.apache.lucene.geo.Line randomLine(Random r) {
        int n = 2 + r.nextInt(5);
        double[] lats = new double[n], lons = new double[n];
        double la = lat(r), lo = lon(r);
        for (int i = 0; i < n; i++) {
            lats[i] = Math.max(-90, Math.min(90, la + r.nextGaussian() * 3));
            lons[i] = Math.max(-180, Math.min(180, lo + r.nextGaussian() * 3));
        }
        return new org.apache.lucene.geo.Line(lats, lons);
    }

    /**
     * A ring of 3-12 vertices around a centre (clamped to the valid range, so a ring near a pole or
     * the antimeridian is flattened against it), optionally with a hole; sometimes degenerate: all
     * vertices on one parallel or meridian, or repeated vertices.
     */
    private static org.apache.lucene.geo.Polygon randomPolygon(Random r, boolean hole) {
        double cLat = lat(r), cLon = lon(r);
        double radius = Math.pow(10, r.nextDouble() * 2.5 - 1.5);
        int n = 3 + r.nextInt(10);
        int degenerate = r.nextInt(12);
        double[] lats = new double[n + 1], lons = new double[n + 1];
        for (int i = 0; i < n; i++) {
            double a = 2 * Math.PI * i / n;
            lats[i] = Math.max(-90, Math.min(90, cLat + radius * Math.sin(a)));
            lons[i] = Math.max(-180, Math.min(180, cLon + radius * Math.cos(a)));
            if (degenerate == 0) {
                lats[i] = Math.max(-90, Math.min(90, cLat));
            } else if (degenerate == 1) {
                lons[i] = Math.max(-180, Math.min(180, cLon));
            } else if (degenerate == 2 && i % 2 == 1) {
                lats[i] = lats[i - 1];
                lons[i] = lons[i - 1];
            }
        }
        lats[n] = lats[0];
        lons[n] = lons[0];
        if (hole && degenerate > 2) {
            double[] hl = new double[5], ho = new double[5];
            double h = radius / 4;
            double[][] corners = { { -h, -h }, { -h, h }, { h, h }, { h, -h }, { -h, -h } };
            for (int i = 0; i < 5; i++) {
                hl[i] = Math.max(-90, Math.min(90, cLat + corners[i][0]));
                ho[i] = Math.max(-180, Math.min(180, cLon + corners[i][1]));
            }
            return new org.apache.lucene.geo.Polygon(lats, lons, new org.apache.lucene.geo.Polygon(hl, ho));
        }
        return new org.apache.lucene.geo.Polygon(lats, lons);
    }

    private static org.apache.lucene.document.ShapeField.QueryRelation relation(Random r) {
        return org.apache.lucene.document.ShapeField.QueryRelation.values()[r.nextInt(4)];
    }

    /** A random geometry of any kind Lucene's queries take. */
    private static org.apache.lucene.geo.LatLonGeometry randomGeometry(Random r, boolean lines) {
        return switch (r.nextInt(lines ? 5 : 4)) {
            case 0 -> new org.apache.lucene.geo.Point(lat(r), lon(r));
            case 1 -> randomPolygon(r, r.nextBoolean());
            case 2 -> randomRectangle(r);
            case 3 -> new org.apache.lucene.geo.Circle(lat(r), lon(r), 1 + r.nextDouble() * 3e6);
            default -> randomLine(r);
        };
    }

    /** A rectangle, crossing the antimeridian (min lon above max lon) about a third of the time. */
    private static org.apache.lucene.geo.Rectangle randomRectangle(Random r) {
        double a = lat(r), b = lat(r);
        double minLon = lon(r), maxLon = lon(r);
        if (minLon > maxLon && r.nextInt(3) != 0) {
            double t = minLon;
            minLon = maxLon;
            maxLon = t;
        }
        return new org.apache.lucene.geo.Rectangle(Math.min(a, b), Math.max(a, b), minLon, maxLon);
    }

    /** One geo query, built by the factories OpenSearch's geo queries call (and their siblings). */
    private static Query randomGeoQuery(Random r) {
        String loc = "loc";
        switch (r.nextInt(9)) {
            case 0, 1: {
                // geo_bounding_box on a geo_point: the box and its doc-values twin.
                org.apache.lucene.geo.Rectangle b = randomRectangle(r);
                double minLat = r.nextInt(20) == 0 ? 90 : b.minLat;
                double minLon = r.nextInt(20) == 0 ? 180 : b.minLon;
                Query index = LatLonPoint.newBoxQuery(loc, minLat, Math.max(minLat, b.maxLat), minLon, b.maxLon);
                Query dv = org.apache.lucene.document.LatLonDocValuesField.newSlowBoxQuery(loc, minLat, Math.max(minLat, b.maxLat), minLon, b.maxLon);
                return r.nextBoolean() ? new org.apache.lucene.search.IndexOrDocValuesQuery(index, dv) : index;
            }
            case 2, 3: {
                // geo_distance on a geo_point, from a metre to the whole earth.
                double la = lat(r), lo = lon(r);
                double m = r.nextInt(10) == 0 ? 2.1e7 : Math.pow(10, r.nextDouble() * 7);
                Query index = LatLonPoint.newDistanceQuery(loc, la, lo, m);
                Query dv = org.apache.lucene.document.LatLonDocValuesField.newSlowDistanceQuery(loc, la, lo, m);
                return r.nextBoolean() ? new org.apache.lucene.search.IndexOrDocValuesQuery(index, dv) : index;
            }
            case 4: {
                // geo_polygon / geo_shape polygons on a geo_point.
                org.apache.lucene.geo.Polygon[] polys = new org.apache.lucene.geo.Polygon[1 + (r.nextInt(4) == 0 ? 1 : 0)];
                for (int i = 0; i < polys.length; i++) {
                    polys[i] = randomPolygon(r, r.nextInt(3) == 0);
                }
                Query index = LatLonPoint.newPolygonQuery(loc, polys);
                Query dv = org.apache.lucene.document.LatLonDocValuesField.newSlowPolygonQuery(loc, polys);
                return r.nextBoolean() ? new org.apache.lucene.search.IndexOrDocValuesQuery(index, dv) : index;
            }
            case 5: {
                // LatLonPoint.newGeometryQuery under any relation (OpenSearch
                // asks only INTERSECTS).
                var rel = relation(r);
                int n = 1 + r.nextInt(2);
                org.apache.lucene.geo.LatLonGeometry[] g = new org.apache.lucene.geo.LatLonGeometry[n];
                for (int i = 0; i < n; i++) {
                    g[i] = rel == org.apache.lucene.document.ShapeField.QueryRelation.CONTAINS ? new org.apache.lucene.geo.Point(lat(r), lon(r))
                        : randomGeometry(r, rel != org.apache.lucene.document.ShapeField.QueryRelation.WITHIN);
                }
                return LatLonPoint.newGeometryQuery(loc, rel, g);
            }
            case 6: {
                // geo_bounding_box on a geo_shape: LatLonShape.newBoxQuery, any relation.
                org.apache.lucene.geo.Rectangle b = randomRectangle(r);
                return org.apache.lucene.document.LatLonShape.newBoxQuery("shape", relation(r), b.minLat, b.maxLat, b.minLon, b.maxLon);
            }
            default: {
                // geo_shape / geo_distance / geo_polygon on a geo_shape:
                // LatLonShape.newGeometryQuery.
                var rel = relation(r);
                int n = 1 + (r.nextInt(3) == 0 ? 1 + r.nextInt(2) : 0);
                org.apache.lucene.geo.LatLonGeometry[] g = new org.apache.lucene.geo.LatLonGeometry[n];
                for (int i = 0; i < n; i++) {
                    g[i] = randomGeometry(r, rel != org.apache.lucene.document.ShapeField.QueryRelation.WITHIN);
                }
                return org.apache.lucene.document.LatLonShape.newGeometryQuery("shape", rel, g);
            }
        }
    }

    static Document doc(Random r, int id) {
        Document d = new Document();
        d.add(new StringField("id", Integer.toString(id), Field.Store.YES));
        StringBuilder body = new StringBuilder();
        for (int i = 0, n = 1 + r.nextInt(40); i < n; i++) {
            body.append(word(r)).append(' ');
        }
        d.add(new TextField("body", body.toString(), Field.Store.NO));
        String tag = word(r);
        d.add(new StringField("tag", tag, Field.Store.NO));
        // Keyword sort fields: dense with postings (`kt`), multi-valued and sparse with postings
        // (`kw`), and doc values alone (`kx`).
        d.add(new StringField("kt", tag, Field.Store.NO));
        d.add(new org.apache.lucene.document.SortedSetDocValuesField("kt", new org.apache.lucene.util.BytesRef(tag)));
        for (int i = 0, n = r.nextInt(3); i < n; i++) {
            String k = word(r) + r.nextInt(20);
            d.add(new StringField("kw", k, Field.Store.NO));
            d.add(new org.apache.lucene.document.SortedSetDocValuesField("kw", new org.apache.lucene.util.BytesRef(k)));
        }
        if (r.nextInt(4) != 0) {
            d.add(new org.apache.lucene.document.SortedSetDocValuesField("kx", new org.apache.lucene.util.BytesRef(word(r))));
        }
        d.add(new LongPoint("n", id));
        // Sort fields: doc values and points, with ties, gaps and several values per document.
        if (r.nextInt(8) != 0) {
            long l = r.nextInt(200) - 100;
            d.add(new org.apache.lucene.document.SortedNumericDocValuesField("sl", l));
            d.add(new LongPoint("sl", l));
        }
        for (int i = 0, n = r.nextInt(3); i < n; i++) {
            int v = r.nextInt(50);
            d.add(new org.apache.lucene.document.SortedNumericDocValuesField("si", v));
            d.add(new org.apache.lucene.document.IntPoint("si", v));
        }
        double dv = r.nextInt(10) == 0 ? -0.0 : r.nextGaussian() * 1e3;
        d.add(new org.apache.lucene.document.SortedNumericDocValuesField("sd", org.apache.lucene.util.NumericUtils.doubleToSortableLong(dv)));
        d.add(new org.apache.lucene.document.DoublePoint("sd", dv));
        float fv = (float) r.nextGaussian();
        d.add(new org.apache.lucene.document.SortedNumericDocValuesField("sf", org.apache.lucene.util.NumericUtils.floatToSortableInt(fv)));
        d.add(new org.apache.lucene.document.FloatPoint("sf", fv));
        if (r.nextInt(5) != 0) {
            d.add(new org.apache.lucene.document.InetAddressPoint("ip", ip(r.nextInt(300))));
        }
        return d;
    }

    /**
     * Every fixture directory holding a {@code segments_N}, one level down, plus -- for the
     * backward-codecs corpora ({@code bwc/<version>}, {@code bwc-big/<version>},
     * {@code bwc-quantized/<version>}) -- two levels down.
     */
    private static List<Path> fixtureIndexes(Path root) throws Exception {
        List<Path> out = new ArrayList<>();
        try (Stream<Path> s = Files.list(root)) {
            for (Path p : s.sorted().toList()) {
                if (Files.isDirectory(p) == false) {
                    continue;
                }
                if (isIndex(p)) {
                    out.add(p);
                } else if (p.getFileName().toString().startsWith("bwc")) {
                    try (Stream<Path> versions = Files.list(p)) {
                        for (Path v : versions.sorted().toList()) {
                            if (Files.isDirectory(v) && isIndex(v) && writtenByHostOrOlder(v)) {
                                out.add(v);
                            }
                        }
                    }
                }
            }
        }
        return out;
    }

    /** A bwc fixture directory is named for the Lucene that wrote it; the node's Lucene cannot read a newer one. */
    private static boolean writtenByHostOrOlder(Path versionDir) {
        String[] v = versionDir.getFileName().toString().split("\\.");
        int major = Integer.parseInt(v[0]);
        int minor = Integer.parseInt(v[1]);
        return major < org.apache.lucene.util.Version.LATEST.major
            || (major == org.apache.lucene.util.Version.LATEST.major && minor <= org.apache.lucene.util.Version.LATEST.minor);
    }

    private static boolean isIndex(Path dir) throws Exception {
        try (Stream<Path> files = Files.list(dir)) {
            return files.anyMatch(f -> f.getFileName().toString().startsWith("segments_"));
        }
    }

    /** A Java-written fixture: term and boolean queries over its own terms; true if it was compared. */
    private static boolean fixture(Path path) throws Exception {
        NativeReaders readers = new NativeReaders();
        try (FSDirectory d = FSDirectory.open(path); DirectoryReader reader = DirectoryReader.open(d)) {
            NativeReaders.Acquired a = readers.acquire(reader);
            if (a.handle() == 0) {
                // Not every fixture is a searchable index (some hold only vectors, points, or
                // deliberately corrupt files); an unopenable one must fail cleanly, which it did.
                System.out.println("fixture " + path.getFileName() + ": not opened natively (" + a.fallbackReason() + ")");
                return false;
            }
            List<Term> terms = new ArrayList<>();
            for (var leaf : reader.leaves()) {
                for (var fi : leaf.reader().getFieldInfos()) {
                    if (fi.getIndexOptions() == org.apache.lucene.index.IndexOptions.NONE) {
                        continue;
                    }
                    var t = leaf.reader().terms(fi.name);
                    if (t == null) {
                        continue;
                    }
                    var it = t.iterator();
                    for (int i = 0; i < 12 && it.next() != null; i++) {
                        terms.add(new Term(fi.name, org.apache.lucene.util.BytesRef.deepCopyOf(it.term())));
                    }
                }
            }
            if (terms.isEmpty()) {
                return false;
            }
            Random r = new Random(path.getFileName().toString().hashCode());
            List<Query> queries = new ArrayList<>();
            for (Term t : terms) {
                queries.add(new TermQuery(t));
            }
            for (int i = 0; i < 20; i++) {
                BooleanQuery.Builder b = new BooleanQuery.Builder();
                for (int c = 0; c < 2 + r.nextInt(3); c++) {
                    b.add(new TermQuery(terms.get(r.nextInt(terms.size()))), r.nextBoolean() ? Occur.SHOULD : Occur.MUST);
                }
                queries.add(b.build());
            }
            compare("fixture " + path.getFileName(), reader, readers, queries);
        }
        check(readers.openCount() == 0, "fixture " + path.getFileName() + ": native reader closed with the Java reader");
        check(readers.cachedCount() == 0, "fixture " + path.getFileName() + ": cache entry evicted with the Java reader");
        return true;
    }
}
