/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

import org.apache.logging.log4j.LogManager;
import org.apache.lucene.index.LeafReader;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.index.SegmentCommitInfo;
import org.apache.lucene.index.SegmentInfos;
import org.opensearch.common.lucene.Lucene;
import org.opensearch.index.engine.Engine;
import org.opensearch.index.engine.Segment;
import org.opensearch.index.engine.SegmentsStats;

import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.Comparator;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.Lock;

/**
 * Adapters for package-private engine methods that {@link AcceleratedEngine}
 * cannot call across class loaders. Resolve reflective access at startup.
 */
final class EngineAccess {
    private static final Method UPDATE_MAX_UNSAFE_AUTO_ID_TIMESTAMP;

    static {
        try {
            UPDATE_MAX_UNSAFE_AUTO_ID_TIMESTAMP = SegmentsStats.class.getDeclaredMethod("updateMaxUnsafeAutoIdTimestamp", long.class);
            UPDATE_MAX_UNSAFE_AUTO_ID_TIMESTAMP.setAccessible(true);
        } catch (NoSuchMethodException e) {
            throw new ExceptionInInitializerError(e);
        }
    }

    private EngineAccess() {}

    /** {@code Engine.Operation.id()}: only indexes and deletes have one. */
    static String id(Engine.Operation op) {
        if (op instanceof Engine.Index index) {
            return index.id();
        }
        if (op instanceof Engine.Delete delete) {
            return delete.id();
        }
        return null;
    }

    /**
     * Follow Engine.getSegmentInfo's precedence. The accelerated reader applies soft
     * deletes above SegmentReader, so take counts from the same wrapped leaf that
     * supplied the segment metadata. Reacquiring it later could cross a refresh.
     * OpenSearch 3.9.0 returns the same metadata for both values of verbose.
     */
    static Segment[] segmentInfo(Engine engine, SegmentInfos infos, boolean verbose) {
        engine.ensureOpen();
        Map<String, Segment> segments = new HashMap<>();
        addReaderSegments(engine, Engine.SearcherScope.EXTERNAL, segments);
        addReaderSegments(engine, Engine.SearcherScope.INTERNAL, segments);
        if (infos != null) {
            for (SegmentCommitInfo info : infos) {
                Segment segment = segments.computeIfAbsent(info.info.name, name ->
                    describe(info, false, info.getDelCount() + info.getSoftDelCount())
                );
                segment.committed = true;
            }
        }
        return segments.values().stream().sorted(Comparator.comparingLong(Segment::getGeneration)).toArray(Segment[]::new);
    }

    private static void addReaderSegments(Engine engine, Engine.SearcherScope scope, Map<String, Segment> segments) {
        try (Engine.Searcher searcher = engine.acquireSearcher("segments", scope)) {
            for (LeafReaderContext context : searcher.getIndexReader().leaves()) {
                LeafReader leaf = context.reader();
                SegmentCommitInfo info = Lucene.segmentReader(leaf).getSegmentInfo();
                segments.computeIfAbsent(info.info.name, name ->
                    describe(info, scope == Engine.SearcherScope.EXTERNAL, leaf.numDeletedDocs())
                );
            }
        }
    }

    private static Segment describe(SegmentCommitInfo info, boolean searchable, int deleted) {
        Segment segment = new Segment(info.info.name);
        segment.search = searchable;
        segment.delDocCount = deleted;
        segment.docCount = info.info.maxDoc() - deleted;
        segment.version = info.info.getVersion();
        segment.compound = info.info.getUseCompoundFile();
        segment.segmentSort = info.info.getIndexSort();
        segment.attributes = info.info.getAttributes();
        try {
            segment.sizeInBytes = info.sizeInBytes();
        } catch (IOException e) {
            LogManager.getLogger(EngineAccess.class).trace("Could not get segment size for {}", info.info.name, e);
        }
        return segment;
    }

    /** {@code SegmentsStats.updateMaxUnsafeAutoIdTimestamp(long)}. */
    static void updateMaxUnsafeAutoIdTimestamp(SegmentsStats stats, long timestamp) {
        invoke(UPDATE_MAX_UNSAFE_AUTO_ID_TIMESTAMP, stats, timestamp);
    }

    private static Object invoke(Method m, Object target, Object... args) {
        try {
            return m.invoke(target, args);
        } catch (IllegalAccessException e) {
            throw new IllegalStateException(e);
        } catch (InvocationTargetException e) {
            if (e.getCause() instanceof RuntimeException r) {
                throw r;
            }
            throw new IllegalStateException(e.getCause());
        }
    }

    /** {@code Engine.NoOpLock}, which is protected. */
    static final class NoOpLock implements Lock {
        @Override
        public void lock() {}

        @Override
        public void lockInterruptibly() {}

        @Override
        public boolean tryLock() {
            return true;
        }

        @Override
        public boolean tryLock(long time, TimeUnit unit) {
            return true;
        }

        @Override
        public void unlock() {}

        @Override
        public Condition newCondition() {
            throw new UnsupportedOperationException("NoOpLock can't provide a condition");
        }
    }
}
