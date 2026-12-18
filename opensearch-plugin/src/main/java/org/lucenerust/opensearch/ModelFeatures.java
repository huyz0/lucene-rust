/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.Collection;
import java.util.List;
import java.util.function.Supplier;

import org.lucenerust.opensearch.knn.KnnSettings;
import org.lucenerust.opensearch.knn.rest.KnnModelActions;
import org.lucenerust.opensearch.knn.rest.KnnModelHandlers;
import org.lucenerust.opensearch.knn.rest.KnnRestHandlers;
import org.lucenerust.opensearch.ml.MlActions;
import org.lucenerust.opensearch.ml.MlIndices;
import org.lucenerust.opensearch.ml.MlRestHandlers;
import org.lucenerust.opensearch.ml.MlSettings;
import org.opensearch.action.ActionRequest;
import org.opensearch.cluster.metadata.IndexNameExpressionResolver;
import org.opensearch.cluster.service.ClusterService;
import org.opensearch.common.settings.Setting;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.indices.SystemIndexDescriptor;
import org.opensearch.plugins.ActionPlugin.ActionHandler;
import org.opensearch.rest.RestHandler;

/** Keep k-NN and ML registrations consistent when either stock plugin owns its endpoints and indices. */
record ModelFeatures(boolean stockKnn, boolean stockMl) {
    Collection<Setting<?>> knnSettings() {
        return stockKnn ? List.of() : KnnSettings.settings();
    }

    Collection<Setting<?>> mlSettings() {
        return stockMl ? List.of() : MlSettings.all();
    }

    void addRestHandlers(List<RestHandler> handlers, Supplier<ClusterService> cluster, IndexNameExpressionResolver resolver) {
        if (stockKnn == false) {
            handlers.addAll(KnnRestHandlers.all(cluster, resolver));
            handlers.addAll(KnnModelHandlers.all(cluster));
        }
        if (stockMl == false) {
            handlers.addAll(MlRestHandlers.all());
        }
    }

    void addActions(List<ActionHandler<? extends ActionRequest, ? extends ActionResponse>> actions) {
        if (stockKnn == false) {
            KnnRestHandlers.register(actions);
        }
        if (stockMl == false) {
            actions.addAll(MlActions.handlers());
        }
    }

    Collection<SystemIndexDescriptor> systemIndices() {
        return KnnModelActions.withModelIndex(stockMl ? List.of() : MlIndices.descriptors(), stockKnn);
    }
}
