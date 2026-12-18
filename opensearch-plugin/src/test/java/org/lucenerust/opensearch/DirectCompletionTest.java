/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

import org.junit.Test;
import org.opensearch.core.tasks.TaskCancelledException;
import org.opensearch.core.tasks.TaskId;
import org.opensearch.tasks.CancellableTask;

import static org.junit.Assert.*;

public class DirectCompletionTest {
    @Test
    public void inlineCallbackThenFailedSendCannotFinishEarly() {
        AtomicInteger finishes = new AtomicInteger();
        DirectCompletion completion = new DirectCompletion((reason, stopped) -> {
            assertNull(reason);
            assertNull(stopped);
            finishes.incrementAndGet();
        });
        completion.coordinate(() -> {
            completion.submit(slot -> {
                slot.complete(() -> true);
                throw new IllegalStateException("send failed after inline completion");
            });
            assertEquals(0, finishes.get());
            completion.submit(slot -> slot.complete(() -> true));
            return true;
        });
        assertEquals(1, finishes.get());
    }

    @Test
    public void cancellationOverridesDeclineAndOutstandingWorkDrains() {
        TaskCancelledException cancelled = new TaskCancelledException("gone");
        AtomicReference<RuntimeException> failure = new AtomicReference<>();
        List<DirectCompletion.Slot> tasks = new ArrayList<>();
        DirectCompletion completion = new DirectCompletion((reason, stopped) -> failure.set(stopped));
        completion.coordinate(() -> {
            completion.submit(tasks::add);
            completion.submit(tasks::add);
            completion.submit(slot -> slot.complete(() -> false));
            assertTrue(completion.declined());
            return true;
        });
        tasks.get(0).fail(new IllegalStateException(cancelled));
        assertNull(failure.get());
        tasks.get(1).complete(() -> true);
        assertSame(cancelled, failure.get());
    }

    @Test
    public void failedDispatchAndResponseDecodingReturnToAction() {
        List<DirectFallback> reasons = new ArrayList<>();
        DirectCompletion completion = new DirectCompletion((reason, stopped) -> {
            assertNull(stopped);
            reasons.add(reason);
        });
        completion.coordinate(() -> {
            completion.submit(slot -> { throw new RejectedExecutionException(); });
            return true;
        });
        DirectCompletion decode = new DirectCompletion((reason, stopped) -> reasons.add(reason));
        decode.coordinate(() -> {
            decode.submit(slot -> slot.complete(() -> { throw new IOException("bad response"); }));
            return true;
        });
        assertEquals(List.of(DirectFallback.SHARD_FAILURE, DirectFallback.SHARD_FAILURE), reasons);
    }

    @Test
    public void competingCallbacksPublishExactlyOnce() throws InterruptedException {
        AtomicInteger publications = new AtomicInteger();
        AtomicInteger finishes = new AtomicInteger();
        DirectCompletion completion = new DirectCompletion((reason, stopped) -> finishes.incrementAndGet());
        AtomicReference<DirectCompletion.Slot> callback = new AtomicReference<>();
        completion.coordinate(() -> {
            completion.submit(callback::set);
            return true;
        });
        CountDownLatch start = new CountDownLatch(1);
        Runnable publish = () -> {
            try {
                start.await();
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
                return;
            }
            callback.get().complete(() -> publications.incrementAndGet() == 1);
        };
        Thread first = new Thread(publish);
        Thread second = new Thread(publish);
        first.start();
        second.start();
        start.countDown();
        first.join();
        second.join();
        assertEquals(1, publications.get());
        assertEquals(1, finishes.get());
    }

    @Test
    public void failedCloseDoesNotStrandOtherReaders() {
        AtomicInteger closes = new AtomicInteger();
        DirectCompletion.release(() -> {
            closes.incrementAndGet();
            throw new IOException("reader");
        });
        DirectCompletion.release(() -> {
            closes.incrementAndGet();
            throw new AssertionError("already closed");
        });
        DirectCompletion.release(closes::incrementAndGet);
        assertEquals(3, closes.get());
    }

    @Test
    public void cancellationDuringFetchIsTerminalAndPreservesEarlierFailure() {
        CancellableTask task = new CancellableTask(1, "transport", "search", "fetch", TaskId.EMPTY_TASK_ID, java.util.Map.of()) {
            @Override
            public boolean shouldCancelChildrenOnCancellation() {
                return true;
            }
        };
        assertNull(DirectCompletion.failure(task, null));
        task.cancel("cancelled during fetch");
        assertTrue(DirectCompletion.failure(task, null) instanceof TaskCancelledException);
        RuntimeException earlier = new TaskCancelledException("already stopped");
        assertSame(earlier, DirectCompletion.failure(task, earlier));
    }

    @Test
    public void fallbackReasonsHaveSeparateCounters() {
        SearchStats stats = new SearchStats();
        stats.directFallback(DirectFallback.WINDOW);
        stats.directFallback(DirectFallback.WINDOW);
        stats.directFallback(DirectFallback.SHARD_FAILURE);
        assertEquals(java.util.Map.of("window", 2L, "shard_failure", 1L), stats.directFallbackCounts());
        assertTrue(stats.fallbackCounts().isEmpty());
        assertEquals(0, stats.directCount());
    }
}
