/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.codecs.StoredFieldsReader;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.index.DocValuesType;
import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.index.FilterDirectoryReader;
import org.apache.lucene.index.FilterLeafReader;
import org.apache.lucene.index.IndexReader;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.index.ReaderUtil;
import org.apache.lucene.index.LeafReader;
import org.apache.lucene.index.FieldInfos;
import org.apache.lucene.index.StoredFieldDataInput;
import org.apache.lucene.index.StoredFieldVisitor;
import org.apache.lucene.index.SortedNumericDocValues;
import org.apache.lucene.index.SortedSetDocValues;
import org.apache.lucene.index.StoredFields;
import org.apache.lucene.store.ByteArrayDataInput;
import org.apache.lucene.store.ByteBuffersDataInput;
import org.apache.lucene.util.BytesRef;

import org.opensearch.index.fieldvisitor.CustomFieldsVisitor;
import org.opensearch.index.fieldvisitor.FieldsVisitor;
import org.opensearch.search.internal.SearchContext;
import org.opensearch.common.lucene.index.SequentialStoredFieldsLeafReader;

import java.io.IOException;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.BooleanSupplier;

/**
 * A searcher's reader whose segments answer {@link StoredFields#document} natively:
 * the fetch phase's {@code _source}, {@code _id} and stored fields, and the get API's, read from the
 * Rust reader of the same segments ({@code ffi_jvm_reader_document}) and replayed into OpenSearch's
 * {@link StoredFieldVisitor} in stored order, with its {@code needsField} answers ({@code NO}
 * skips a field, {@code STOP} ends the document) -- what Lucene's {@code
 * Lucene90CompressingStoredFieldsReader.document} does.
 *
 * <p>Installed as the index's reader wrapper ({@code IndexModule.setReaderWrapper}), so it wraps
 * each searcher OpenSearch hands out, per request; it changes nothing else: every other read goes to
 * the wrapped reader, and both cache helpers are the wrapped reader's (OpenSearch requires it). The
 * native handle is the query phase's own ({@link NativeReaders#peek}, keyed by that cache key), never
 * opened here: a reader no search has opened natively -- the realtime get's internal reader -- is
 * read by Lucene. A reader the native side cannot open, or a document it
 * fails to read, is read by Lucene, as is every document while {@code index.fetch.accelerated}
 * is off.
 */
final class NativeStoredFieldsReader extends FilterDirectoryReader {
    private static final Logger logger = LogManager.getLogger(NativeStoredFieldsReader.class);

    static final byte STRING = 0;
    static final byte BINARY = 1;
    static final byte INT = 2;
    static final byte LONG = 3;
    static final byte FLOAT = 4;
    static final byte DOUBLE = 5;
    /** A derived {@code _source} whose value the blob leaves out: read with {@link SourceLoader} when wanted. */
    static final byte DERIVED_SOURCE = 6;

    /** A derived {@code _source}'s value, read only when the visitor asks for it. */
    @FunctionalInterface
    interface SourceLoader {
        /** Hands {@code fi}'s value to {@code visitor}. */
        void load(FieldInfo fi, StoredFieldVisitor visitor) throws IOException;
    }

    private static final SourceLoader NO_DERIVED_SOURCE = (fi, visitor) -> {
        throw new IOException("a derived _source from a reader that has none");
    };

    /** A large string or binary value the blob leaves out: read with {@link ValueLoader} when wanted. */
    static final byte DEFERRED = 7;

    /** A {@code DEFERRED} value, read only when the visitor asks for it. */
    @FunctionalInterface
    interface ValueLoader {
        /** Hands the value of the field at {@code ordinal}, {@code len} bytes of {@code type} ({@code STRING} or {@code BINARY}), to {@code visitor}. */
        void load(FieldInfo fi, byte type, int len, int ordinal, StoredFieldVisitor visitor) throws IOException;
    }

    private static final ValueLoader NO_DEFERRED = (fi, type, len, ordinal, visitor) -> {
        throw new IOException("a deferred value from a reader that has none");
    };

    /** What the leaves share: the top reader, once built, and its native handle. */
    static final class Shared {
        final NativeReaders readers;
        final SearchStats stats;
        /** Whether documents are read natively ({@code index.fetch.accelerated}). */
        final BooleanSupplier enabled;
        /**
         * The index derives {@code _source} ({@code index.derived_source.enabled}): its mappers read
         * each stored field they rebuild from with a document read of its own, so a leaf keeps the
         * last document it read natively ({@link Leaf#last}).
         */
        final boolean derivedSource;
        volatile DirectoryReader top;
        private volatile long handle = -1;

        Shared(NativeReaders readers, SearchStats stats, BooleanSupplier enabled, boolean derivedSource) {
            this.readers = readers;
            this.stats = stats;
            this.enabled = enabled;
            this.derivedSource = derivedSource;
        }

        /** The query phase's native handle for this reader, looked up on first use; 0 when there is none. */
        long handle() {
            long h = handle;
            if (h < 0) {
                h = readers.peek(top);
                handle = h;
            }
            return h;
        }
    }

    private final Shared shared;

    /**
     * Per thread, how many fetch phases are running on it ({@link #fetchStarted}): their doc
     * values ({@code docvalue_fields}) are read a document at a time natively. Then, a bit per
     * running fetch phase, innermost lowest: whether its {@code _source} filter drops every k-NN
     * vector field, so a derived {@code _source} is read without its vectors.
     */
    private static final ThreadLocal<long[]> FETCHING = ThreadLocal.withInitial(() -> new long[2]);

    /**
     * Native fetch counters of this thread, folded into {@link SearchStats} once per fetch phase
     * instead of with three atomic adds and two clock reads per document. Every {@value #TIME_EVERY}th
     * document is timed and stands for the others.
     */
    private static final class Tally {
        SearchStats stats;
        long docs;
        long sequential;
        long nanos;
        int tick;

        void flush() {
            if (stats != null && (docs | nanos) != 0) {
                stats.nativeFetches(docs, sequential, nanos);
            }
            docs = sequential = nanos = 0;
        }
    }

