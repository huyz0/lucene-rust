/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.rest;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;

import java.util.Map;
import java.util.concurrent.atomic.AtomicReference;

import org.junit.Test;
import org.opensearch.common.io.stream.BytesStreamOutput;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.util.concurrent.ThreadContext;
import org.opensearch.core.action.ActionListener;

public class KnnModelActionsTest {
    /** The names the security plugin's knn_read_access and knn_full_access roles grant. */
    @Test
    public void actionsCarryStockNames() {
        assertEquals("cluster:admin/knn_get_model_action", KnnModelActions.GET.name());
        assertEquals("cluster:admin/knn_delete_model_action", KnnModelActions.DELETE.name());
        assertEquals("cluster:admin/knn_search_model_action", KnnModelActions.SEARCH.name());
        assertEquals("cluster:admin/knn_training_job_router_action", KnnModelActions.TRAIN.name());
    }

    @Test
    public void modelIndexCallsRunWithoutTheCallerAndAnswerInTheCallersContext() {
        ThreadContext context = new ThreadContext(Settings.EMPTY);
        context.putTransient("_opendistro_security_user", "alice");
        AtomicReference<Object> during = new AtomicReference<>("unset");
        AtomicReference<Object> after = new AtomicReference<>();
        KnnModelActions.<String>system(context, listener -> {
            during.set(context.getTransient("_opendistro_security_user"));
            listener.onResponse("done");
        }, ActionListener.wrap(r -> after.set(context.getTransient("_opendistro_security_user")), e -> { throw new AssertionError(e); }));
        assertNull(during.get());
        assertEquals("alice", after.get());
        assertEquals("alice", context.getTransient("_opendistro_security_user"));
    }

    @Test
    public void requestsAndResponsesRoundTrip() throws Exception {
        var request = new KnnModelActions.ModelRequest("m1", Map.of("training_index", "train", "dimension", 4), "_local");
        try (BytesStreamOutput out = new BytesStreamOutput()) {
            request.writeTo(out);
            var copy = new KnnModelActions.ModelRequest(out.bytes().streamInput());
            assertEquals("m1", copy.id);
            assertEquals(request.body, copy.body);
            assertEquals("_local", copy.preference);
        }
        var response = new KnnModelActions.ModelResponse("m1", Map.of("state", "created"));
        try (BytesStreamOutput out = new BytesStreamOutput()) {
            response.writeTo(out);
            var copy = new KnnModelActions.ModelResponse(out.bytes().streamInput());
            assertEquals("m1", copy.id);
            assertEquals(response.source, copy.source);
        }
        try (BytesStreamOutput out = new BytesStreamOutput()) {
            new KnnModelActions.ModelRequest("m2", null, null).writeTo(out);
            var copy = new KnnModelActions.ModelRequest(out.bytes().streamInput());
            assertNull(copy.body);
            assertNull(copy.preference);
        }
    }
}
