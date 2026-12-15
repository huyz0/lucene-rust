/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.opensearch.common.settings.Setting;
import org.opensearch.common.settings.Settings;
import org.opensearch.core.common.breaker.CircuitBreaker;
import org.opensearch.core.common.breaker.CircuitBreakingException;
import org.opensearch.core.common.unit.ByteSizeValue;
import org.opensearch.core.indices.breaker.CircuitBreakerService;
import org.opensearch.core.tasks.TaskCancelledException;
import org.opensearch.search.internal.SearchContext;

import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

/**
 * The memory a native search, aggregation or rescore allocates, charged to OpenSearch's own {@code
 * request} circuit breaker while the call runs, and the node's bound on everything the library holds.
 *
 * <p>Each native query phase runs in a {@link Scope}. The library counts what the call's threads
 * allocate and, as the request grows, asks for more through an upcall, which this class answers by
 * charging the request breaker ({@code addEstimateBytesAndMaybeBreak}), as OpenSearch's aggregators
 * charge it for their {@code BigArrays}. Native and Java memory of every concurrent request so share
 * one limit, {@code indices.breaker.request.limit}, and the parent breaker. A refused charge stops
 * the native call at its next checkpoint; the search then fails with the breaker's own {@link
 * CircuitBreakingException} (a 429), and is not run again on Lucene. When the scope closes, every
 * byte it was granted is released.
 *
 * <p>{@link #OFF_HEAP_LIMIT} bounds what the library holds across the node -- indexing buffers,
 * caches and every running request -- so that memory outside the heap cannot grow until the
 * container is killed: past it, native requests fail with a {@code CircuitBreakingException} until
 * enough is freed, and indexing goes on under its own breaker. A task cancelled while its native
 * call runs (by the tasks API or search backpressure) stops at the call's next checkpoint.
 */
public final class NativeMemory {
    private static final Logger logger = LogManager.getLogger(NativeMemory.class);

    /**
     * The most the library may hold on this node, outside the JVM heap: {@code auto} (the default)
     * is half of what the machine or container leaves after the heap and the page cache budget, at
     * least 256mb; {@code 0} or {@code -1} is no bound; otherwise a byte size.
     */
    public static final Setting<String> OFF_HEAP_LIMIT = new Setting<>(
        "indices.memory.off_heap.limit",
        "auto",
        v -> {
            parseLimit(v, 1L << 30, 0, 0);
            return v;
        },
        Setting.Property.NodeScope,
        Setting.Property.Dynamic
    );

    /** The smallest automatic bound. */
    static final long MIN_AUTO_LIMIT = 256L << 20;

    /** How often running scopes are checked for a cancelled task. */
    static final long CANCEL_POLL_MILLIS = 20;
    private static final long FIELD_DATA_POLLS = 100 / CANCEL_POLL_MILLIS;

    private static final ConcurrentHashMap<Long, Scope> OPEN = new ConcurrentHashMap<>();
    // The ABI copies labels during begin and writes all four counters before end returns.
    private static final byte[] SEARCH_LABEL = "accelerated_search".getBytes(StandardCharsets.UTF_8);
    private static final byte[] FETCH_LABEL = "accelerated_fetch".getBytes(StandardCharsets.UTF_8);
    private static final ThreadLocal<long[]> END_COUNTERS = ThreadLocal.withInitial(() -> new long[4]);
    private static final AtomicLong TOKENS = new AtomicLong();
    /** The innermost scope open on this thread. */
    private static final ThreadLocal<Scope> CURRENT = new ThreadLocal<>();
    /** Per thread, when the query phase running on it must stop collecting ({@link System#nanoTime}); 0 for never. */
    private static final ThreadLocal<long[]> DEADLINE = ThreadLocal.withInitial(() -> new long[1]);
    private static volatile boolean installed;
    /** The node's breakers, from the first request (for the global ordinals' fielddata charge). */
    private static volatile CircuitBreakerService breakers;
    /** What the global ordinals' bytes last charged the fielddata breaker; the watch thread only. */
    private static long fielddataCharged;
    private static volatile long limit;

    private NativeMemory() {}