    private static final int TIME_EVERY = 8;
    private static final ThreadLocal<Tally> TALLY = ThreadLocal.withInitial(Tally::new);

    /**
     * A running fetch phase's claim on {@code _source}: {@code unused} when nothing in the request
     * reads it, and then {@code main}, the visitor of its first read, the only one served without
     * it. A sub phase that loads {@code _source} on its own reads with another visitor.
     */
    private static final class SourceUse {
        final boolean unused;
        /** The request's {@code _source} filter for native code ({@link #sourceFilter}), or null. */
        final byte[] filter;
        StoredFieldVisitor main;

        SourceUse(boolean unused, byte[] filter) {
            this.unused = unused;
            this.filter = filter;
        }
    }

    private static final ThreadLocal<java.util.ArrayDeque<SourceUse>> SOURCE_USE = ThreadLocal.withInitial(java.util.ArrayDeque::new);

    /**
     * A visitor that says itself whether it wants {@code _source}: the direct search's, which knows
     * its request. OpenSearch's own visitors cannot be asked, since {@code needsField} consumes what
     * they still require.
     */
    interface SourceNeed {
        boolean sourceWanted();
    }

    /** Whether nothing in {@code context}'s fetch phase reads {@code _source}: not the hits, a field, a highlight, a script or an inner hit. */
    static boolean sourceUnused(SearchContext context) {
        // A request that names no _source has no fetch source context and still returns it.
        if (context.hasFetchSourceContext() == false
            || context.sourceRequested()
            || context.fetchFieldsContext() != null
            || context.highlight() != null
            || context.hasScriptFields()
            || (context.innerHits() != null && context.innerHits().getInnerHits().isEmpty() == false)) {
            return false;
        }
        var stored = context.storedFieldsContext();
        return stored == null || stored.fieldNames() == null || stored.fieldNames().contains("_source") == false;
    }

    /** Whether this read of a document may leave {@code _source} out of what native sends. */
    static boolean skipsSource(StoredFieldVisitor visitor) {
        if (visitor instanceof SourceNeed need) {
            return need.sourceWanted() == false;
        }
        SourceUse use = SOURCE_USE.get().peek();
        if (use == null || use.unused == false) {
            return false;
        }
        if (use.main == null) {
            use.main = visitor;
        }
        return use.main == visitor;
    }

    private static boolean fetchSkipsSource() {
        SourceUse use = SOURCE_USE.get().peek();
        return use != null && use.unused;
    }

    /**
     * A fetch phase starts on this thread; {@code vectorsDropped}: its output never shows a k-NN
     * vector; {@code sourceUnused}: see {@link #sourceUnused}.
     */
    static void fetchStarted(boolean vectorsDropped, boolean sourceUnused) {
        fetchStarted(vectorsDropped, sourceUnused, null);
    }

    /** {@code sourceFilter}: see {@link #sourceFilter}, or null. */
    static void fetchStarted(boolean vectorsDropped, boolean sourceUnused, byte[] sourceFilter) {
        long[] n = FETCHING.get();
        n[0]++;
        n[1] = (n[1] << 1) | (vectorsDropped ? 1 : 0);
        SOURCE_USE.get().push(new SourceUse(sourceUnused, sourceUnused ? null : sourceFilter));
    }

    /**
     * The request's {@code _source} includes and excludes, encoded for native code, when the fetch
     * phase's only use of {@code _source} is the hits' own, filtered by them: native code then
     * leaves out of each {@code _source} what the filter drops, and OpenSearch's filter, run on what
     * is left, returns what it would have returned from the whole. Null when something else in the
     * fetch phase reads {@code _source} (a field, a highlight, a script, an inner hit, a search
     * extension's sub phase) or there is nothing to filter.
     */
    static byte[] sourceFilter(SearchContext context) {
        if (SOURCE_PREFILTER == false
            || context.hasFetchSourceContext() == false
            || context.fetchSourceContext() == null
            || context.fetchSourceContext().fetchSource() == false
            || context.fetchFieldsContext() != null
            || context.highlight() != null
            || context.hasScriptFields()
            || (context.innerHits() != null && context.innerHits().getInnerHits().isEmpty() == false)
            || context.request() == null
            || context.request().source() == null
            || context.request().source().ext().isEmpty() == false) {
            return null;
        }
        return sourceFilter(context.fetchSourceContext().includes(), context.fetchSourceContext().excludes());
    }

    /** {@code -Daccelerated.fetch.source_prefilter=false} turns {@link #sourceFilter} off: an escape hatch. */
    private static final boolean SOURCE_PREFILTER = "false".equals(System.getProperty("accelerated.fetch.source_prefilter")) == false;

    /** {@code includes} and {@code excludes} encoded for native code, or null when both are empty. */
    static byte[] sourceFilter(String[] includes, String[] excludes) {
        if (includes.length == 0 && excludes.length == 0) {
            return null;
        }
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        for (String[] side : new String[][] { includes, excludes }) {
            word(out, side.length);
            for (String pattern : side) {
                byte[] b = pattern.getBytes(java.nio.charset.StandardCharsets.UTF_8);
                word(out, b.length);
                out.writeBytes(b);
            }
        }
        return out.toByteArray();
    }

    private static void word(java.io.ByteArrayOutputStream out, int v) {
        out.write(v);
        out.write(v >>> 8);
        out.write(v >>> 16);
        out.write(v >>> 24);
    }

    /** The running fetch phase's {@link #sourceFilter}, or null. */
    private static byte[] fetchSourceFilter() {
        SourceUse use = SOURCE_USE.get().peek();
        return use == null ? null : use.filter;
    }

    /** Whether {@code visitor} may read a {@code _source} with the fetch's filter applied: the fetch phase's own, its first. */
    static boolean takesFilteredSource(StoredFieldVisitor visitor) {
        SourceUse use = SOURCE_USE.get().peek();
        if (use == null || use.filter == null) {
            return false;
        }
        if (use.main == null) {
            use.main = visitor;
        }
        return use.main == visitor;
    }

