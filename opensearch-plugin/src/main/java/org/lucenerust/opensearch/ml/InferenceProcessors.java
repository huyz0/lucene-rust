/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BiConsumer;
import java.util.function.Supplier;

import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.common.xcontent.XContentType;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.core.xcontent.NamedXContentRegistry;
import org.opensearch.ingest.IngestDocument;
import org.opensearch.search.SearchHit;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.pipeline.AbstractProcessor;
import org.opensearch.search.pipeline.PipelineProcessingContext;
import org.opensearch.search.pipeline.Processor;
import org.opensearch.search.pipeline.SearchRequestProcessor;
import org.opensearch.search.pipeline.SearchResponseProcessor;

/** ML Commons inference adapters. All state that depends on a document or a query is per invocation. */
public final class InferenceProcessors {
    public static final String TYPE = InferenceMapping.TYPE;

    private InferenceProcessors() {}

    public static org.opensearch.ingest.Processor.Factory ingest() {
        return (factories, tag, description, config) -> new Ingest(tag, description, config);
    }

    public static Processor.Factory<SearchRequestProcessor> request(Supplier<NamedXContentRegistry> registry) {
        return (factories, tag, description, ignore, config, context) -> new Request(tag, description, ignore, config, registry);
    }

    public static Processor.Factory<SearchResponseProcessor> response() {
        return (factories, tag, description, ignore, config, context) -> new Response(tag, description, ignore, config);
    }

    private record Source(Map<String, Object> all) implements InferenceMapping.Input {
        @Override
        public Object get(String path, boolean optional) {
            return InferenceMapping.read(all, path, optional);
        }

        @Override
        public boolean exists(String path) {
            return get(path, true) != null;
        }
    }

    private static final class Ingest extends org.opensearch.ingest.AbstractProcessor {
        private final InferenceMapping mapping;

        Ingest(String tag, String description, Map<String, Object> config) {
            super(tag, description);
            mapping = new InferenceMapping(tag, config, InferenceMapping.Stage.INGEST);
        }

        @Override
        public String getType() {
            return TYPE;
        }

        @Override
        public IngestDocument execute(IngestDocument document) {
            throw new UnsupportedOperationException("ml_inference runs asynchronously");
        }

        @Override
        public void execute(IngestDocument document, BiConsumer<IngestDocument, Exception> handler) {
            Map<String, Object> values = new LinkedHashMap<>(document.getSourceAndMetadata());
            values.put(IngestDocument.INGEST_KEY, document.getIngestMetadata());
            mapping.infer(new Source(values), ActionListener.wrap(result -> {
                result.forEach(document::setFieldValue);
                handler.accept(document, null);
            }, e -> handler.accept(null, e)));
        }
    }

    private static Map<String, Object> source(SearchRequest request, PipelineProcessingContext context) {
        if (request.source() != null && request.source().ext() != null) {
            for (var ext : request.source().ext()) {
                if (ext instanceof InferenceExtension inference) inference.publish(context);
            }
        }
        return request.source() == null ? new LinkedHashMap<>()
            : MlCommons.parse(request.source().toString().getBytes(StandardCharsets.UTF_8));
    }

    @SuppressWarnings("unchecked")
    private static void write(Map<String, Object> target, String path, Object value) {
        String[] parts = path.replaceFirst("^\\$\\.", "").replaceAll("\\[(\\d+)]", ".$1").split("\\.");
        Object parent = target;
        for (int i = 0; i < parts.length - 1; i++) {
            if (parent instanceof List<?> list) {
                parent = list.get(Integer.parseInt(parts[i]));
            } else {
                parent = ((Map<String, Object>) parent).computeIfAbsent(parts[i], k -> new LinkedHashMap<>());
            }
        }
        String key = parts[parts.length - 1];
        if (parent instanceof List<?> list) {
            ((List<Object>) list).set(Integer.parseInt(key), value);
        } else {
            ((Map<String, Object>) parent).put(key, value);
        }
    }

    private static final class Request extends AbstractProcessor implements SearchRequestProcessor {
        private final InferenceMapping mapping;
        private final Supplier<NamedXContentRegistry> registry;

        Request(String tag, String description, boolean ignore, Map<String, Object> config, Supplier<NamedXContentRegistry> registry) {
            super(tag, description, ignore);
            this.registry = registry;
            mapping = new InferenceMapping(tag, config, InferenceMapping.Stage.REQUEST);
        }

        @Override
        public String getType() {
            return TYPE;
        }

        @Override
        public SearchRequest processRequest(SearchRequest request) {
            throw new UnsupportedOperationException("ml_inference runs asynchronously");
        }

