/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.apache.lucene.index.FieldInfos;
import org.lucenerust.opensearch.LiveDirectoryReader;
import org.lucenerust.opensearch.LiveView;
import org.lucenerust.opensearch.NativeBridge;
import org.lucenerust.opensearch.NativeLive;
import org.lucenerust.opensearch.NativeReaders;
import org.opensearch.common.lucene.index.OpenSearchDirectoryReader;
import org.opensearch.index.engine.Engine;
import org.opensearch.index.engine.EngineException;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.concurrent.Executor;
import java.util.concurrent.RejectedExecutionException;
import java.util.function.BiFunction;
import java.util.function.Function;

/**
 * External searchers that also read the writer's buffered documents ({@code
 * index.search.realtime.enabled}): each searcher supplier -- one search request, its query and
 * fetch phases, or a point in time -- opens one view of the buffers beside its reader as it is
 * made, so every phase numbers the buffered documents alike, and closes it with the supplier.
 * Searches sharing a view share its reader too ({@link
 * SharedLiveReader}), kept until the next refresh or a newer view: a search Lucene answers that
 * gives it the buffered documents ({@link LiveDirectoryReader#readByLucene}) gives them to the
 * searches reading it beside, as it does to the pages of a point in time.
 */
final class LiveSearchers {
    /** A standalone searcher owns the supplier it came from. */
    static Engine.Searcher acquire(Engine.SearcherSupplier supplier, String source) {
        Engine.Searcher searcher = null;
        try {
            searcher = supplier.acquireSearcher(source);
            Engine.Searcher acquired = searcher;
            return new Engine.Searcher(
                source,
                acquired.getDirectoryReader(),
                acquired.getSimilarity(),
                acquired.getQueryCache(),
                acquired.getQueryCachingPolicy(),
                () -> org.opensearch.common.lease.Releasables.close(acquired, supplier)
            );
        } catch (RuntimeException e) {
            org.opensearch.common.lease.Releasables.closeWhileHandlingException(searcher, supplier);
            throw e;
        }
    }

    private static final Logger LOGGER = LogManager.getLogger(LiveSearchers.class);
    private final AcceleratedIndexWriter writer;
    /** The reader with the view, once the first searcher opened it; null when there is none. */
    private OpenSearchDirectoryReader live;
    private boolean opened;
    /** Where the view is closed, off the search's thread; null closes it there. */
    private final Executor closer;

    private LiveSearchers(AcceleratedIndexWriter writer, Executor closer) {
        this.writer = writer;
        this.closer = closer;
    }

    /**
     * {@code base}'s supplier for {@code scope}, its external searchers reading the buffers too when
     * {@code writer} keeps them.
     */
    static Engine.SearcherSupplier supplier(
        Object writer,
        Function<Engine.Searcher, Engine.Searcher> wrapper,
        Engine.SearcherScope scope,
        BiFunction<Function<Engine.Searcher, Engine.Searcher>, Engine.SearcherScope, Engine.SearcherSupplier> base,
        Executor closer
    ) throws EngineException {
        if (scope != Engine.SearcherScope.EXTERNAL || !(writer instanceof AcceleratedIndexWriter w) || w.liveSearch() == false) {
            return base.apply(wrapper, scope);
        }
        LiveSearchers live = new LiveSearchers(w, closer);
        // The view goes on in acquireSearcherInternal, not through a wrapper: a supplier applies
        // none to a can-match searcher, whose bounds must count the buffered documents too.
        Engine.SearcherSupplier inner = base.apply(Function.identity(), scope);
        // Opened now, not on the first search: a point in time reads the documents written before
        // it was opened, as its reader does, not those before its first search.
        try (Engine.Searcher s = inner.acquireSearcher("live_view")) {
            live.open(s);
        } catch (RuntimeException e) {
            try {
                inner.close();
            } finally {
                live.close();
            }
            throw e;
        }
        // The wrapper is applied here, not by the supplier: a wrapper that copies what its leaves hold
        // when it is made (the security plugin's counts the documents of each leaf then) must be made
        // after Lucene is given the buffers, not before.
        return new Engine.SearcherSupplier(Function.identity()) {
            @Override
            protected Engine.Searcher acquireSearcherInternal(String source) {
                Engine.Searcher wrapped = wrapped(inner, wrapper, source);
                OpenSearchDirectoryReader reader = live.reader();
                if (reader == null || LiveDirectoryReader.find(reader).readsLucene() || NativeReaders.shared().wrapsForeign(wrapped.getDirectoryReader()) == false) {
                    return wrapped;
                }
                try {
                    live.giveLucene(reader);
                } catch (IOException | RuntimeException e) {
                    org.opensearch.common.lease.Releasables.closeWhileHandlingException(wrapped);
                    throw e instanceof RuntimeException r ? r : new UncheckedIOException((IOException) e);
                }
                org.opensearch.common.lease.Releasables.closeWhileHandlingException(wrapped);
                return wrapped(inner, wrapper, source);
            }

            private Engine.Searcher wrapped(
                Engine.SearcherSupplier from,
                Function<Engine.Searcher, Engine.Searcher> wrap,
                String source
            ) {
                Engine.Searcher s = from.acquireSearcher(source);
                try {
                    return wrap.apply(live.wrap(s));
                } catch (RuntimeException e) {
                    org.opensearch.common.lease.Releasables.closeWhileHandlingException(s);
                    throw e;
                }
            }

            @Override
            protected void doClose() {
                // The base searcher (and the store reference it holds) goes after the view, so a
                // shard closing waits for the commit's reader the view may close.
                live.close(inner::close);
            }
        };
    }