    private static final ThreadLocal<SearchContext> DEFERRED_PREFETCH = new ThreadLocal<>();

    /** The documents of {@code context} are not chosen yet: announce them at this thread's first read. */
    static void deferPrefetch(SearchContext context) {
        DEFERRED_PREFETCH.set(context);
    }

    /** Announce the documents {@code context} will fetch; only a hint, the fetch phase reads every document itself. */
    static void prefetchFor(SearchContext context) {
        try {
            // Suggest-only searches skip the query phase that normally opens the
            // reader. Completion still fetches stored documents for its options.
            if (context.docIdsToLoadSize() > 0 && context.hasOnlySuggest() && SearchFlags.of(context).enabled()) {
                var reader = context.searcher().getIndexReader();
                var readers = NativeReaders.shared();
                if (!readers.wrapsForeign(reader) && LiveDirectoryReader.find(reader) == null) {
                    readers.acquire(reader);
                }
            }
            prefetch(
                context.searcher().getIndexReader(),
                context.docIdsToLoad(),
                context.docIdsToLoadFrom(),
                context.docIdsToLoadSize(),
                context::isCancelled
            );
        } catch (RuntimeException e) {
            logger.debug("accelerated-search: stored-fields prefetch failed", e);
        }
    }

    /** A fetch phase ends on this thread, done or failed. */
    static void fetchEnded() {
        DEFERRED_PREFETCH.remove();
        long[] n = FETCHING.get();
        if (n[0] > 0) {
            if (--n[0] == 0) {
                NativeDocumentBatch.clear();
                TALLY.get().flush();
            }
            n[1] >>>= 1;
            SOURCE_USE.get().poll();
        }
    }

    /** Whether the fetch phase running on this thread drops every k-NN vector from its output. */
    static boolean vectorsDropped() {
        long[] n = FETCHING.get();
        return n[0] > 0 && (n[1] & 1) != 0;
    }

    static DirectoryReader wrap(DirectoryReader in, NativeReaders readers, SearchStats stats, BooleanSupplier enabled)
        throws IOException {
        return wrap(in, readers, stats, enabled, false);
    }

    static DirectoryReader wrap(
        DirectoryReader in,
        NativeReaders readers,
        SearchStats stats,
        BooleanSupplier enabled,
        boolean derivedSource
    ) throws IOException {
        Shared shared = new Shared(readers, stats, enabled, derivedSource);
        NativeStoredFieldsReader r = new NativeStoredFieldsReader(in, shared);
        shared.top = r;
        return r;
    }

    private NativeStoredFieldsReader(DirectoryReader in, Shared shared) throws IOException {
        super(in, new SubReaderWrapper() {
            @Override
            protected LeafReader[] wrap(List<? extends LeafReader> readers) {
                LeafReader[] out = new LeafReader[readers.size()];
                for (int i = 0; i < out.length; i++) {
                    out[i] = new Leaf(readers.get(i), shared, i);
                }
                return out;
            }

            @Override
            public LeafReader wrap(LeafReader reader) {
                throw new UnsupportedOperationException("leaves are wrapped with their ordinals");
            }
        });
        this.shared = shared;
    }

    @Override
    protected DirectoryReader doWrapDirectoryReader(DirectoryReader in) throws IOException {
        return wrap(in, shared.readers, shared.stats, shared.enabled, shared.derivedSource);
    }

    @Override
    public CacheHelper getReaderCacheHelper() {
        return in.getReaderCacheHelper();
    }

    /** Per segment core, the fields its native doc-values reads ask for ({@link NativeDocValues.Wanted}). */
    private static final Map<IndexReader.CacheKey, NativeDocValues.Wanted> WANTED = new ConcurrentHashMap<>();

    /** {@code leaf}'s segment's {@link #WANTED} fields, dropped when the segment closes. */
    private static NativeDocValues.Wanted wanted(LeafReader leaf) {
        IndexReader.CacheHelper helper = leaf.getCoreCacheHelper();
        if (helper == null) {
            return new NativeDocValues.Wanted();
        }
        IndexReader.CacheKey key = helper.getKey();
        NativeDocValues.Wanted w = WANTED.get(key);
        if (w == null) {
            NativeDocValues.Wanted fresh = new NativeDocValues.Wanted();
            w = WANTED.putIfAbsent(key, fresh);
            if (w == null) {
                w = fresh;
                try {
                    helper.addClosedListener(WANTED::remove);
                } catch (RuntimeException e) {
                    // Closed already: nothing would remove the entry, and nothing reads it again.
                    WANTED.remove(key);
                }
            }
        }
        return w;
    }

    /** A document's native bytes, as {@link #replay} reads them, and the thread that read them. */
    record LastDocument(Thread thread, int doc, byte[] blob) {}

    /** The largest document a leaf keeps for its next replay: a bigger one is read again. */
    static final int KEEP_BYTES = 1 << 20;

    /**
     * One segment: its stored fields from the native reader, everything else from Lucene. A {@link
     * SequentialStoredFieldsLeafReader}, as OpenSearch's own leaf wrappers are, so the fetch phase's
     * sequential reader (and any wrapper around this one asking for it) reads natively too.
     */
    static final class Leaf extends SequentialStoredFieldsLeafReader {
        private final Shared shared;
        private final int ord;
        private final boolean live;
        /**
         * In a derived-source index, the last document read natively and the thread that read it.
         * Deriving one hit's {@code _source} reads the document once per stored field it rebuilds
         * from ({@code StoredFieldFetcher}), then once more for the hit's other stored fields; the
         * same thread asking for the same document again replays these bytes instead.
         */
        private volatile LastDocument last;
        /** The leaf's doc values read a document at a time, natively ({@link #pointReads}). */
        private final NativeDocValues.Batch docValues;
        /** {@code in}'s, which never change: asked for on every native read. */
        private final FieldInfos fieldInfos;

