/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.opensearch.action.search.SearchAction;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.TransportSearchAction;
import org.opensearch.common.inject.Inject;
import org.opensearch.common.settings.ClusterSettings;
import org.opensearch.common.util.concurrent.ThreadContext;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.common.breaker.CircuitBreakingException;
import org.opensearch.core.indices.breaker.CircuitBreakerService;
import org.opensearch.core.tasks.TaskCancelledException;
import org.opensearch.http.HttpChannel;
import org.opensearch.indices.IndicesService;
import org.opensearch.search.SearchService;
import org.opensearch.tasks.CancellableTask;
import org.opensearch.tasks.Task;
import org.opensearch.tasks.TaskAwareRequest;
import org.opensearch.tasks.TaskManager;
import org.opensearch.transport.TransportService;

/**
 * What a direct search keeps of the search action's safety: a cancellable search task (listed by {@code _tasks},
 * cancelled by {@code _tasks/_cancel}, by search backpressure, or when the client closes its connection), the request
 * circuit breaker for what the native calls and the fetched documents hold, and the cluster's search timeouts, which
 * a direct search does not implement and so leaves to the search action when either is set.
 */
final class DirectGuard {
    private static final Logger logger = LogManager.getLogger(DirectGuard.class);

    private static volatile TaskManager tasks;
    private static volatile CircuitBreakerService breakers;

    /** The tasks of each open HTTP connection, cancelled when it closes: one close listener per connection, not per request. */
    private static final Map<HttpChannel, Set<CancellableTask>> OPEN = new ConcurrentHashMap<>();

    private DirectGuard() {}

    static void install(TaskManager taskManager, CircuitBreakerService breakerService) {
        tasks = taskManager;
        breakers = breakerService;
        NativeMemory.rememberBreakers(breakerService);
    }

    /**
     * Whether the cluster sets {@code search.default_search_timeout} or {@code search.cancel_after_time_interval}: the
     * search action applies them and a direct search does not, so such a search is left to it.
     */
    static boolean clusterTimeouts(ClusterSettings settings) {
        return settings != null
            && (settings.get(SearchService.DEFAULT_SEARCH_TIMEOUT_SETTING).nanos() >= 0
                || settings.get(TransportSearchAction.SEARCH_CANCEL_AFTER_TIME_INTERVAL_SETTING).nanos() >= 0);
    }

    /**
     * Registers the search task for a direct REST search of {@code request} and cancels it if {@code channel} closes
     * first; null before the node has handed over its task manager. Unregister it with {@link #finish}.
     */
    static CancellableTask start(SearchRequest request, HttpChannel channel) {
        return start(SearchAction.NAME, request, channel);
    }

    /** {@link #start(SearchRequest, HttpChannel)} for another action whose request makes a cancellable task. */
    static CancellableTask start(String action, TaskAwareRequest request, HttpChannel channel) {
        TaskManager manager = tasks;
        if (manager == null) {
            return null;
        }
        CancellableTask task = (CancellableTask) manager.register("transport", action, request);
        try {
            if (channel != null) {
                Set<CancellableTask> open = OPEN.get(channel);
                if (open == null) {
                    Set<CancellableTask> fresh = ConcurrentHashMap.newKeySet();
                    open = OPEN.putIfAbsent(channel, fresh);
                    if (open == null) {
                        open = fresh;
                        // Outside the map's update: on a closed channel the listener runs at once.
                        channel.addCloseListener(ActionListener.wrap(() -> closed(channel)));
                    }
                }
                open.add(task);
                if (OPEN.get(channel) != open || channel.isOpen() == false) {
                    // The connection closed while this task joined it.
                    cancel(task);
                }
            }
        } catch (RuntimeException | Error e) {
            manager.unregister(task);
            throw e;
        }
        return task;
    }

    /**
     * Marks {@code task} as running on this thread, as the transport layer does for an action, so the node's task
     * resource tracking (and search backpressure, which reads it) sees its CPU and heap; close the result on the same
     * thread when it ends.
     */
    static ThreadContext.StoredContext running(CancellableTask task) {
        TaskManager manager = tasks;
        return task == null || manager == null ? () -> {} : manager.taskExecutionStarted(task);
    }

    /** Unregisters a task {@link #start} registered. */
    static void finish(CancellableTask task, HttpChannel channel) {
        if (task == null) {
            return;
        }
        if (channel != null) {
            Set<CancellableTask> open = OPEN.get(channel);
            if (open != null) {
                open.remove(task);
            }
        }
        tasks.unregister(task);
    }

    private static void closed(HttpChannel channel) {
        Set<CancellableTask> open = OPEN.remove(channel);
        if (open != null) {
            open.forEach(DirectGuard::cancel);
        }
    }

    private static void cancel(CancellableTask task) {
        try {
            tasks.cancel(task, "channel closed", () -> {});
        } catch (RuntimeException e) {
            logger.debug("accelerated-search: cannot cancel a direct search", e);
        }
    }

    /** Hands the node's task manager and breakers over; always bound, used only by direct search and direct SQL. */
    public static final class Holder {
        @Inject
        public Holder(TransportService transportService, IndicesService indicesService) {
            install(transportService.getTaskManager(), indicesService.getCircuitBreakerService());
        }
    }

    /**
     * Opens the native memory scope a direct search runs in, on this thread: what its native calls allocate and the
     * documents it copies are charged to the request breaker, and its native collection stops once {@code task} is
     * cancelled. Throws when the task is already cancelled.
     */
    static NativeMemory.Scope scope(Task task) {
        CancellableTask cancellable = task instanceof CancellableTask c ? c : null;
        if (cancellable != null && cancellable.isCancelled()) {
            throw new TaskCancelledException("cancelled");
        }
        return NativeMemory.open(breakers, cancellable == null ? () -> false : cancellable::isCancelled, "direct_search");
    }

    /**
     * The cancellation or breaker refusal in {@code e} or its causes, which the request fails with rather than running
     * again on the search action; null for anything else.
     */
    static RuntimeException stopped(Throwable e) {
        for (Throwable t = e; t != null; t = t.getCause() == t ? null : t.getCause()) {
            if (t instanceof TaskCancelledException || t instanceof CircuitBreakingException) {
                return (RuntimeException) t;
            }
        }
        return null;
    }
}