    /** Registers the grant upcall, applies {@link #OFF_HEAP_LIMIT} and starts the cancel watch. */
    @SuppressWarnings("restricted") // the stub has MemoryUpcall's signature in memory.rs
    public static synchronized void install(Settings settings, long pageCacheBudget) {
        if (installed == false) {
            try {
                MethodHandle target = MethodHandles.lookup()
                    .findStatic(NativeMemory.class, "grant", MethodType.methodType(int.class, long.class, long.class));
                MemorySegment stub = Linker.nativeLinker()
                    .upcallStub(target, FunctionDescriptor.of(JAVA_INT, JAVA_LONG, JAVA_LONG), Arena.global());
                if (NativeLimits.memorySetUpcall(stub) != NativeBridge.OK) {
                    throw new IllegalStateException("accelerated-search: registering the memory upcall failed: " + NativeBridge.lastError());
                }
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
            Thread watch = new Thread(NativeMemory::watchCancels, "accelerated-search-memory-cancel");
            watch.setDaemon(true);
            watch.start();
            installed = true;
        }
        applyLimit(OFF_HEAP_LIMIT.get(settings), pageCacheBudget);
        // The native query caches take OpenSearch's own query cache budget: the sets they hold are
        // the ones IndicesQueryCache would hold on the heap for the same searches.
        long queryCache = org.opensearch.indices.IndicesQueryCache.INDICES_CACHE_QUERY_SIZE_SETTING.get(settings).getBytes();
        if (NativeLimits.queryCacheSetBudget(queryCache) != NativeBridge.OK) {
            throw new IllegalStateException("accelerated-search: cannot set the query cache budget: " + NativeBridge.lastError());
        }
    }

    /** Applies a value of {@link #OFF_HEAP_LIMIT}. */
    static void applyLimit(String value, long pageCacheBudget) {
        long total = totalMemory();
        long heap = Runtime.getRuntime().maxMemory();
        long bytes = parseLimit(value, total, heap, pageCacheBudget);
        limit = bytes;
        int rc = NativeLimits.memorySetProcessLimit(bytes);
        if (rc != NativeBridge.OK) {
            throw new IllegalStateException("accelerated-search: cannot set the off-heap limit (status " + rc + ")");
        }
        logger.info(
            "accelerated-search: off-heap limit {} (machine or container {}, heap {})",
            bytes == 0 ? "none" : new ByteSizeValue(bytes),
            new ByteSizeValue(total),
            new ByteSizeValue(heap)
        );
    }

    /** {@code value} of {@link #OFF_HEAP_LIMIT} in bytes, 0 for no bound. */
    static long parseLimit(String value, long total, long heap, long pageCacheBudget) {
        String v = value.trim();
        if (v.equals("auto")) {
            long left = total - heap - Math.max(0, pageCacheBudget);
            return Math.max(MIN_AUTO_LIMIT, left / 2);
        }
        if (v.equals("0") || v.equals("-1")) {
            return 0;
        }
        long bytes = ByteSizeValue.parseBytesSizeValue(v, OFF_HEAP_LIMIT.getKey()).getBytes();
        if (bytes < 0) {
            throw new IllegalArgumentException("[" + OFF_HEAP_LIMIT.getKey() + "] must be auto, 0 or a byte size, got [" + value + "]");
        }
        return bytes;
    }

    /** The machine's memory, or the container's limit when there is one (the JDK reads the cgroup). */
    @SuppressWarnings("removal")
    static long totalMemory() {
        try {
            // The JDK reads the cgroup's memory.max (and /proc files) for this; the plugin's own domain is on the stack
            // under the security manager, so the read runs privileged, with the grants in plugin-security.policy.
            return java.security.AccessController.doPrivileged((java.security.PrivilegedAction<Long>) () -> {
                if (ManagementFactory.getOperatingSystemMXBean() instanceof com.sun.management.OperatingSystemMXBean os) {
                    return os.getTotalMemorySize();
                }
                return Runtime.getRuntime().maxMemory() * 2;
            });
        } catch (SecurityException e) {
            return Runtime.getRuntime().maxMemory() * 2;
        }
    }

    /** The node's bound in bytes, 0 when there is none. */
    public static long limit() {
        return limit;
    }

    /**
     * The library's counters: bytes held, the most held, the bound, requests stopped by the request
     * breaker, requests stopped by the bound, requests cancelled mid-call, the query caches' bytes,
     * budget and evictions, decoded sort columns' bytes, and the global ordinals' bytes. Null when
     * unavailable.
     */
    public static long[] stats() {
        long[] out = new long[12];
        return NativeLimits.memoryStats(out) == NativeBridge.OK ? out : null;
    }

    /**
     * The query phase on this thread starts, with a {@code timeout} of {@code timeoutNanos} (0: none,
     * and 0 again when it ends): scopes opened in it stop their native collection at that deadline.
     */
    public static void queryStarted(long timeoutNanos) {
        DEADLINE.get()[0] = timeoutNanos <= 0 ? 0 : System.nanoTime() + timeoutNanos;
    }

    /** Opens a scope on this thread for {@code ctx}'s native calls; close it after them. */
    public static Scope open(SearchContext ctx, String label) {
        return begin(requestBreaker(ctx), ctx::isCancelled, label);
    }

    /**
     * Opens a scope on this thread for a request that has no search context (a SQL statement): its
     * native memory is charged to the request breaker of {@code service} (none when null), and it
     * stops at its next checkpoint once {@code cancelled} says so or the deadline set by {@link
     * #queryStarted} passes.
     */
    public static Scope open(CircuitBreakerService service, java.util.function.BooleanSupplier cancelled, String label) {
        CircuitBreaker breaker = null;
        if (service != null) {
            if (breakers == null) {
                breakers = service;
            }
            breaker = service.getBreaker(CircuitBreaker.REQUEST);
        }
        return begin(breaker, cancelled, label);
    }

    /** Remembers the node's breakers for requests that have no search context to show them. */
    static void rememberBreakers(CircuitBreakerService service) {
        if (service != null && breakers == null) {
            breakers = service;
        }
    }

    /** The node's breakers, once a request has shown them; null before. */
    public static CircuitBreakerService breakerService() {
        return breakers;
    }

    /** Live registrations, including a scope being opened or unwound. */
    static int activeScopes() {
        return OPEN.size();
    }

    private static Scope begin(CircuitBreaker breaker, java.util.function.BooleanSupplier cancelled, String label) {
        byte[] encoded = switch (label) {
            case "accelerated_search" -> SEARCH_LABEL;
            case "accelerated_fetch" -> FETCH_LABEL;
            default -> label.getBytes(StandardCharsets.UTF_8);
        };
        long token = TOKENS.incrementAndGet();
        Scope s = new Scope(token, cancelled, breaker, label);
        s.outer = CURRENT.get();
        CURRENT.set(s);
        try {
            OPEN.put(s.token, s);
            int rc = NativeLimits.memoryScopeBegin(token, 0, encoded);
            if (rc != NativeBridge.OK) {
                OPEN.remove(s.token);
                logger.warn("accelerated-search: cannot open a memory scope ({}): {}", rc, NativeBridge.lastError());
            } else {
                s.opened = true;
                s.registered = true;
                long deadline = DEADLINE.get()[0];
                if (deadline != 0) {
                    NativeLimits.memoryScopeSetDeadline(token, deadline - System.nanoTime());
                }
            }
            return s;
        } catch (RuntimeException | Error failure) {
            // No caller received this scope to close it. Unwind only a successful
            // native begin, otherwise ending it would pop the outer registration.
            try {
                s.close();
            } catch (RuntimeException | Error cleanup) {
                failure.addSuppressed(cleanup);
            }
            throw failure;
        }
    }

    /**
     * Throws what a native call's status {@code rc} means when the request's memory bound or a cancel
     * stopped it (see {@link Scope#stopped}); returns for any other status. Call it right after the
     * native call, on its thread, before anything else reads the last error.
     */
    public static void check(int rc) {
        if (rc != NativeBridge.MEMORY_LIMIT && rc != NativeBridge.CANCELLED) {
            return;
        }
        String message = NativeBridge.lastError();
        Scope s = CURRENT.get();
        RuntimeException e = s != null ? s.stopped(rc, message)
            : rc == NativeBridge.CANCELLED ? new TaskCancelledException("cancelled while a native call ran")
            : new CircuitBreakingException("[" + OFF_HEAP_LIMIT.getKey() + "] " + message, CircuitBreaker.Durability.TRANSIENT);
        throw e;
    }

    /**
     * Charges {@code bytes} the current scope's request copies onto the heap (a fetched document)
     * to its request breaker until the scope closes, throwing the breaker's exception when it
     * refuses them; no-op outside a scope.
     */
    public static void chargeHeap(long bytes) {
        Scope s = CURRENT.get();
        if (s == null || s.breaker == null || bytes <= 0) {
            return;
        }
        s.breaker.addEstimateBytesAndMaybeBreak(bytes, s.label);
        s.charged.addAndGet(bytes);
    }

    private static CircuitBreaker requestBreaker(SearchContext ctx) {
        try {
            CircuitBreakerService service = ctx.bigArrays().breakerService();
            if (service != null && breakers == null) {
                breakers = service;
            }
            return service == null ? null : service.getBreaker(CircuitBreaker.REQUEST);
        } catch (RuntimeException e) {
            return null;
        }
    }

    /**
     * The library asking for {@code bytes} more for the request {@code token}: charged to its
     * breaker, 0 when granted. Never throws, since an exception crossing an upcall ends the JVM.
     */
    private static int grant(long token, long bytes) {
        try {
            Scope s = OPEN.get(token);
            if (s == null || s.breaker == null) {
                return 0;
            }
            s.breaker.addEstimateBytesAndMaybeBreak(bytes, s.label);
            s.charged.addAndGet(bytes);
            return 0;
        } catch (CircuitBreakingException e) {
            Scope s = OPEN.get(token);
            if (s != null) {
                s.tripped = e;
            }
            return 1;
        } catch (Throwable t) {
            return 1;
        }
    }

    private static void watchCancels() {
        int polls = 0;
        while (true) {
            try {
                Thread.sleep(CANCEL_POLL_MILLIS);
                for (Scope s : OPEN.values()) {
                    try {
                        s.pollCancellation(NativeLimits::memoryScopeCancel);
                    } catch (RuntimeException e) {
                        logger.debug("accelerated-search: cancellation check failed", e);
                    }
                }
                if (++polls >= FIELD_DATA_POLLS) {
                    polls = 0;
                    syncFielddata();
                }
            } catch (InterruptedException e) {
                return;
            } catch (Throwable t) {
                logger.debug("accelerated-search: memory cancel watch", t);
            }
        }
    }

    /**
     * Brings the {@code fielddata} breaker to what the library's global ordinals hold now, as
     * OpenSearch charges it for the global ordinals it builds on the heap: they outlive the request
     * that built them, so the parent breaker counts them until the reader holding them closes. The
     * charge follows the library's count; it never refuses, since the ordinals are already built.
     */
    private static void syncFielddata() {
        CircuitBreakerService service = breakers;
        if (service == null) {
            return;
        }
        long[] s = stats();
        if (s == null) {
            return;
        }
        long now = Math.max(0, s[10]);
        long delta = now - fielddataCharged;
        if (delta != 0) {
            service.getBreaker(CircuitBreaker.FIELDDATA).addWithoutBreaking(delta);
            fielddataCharged = now;
        }
    }

    /** One request's native calls on one thread. */
    public static final class Scope implements AutoCloseable {
        // Use the same boxed map key at registration and removal.
        final Long token;
        final java.util.function.BooleanSupplier cancelled;
        final CircuitBreaker breaker;
        final String label;
        final AtomicLong charged = new AtomicLong();
        volatile CircuitBreakingException tripped;
        // OPEN must be visible to breaker upcalls during begin. Cancellation must wait
        // until the token actually exists in the native registry.
        volatile boolean registered;
        private boolean cancelSent;

        void pollCancellation(java.util.function.LongToIntFunction cancel) {
            if (registered && !cancelSent && cancelled.getAsBoolean()) {
                cancelSent = cancel.applyAsInt(token) == NativeBridge.OK;
            }
        }

        boolean opened;
        Scope outer;
        private boolean closed;
        private long peak;
        private boolean timedOut;

        Scope(long token, java.util.function.BooleanSupplier cancelled, CircuitBreaker breaker, String label) {
            this.token = token;
            this.cancelled = cancelled;
            this.breaker = breaker;
            this.label = label;
        }

        /** Whether the native calls stopped collecting at the query phase's deadline, once closed. */
        public boolean timedOut() {
            return timedOut;
        }

        /** The most the request's native calls held, once closed. */
        public long peak() {
            return peak;
        }

        /**
         * The exception to throw for a native call that returned {@code rc}: the request breaker's own
         * when it refused the request, one for the node bound, a cancellation; null for any other
         * status, which the caller handles as before.
         */
        public RuntimeException stopped(int rc, String message) {
            if (rc == NativeBridge.CANCELLED) {
                return new TaskCancelledException("cancelled while the " + label + " ran");
            }
            if (rc != NativeBridge.MEMORY_LIMIT) {
                return null;
            }
            CircuitBreakingException e = tripped;
            if (e != null) {
                return e;
            }
            return new CircuitBreakingException(
                "[" + OFF_HEAP_LIMIT.getKey() + "] " + message,
                0,
                limit,
                CircuitBreaker.Durability.TRANSIENT
            );
        }

        @Override
        public void close() {
            if (closed) {
                return;
            }
            closed = true;
            if (CURRENT.get() == this) {
                CURRENT.set(outer);
            }
            registered = false;
            try {
                if (opened) {
                    long[] out = END_COUNTERS.get();
                    if (NativeLimits.memoryScopeEnd(out) == NativeBridge.OK) {
                        peak = out[1];
                        timedOut = out[3] != 0;
                    }
                }
            } finally {
                OPEN.remove(token);
                long c = charged.getAndSet(0);
                if (c != 0 && breaker != null) {
                    breaker.addWithoutBreaking(-c);
                }
            }
        }
    }
}