        Leaf(LeafReader in, Shared shared, int ord) {
            super(in);
            this.shared = shared;
            this.ord = ord;
            this.live = LiveLeafReader.unwrap(in) != null;
            this.fieldInfos = in.getFieldInfos();
            this.docValues = new NativeDocValues.Batch((doc, fields) -> {
                byte[][] out = new byte[1][];
                int rc = NativeSearch.docValues(shared.handle(), ord, doc, fields, out);
                if (rc != NativeBridge.OK) {
                    // As for stored fields: the segment's own iterator answers instead.
                    shared.stats.nativeError();
                    logger.warn("accelerated-search: native doc values failed ({}), reading with Lucene: {}", rc, NativeBridge.lastError());
                    return null;
                }
                shared.stats.nativeDocValues();
                return out[0];
            }, live ? new NativeDocValues.Wanted() : wanted(in));
        }

        /**
         * Whether doc values are read a document at a time natively: in the fetch phase ({@link
         * #FETCHING}) and wherever a derived-source index rebuilds {@code _source} -- its mappers
         * read each field's values per hit -- once the searcher's reader is open natively.
         */
        private boolean pointReads() {
            return live == false
                && shared.enabled.getAsBoolean()
                && (shared.derivedSource || FETCHING.get()[0] > 0)
                && shared.handle() != 0;
        }

        @Override
        public FieldInfos getFieldInfos() {
            return fieldInfos;
        }

        @Override
        public SortedNumericDocValues getSortedNumericDocValues(String field) throws IOException {
            FieldInfo fi = pointReads() ? fieldInfos.fieldInfo(field) : null;
            if (fi == null || fi.getDocValuesType() != DocValuesType.SORTED_NUMERIC) {
                return in.getSortedNumericDocValues(field);
            }
            return new NativeDocValues.Numbers(docValues, fi.number, () -> in.getSortedNumericDocValues(field));
        }

        @Override
        public SortedSetDocValues getSortedSetDocValues(String field) throws IOException {
            FieldInfo fi = pointReads() ? fieldInfos.fieldInfo(field) : null;
            if (fi == null || fi.getDocValuesType() != DocValuesType.SORTED_SET) {
                return in.getSortedSetDocValues(field);
            }
            return new NativeDocValues.Terms(docValues, fi.number, () -> in.getSortedSetDocValues(field));
        }

        @Override
        public StoredFields storedFields() throws IOException {
            if (shared.enabled.getAsBoolean() == false || live) {
                StoredFields lucene = in.storedFields();
                return new StoredFields() {
                    @Override
                    public void prefetch(int docID) throws IOException {
                        lucene.prefetch(docID);
                    }

                    @Override
                    public void document(int docID, StoredFieldVisitor visitor) throws IOException {
                        read(docID, visitor, lucene::document, false);
                    }
                };
            }
            // Lucene's reader (a clone of the segment's, with its own inputs and index) only as the
            // fallback: a derived _source asks for stored fields once per field it rebuilds from.
            // Its prefetch is only a hint, passed on once the fallback has been needed: the native
            // reads are announced to the native reader (prefetchNative).
            return new StoredFields() {
                private StoredFields lucene;

                private StoredFields lucene() throws IOException {
                    if (lucene == null) {
                        lucene = in.storedFields();
                    }
                    return lucene;
                }

                @Override
                public void prefetch(int docID) throws IOException {
                    if (lucene != null) {
                        lucene.prefetch(docID);
                    }
                }

                private final BatchReads reads = new BatchReads((d, v) -> lucene().document(d, v), false);

                @Override
                public void document(int docID, StoredFieldVisitor visitor) throws IOException {
                    if (reads.read(docID, visitor) == false) {
                        read(docID, visitor, reads.lucene, false);
                    }
                }
            };
        }

        @Override
        protected StoredFieldsReader doGetSequentialStoredFieldsReader(StoredFieldsReader reader) {
            return new NativeFieldsReader(reader);
        }

        /** The sequential reader: native documents, Lucene's reader for the rest of its contract. */
        private final class NativeFieldsReader extends StoredFieldsReader {
            private final StoredFieldsReader lucene;
            private final BatchReads reads;

            NativeFieldsReader(StoredFieldsReader lucene) {
                this.lucene = lucene;
                this.reads = new BatchReads(lucene::document, true);
            }

            @Override
            public void document(int docID, StoredFieldVisitor visitor) throws IOException {
                if (reads.read(docID, visitor) == false) {
                    read(docID, visitor, reads.lucene, true);
                }
            }

            @Override
            public StoredFieldsReader clone() {
                return new NativeFieldsReader(lucene.clone());
            }

            @Override
            public void checkIntegrity() throws IOException {
                lucene.checkIntegrity();
            }

            @Override
            public void close() throws IOException {
                lucene.close();
            }
        }

        /**
         * One reader's reads of its leaf's batch in a fetch phase. The plan, the thread's counters and
         * the visitor's {@code _source} need are looked up at the first read, not at every hit, and the
         * replay callback is this object, not a lambda per hit.
         */
        private final class BatchReads implements NativeDocumentBatch.Visitor, SourceLoader, ValueLoader {
            final LuceneDocument lucene;
            private final boolean sequential;
            private NativeDocumentBatch.Cursor cursor;
            private Tally tally;
            /** The last visitor checked for {@link #skipsSource} and {@link #keepsBytes}, and the answer. */
            private StoredFieldVisitor checked;
            private boolean keep;
            // The read in progress.
            private long handle;
            private int doc;
            private StoredFieldVisitor visitor;

            BatchReads(LuceneDocument lucene, boolean sequential) {
                this.lucene = lucene;
                this.sequential = sequential;
            }

