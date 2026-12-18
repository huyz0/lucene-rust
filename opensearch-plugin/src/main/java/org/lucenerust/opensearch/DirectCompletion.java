/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.BiConsumer;
import java.util.function.Consumer;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.opensearch.core.tasks.TaskCancelledException;
import org.opensearch.tasks.CancellableTask;
import org.opensearch.tasks.Task;

/** Owns the search until dispatch and every submitted operation have published their results. */
final class DirectCompletion {
    private static final Logger logger = LogManager.getLogger(DirectCompletion.class);

    @FunctionalInterface
    interface Work {
        boolean run() throws Exception;
    }

    private final AtomicInteger pending = new AtomicInteger();
    private final AtomicReference<DirectFallback> declined = new AtomicReference<>();
    private final AtomicReference<RuntimeException> stopped = new AtomicReference<>();
    private final BiConsumer<DirectFallback, RuntimeException> finish;

    DirectCompletion(BiConsumer<DirectFallback, RuntimeException> finish) {
        this.finish = finish;
    }

    boolean declined() {
        return declined.get() != null;
    }

    /** The coordinator holds its own slot while registering children, even for inline callbacks. */
    void coordinate(Work dispatch) {
        new Slot().complete(dispatch);
    }

    void submit(Consumer<Slot> dispatch) {
        Slot slot = new Slot();
        try {
            dispatch.accept(slot);
        } catch (Exception | LinkageError e) {
            slot.fail(e);
        }
    }

    /** A transport callback and a synchronous send failure can race. Only one may touch results. */
    final class Slot {
        private final AtomicBoolean claimed = new AtomicBoolean();

        private Slot() {
            pending.incrementAndGet();
        }

        void fail(Throwable cause) {
            if (claimed.compareAndSet(false, true)) {
                try {
                    record(cause);
                } finally {
                    done();
                }
            }
        }

        void complete(Work work) {
            if (claimed.compareAndSet(false, true)) {
                try {
                    if (work.run() == false) {
                        declined.compareAndSet(null, DirectFallback.SHARD_DECLINED);
                    }
                } catch (Exception | LinkageError e) {
                    record(e);
                } finally {
                    done();
                }
            }
        }
    }

    private void record(Throwable cause) {
        RuntimeException stop = DirectGuard.stopped(cause);
        if (stop != null) {
            stopped.compareAndSet(null, stop);
        } else {
            logger.debug("accelerated-search: direct shard failed", cause);
        }
        declined.compareAndSet(null, DirectFallback.SHARD_FAILURE);
    }

    private void done() {
        if (pending.decrementAndGet() == 0) {
            finish.accept(declined.get(), stopped.get());
        }
    }

    /** Preserve an earlier breaker or cancellation when a task is cancelled during fetch. */
    static RuntimeException failure(Task task, RuntimeException stopped) {
        if (stopped == null && task instanceof CancellableTask cancellable && cancellable.isCancelled()) {
            return new TaskCancelledException("cancelled");
        }
        return stopped;
    }

    /** Engine.Searcher wraps AlreadyClosedException in AssertionError. Keep draining the other readers. */
    static void release(AutoCloseable reader) {
        try {
            reader.close();
        } catch (Exception | LinkageError | AssertionError e) {
            logger.warn("accelerated-search: could not close direct shard searcher", e);
        }
    }
}
