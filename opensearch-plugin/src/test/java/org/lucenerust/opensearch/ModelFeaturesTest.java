/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.ArrayList;
import java.util.List;

import org.junit.Test;
import org.opensearch.action.ActionRequest;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.plugins.ActionPlugin.ActionHandler;
import org.opensearch.rest.RestHandler;

import static org.junit.Assert.*;

public class ModelFeaturesTest {
    private record Counts(int actions, int endpoints, int indices) {}

    private static Counts registrations(boolean stockKnn, boolean stockMl) {
        ModelFeatures features = new ModelFeatures(stockKnn, stockMl);
        List<ActionHandler<? extends ActionRequest, ? extends ActionResponse>> actions = new ArrayList<>();
        List<RestHandler> handlers = new ArrayList<>();
        features.addActions(actions);
        features.addRestHandlers(handlers, () -> null, null);
        assertEquals(stockKnn, features.knnSettings().isEmpty());
        assertEquals(stockMl, features.mlSettings().isEmpty());
        var names = actions.stream().map(handler -> handler.getAction().name()).toList();
        var routes = handlers.stream().flatMap(handler -> handler.routes().stream()).map(RestHandler.Route::getPath).toList();
        var indices = features.systemIndices().stream().map(index -> index.getIndexPattern()).toList();
        assertEquals(!stockKnn, names.contains("cluster:admin/knn_get_model_action"));
        assertEquals(!stockKnn, routes.contains("/_plugins/_knn/stats/"));
        assertEquals(!stockKnn, indices.contains(".opensearch-knn-models"));
        assertEquals(!stockMl, names.contains("cluster:admin/opensearch/ml/models/get"));
        assertEquals(!stockMl, routes.contains("/_plugins/_ml/models/{model_id}"));
        assertEquals(!stockMl, indices.contains(".plugins-ml-model"));
        return new Counts(actions.size(), handlers.size(), features.systemIndices().size());
    }

    @Test
    public void eachStockPluginSuppressesOnlyItsOwnRegistrations() {
        assertEquals(new Counts(0, 0, 0), registrations(true, true));
        Counts knn = registrations(false, true);
        Counts ml = registrations(true, false);
        for (Counts feature : List.of(knn, ml)) {
            assertTrue(feature.actions() > 0 && feature.endpoints() > 0 && feature.indices() > 0);
        }
        assertEquals(new Counts(knn.actions() + ml.actions(), knn.endpoints() + ml.endpoints(),
            knn.indices() + ml.indices()), registrations(false, false));
    }
}