            /** {@code docID} read from the batch; false when it was not, and nothing was handed to {@code v}. */
            boolean read(int docID, StoredFieldVisitor v) throws IOException {
                NativeDocumentBatch.Cursor c = cursor;
                if (c == null || c.current() == false) {
                    if ((c = bind()) == null) {
                        return false;
                    }
                }
                long h = shared.handle();
                if (h == 0 || shared.enabled.getAsBoolean() == false) {
                    return false;
                }
                if (v != checked) {
                    if (c.skipsSource() && skipsSource(v) == false) {
                        return false;
                    }
                    if (c.filtersSource() && takesFilteredSource(v) == false) {
                        return false;
                    }
                    checked = v;
                    keep = keepsBytes(v);
                }
                Tally t = tally;
                boolean timed = (++t.tick % TIME_EVERY) == 0;
                long start = timed ? System.nanoTime() : 0;
                handle = h;
                doc = docID;
                visitor = v;
                boolean done;
                try {
                    done = c.read(h, ord, docID, keep, this);
                } finally {
                    visitor = null;
                }
                if (done == false) {
                    // This hit did not fit a batch: it is read alone, without trying the batch again.
                    Leaf.this.read(docID, v, lucene, sequential);
                    return true;
                }
                if (timed) {
                    t.nanos += (System.nanoTime() - start) * TIME_EVERY;
                }
                t.docs++;
                t.sequential += sequential ? 1 : 0;
                return true;
            }

            private NativeDocumentBatch.Cursor bind() {
                cursor = null;
                if (live || shared.derivedSource) {
                    return null;
                }
                SearchContext deferred = DEFERRED_PREFETCH.get();
                if (deferred != null) {
                    DEFERRED_PREFETCH.remove();
                    prefetchFor(deferred);
                }
                if (FETCHING.get()[0] != 1) {
                    return null;
                }
                NativeDocumentBatch.Cursor c = NativeDocumentBatch.cursor(Leaf.this);
                if (c == null) {
                    return null;
                }
                Tally t = TALLY.get();
                if (t.stats != shared.stats) {
                    t.flush();
                    t.stats = shared.stats;
                }
                tally = t;
                checked = null;
                cursor = c;
                return c;
            }

            @Override
            public void read(ByteBuffer bytes) throws IOException {
                replay(fieldInfos, bytes, visitor, this, this, keep);
            }

            @Override
            public void load(FieldInfo fi, StoredFieldVisitor v) throws IOException {
                derivedSource(handle, doc, fi, v, lucene);
            }

            @Override
            public void load(FieldInfo fi, byte type, int len, int ordinal, StoredFieldVisitor v) throws IOException {
                deferredValue(handle, doc, fi, type, len, ordinal, v, lucene);
            }
        }

        /** Lucene's own read of a document, the fallback. */
        @FunctionalInterface
        private interface LuceneDocument {
            void document(int docID, StoredFieldVisitor visitor) throws IOException;
        }

        /** Document {@code docID}, natively when enabled and possible, else by Lucene; timed either way. */
        private void read(int docID, StoredFieldVisitor visitor, LuceneDocument lucene, boolean sequential) throws IOException {
            SearchContext deferred = DEFERRED_PREFETCH.get();
            if (deferred != null) {
                DEFERRED_PREFETCH.remove();
                prefetchFor(deferred);
            }
            LastDocument l = last;
            if (l != null && l.doc == docID && l.thread == Thread.currentThread() && shared.enabled.getAsBoolean()) {
                // The same document again, for another field a derived _source rebuilds from:
                // counted and timed once, when it was read.
                long h = shared.handle();
                replay(fieldInfos, l.blob, visitor, (fi, v) -> derivedSource(h, docID, fi, v, lucene), values(h, docID, lucene));
                return;
            }
            Tally tally = TALLY.get();
            if (tally.stats != shared.stats) {
                tally.flush();
                tally.stats = shared.stats;
            }
            boolean timed = (++tally.tick % TIME_EVERY) == 0;
            long start = timed ? System.nanoTime() : 0;
            if (shared.enabled.getAsBoolean() && nativeDocument(docID, visitor, sequential, lucene, tally)) {
                if (timed) {
                    tally.nanos += (System.nanoTime() - start) * TIME_EVERY;
                }
                if (FETCHING.get()[0] == 0) {
                    tally.flush();
                }
                return;
            }
            start = System.nanoTime();
            lucene.document(docID, visitor);
            shared.stats.fetchTime(false, System.nanoTime() - start);
        }

        /** Announces that {@code docs} (segment-local, sorted) are about to be read natively. */
        void prefetchNative(int[] docs, int from, int count, java.util.function.BooleanSupplier cancelled) {
            if (live || docs.length == 0 || shared.enabled.getAsBoolean() == false) {
                return;
            }
            long h = shared.handle();
            if (h == 0) {
                return;
            }
            if (!shared.derivedSource && FETCHING.get()[0] == 1) {
                NativeDocumentBatch.plan(this, docs, from, count, fetchSkipsSource(), fetchSourceFilter());
            }
            // Keep cancellation granularity and scratch copies bounded independently of the plan.
            while (count > 0 && !cancelled.getAsBoolean()) {
                int chunk = Math.min(count, PREFETCH_BATCH);
                int rc = NativeSearch.prefetchDocuments(h, ord, docs, from, chunk);
                if (rc != NativeBridge.OK) {
                    logger.debug("accelerated-search: native stored-fields prefetch failed ({}): {}", rc, NativeBridge.lastError());
                    return;
                }
                from += chunk;
                count -= chunk;
            }
        }

