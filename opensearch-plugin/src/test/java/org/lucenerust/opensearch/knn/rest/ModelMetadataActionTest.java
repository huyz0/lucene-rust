/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn.rest;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import org.junit.Test;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.core.rest.RestStatus;

public class ModelMetadataActionTest {
    @Test
    public void aRepeatedPublicationIsHarmless() {
        var publish = new ModelMetadataAction.Request("v", "training-a", "created-a");
        assertTrue(publish.shouldApply("training-a"));
        assertFalse(publish.shouldApply("created-a"));
    }

    @Test
    public void staleRequestsCannotOverwriteANewerGeneration() {
        for (var request : new ModelMetadataAction.Request[] {
            new ModelMetadataAction.Request("v", null, "training-a"),
            new ModelMetadataAction.Request("v", "training-a", "created-a"),
            new ModelMetadataAction.Request("v", "created-a", null)
        }) {
            try {
                request.shouldApply("training-b");
                fail("accepted a stale update");
            } catch (OpenSearchStatusException e) {
                assertEquals(RestStatus.CONFLICT, e.status());
            }
        }
    }
}
