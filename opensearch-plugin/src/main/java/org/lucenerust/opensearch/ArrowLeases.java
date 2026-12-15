/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.security.SecureRandom;
import java.util.Base64;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import java.util.function.BooleanSupplier;
import java.util.function.Supplier;

import org.opensearch.OpenSearchStatusException;
import org.opensearch.common.util.concurrent.ThreadContext;
import org.opensearch.core.rest.RestStatus;

/**
 * A lease keeps one authorized searcher and its native scope on the same
 * platform thread. Only a waiting HTTP request can trigger another IPC pull.
 * No search-pool thread waits for a client to read the next page.
 */
final class ArrowLeases implements AutoCloseable {
    private static final SecureRandom RANDOM = new SecureRandom();
    private final Map<String, Lease> active = new HashMap<>();
    private final long idleNanos;
    private final long lifetimeNanos;
    private boolean closed;

    ArrowLeases(long idleNanos, long lifetimeNanos) {
        this.idleNanos = idleNanos;
        this.lifetimeNanos = lifetimeNanos;
    }

    /** Compare policy context on each pull, including changes that keep the same role names. */
    record Policy(String documents, String fields, String masking) {}

    record Owner(String securityContext, String indexUuid, String table, String sql, Policy policy) {}

    record Page(String lease, byte[] bytes) {}

    @FunctionalInterface
    interface Worker {
        void run(BooleanSupplier cancelled, Pulls pulls) throws IOException;
    }

    @FunctionalInterface
    interface Pulls {
        void consume(Supplier<byte[]> next) throws IOException;
    }

    private static OpenSearchStatusException unavailable() {
        return new OpenSearchStatusException("Arrow query unavailable", RestStatus.NOT_FOUND);
    }

    private synchronized Lease reserve(Owner owner) {
        if (closed || active.size() >= 16 ||
            active.values().stream().filter(l -> l.owner.securityContext().equals(owner.securityContext())).count() >= 4) {
            throw new OpenSearchStatusException("Arrow query capacity reached", RestStatus.TOO_MANY_REQUESTS);
        }
        byte[] bytes = new byte[32];
        RANDOM.nextBytes(bytes);
        Lease lease = new Lease(owner, Base64.getUrlEncoder().withoutPadding().encodeToString(bytes));
        active.put(lease.key, lease);
        return lease;
    }

    CompletableFuture<Page> open(Owner owner, Executor executor, Worker worker) {
        Lease lease = reserve(owner);
        CompletableFuture<Page> first = lease.request(0, null);
        try {
            executor.execute(() -> {
                synchronized (ArrowLeases.this) {
                    if (closed) return;
                    lease.running = true;
                }
                try {
                    worker.run(lease::cancelled, lease::consume);
                } catch (Exception e) {
                    lease.stop(e);
                } finally {
                    lease.stop(unavailable());
                    synchronized (ArrowLeases.this) {
                        active.remove(lease.key, lease);
                    }
                    lease.drained.complete(null);
                }
            });
        } catch (RuntimeException e) {
            synchronized (this) {
                active.remove(lease.key, lease);
            }
            lease.stop(e);
        }
        return first;
    }

    private synchronized Lease lookup(Owner owner, String key) {
        Lease lease = active.get(key);
        if (lease == null || !lease.owner.equals(owner) || lease.cancelled()) throw unavailable();
        return lease;
    }

    CompletableFuture<Page> next(Owner owner, String key, long sequence, Supplier<ThreadContext.StoredContext> context) {
        return lookup(owner, key).request(sequence, java.util.Objects.requireNonNull(context));
    }

    CompletableFuture<Page> cancel(Owner owner, String key) {
        Lease lease = lookup(owner, key);
        lease.stop(unavailable());
        return lease.drained.thenApply(ignored -> new Page("", new byte[0]));
    }

    @Override
    public void close() {
        closeAfterDrain(() -> {}, TimeUnit.SECONDS.toNanos(5));
    }

    /** Keep callback arenas live through the last worker's native cursor close.
     * A timeout or interruption leaves the cleanup attached to the drain future. */
    void closeAfterDrain(Runnable cleanup, long waitNanos) {
        List<Lease> leases;
        CompletableFuture<Void> drained;
        synchronized (this) {
            closed = true;
            leases = List.copyOf(active.values());
            active.values().removeIf(lease -> !lease.running);
            drained = CompletableFuture.allOf(active.values().stream().map(lease -> lease.drained)
                .toArray(CompletableFuture<?>[]::new));
        }
        for (Lease lease : leases) lease.stop(unavailable());
        var done = drained.thenRun(cleanup);
        try {
            done.get(waitNanos, TimeUnit.NANOSECONDS);
        } catch (java.util.concurrent.TimeoutException waiting) {
            // The last worker owns the outstanding cleanup.
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
        } catch (java.util.concurrent.ExecutionException failure) {
            throw new IllegalStateException("Arrow reader cleanup failed", failure.getCause());
        }
    }

    private final class Lease {
        final Owner owner;
        final String key;
        final long started = System.nanoTime();
        private final CompletableFuture<Void> drained = new CompletableFuture<>();
        private boolean running;
        private volatile boolean stopped;
        private long sequence;
        private CompletableFuture<Page> pending;
        private Supplier<ThreadContext.StoredContext> context;

        Lease(Owner owner, String key) {
            this.owner = owner;
            this.key = key;
        }

        boolean cancelled() {
            return stopped || System.nanoTime() - started >= lifetimeNanos;
        }

        synchronized CompletableFuture<Page> request(long requested, Supplier<ThreadContext.StoredContext> current) {
            if (cancelled() || requested != sequence || pending != null) throw unavailable();
            context = current;
            pending = new CompletableFuture<>();
            notifyAll();
            return pending;
        }

        void stop(Exception error) {
            CompletableFuture<Page> waiting;
            synchronized (this) {
                stopped = true;
                waiting = pending;
                pending = null;
                notifyAll();
            }
            if (waiting != null) waiting.completeExceptionally(error);
        }

        private synchronized boolean demand() throws IOException {
            long since = System.nanoTime();
            while (pending == null && !cancelled()) {
                long now = System.nanoTime();
                long left = Math.min(idleNanos - (now - since), lifetimeNanos - (now - started));
                if (left <= 0) {
                    stopped = true;
                    return false;
                }
                try {
                    TimeUnit.NANOSECONDS.timedWait(this, left);
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    throw new IOException("Arrow worker interrupted", e);
                }
            }
            return !cancelled();
        }

        @SuppressWarnings("try")
        void consume(Supplier<byte[]> next) throws IOException {
            while (demand()) {
                byte[] bytes;
                // The first page is already on OPEN's executor context. Each
                // NEXT restores its own authorization while rewrapping the reader.
                try (var restored = context == null ? null : context.get()) {
                    bytes = next.get();
                } finally {
                    context = null;
                }
                CompletableFuture<Page> waiting;
                synchronized (this) {
                    if (cancelled()) return;
                    waiting = pending;
                    pending = null;
                    sequence++;
                    if (bytes.length == 0) stopped = true;
                }
                waiting.complete(new Page(key, bytes));
            }
        }
    }
}