        /** Document {@code docID} replayed into {@code visitor} from the native reader; false when it cannot be. */
        private boolean nativeDocument(int docID, StoredFieldVisitor visitor, boolean sequential, LuceneDocument lucene, Tally tally)
            throws IOException {
            if (live) {
                // The writer's buffered documents: the leaf reads them from its view itself.
                return false;
            }
            long h = shared.handle();
            if (h == 0) {
                return false;
            }
            boolean derived = shared.derivedSource;
            // A derived _source is rebuilt from the fields around it, and the same blob serves the
            // reads that follow, so it is never left out.
            boolean skipSource = !derived && skipsSource(visitor);
            SourceLease lease = !derived && visitor instanceof DirectResponse.HitFields hit ? hit.lease : null;
            NativeBridge.Borrowed replayDoc = bytes -> {
                // Budget for the ordinary response copy even when the channel can retain the source.
                NativeMemory.chargeHeap(2 * bytes.byteSize());
                SourceLoader source = (fi, v) -> derivedSource(h, docID, fi, v, lucene);
                ValueLoader values = values(h, docID, lucene);
                if (derived && bytes.byteSize() <= KEEP_BYTES) {
                    // Kept for the reads that follow: the bytes are freed once this returns.
                    byte[] blob = bytes.toArray(ValueLayout.JAVA_BYTE);
                    last = new LastDocument(Thread.currentThread(), docID, blob);
                    replay(fieldInfos, blob, visitor, source, values);
                    return;
                }
                if (derived) {
                    last = null;
                }
                replay(fieldInfos, bytes, visitor, source, values);
            };
            int rc;
            if (lease != null && !skipSource && DirectDocs.limit > 0 && lease.cached(in.getReaderCacheHelper(), docID, replayDoc)) {
                rc = NativeBridge.OK;
            } else {
                int flags = skipSource ? NativeCall.SKIP_SOURCE : 0;
                rc = NativeCall.lendOwned(NativeCall.H.DOCUMENT, h, ord, docID, flags, lease, replayDoc);
            }
            // The fetch phase's memory bound or a cancel: the request fails as the breaker or the
            // task says, rather than reading the document again on the heap.
            NativeMemory.check(rc);
            if (rc != NativeBridge.OK) {
                shared.stats.nativeError();
                logger.warn("accelerated-search: native stored fields failed ({}), reading with Lucene: {}", rc, NativeBridge.lastError());
                return false;
            }
            tally.docs++;
            tally.sequential += sequential ? 1 : 0;
            return true;
        }


        /** {@code docID}'s {@code DEFERRED} values, natively, else from Lucene's codec. */
        private ValueLoader values(long h, int docID, LuceneDocument lucene) {
            return (fi, type, len, ordinal, visitor) -> deferredValue(h, docID, fi, type, len, ordinal, visitor, lucene);
        }

        /**
         * The value a document blob left out ({@code DEFERRED}), read when the visitor wants it:
         * charged to the request breaker as the document was (the replay and the response each copy
         * it), natively, else from Lucene's codec.
         */
        private void deferredValue(
            long h,
            int docID,
            FieldInfo fi,
            byte type,
            int len,
            int ordinal,
            StoredFieldVisitor visitor,
            LuceneDocument lucene
        ) throws IOException {
            NativeMemory.chargeHeap(2L * len);
            boolean[] read = new boolean[1];
            int rc = NativeStore.storedValue(h, ord, docID, ordinal, bytes -> {
                if (bytes.byteSize() != len) {
                    return;
                }
                ByteBuffer b = bytes.asByteBuffer();
                if (type == STRING) {
                    visitor.stringField(fi, string(b, 0, len));
                } else {
                    visitor.binaryField(fi, binary(b, 0, len));
                }
                read[0] = true;
            });
            NativeMemory.check(rc);
            if (rc == NativeBridge.OK && read[0]) {
                return;
            }
            shared.stats.nativeError();
            logger.warn("accelerated-search: native stored value failed ({}), reading with Lucene: {}", rc, NativeBridge.lastError());
            lucene.document(docID, new StoredFieldVisitor() {
                private int at;

                @Override
                public Status needsField(FieldInfo field) {
                    int i = at++;
                    return i < ordinal ? Status.NO : i == ordinal ? Status.YES : Status.STOP;
                }

                @Override
                public void binaryField(FieldInfo field, StoredFieldDataInput value) throws IOException {
                    visitor.binaryField(fi, value);
                }

                @Override
                public void stringField(FieldInfo field, String value) throws IOException {
                    visitor.stringField(fi, value);
                }
            });
        }

        /**
         * The {@code _source} of {@code docID} with its vectors spliced back, natively, else from
         * Lucene's codec (which splices them too): the document's other fields are already replayed.
         */
        private void derivedSource(long h, int docID, FieldInfo fi, StoredFieldVisitor visitor, LuceneDocument lucene)
            throws IOException {
            boolean[] read = new boolean[1];
            // A fetch that filters every vector out of what it returns: the vectors would only be
            // written out as text to be parsed and dropped, so the _source is read as stored, the
            // vectors masked where the filter drops them.
            NativeBridge.Borrowed take = bytes -> {
                // A _source past what a Java array holds is left to Lucene below.
                if (bytes.byteSize() <= Integer.MAX_VALUE) {
                    visitor.binaryField(fi, binary(bytes.asByteBuffer(), 0, (int) bytes.byteSize()));
                    read[0] = true;
                }
            };
            boolean masked = vectorsDropped();
            int rc = masked ? NativeStore.storedSource(h, ord, docID, take) : NativeSearch.derivedSource(h, ord, docID, take);
            if (rc == NativeBridge.OK && read[0]) {
                if (masked) {
                    shared.stats.sourceWithoutVectors();
                }
                return;
            }
            shared.stats.nativeError();
            logger.warn("accelerated-search: native derived _source failed ({}), reading with Lucene: {}", rc, NativeBridge.lastError());
            lucene.document(docID, new StoredFieldVisitor() {
                private boolean done;

                @Override
                public Status needsField(FieldInfo field) {
                    return done ? Status.STOP : field.number == fi.number ? Status.YES : Status.NO;
                }

                @Override
                public void binaryField(FieldInfo field, StoredFieldDataInput value) throws IOException {
                    done = true;
                    visitor.binaryField(fi, value);
                }
            });
        }


        @Override
        public CacheHelper getCoreCacheHelper() {
            return in.getCoreCacheHelper();
        }

        @Override
        public CacheHelper getReaderCacheHelper() {
            return in.getReaderCacheHelper();
        }
    }

    static final int PREFETCH_BATCH = 1024;