    /** The reader with the view, or null when there is none. */
    private synchronized OpenSearchDirectoryReader reader() {
        return live;
    }

    /**
     * Gives Lucene the buffers of {@code reader}'s view, before a wrapper that copies what its
     * leaves hold is made over it.
     */
    private void giveLucene(OpenSearchDirectoryReader reader) throws IOException {
        NativeReaders.Acquired acquired = NativeReaders.shared().acquireCommit(reader);
        if (acquired.fallbackReason() != null) {
            return;
        }
        LiveDirectoryReader view = LiveDirectoryReader.find(reader);
        if (view.readByLucene(acquired.handle(), FLUSH_WAIT_MILLIS, reader) == false) {
            throw new IllegalStateException("realtime search: the buffered documents cannot be read by Lucene: " + NativeBridge.lastError());
        }
    }

    /** How long a search Lucene answers waits for a buffer being flushed to be published. */
    private static final long FLUSH_WAIT_MILLIS = 30_000;

    /** Opens the view of the buffers {@code s}'s reader's commit lacks, once. */
    private synchronized void open(Engine.Searcher s) {
        if (opened == false) {
            opened = true;
            live = open((OpenSearchDirectoryReader) s.getDirectoryReader());
        }
    }

    /** {@code s} over its reader and the view of the buffers its reader's commit lacks. */
    private synchronized Engine.Searcher wrap(Engine.Searcher s) {
        open(s);
        OpenSearchDirectoryReader reader = live;
        if (reader == null) {
            return s;
        }
        reader.incRef();
        return new Engine.Searcher(s.source(), reader, s.getSimilarity(), s.getQueryCache(), s.getQueryCachingPolicy(), () -> {
            try {
                reader.decRef();
            } finally {
                s.close();
            }
        });
    }

    private OpenSearchDirectoryReader open(OpenSearchDirectoryReader reader) {
        LiveSearchState state = writer.live();
        SharedLiveReader cache = state.sharedLive();
        boolean strict = state.stalenessNanos() == 0;
        // Sample before opening. A concurrent mutation makes this stamp unusable by later searches.
        long stamp = cache.generation();
        if (strict) {
            SharedLiveReader.Entry hit = cache.take(stamp, 0, reader);
            if (hit != null) {
                return hit.reader();
            }
        }
        long version = AcceleratedReaderManager.version(reader);
        state.release(version);
        LiveSearchState.ViewHandle handle = state.openView(version);
        if (handle == null) {
            return null;
        }
        if (strict == false) {
            SharedLiveReader.Entry hit = cache.take(stamp, handle.id(), reader);
            if (hit != null) {
                NativeLive.liveViewClose(handle.id());
                return hit.reader();
            }
        }
        LiveView view = LiveView.of(handle.id(), handle.blob());
        if (view.maxDoc() == 0) {
            view.close();
            if (strict) {
                release(cache.keep(stamp, 0, reader, null));
            }
            return null;
        }
        FieldInfos infos = state.fieldInfos();
        if (infos == null) {
            view.close();
            return null;
        }
        OpenSearchDirectoryReader wrapped;
        try {
            wrapped = LiveDirectoryReader.wrap(reader, view, infos);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        release(cache.keep(stamp, strict ? 0 : handle.id(), reader, wrapped));
        return wrapped;
    }

    /** Drops a reference on {@code reader}, a reader no longer kept, if any, off the search's thread. */
    private void release(OpenSearchDirectoryReader reader) {
        if (reader == null) {
            return;
        }
        if (closer != null) {
            try {
                closer.execute(() -> {
                    try {
                        decRef(reader);
                    } catch (Throwable t) {
                        LOGGER.warn("accelerated-search: closing a realtime search's view failed", t);
                    }
                });
                return;
            } catch (RejectedExecutionException e) {
                // The node is shutting down: closed here.
            }
        }
        try {
            decRef(reader);
        } catch (RuntimeException e) {
            // The search goes on: the reader it reads is another.
            LOGGER.warn("accelerated-search: closing a realtime search's view failed", e);
        }
    }

    /**
     * Drops the supplier's reference on the view's reader, then runs {@code after}. The last
     * reference closes the view and, often, a commit's reader no newer search holds: that runs on
     * {@code closer}, after the search answered, not before. A searcher still out when the supplier
     * closes drops the last reference itself, on its own thread.
     */
    private void close(Runnable after) {
        OpenSearchDirectoryReader reader;
        synchronized (this) {
            reader = live;
            live = null;
            opened = true;
        }
        Runnable task = () -> {
            try {
                if (reader != null) {
                    decRef(reader);
                }
            } finally {
                after.run();
            }
        };
        if (closer != null && reader != null) {
            try {
                closer.execute(() -> {
                    try {
                        task.run();
                    } catch (Throwable t) {
                        // Logged, never thrown on the pool's thread: an error there halts the node.
                        LOGGER.warn("accelerated-search: closing a realtime search's view failed", t);
                    }
                });
                return;
            } catch (RejectedExecutionException e) {
                // The node is shutting down: closed here.
            }
        }
        task.run();
    }

    private void close() {
        close(() -> {});
    }

    private static void decRef(OpenSearchDirectoryReader reader) {
        try {
            reader.decRef();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
