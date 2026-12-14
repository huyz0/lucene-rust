/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.util.ArrayList;
import java.util.List;

import org.lucenerust.opensearch.ml.MlCommons;
import org.lucenerust.opensearch.neural.HybridSearch;
import org.lucenerust.opensearch.neural.NeuralSearchSettings;
import org.lucenerust.opensearch.sparse.SparseShardsTransport;
import org.opensearch.common.settings.Settings;
import org.opensearch.threadpool.ExecutorBuilder;
import org.opensearch.threadpool.FixedExecutorBuilder;

/** Node worker pools for installed accelerated-search features. */
final class AcceleratedExecutors {
    private AcceleratedExecutors() {}

    static List<ExecutorBuilder<?>> builders(Settings settings, boolean arrow, boolean stockKnn, boolean stockMl) {
        List<ExecutorBuilder<?>> builders = new ArrayList<>();
        builders.add(HybridSearch.executorBuilder(settings));
        if (arrow) {
            // A zero-capacity OpenSearch queue rejects even idle worker reuse
            // once all core threads exist. Admission still caps outstanding leases.
            builders.add(new FixedExecutorBuilder(settings, AcceleratedArrow.POOL, 16, 16, AcceleratedArrow.POOL, false));
        }
        if (stockKnn == false) {
            builders.add(new FixedExecutorBuilder(settings, "training", 1, 1, "knn", false));
        }
        builders.add(
            new FixedExecutorBuilder(
                settings,
                SparseShardsTransport.THREAD_POOL,
                NeuralSearchSettings.SPARSE_ALGO_PARAM_INDEX_THREAD_QTY.getDefault(Settings.EMPTY),
                -1,
                SparseShardsTransport.THREAD_POOL,
                false
            )
        );
        if (stockMl == false) {
            builders.addAll(MlCommons.executorBuilders(settings));
        }
        return builders;
    }
}