    /**
     * Bound the scratch array and the FFM copy independently of the result window. Sort only
     * the private batch, then convert each leaf range in place. The fetch phase still visits
     * hits in its original order through the authorized reader.
     */
    static void prefetch(IndexReader reader, int[] docIds, int from, int size, java.util.function.BooleanSupplier cancelled) {
        if (size <= 0 || cancelled.getAsBoolean()) {
            return;
        }
        java.util.Objects.checkFromIndexSize(from, size, docIds.length);
        List<LeafReaderContext> leaves = reader.leaves();
        // A sorted window in the first leaf already contains segment-local IDs. The
        // downcall copies that slice synchronously and never mutates the caller's array.
        if (size <= PREFETCH_BATCH && !leaves.isEmpty() && docIds[from] >= 0
            && docIds[from + size - 1] < leaves.getFirst().reader().maxDoc() && sorted(docIds, from, size)) {
            Leaf leaf = unwrapLeaf(leaves.getFirst().reader());
            if (leaf != null) {
                leaf.prefetchNative(docIds, from, size, cancelled);
            }
            return;
        }
        // Sort the whole ordinary result window once. Sorting independent chunks can leave
        // the fetch cursor seeking through a partial leaf plan on nearly every hit.
        int capacity = size <= NativeDocumentBatch.MAX_PLAN ? size : PREFETCH_BATCH;
        NativeMemory.chargeHeap((long) capacity * Integer.BYTES);
        int[] docs = new int[capacity];
        while (size > 0) {
            int count = Math.min(size, capacity);
            System.arraycopy(docIds, from, docs, 0, count);
            Arrays.sort(docs, 0, count);
            int at = 0;
            while (at < count) {
                if (cancelled.getAsBoolean()) {
                    return;
                }
                LeafReaderContext ctx = leaves.get(ReaderUtil.subIndex(docs[at], leaves));
                int end = ctx.docBase + ctx.reader().maxDoc();
                int stop = at;
                while (stop < count && docs[stop] < end) {
                    docs[stop++] -= ctx.docBase;
                }
                if (stop == at) {
                    return; // Invalid document ID. The actual fetch reports the failure.
                }
                Leaf leaf = unwrapLeaf(ctx.reader());
                if (leaf != null) {
                    leaf.prefetchNative(docs, at, stop - at, cancelled);
                }
                at = stop;
            }
            size -= count;
            from += count;
        }
    }

    private static boolean sorted(int[] docs, int from, int size) {
        for (int i = from + 1; i < from + size; i++) {
            if (docs[i - 1] > docs[i]) {
                return false;
            }
        }
        return true;
    }

    /** This reader's leaf under {@code reader}'s filter wrappers, or null when it has none. */
    private static Leaf unwrapLeaf(LeafReader reader) {
        LeafReader r = reader;
        while (true) {
            if (r instanceof Leaf leaf) {
                return leaf;
            }
            if (r instanceof FilterLeafReader f) {
                r = f.getDelegate();
            } else {
                return null;
            }
        }
    }

    /**
     * A native document's fields into {@code visitor} as {@code
     * Lucene90CompressingStoredFieldsReader.document} visits them: each field's {@code FieldInfo}
     * (null for a number {@code infos} does not know, asked all the same) to {@code needsField} before
     * its value, {@code NO} skipping the value and {@code STOP} ending the document, a binary value
     * handed over as a {@link StoredFieldDataInput}. A {@code DERIVED_SOURCE} field's value comes from
     * {@code source}, and a {@code DEFERRED} one's from {@code values}, each asked only when the
     * visitor wants it.
     */
    static void replay(FieldInfos infos, byte[] blob, StoredFieldVisitor visitor) throws IOException {
        replay(infos, blob, visitor, NO_DERIVED_SOURCE, NO_DEFERRED);
    }

    static void replay(FieldInfos infos, byte[] blob, StoredFieldVisitor visitor, SourceLoader source, ValueLoader values)
        throws IOException {
        replay(infos, ByteBuffer.wrap(blob), visitor, source, values, false);
    }

    /**
     * Whether {@code visitor} takes its binary values ({@code _id}, {@code _source}) as slices of a
     * buffer it may keep: OpenSearch's fetch visitors, whose {@code binaryField(FieldInfo, BytesRef)}
     * wraps the bytes it is given. Exact classes only: a subclass may override the {@code byte[]}
     * overload and expect a value of its own.
     */
    static boolean keepsBytes(StoredFieldVisitor visitor) {
        Class<?> c = visitor.getClass();
        return c == FieldsVisitor.class || c == CustomFieldsVisitor.class;
    }

    /**
     * {@link #replay} over native bytes lent for the call: as with Lucene's own reader, a binary
     * value's input is valid only during {@code binaryField}, so a visitor copies what it keeps.
     */
    static void replay(FieldInfos infos, MemorySegment blob, StoredFieldVisitor visitor, SourceLoader source, ValueLoader values)
        throws IOException {
        if (blob.byteSize() > Integer.MAX_VALUE) {
            throw new IOException("a native document of " + blob.byteSize() + " bytes");
        }
        int n = (int) blob.byteSize();
        ReplayScratch scratch = REPLAY_SCRATCH.get();
        // Large sources go straight from the borrowed native view to their final heap array.
        boolean sourceVisitor = visitor instanceof SourceNeed ? CoreAccess.DIRECT && n >= 8192 : CoreAccess.STORED && keepsBytes(visitor);
        if (n <= SCRATCH_BYTES && scratch.busy == false && (n < 1024 || !sourceVisitor)) {
            // A small document is copied into the thread's buffer and read from the heap: reading it in place
            // took a direct buffer per document and, for each binary value, a view of it and a few more objects.
            scratch.busy = true;
            try {
                if (scratch.bytes.length < n) {
                    scratch.bytes = new byte[Math.min(SCRATCH_BYTES, Math.max(n, scratch.bytes.length * 2))];
                    scratch.buffer = ByteBuffer.wrap(scratch.bytes);
                }
                MemorySegment.copy(blob, ValueLayout.JAVA_BYTE, 0, scratch.bytes, 0, n);
                replay(infos, scratch.buffer.clear().limit(n), visitor, source, values, false);
            } finally {
                scratch.busy = false;
            }
            return;
        }
        replay(infos, blob.asByteBuffer(), visitor, source, values, false);
    }

