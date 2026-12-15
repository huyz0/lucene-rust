/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.Executors;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

import org.junit.Test;
import org.opensearch.OpenSearchStatusException;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;

public class ArrowLeasesTest {
    private static final long TIMEOUT = TimeUnit.SECONDS.toNanos(10);
    private static final ArrowLeases.Owner OWNER = new ArrowLeases.Owner("tenant-a/alice", "uuid", "logs", "SELECT ts FROM logs",
        new ArrowLeases.Policy("blue", "ts", null));

    @Test
    public void pullsAreOrderedAndScopedToTheOriginalReader() throws Exception {
        AtomicInteger pulls = new AtomicInteger();
        CountDownLatch released = new CountDownLatch(1);
        try (var pool = Executors.newSingleThreadExecutor(); var leases = new ArrowLeases(TIMEOUT, TIMEOUT)) {
            var first = leases.open(OWNER, pool, (cancelled, stream) -> {
                try {
                    stream.consume(() -> new byte[] {(byte) pulls.incrementAndGet()});
                } finally {
                    released.countDown();
                }
            }).get(5, TimeUnit.SECONDS);
            String key = first.lease();
            assertArrayEquals(new byte[] {1}, first.bytes());
            for (ArrowLeases.Owner other : List.of(
                new ArrowLeases.Owner("tenant-b/alice", "uuid", "logs", OWNER.sql(), OWNER.policy()),
                new ArrowLeases.Owner(OWNER.securityContext(), "different", "logs", OWNER.sql(), OWNER.policy()),
                new ArrowLeases.Owner(OWNER.securityContext(), "uuid", "logs", "SELECT * FROM logs", OWNER.policy()),
                new ArrowLeases.Owner(OWNER.securityContext(), "uuid", "logs", OWNER.sql(), new ArrowLeases.Policy("red", "ts", null))
            )) {
                assertThrows(OpenSearchStatusException.class, () -> leases.next(other, key, 1, () -> null));
                assertThrows(OpenSearchStatusException.class, () -> leases.cancel(other, key));
            }
            assertThrows(OpenSearchStatusException.class, () -> leases.next(OWNER, key, 0, () -> null));
            assertThrows(OpenSearchStatusException.class, () -> leases.next(OWNER, key, 2, () -> null));
            assertEquals(1, pulls.get());
            assertArrayEquals(new byte[] {2}, leases.next(OWNER, key, 1, () -> null).get(5, TimeUnit.SECONDS).bytes());
            leases.cancel(OWNER, key);
            assertTrue(released.await(5, TimeUnit.SECONDS));
            assertThrows(OpenSearchStatusException.class, () -> leases.next(OWNER, key, 2, () -> null));
            assertEquals(2, pulls.get());
        }
    }

    @Test
    public void closeAcknowledgesOnlyAfterWorkerCleanupAndCapacityRelease() throws Exception {
        var closing = new CountDownLatch(1);
        var finish = new CountDownLatch(1);
        try (var pool = Executors.newFixedThreadPool(4); var leases = new ArrowLeases(TIMEOUT, TIMEOUT)) {
            ArrowLeases.Worker worker = (cancelled, stream) -> stream.consume(() -> new byte[] {1});
            var first = leases.open(OWNER, pool, (cancelled, stream) -> {
                stream.consume(() -> new byte[] {1});
                closing.countDown();
                try {
                    if (!finish.await(5, TimeUnit.SECONDS)) throw new IOException("cleanup timed out");
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    throw new IOException(e);
                }
            }).get(5, TimeUnit.SECONDS);
            for (int i = 0; i < 3; i++) leases.open(OWNER, pool, worker).get(5, TimeUnit.SECONDS);
            var closed = leases.cancel(OWNER, first.lease());
            try {
                assertTrue(closing.await(5, TimeUnit.SECONDS));
                org.junit.Assert.assertFalse(closed.isDone());
                assertThrows(OpenSearchStatusException.class, () -> leases.open(OWNER, pool, worker));
            } finally {
                finish.countDown();
            }
            closed.get(5, TimeUnit.SECONDS);
            assertArrayEquals(new byte[] {1}, leases.open(OWNER, pool, worker).get(5, TimeUnit.SECONDS).bytes());
        }
    }

    @Test
    public void shutdownDefersCallbackReleaseThroughAnOutstandingPull() throws Exception {
        var entered = new CountDownLatch(1);
        var resume = new CountDownLatch(1);
        var cleaned = new CountDownLatch(1);
        var events = new java.util.concurrent.CopyOnWriteArrayList<String>();
        var leases = new ArrowLeases(TIMEOUT, TIMEOUT);
        try (var pool = Executors.newSingleThreadExecutor()) {
            var page = leases.open(OWNER, pool, (cancelled, stream) -> {
                try {
                    stream.consume(() -> {
                        entered.countDown();
                        try {
                            if (!resume.await(5, TimeUnit.SECONDS)) throw new AssertionError("worker stalled");
                        } catch (InterruptedException e) {
                            throw new AssertionError(e);
                        }
                        events.add("mask");
                        return new byte[] {4};
                    });
                } finally {
                    events.add("cursor closed");
                }
            });
            assertTrue(entered.await(5, TimeUnit.SECONDS));
            try {
                leases.closeAfterDrain(() -> {
                    events.add("callbacks closed");
                    cleaned.countDown();
                }, 0);
                assertTrue(events.isEmpty());
                assertTrue(page.isCompletedExceptionally());
                assertThrows(OpenSearchStatusException.class, () -> leases.open(OWNER, pool, (cancelled, stream) -> {}));
            } finally {
                resume.countDown();
            }
            assertTrue(cleaned.await(5, TimeUnit.SECONDS));
            assertEquals(List.of("mask", "cursor closed", "callbacks closed"), events);
        }
    }

    @Test
    public void idleLeaseReleasesTheWorker() throws Exception {
        CountDownLatch released = new CountDownLatch(1);
        try (var pool = Executors.newSingleThreadExecutor(); var leases = new ArrowLeases(TimeUnit.MILLISECONDS.toNanos(30), TIMEOUT)) {
            var page = leases.open(OWNER, pool, (cancelled, stream) -> {
                stream.consume(() -> new byte[] {3});
                released.countDown();
            }).get(5, TimeUnit.SECONDS);
            assertTrue(released.await(5, TimeUnit.SECONDS));
            assertThrows(OpenSearchStatusException.class, () -> leases.next(OWNER, page.lease(), 1, () -> null));
        }
    }

    @Test
    public void admissionAndErrorsDoNotLeakReservations() {
        try (var leases = new ArrowLeases(TIMEOUT, TIMEOUT)) {
            ArrowLeases.Worker failure = (cancelled, stream) -> { throw new IOException("reader stopped"); };
            for (int i = 0; i < 5; i++) {
                var rejected = leases.open(OWNER, job -> { throw new RejectedExecutionException(); }, failure);
                assertThrows(ExecutionException.class, rejected::get);
                var failed = leases.open(OWNER, Runnable::run, failure);
                assertThrows(ExecutionException.class, failed::get);
            }
            List<Runnable> waiting = new ArrayList<>();
            for (int i = 0; i < 4; i++) leases.open(OWNER, waiting::add, failure);
            assertThrows(OpenSearchStatusException.class, () -> leases.open(OWNER, waiting::add, failure));
            assertEquals(4, waiting.size());
        }
    }
}
