/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.neural;

import java.util.Map;
import java.util.HashMap;
import java.util.function.Supplier;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.search.pipeline.SearchRequestProcessor;
import org.lucenerust.opensearch.ml.InferenceProcessors;
import org.lucenerust.opensearch.ml.RagProcessors;
import org.lucenerust.opensearch.ml.AgentSearchClient;
import org.lucenerust.opensearch.neural.processor.AgenticQueryTranslatorProcessor;
import org.lucenerust.opensearch.neural.processor.NeuralQueryEnricherProcessor;
import org.lucenerust.opensearch.neural.processor.NeuralSparseTwoPhaseProcessor;
import org.opensearch.ingest.Processor;
import org.lucenerust.opensearch.neural.ml.MLCommonsClientAccessor;
import org.lucenerust.opensearch.neural.processor.SparseEncodingProcessor;
import org.lucenerust.opensearch.neural.processor.TextChunkingProcessor;
import org.lucenerust.opensearch.neural.processor.TextEmbeddingProcessor;
import org.lucenerust.opensearch.neural.processor.TextImageEmbeddingProcessor;
import org.lucenerust.opensearch.neural.processor.factory.SparseEncodingProcessorFactory;
import org.lucenerust.opensearch.neural.processor.factory.TextChunkingProcessorFactory;
import org.lucenerust.opensearch.neural.processor.factory.TextEmbeddingProcessorFactory;
import org.lucenerust.opensearch.neural.processor.factory.TextImageEmbeddingProcessorFactory;

/** The pipeline factories that share the node's ML client. */
public final class NeuralProcessors {
    private NeuralProcessors() {}

    public static Map<String, Processor.Factory> factories(Processor.Parameters parameters, MLCommonsClientAccessor accessor) {
        org.opensearch.cluster.service.ClusterService cs = parameters.ingestService.getClusterService();
        return Map.of(
            TextEmbeddingProcessor.TYPE,
            new TextEmbeddingProcessorFactory(parameters.client, accessor, parameters.env, cs),
            SparseEncodingProcessor.TYPE,
            new SparseEncodingProcessorFactory(parameters.client, accessor, parameters.env, cs),
            TextImageEmbeddingProcessor.TYPE,
            new TextImageEmbeddingProcessorFactory(parameters.client, accessor, parameters.env, cs),
            TextChunkingProcessor.TYPE,
            new TextChunkingProcessorFactory(parameters.env, cs, parameters.analysisRegistry)
        );
    }

    public static Map<String, org.opensearch.search.pipeline.Processor.Factory<SearchRequestProcessor>> requests(
        boolean stockMl, Supplier<NamedXContentRegistry> registry
    ) {
        Map<String, org.opensearch.search.pipeline.Processor.Factory<SearchRequestProcessor>> processors = new HashMap<>();
        processors.put(NeuralQueryEnricherProcessor.TYPE, new NeuralQueryEnricherProcessor.Factory());
        processors.put(NeuralSparseTwoPhaseProcessor.TYPE, new NeuralSparseTwoPhaseProcessor.Factory());
        processors.put(AgenticQueryTranslatorProcessor.TYPE, new AgenticQueryTranslatorProcessor.Factory(new AgentSearchClient(), registry));
        if (!stockMl) {
            processors.put(InferenceProcessors.TYPE, InferenceProcessors.request(registry));
            processors.put(RagProcessors.REQUEST, RagProcessors.request());
        }
        return processors;
    }
}