        @Override
        public void processRequestAsync(SearchRequest request, PipelineProcessingContext context, ActionListener<SearchRequest> listener) {
            if (request.source() == null) {
                listener.onResponse(request);
                return;
            }
            Map<String, Object> input = source(request, context);
            mapping.infer(new Source(input), ActionListener.wrap(result -> {
                String json;
                if (mapping.queryTemplate == null) {
                    result.forEach((path, value) -> {
                        context.setAttribute(path, value);
                        write(input, path, value);
                    });
                    json = MlCommons.json(input);
                } else {
                    json = InferenceMapping.substitute(mapping.queryTemplate, result);
                }
                try (var parser = XContentType.JSON.xContent().createParser(registry.get(), null, json)) {
                    request.source(SearchSourceBuilder.fromXContent(parser));
                }
                listener.onResponse(request);
            }, listener::onFailure));
        }
    }

    private record Hits(List<Map<String, Object>> docs, Map<String, Object> request, boolean individual) implements InferenceMapping.Input {
        @Override
        public Object get(String path, boolean optional) {
            if (path.startsWith("$._request.")) path = path.substring(2);
            if (path.startsWith("_request.")) {
                return InferenceMapping.read(request, path.substring("_request.".length()), optional);
            }
            String field = path.startsWith("_source.") ? path.substring("_source.".length()) : path;
            if (individual) {
                return InferenceMapping.read(docs.getFirst(), field, optional);
            }
            return docs.stream().map(doc -> InferenceMapping.read(doc, field, optional)).toList();
        }

        @Override
        public Map<String, Object> all() {
            Map<String, Object> fields = new LinkedHashMap<>();
            for (var doc : docs) {
                doc.keySet().forEach(key -> fields.computeIfAbsent(key, k -> get(k, true)));
            }
            return fields;
        }

        @Override
        public boolean exists(String path) {
            return docs.stream().allMatch(doc -> InferenceMapping.read(doc, path, true) != null);
        }
    }

    private static final class Response extends AbstractProcessor implements SearchResponseProcessor {
        private final InferenceMapping mapping;

        Response(String tag, String description, boolean ignore, Map<String, Object> config) {
            super(tag, description, ignore);
            mapping = new InferenceMapping(tag, config, InferenceMapping.Stage.RESPONSE);
        }

        @Override
        public String getType() {
            return TYPE;
        }

        @Override
        public SearchResponse processResponse(SearchRequest request, SearchResponse response) {
            throw new UnsupportedOperationException("ml_inference runs asynchronously");
        }

        @Override
        public void processResponseAsync(SearchRequest request, SearchResponse response, PipelineProcessingContext context,
                                         ActionListener<SearchResponse> listener) {
            apply(source(request, context), response, 0, listener);
        }

        private void apply(Map<String, Object> request, SearchResponse response, int start, ActionListener<SearchResponse> listener) {
            SearchHit[] hits = response.getHits().getHits();
            if (start >= hits.length) {
                listener.onResponse(response);
                return;
            }
            int end = mapping.oneToOne ? start + 1 : hits.length;
            List<Map<String, Object>> docs = new ArrayList<>();
            for (int i = start; i < end; i++) {
                var data = hits[i].getSourceAsMap();
                docs.add(data == null ? new LinkedHashMap<>() : new LinkedHashMap<>(data));
            }
            mapping.infer(new Hits(docs, request, mapping.oneToOne), ActionListener.wrap(result -> {
                Map<String, Object> extras = new LinkedHashMap<>();
                result.entrySet().removeIf(entry -> {
                    if (!entry.getKey().startsWith(InferenceExtension.PREFIX)) return false;
                    extras.put(entry.getKey().substring(InferenceExtension.PREFIX.length()), entry.getValue());
                    return true;
                });
                for (int i = start; !result.isEmpty() && i < end; i++) {
                    Map<String, Object> doc = docs.get(i - start);
                    for (var entry : result.entrySet()) {
                        String key = entry.getKey();
                        if (mapping.override || InferenceMapping.read(doc, key, true) == null) {
                            Object value = entry.getValue();
                            if (!mapping.oneToOne && value instanceof List<?> list && list.size() == docs.size()) {
                                value = list.get(i - start);
                            }
                            write(doc, key, value);
                        }
                    }
                    hits[i].sourceRef(new BytesArray(MlCommons.json(doc)));
                }
                SearchResponse updated = extras.isEmpty() ? response : GenerativeSearchResponse.append(response, new InferenceExtension(extras));
                apply(request, updated, end, listener);
            }, listener::onFailure));
        }
    }
}
