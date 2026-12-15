/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.LongToIntFunction;
import org.apache.lucene.index.MultiReader;
import org.junit.Test;

import static org.junit.Assert.assertEquals;

public class NativeCancellationTest {
    @Test
    public void interruptedNestedWorkReleasesBothScopes() {
        NativeLibrary.load(java.nio.file.Path.of("."));
        int initial = NativeMemory.activeScopes();
        NativeMemory.Scope outer = NativeMemory.open(null, () -> false, "accelerated_search");
        try {
            assertEquals(initial + 1, NativeMemory.activeScopes());
            NativeMemory.Scope inner = NativeMemory.open(null, () -> true, "accelerated_fetch");
            try {
                assertEquals(initial + 2, NativeMemory.activeScopes());
                inner.pollCancellation(NativeLimits::memoryScopeCancel);
            } finally {
                inner.close();
                inner.close();
            }
            assertEquals(initial + 1, NativeMemory.activeScopes());
        } finally {
            outer.close();
        }
        assertEquals(initial, NativeMemory.activeScopes());
    }

    @Test
    public void cancelledPrefetchDoesNotReadOrAllocateForTheWindow() throws Exception {
        try (MultiReader reader = new MultiReader()) {
            NativeStoredFieldsReader.prefetch(reader, new int[0], 0, Integer.MAX_VALUE, () -> true);
            NativeStoredFieldsReader.prefetch(reader, new int[0], 0, 0, () -> false);
        }
    }

    @Test
    public void waitsForRegistrationRetriesFailureAndStopsAfterSuccess() {
        AtomicBoolean cancelled = new AtomicBoolean(true);
        AtomicInteger attempts = new AtomicInteger();
        NativeMemory.Scope scope = new NativeMemory.Scope(91L, cancelled::get, null, "test");
        LongToIntFunction send = token -> {
            assertEquals(91L, token);
            return attempts.incrementAndGet() == 1 ? -1 : NativeBridge.OK;
        };
        scope.pollCancellation(send);
        scope.registered = true;
        cancelled.set(false);
        scope.pollCancellation(send);
        assertEquals(0, attempts.get());
        cancelled.set(true);
        scope.pollCancellation(send);
        scope.pollCancellation(send);
        scope.pollCancellation(send);
        assertEquals(2, attempts.get());
    }
}