    /** A thread's copy of the document being replayed, while it is. */
    private static final class ReplayScratch {
        byte[] bytes = new byte[4096];
        ByteBuffer buffer = ByteBuffer.wrap(bytes);
        /** A replay inside the visitor's callbacks reads in place, the buffer being in use. */
        boolean busy;
    }

    private static final ThreadLocal<ReplayScratch> REPLAY_SCRATCH = ThreadLocal.withInitial(ReplayScratch::new);

    /**
     * {@code lend}: {@code b} is a heap buffer that is never reused, and {@code visitor} one of
     * {@link #keepsBytes}: binary values are handed over as slices of it, not copied.
     */
    private static void replay(
        FieldInfos infos,
        ByteBuffer b,
        StoredFieldVisitor visitor,
        SourceLoader source,
        ValueLoader values,
        boolean lend
    ) throws IOException {
        FieldsVisitor fields = lend && b.hasArray() ? (FieldsVisitor) visitor : null;
        b.order(ByteOrder.LITTLE_ENDIAN);
        int n = b.getInt();
        for (int i = 0; i < n; i++) {
            FieldInfo fi = infos.fieldInfo(b.getInt());
            byte type = b.get();
            if (type == DERIVED_SOURCE) {
                StoredFieldVisitor.Status status = visitor.needsField(fi);
                if (status == StoredFieldVisitor.Status.STOP) {
                    return;
                }
                if (status == StoredFieldVisitor.Status.YES) {
                    if (fi == null) {
                        throw new IOException("a derived _source of a field number the reader does not know");
                    }
                    source.load(fi, visitor);
                }
                continue;
            }
            if (type == DEFERRED) {
                byte valueType = b.get();
                int len = b.getInt();
                int ordinal = b.getInt();
                StoredFieldVisitor.Status status = visitor.needsField(fi);
                if (status == StoredFieldVisitor.Status.STOP) {
                    return;
                }
                if (status == StoredFieldVisitor.Status.YES) {
                    values.load(fi, valueType, len, ordinal, visitor);
                }
                continue;
            }
            int len = type == STRING || type == BINARY ? b.getInt() : 0;
            StoredFieldVisitor.Status status = visitor.needsField(fi);
            if (status == StoredFieldVisitor.Status.STOP) {
                return;
            }
            boolean yes = status == StoredFieldVisitor.Status.YES;
            switch (type) {
                case STRING -> {
                    if (yes) {
                        visitor.stringField(fi, string(b, b.position(), len));
                    }
                    b.position(b.position() + len);
                }
                case BINARY -> {
                    if (yes && len >= 8192 && visitor instanceof DirectResponse.HitFields hit && hit.lease != null
                        && "_source".equals(fi.name) && hit.lease.owns(b)) {
                        hit.nativeSource = b.slice(b.position(), len);
                        hit.sourceLength = len;
                    } else if (yes && fields != null) {
                        CoreAccess.binary(fields, fi, new BytesRef(b.array(), b.arrayOffset() + b.position(), len));
                    } else if (yes && CoreAccess.STORED && len >= 1024 && "_source".equals(fi.name) && keepsBytes(visitor)) {
                        if (len > b.remaining()) {
                            throw new IOException("truncated stored source");
                        }
                        byte[] owned = new byte[len];
                        b.get(b.position(), owned);
                        CoreAccess.binary((FieldsVisitor) visitor, fi, new BytesRef(owned));
                    } else if (yes) {
                        visitor.binaryField(fi, binary(b, b.position(), len));
                    }
                    b.position(b.position() + len);
                }
                case INT -> {
                    int v = b.getInt();
                    if (yes) {
                        visitor.intField(fi, v);
                    }
                }
                case LONG -> {
                    long v = b.getLong();
                    if (yes) {
                        visitor.longField(fi, v);
                    }
                }
                case FLOAT -> {
                    float v = Float.intBitsToFloat(b.getInt());
                    if (yes) {
                        visitor.floatField(fi, v);
                    }
                }
                case DOUBLE -> {
                    double v = Double.longBitsToDouble(b.getLong());
                    if (yes) {
                        visitor.doubleField(fi, v);
                    }
                }
                default -> throw new IOException("native stored field of unknown type " + type);
            }
        }
    }

    /** Native string values at most this long decode through a per-thread scratch; longer ones through a copy of their own. */
    private static final int SCRATCH_BYTES = 64 * 1024;

    private static final ThreadLocal<byte[]> STRING_SCRATCH = ThreadLocal.withInitial(() -> new byte[1024]);

    /** The UTF-8 string at {@code [at, at + len)} of {@code b}. */
    private static String string(ByteBuffer b, int at, int len) {
        if (b.hasArray()) {
            return new String(b.array(), b.arrayOffset() + at, len, StandardCharsets.UTF_8);
        }
        byte[] scratch = len <= SCRATCH_BYTES ? STRING_SCRATCH.get() : new byte[len];
        if (scratch.length < len) {
            scratch = new byte[Math.min(SCRATCH_BYTES, Math.max(len, scratch.length * 2))];
            STRING_SCRATCH.set(scratch);
        }
        b.get(at, scratch, 0, len);
        return new String(scratch, 0, len, StandardCharsets.UTF_8);
    }

    /** The binary value at {@code [at, at + len)} of {@code b}, read in place. */
    private static StoredFieldDataInput binary(ByteBuffer b, int at, int len) {
        if (b.hasArray()) {
            // Two arguments: `ByteArrayDataInput.length()` is its limit (offset + len), not len.
            return new StoredFieldDataInput(new ByteArrayDataInput(b.array(), b.arrayOffset() + at, len), len);
        }
        return new StoredFieldDataInput(new ByteBuffersDataInput(List.of(b.slice(at, len))), len);
    }
}
