/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.util.Map;
import org.lucenerust.opensearch.knn.search.processor.mmr.MMRRerankProcessor;
import org.lucenerust.opensearch.neural.highlight.SemanticHighlighter;
import org.lucenerust.opensearch.neural.highlight.SemanticHighlightingConstants;
import org.lucenerust.opensearch.neural.highlight.batch.processor.SemanticHighlightingFactory;
import org.lucenerust.opensearch.neural.highlight.single.SemanticHighlighterEngine;
import org.lucenerust.opensearch.neural.highlight.single.extractor.QueryTextExtractorRegistry;
import org.lucenerust.opensearch.neural.ml.MLCommonsClientAccessor;
import org.opensearch.common.settings.Settings;
import org.opensearch.search.fetch.subphase.highlight.Highlighter;
import org.opensearch.search.pipeline.SearchResponseProcessor;
import org.opensearch.search.pipeline.SystemGeneratedProcessor.SystemGeneratedFactory;

/** Register the fetch-phase highlighters and their coordinating response processors. */
final class SearchHighlighters {
    private SearchHighlighters() {}

    static Map<String, Highlighter> highlighters(NativeReaders readers, SearchStats stats, Settings nodeSettings, MLCommonsClientAccessor ml) {
        var semantic = new SemanticHighlighter();
        semantic.initialize(SemanticHighlighterEngine.builder()
            .mlCommonsClient(ml)
            .queryTextExtractorRegistry(new QueryTextExtractorRegistry())
            .build());
        return Map.of(
            SemanticHighlightingConstants.HIGHLIGHTER_TYPE, semantic,
            org.lucenerust.opensearch.highlight.NativeUnifiedHighlighter.NAME,
            new org.lucenerust.opensearch.highlight.NativeUnifiedHighlighter(readers, stats),
            org.lucenerust.opensearch.highlight.NativePlainHighlighter.NAME,
            new org.lucenerust.opensearch.highlight.NativePlainHighlighter(stats),
            org.lucenerust.opensearch.highlight.NativeFvhHighlighter.NAME,
            new org.lucenerust.opensearch.highlight.NativeFvhHighlighter(nodeSettings, readers, stats)
        );
    }

    static Map<String, SystemGeneratedFactory<SearchResponseProcessor>> processors(boolean stockKnn, MLCommonsClientAccessor ml) {
        var semantic = new SemanticHighlightingFactory(ml);
        return stockKnn ? Map.of(SemanticHighlightingConstants.SYSTEM_FACTORY_TYPE, semantic) : Map.of(
            SemanticHighlightingConstants.SYSTEM_FACTORY_TYPE, semantic,
            MMRRerankProcessor.MMRRerankProcessorFactory.TYPE, new MMRRerankProcessor.MMRRerankProcessorFactory()
        );
    }
}
