/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;
import static org.junit.Assert.assertThrows;
import static org.junit.Assert.assertTrue;

import java.util.concurrent.atomic.AtomicInteger;
import org.junit.Test;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.core.rest.RestStatus;

public class MlLimitsTest {
    @Test
    public void scheduledFailureRecordsMatchStock() {
        var job = new java.util.LinkedHashMap<String, Object>();
        job.put("job_name", "fallback");
        assertNull(MlBatchFailure.prepare(job, "FAILED", null));
        job.put("dlq", java.util.Map.of("bucket", "test.bucket", "region", "us-east-1"));
        assertNull(MlBatchFailure.prepare(job, "RUNNING", null));
        assertNull(MlBatchFailure.prepare(job, "COMPLETED", null));
        assertNull(MlBatchFailure.prepare(job, "UNREACHABLE", null));
        var error = new IllegalArgumentException("provider unavailable");
        var lost = MlBatchFailure.prepare(job, "UNREACHABLE", error);
        assertEquals("Unable to reach the Job: fallback. Error Message: provider unavailable", lost.body());
        job.put("TransformJobName", "preferred");
        job.put("status", "Failed");
        assertEquals(new MlBatchFailure("test.bucket", "us-east-1", "preferred",
            "{job_name=fallback, TransformJobName=preferred, status=Failed}"), MlBatchFailure.prepare(job, "FAILED", null));
        assertTrue(job.containsKey("dlq"));
    }

    @Test
    public void modelTaskSlotsFollowChangedLimitsAndReleaseOnce() {
        var slots = new MlTaskActivity();
        assertTrue(slots.register("a", 1));
        org.junit.Assert.assertFalse(slots.register("b", 1));
        assertTrue(slots.register("b", 2));
        slots.finish("a");
        slots.finish("a");
        org.junit.Assert.assertFalse(slots.register("c", 1));
        slots.finish("b");
        assertTrue(slots.register("c", 1));
        slots.acquireDeployment(1);
        assertThrows(MlTaskActivity.MLLimitExceededException.class, () -> slots.acquireDeployment(1));
        slots.releaseDeployment();
        assertThrows(MlTaskActivity.MLLimitExceededException.class, () -> slots.acquireDeployment(0));
        slots.acquireDeployment(1);
        slots.releaseDeployment();
    }

    @Test
    public void emptyRemoteAndCoordinatorPayloadsRejectDuplicateDeployments() {
        for (byte[] payload : new byte[][] { new byte[0], "node".getBytes(java.nio.charset.StandardCharsets.UTF_8) }) {
            var loads = new LocalModels.Loads();
            var listener = org.opensearch.core.action.ActionListener.<Void>wrap(v -> {}, e -> org.junit.Assert.fail(e.toString()));
            boolean explicit = MlTaskActivity.explicitDeployment(payload);
            var owner = loads.begin("model", explicit, () -> true, listener);
            assertThrows(MlTaskActivity.MLLimitExceededException.class,
                () -> loads.begin("model", explicit, () -> true, listener));
            assertNull(loads.begin("model", MlTaskActivity.explicitDeployment(new byte[] { 1 }), () -> true, listener));
            owner.onResponse(null);
        }
    }

    @Test
    public void retryDuringNativeCleanupKeepsItsOwnCompletion() {
        var loads = new LocalModels.Loads();
        var slots = new MlTaskActivity();
        var events = new java.util.ArrayList<String>();
        slots.acquireDeployment(2);
        var first = loads.begin("model", true, () -> false, org.opensearch.core.action.ActionListener.wrap(
            ignored -> events.add("unexpected"), e -> events.add("abandoned")));
        var duplicate = assertThrows(MlTaskActivity.MLLimitExceededException.class,
            () -> loads.begin("model", true, () -> true, first));
        assertEquals("Duplicate deploy model task", duplicate.getMessage());
        var next = new java.util.concurrent.atomic.AtomicReference<org.opensearch.core.action.ActionListener<Void>>();
        var failure = assertThrows(IllegalStateException.class, () -> loads.checkCoordinator("model", () -> {
            // Synchronously inject the retry while the old handle is closing.
            slots.acquireDeployment(2);
            next.set(loads.begin("model", true, () -> true, org.opensearch.core.action.ActionListener.wrap(
                ignored -> events.add("retry"), e -> events.add("wrong failure"))));
        }));
        first.onFailure(failure);
        slots.releaseDeployment();
        assertEquals(java.util.List.of("abandoned"), events);
        org.junit.Assert.assertNull(loads.begin("model", false, () -> false, org.opensearch.core.action.ActionListener.wrap(
            ignored -> events.add("shared"), e -> events.add("wrong failure"))));
        loads.checkCoordinator("model", () -> org.junit.Assert.fail("live coordinator"));
        next.get().onResponse(null);
        slots.releaseDeployment();
        assertEquals(java.util.List.of("abandoned", "retry", "shared"), events);
    }

    @Test
    public void customModelIdsReserveChunksAndSystemNames() {
        for (String value : java.util.List.of("a", "ABC-42", "m".repeat(256), "x_1a")) {
            MlRegistrationWire.validateId(java.util.Map.of("model_id", value));
        }
        MlRegistrationWire.validateId(java.util.Map.of());
        for (String value : java.util.List.of("", "-a", "_foo", "m".repeat(257), "Metrics_Correlation", "a_0", "a/b")) {
            assertThrows(IllegalArgumentException.class, () -> MlRegistrationWire.validateId(java.util.Map.of("model_id", value)));
        }
    }

    @Test
    public void duplicateForwardDoesNotReleaseOrFailAnActiveRegistration() {
        var slots = new MlTaskActivity();
        var starts = new AtomicInteger();
        var replies = new AtomicInteger();
        var failures = new AtomicInteger();
        Runnable start = () -> {
            starts.incrementAndGet();
            assertTrue(slots.register("task", 1));
        };
        var reply = org.opensearch.core.action.ActionListener.<MlRegistrationWire.Result>wrap(
            ok -> replies.incrementAndGet(), error -> failures.incrementAndGet());
        MlRegistrationWire.claimListener(start, reply).onResponse(null);
        var shard = new org.opensearch.core.index.shard.ShardId("tasks", "test", 0);
        MlRegistrationWire.claimListener(start, reply).onFailure(
            new org.opensearch.index.engine.VersionConflictEngineException(shard, "task", "claimed"));
        assertEquals(1, starts.get());
        assertEquals(2, replies.get());
        assertEquals(0, failures.get());
        org.junit.Assert.assertFalse(slots.register("other", 1));
        slots.finish("task");
        assertTrue(slots.register("other", 1));
        MlRegistrationWire.claimListener(start, reply).onFailure(new IllegalStateException("write failed"));
        assertEquals(1, failures.get());
    }

    private static final long GB = 1L << 30;

    @Test
    public void heapAtThresholdOpensTheMemoryBreaker() {
        assertEquals(MlLimits.HEAP_OPEN, MlLimits.open(85, 100, 85, 0, GB, 90));
        assertNull(MlLimits.open(84, 100, 85, 0, GB, 90));
    }

    @Test
    public void nativeAnonymousMemoryOpensItsOwnBreaker() {
        assertEquals(MlLimits.NATIVE_OPEN, MlLimits.open(0, 100, 85, 90, 100, 90));
        assertNull(MlLimits.open(0, 100, 85, 89, 100, 90));
    }

    @Test
    public void aThresholdOf100NeverOpensAndUnreadableNativeMemoryNeverOpens() {
        assertNull(MlLimits.open(100, 100, 100, GB, GB, 100));
        assertNull(MlLimits.open(0, 100, 85, -1, GB, 90));
        assertNull(MlLimits.open(0, 100, 85, GB, -1, 90));
    }

    @Test
    public void anAnswerCostsHeapPerFloat() {
        assertEquals(20_000L * 384 * MlLimits.HEAP_PER_FLOAT, MlLimits.answerHeap(20_000, 384));
        assertEquals(0, MlLimits.answerHeap(0, 384));
        assertEquals(0, MlLimits.answerHeap(10, -1));
    }

    @Test
    public void theModelCountRefusesTheOneOverTheLimitWith429() {
        AtomicInteger trips = new AtomicInteger();
        MlLimits limits = new MlLimits(() -> 100, () -> 100, () -> 2, trips, () -> 0, () -> 0);
        limits.checkModelCount(false, 1);
        OpenSearchStatusException e = assertThrows(OpenSearchStatusException.class, () -> limits.checkModelCount(false, 2));
        assertEquals(RestStatus.TOO_MANY_REQUESTS, e.status());
        assertTrue(e.getMessage().contains("local"));
        assertEquals(1, trips.get());
        assertTrue(assertThrows(OpenSearchStatusException.class, () -> limits.checkModelCount(true, 5)).getMessage().contains("remote"));
    }

    @Test
    public void diskThresholdIsDynamicAndEqualityIsAllowed() {
        AtomicInteger trips = new AtomicInteger();
        AtomicInteger threshold = new AtomicInteger(42);
        MlLimits limits = new MlLimits(() -> 100, () -> 100, () -> 10, trips, threshold::get, () -> 42);
        limits.checkBreakers();
        threshold.incrementAndGet();
        var error = assertThrows(org.opensearch.core.common.breaker.CircuitBreakingException.class, limits::checkBreakers);
        assertEquals(MlLimits.DISK_OPEN, error.getMessage());
        assertEquals(RestStatus.TOO_MANY_REQUESTS, error.status());
        threshold.set(0);
        limits.checkBreakers();
        assertEquals(1, trips.get());
    }

    @Test
    public void aHugeAnswerOpensTheBreakerBeforeItIsBuilt() {
        AtomicInteger trips = new AtomicInteger();
        MlLimits limits = new MlLimits(() -> 1, () -> 100, () -> 10, trips, () -> 0, () -> 0);
        OpenSearchStatusException e = assertThrows(OpenSearchStatusException.class, () -> limits.checkBreakers(Long.MAX_VALUE / 2));
        assertEquals(MlLimits.HEAP_OPEN, e.getMessage());
        assertEquals(1, trips.get());
    }
}
