/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Collectors;

import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.core.action.ActionListener;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.search.SearchHit;
import org.opensearch.search.aggregations.Aggregation;
import org.opensearch.search.aggregations.AggregationBuilders;
import org.opensearch.search.aggregations.AggregatorFactories;
import org.opensearch.search.aggregations.bucket.filter.FiltersAggregationBuilder;
import org.opensearch.search.aggregations.bucket.filter.FiltersAggregator.KeyedFilter;
import org.opensearch.search.aggregations.bucket.filter.InternalFilters;
import org.opensearch.search.aggregations.bucket.sampler.InternalSampler;
import org.opensearch.search.aggregations.bucket.sampler.SamplerAggregationBuilder;
import org.opensearch.search.aggregations.bucket.terms.TermsAggregationBuilder;
import org.opensearch.search.aggregations.metrics.CardinalityAggregationBuilder;
import org.opensearch.search.aggregations.metrics.InternalTopHits;
import org.opensearch.search.aggregations.metrics.MaxAggregationBuilder;
import org.opensearch.search.aggregations.metrics.MinAggregationBuilder;
import org.opensearch.search.aggregations.metrics.TopHitsAggregationBuilder;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.search.sort.SortOrder;

// Adapted from OpenSearch ML Commons 3.9.0.0 indexInsight tasks (Apache-2.0).
@SuppressWarnings("unchecked")
final class MlInsightData {
    private static final org.apache.logging.log4j.Logger log = org.apache.logging.log4j.LogManager.getLogger(MlInsightData.class);
    private final String sourceIndex;
    private final MlCommons ml;

    private final List<String> chain;

    MlInsightData(String sourceIndex, MlCommons ml, List<String> chain) {
        this.chain = chain;
        this.sourceIndex = sourceIndex;
        this.ml = ml;
    }

    private static final int TERM_SIZE = 5;
    private static final List<String> PREFIXES = List.of("unique_terms_", "unique_count_", "max_value_", "min_value_");
    private static final List<String> UNIQUE_TERMS_LIST = List.of("text", "keyword", "integer", "long", "short");
    private static final List<String> MIN_MAX_LIST = List.of("integer", "long", "float", "double", "short", "date");
    private static final Double HIGH_PRIORITY_COLUMN_THRESHOLD = 0.001;
    private static final int SAMPLE_NUMBER = 100000;
    private static final String PARSE_COLUMN_NAME_PATTERN = "<column_name>(.*?)</column_name>";
    private static final int FILTER_LLM_NUMBERS = 30;
    public static final String NOT_NULL_KEYWORD = "not_null";
    public static final String IMPORTANT_COLUMN_KEYWORD = "important_column_and_distribution";
    public static final String EXAMPLE_DOC_KEYWORD = "example_docs";

    private static final String UNIQUE_TERM_PREFIX = "unique_terms_";
    private static final String MAX_VALUE_PREFIX = "max_value_";
    private static final String MIN_VALUE_PREFIX = "min_value_";
    private static final String UNIQUE_COUNT_PREFIX = "unique_count_";

    private static final String PROMPT_TEMPLATE = """
        Now I will give you the sample examples and some field's data distribution of one Opensearch index.
        You should help me filter at most %s important columns.
        For logs/trace/metric related indices, make sure you contain error/http response/time/latency/metric related columns.
        You should contain your response column name inside tag <column_name></column_name>
        Here is the information of sample examples and some field's data distribution.

        IndexName: %s
        detailed information: %s
        """;

    protected static void extractFieldNamesTypes(
        Map<String, Object> mappingSource,
        Map<String, String> fieldsToType,
        String prefix,
        boolean includeFields
    ) {
        if (prefix.length() > 0) {
            prefix += ".";
        }

        for (Map.Entry<String, Object> entry : mappingSource.entrySet()) {
            String n = entry.getKey();
            Object v = entry.getValue();

            if (v instanceof Map) {
                Map<String, Object> vMap = (Map<String, Object>) v;
                if (vMap.containsKey("type")) {
                    String fieldType = (String) vMap.getOrDefault("type", "");
                    // no need to extract alias into the result, and for object field, extract the subfields only
                    if (!fieldType.equals("alias") && !fieldType.equals("object")) {
                        fieldsToType.put(prefix + n, fieldType);
                    }
                }
                if (vMap.containsKey("properties")) {
                    extractFieldNamesTypes((Map<String, Object>) vMap.get("properties"), fieldsToType, prefix + n, includeFields);
                }
                if (includeFields && vMap.containsKey("fields")) {
                    extractFieldNamesTypes((Map<String, Object>) vMap.get("fields"), fieldsToType, prefix + n, true);
                }
            }
        }
    }
    private SearchSourceBuilder buildQuery(Map<String, String> fields) {
        AggregatorFactories.Builder subAggs = new AggregatorFactories.Builder();

        for (Map.Entry<String, String> field : fields.entrySet()) {
            String name = field.getKey();
            String type = field.getValue();
            String fieldUsed = name;

            if ("text".equals(type)) {
                fieldUsed = name + ".keyword";
            }

            if (UNIQUE_TERMS_LIST.contains(type)) {
                TermsAggregationBuilder termsAgg = AggregationBuilders.terms(UNIQUE_TERM_PREFIX + name).field(fieldUsed).size(TERM_SIZE);

                CardinalityAggregationBuilder countAgg = AggregationBuilders.cardinality(UNIQUE_COUNT_PREFIX + name).field(fieldUsed);

                subAggs.addAggregator(termsAgg);
                subAggs.addAggregator(countAgg);
            }
            if (MIN_MAX_LIST.contains(type)) {
                MinAggregationBuilder minAgg = AggregationBuilders.min(MIN_VALUE_PREFIX + name).field(fieldUsed);
                MaxAggregationBuilder maxAgg = AggregationBuilders.max(MAX_VALUE_PREFIX + name).field(fieldUsed);

                subAggs.addAggregator(minAgg);
                subAggs.addAggregator(maxAgg);
            }
        }

        // Add top hits example_docs
        TopHitsAggregationBuilder topHitsAgg = AggregationBuilders.topHits(EXAMPLE_DOC_KEYWORD).size(3);
        subAggs.addAggregator(topHitsAgg);

        // Add not none count
        List<KeyedFilter> keyedFilters = new ArrayList<>();
        for (String fieldName : fields.keySet()) {
            keyedFilters.add(new KeyedFilter(fieldName + "_" + NOT_NULL_KEYWORD, QueryBuilders.existsQuery(fieldName)));
        }
        FiltersAggregationBuilder nonNullAgg = AggregationBuilders.filters(NOT_NULL_KEYWORD, keyedFilters.toArray(new KeyedFilter[0]));
        subAggs.addAggregator(nonNullAgg);

        // Wrap everything in a Sampler aggregation
        SamplerAggregationBuilder samplerAgg = AggregationBuilders.sampler("sample").shardSize(SAMPLE_NUMBER).subAggregations(subAggs);

        // Build search source
        SearchSourceBuilder sourceBuilder = new SearchSourceBuilder()
            .query(QueryBuilders.matchAllQuery())
            .sort("_doc", SortOrder.DESC)
            .size(0)
            .aggregation(samplerAgg);

        return sourceBuilder;
    }

    private String generateFilterColumnPrompt(Map<String, Object> parsedResult) {
        return String.format(PROMPT_TEMPLATE, FILTER_LLM_NUMBERS, sourceIndex, MlAgentRunner.gson(parsedResult));
    }

    List<Map<String, Object>> filterSampleColumns(List<Map<String, Object>> originalDocs, List<String> targetColumns) {
        if (targetColumns.isEmpty()) {
            return originalDocs;
        }
        List<Map<String, Object>> results = new ArrayList<>();
        for (Map<String, Object> originalDoc : originalDocs) {
            results.add(constructFilterMap("", originalDoc, targetColumns));
        }
        return results;
    }

    private Map<String, Object> constructFilterMap(String prefix, Map<String, Object> currentNode, List<String> targetColumns) {
        Map<String, Object> filterResult = new HashMap<>();
        for (Map.Entry<String, Object> entry : currentNode.entrySet()) {
            String currentKey = prefix.isEmpty() ? entry.getKey() : prefix + "." + entry.getKey();
            Object currentValue = entry.getValue();
            if (targetColumns.contains(currentKey)) {
                filterResult.put(entry.getKey(), currentValue);
            } else if (currentValue instanceof Map) {
                Map<String, Object> tmpNode = constructFilterMap(currentKey, (Map<String, Object>) currentValue, targetColumns);
                if (!tmpNode.isEmpty()) {
                    filterResult.put(entry.getKey(), tmpNode);
                }
            } else if (currentValue instanceof List) {
                List<?> list = (List<?>) currentValue;
                if (!list.isEmpty() && list.get(0) instanceof Map) {
                    List<Map<String, Object>> newList = new ArrayList<>();
                    for (Object item : list) {
                        Map<String, Object> tmpNode = constructFilterMap(currentKey, (Map<String, Object>) item, targetColumns);
                        if (!tmpNode.isEmpty()) {
                            newList.add(tmpNode);
                        }
                    }
                    if (!newList.isEmpty()) {
                        filterResult.put(entry.getKey(), newList);
                    }
                }
            }
        }
        return filterResult;
    }

    private List<String> parseLLMFilteredResult(String LLMResponse) {
        try {
            Pattern pattern = Pattern.compile(PARSE_COLUMN_NAME_PATTERN);
            Matcher matcher = pattern.matcher(LLMResponse);
            List<String> columns = new ArrayList<>();
            while (matcher.find()) {
                columns.add(matcher.group(1).trim());
            }
            return columns;
        } catch (Exception e) {
            throw new IllegalArgumentException("fail to parse LLM response");
        }
    }

    // Stock reads aggregation JSON as untyped Gson values. Sample documents keep their original numeric types.
    private static Object aggregateValue(Object value) {
        return value instanceof Number n ? n.doubleValue() : value;
    }

    private Map<String, Object> parseSearchResult(
        Map<String, String> allFieldsToType,
        Set<String> filteredNames,
        SearchResponse searchResponse
    ) {
        Map<String, Aggregation> aggregationMap = ((InternalSampler) searchResponse.getAggregations().getAsMap().get("sample"))
            .getAggregations()
            .getAsMap();
        Map<String, Object> result = new LinkedHashMap<>();
        Map<String, Object> finalResult = new LinkedHashMap<>();
        List<Object> exampleDocs = null;
        for (Map.Entry<String, Aggregation> entry : aggregationMap.entrySet()) {
            String key = entry.getKey();
            Aggregation aggregation = entry.getValue();
            if (key.equals(EXAMPLE_DOC_KEYWORD)) {
                SearchHit[] hits = ((InternalTopHits) aggregation).getHits().getHits();
                exampleDocs = new ArrayList<>(hits.length);
                for (SearchHit hit : hits) {
                    exampleDocs.add(hit.getSourceAsMap());
                }
            } else {
                for (String prefix : PREFIXES) {
                    if (key.startsWith(prefix)) {
                        String targetField = key.substring(prefix.length());
                        if (!filteredNames.contains(targetField)) {
                            continue;
                        }
                        String aggregationType = key.substring(0, prefix.length() - 1);
                        Map<String, Object> aggregationResult = (Map<String, Object>) MlAgentRunner.json(aggregation.toString());
                        Object targetValue;
                        try {
                            if (prefix.equals(UNIQUE_TERM_PREFIX)) {
                                // assuming result.get(key) is a Map containing "buckets" -> List<Map<String, Object>>
                                Map<String, Object> aggResult = (Map<String, Object>) aggregationResult.get(key);
                                List<Map<String, Object>> buckets = aggResult != null
                                    ? (List<Map<String, Object>>) aggResult.get("buckets")
                                    : null;
                                if (buckets == null) {
                                    continue;
                                }

                                targetValue = buckets.stream().filter(bucket -> bucket != null).map(bucket -> aggregateValue(bucket.get("key"))).toList();
                            } else {
                                Map<String, Object> aggResult = (Map<String, Object>) aggregationResult.get(key);
                                if (aggResult.containsKey("value_as_string")) {
                                    targetValue = aggResult.get("value_as_string");
                                } else {
                                    targetValue = aggregateValue(aggResult.get("value"));
                                }
                            }
                            result.computeIfAbsent(targetField, k -> new HashMap<>(Map.of("type", allFieldsToType.get(targetField))));
                            ((Map<String, Object>) result.get(targetField)).put(aggregationType, targetValue);
                            break;
                        } catch (Exception e) {
                            log
                                .error(
                                    "Failed to parse aggregation result from DSL in statistical index insight for index name: {}",
                                    sourceIndex,
                                    e
                                );
                        }
                    }
                }
            }
        }
        if (exampleDocs != null) {
            finalResult.put(EXAMPLE_DOC_KEYWORD, exampleDocs);
        }
        finalResult.put(IMPORTANT_COLUMN_KEYWORD, result);
        return finalResult;
    }

    private Set<String> filterColumns(Map<String, String> allFieldsToType, SearchResponse searchResponse) {
        InternalSampler sampleAggregation = ((InternalSampler) searchResponse.getAggregations().getAsMap().get("sample"));
        Map<String, Aggregation> aggregationMap = sampleAggregation.getAggregations().getAsMap();
        long totalDocCount = sampleAggregation.getDocCount();
        Set<String> filteredNames = new HashSet<>();
        InternalFilters aggregation = (InternalFilters) aggregationMap.get(NOT_NULL_KEYWORD);
        for (InternalFilters.InternalBucket bucket : aggregation.getBuckets()) {
            String targetField = bucket.getKey();
            targetField = targetField.substring(0, targetField.length() - 1 - NOT_NULL_KEYWORD.length());
            long docCount = bucket.getDocCount();
            if (docCount > HIGH_PRIORITY_COLUMN_THRESHOLD * totalDocCount && allFieldsToType.containsKey(targetField)) {
                filteredNames.add(targetField);
            }
        }
        return filteredNames;
    }
    private String generateBatchPrompt(List<String> batchFields, Map<String, Object> statisticalContentMap) {
        StringBuilder prompt = new StringBuilder();
        prompt.append("Please analyze the following OpenSearch index fields and provide descriptions:\\n\\n");
        prompt.append("Index Name: ").append(sourceIndex).append("\\n\\n");

        prompt.append("Fields to describe:\\n");
        for (String field : batchFields) {
            prompt.append("- ").append(field).append("\\n");
        }
        prompt.append("\\n");
        // Filter statistical data based on current batch fields
        Map<String, Object> relevantStatisticalData = extractRelevantStatisticalData(statisticalContentMap, batchFields);
        if (!relevantStatisticalData.isEmpty()) {
            if (relevantStatisticalData.containsKey(IMPORTANT_COLUMN_KEYWORD)) {
                prompt.append("Some Field Distribution:\\n").append(relevantStatisticalData.get(IMPORTANT_COLUMN_KEYWORD)).append("\\n\\n");
            }
            if (relevantStatisticalData.containsKey(EXAMPLE_DOC_KEYWORD)) {
                prompt.append("Example Documents:\\n").append(relevantStatisticalData.get(EXAMPLE_DOC_KEYWORD)).append("\\n\\n");
            }
        }

        prompt
            .append(
                "For each field listed above, provide a brief description of what it contains and its purpose. The description should not mention specific values from any example documents or include specific examples.\\n"
            );
        prompt.append("For each field, provide description in the following format EXACTLY:\\n");
        prompt.append("field_name: description");

        return prompt.toString();
    }

    private Map<String, Object> extractRelevantStatisticalData(Map<String, Object> statisticalContentMap, List<String> batchFields) {
        Map<String, Object> result = new LinkedHashMap<>();
        if (statisticalContentMap == null || statisticalContentMap.isEmpty() || batchFields.isEmpty()) {
            return result;
        }

        try {
            Map<String, Object> distribution = (Map<String, Object>) statisticalContentMap.get(IMPORTANT_COLUMN_KEYWORD);

            // Extract relevant mapping
            Map<String, Object> relevantMapping = new LinkedHashMap<>();
            for (String field : batchFields) {
                if (distribution != null && distribution.containsKey(field)) {
                    relevantMapping.put(field, distribution.get(field));
                }
            }
            if (!relevantMapping.isEmpty()) {
                result.put(IMPORTANT_COLUMN_KEYWORD, relevantMapping);
            }

            // Extract example docs from distribution
            List<Map<String, Object>> exampleDocs = (List<Map<String, Object>>) statisticalContentMap.get(EXAMPLE_DOC_KEYWORD);
            if (exampleDocs != null && !exampleDocs.isEmpty()) {
                List<Map<String, Object>> filteredExampleDocs = new ArrayList<>();
                for (Map<String, Object> doc : exampleDocs) {
                    Map<String, Object> filteredDoc = new LinkedHashMap<>();
                    for (String field : batchFields) {
                        if (doc.containsKey(field)) {
                            filteredDoc.put(field, doc.get(field));
                        }
                    }
                    filteredExampleDocs.add(filteredDoc);
                }
                result.put(EXAMPLE_DOC_KEYWORD, filteredExampleDocs);
            }

        } catch (Exception e) {
            return result;
        }
        return result;
    }

    private Map<String, Object> parseFieldDescription(String modelResponse) {
        Map<String, Object> field2Desc = new LinkedHashMap<>();
        String[] lines = modelResponse.trim().split("\\n");

        for (String line : lines) {
            line = line.trim();
            String[] parts = line.split(":", 2);
            if (parts.length == 2) {
                String name = parts[0].trim();
                String desc = parts[1].trim();
                if (!desc.isEmpty()) {
                    field2Desc.put(name, desc);
                }
            }
        }

        return field2Desc;
    }
    private static final Map<String, Object> DEFAULT_RCA_RESULT = new HashMap<>();

    static {
        DEFAULT_RCA_RESULT.put("is_log_index", false);
        DEFAULT_RCA_RESULT.put("log_message_field", null);
        DEFAULT_RCA_RESULT.put("trace_id_field", null);
    }

    private static final String RCA_TEMPLATE =
        """
            I will provide you an index with the types and statistics of each field, and a few sample documents.

            Your task is to analyze the structure and semantics of this index, and determine whether it is suitable for Root Cause Analysis (RCA) on logs.

            Please help me answer the following 3 questions based on the provided information:

            1. Is this index related to **log data**?
            2. Is there any **field that contains full log messages** (e.g., raw log lines or unstructured log content)?
            3. Is there any **field that can serve as a trace ID**, i.e., grouping multiple logs into the same logical execution or transaction flow?

            The index name is:
            {indexName}

            Here are 3 sample documents from this index:
            {samples}

            You should infer your answer **based on both field names, their data types, value examples, and overall context**.
            Avoid simply repeating the input values. Think logically about what each field represents and how it might be used.

            Return your result in the **following strict JSON format** inside tags, so that it can be parsed later. Only include fields that you are confident about.

            <RCA_analysis>
            {
              "is_log_index": true/false,
              "log_message_field": "field_name" or null,
              "trace_id_field": "field_name" or null
            }
            </RCA_analysis>

            Rules:
            - If you cannot confidently find a log message field or trace ID field, use `null`.
            - Your judgment should be based on both semantics and field patterns (e.g., field names like "message", "log", "trace", "span", etc).
            """;

    static void requireComplete(SearchResponse response) {
        if (response.isTimedOut() || response.getFailedShards() != 0) {
            throw new org.opensearch.OpenSearchStatusException("Incomplete index insight search", org.opensearch.core.rest.RestStatus.SERVICE_UNAVAILABLE);
        }
    }

    void statistics(Map<String, String> fields, ActionListener<String> listener) {
        ml.client().search(new SearchRequest(sourceIndex).source(buildQuery(fields)).allowPartialSearchResults(false), ActionListener.wrap(response -> {
            requireComplete(response);
            var data = parseSearchResult(fields, filterColumns(fields, response), response);
            var important = (Map<String, Object>) data.get(IMPORTANT_COLUMN_KEYWORD);
            ActionListener<List<String>> filter = ActionListener.wrap(names -> {
                var filtered = new HashMap<String, Object>();
                filtered.put(EXAMPLE_DOC_KEYWORD, filterSampleColumns((List<Map<String, Object>>) data.get(EXAMPLE_DOC_KEYWORD), names));
                filtered.put(IMPORTANT_COLUMN_KEYWORD, important.entrySet().stream()
                    .filter(e -> names.isEmpty() || names.contains(e.getKey())).collect(Collectors.toMap(Map.Entry::getKey, Map.Entry::getValue)));
                listener.onResponse(MlAgentRunner.gson(filtered));
            }, listener::onFailure);
            if (important.size() <= FILTER_LLM_NUMBERS) {
                filter.onResponse(List.of());
            } else {
                agent(ActionListener.wrap(id -> invoke(id, generateFilterColumnPrompt(data),
                    ActionListener.wrap(text -> filter.onResponse(parseLLMFilteredResult(text)), e -> filter.onResponse(List.of()))),
                    e -> filter.onResponse(List.of())));
            }
        }, listener::onFailure));
    }

    void describe(String stats, ActionListener<String> listener) {
        var data = (Map<String, Object>) MlAgentRunner.json(stats);
        var distribution = (Map<String, Object>) data.get(IMPORTANT_COLUMN_KEYWORD);
        agent(ActionListener.wrap(id -> {
            if (distribution.isEmpty()) listener.onResponse("");
            else batch(id, new ArrayList<>(distribution.keySet()), 0, data, new HashMap<>(), listener);
        }, listener::onFailure));
    }

    // Chain callbacks instead of blocking the transport thread on a latch.
    private void batch(String id, List<String> fields, int start, Map<String, Object> data,
                       Map<String, Object> descriptions, ActionListener<String> listener) {
        int end = Math.min(start + 50, fields.size());
        invoke(id, generateBatchPrompt(fields.subList(start, end), data), ActionListener.wrap(text -> {
            descriptions.putAll(parseFieldDescription(text));
            if (end == fields.size()) listener.onResponse(MlAgentRunner.gson(descriptions));
            else batch(id, fields, end, data, descriptions, listener);
        }, e -> listener.onFailure(new Exception("Batch processing failed", e))));
    }

    void logCheck(ActionListener<String> listener) {
        ml.client().search(new SearchRequest(sourceIndex).source(new SearchSourceBuilder().size(3)).allowPartialSearchResults(false), ActionListener.wrap(response -> {
            requireComplete(response);
            String samples = MlAgentRunner.gson(java.util.Arrays.stream(response.getHits().getHits()).map(SearchHit::getSourceAsMap).toList());
            String prompt = RCA_TEMPLATE.replace("{indexName}", sourceIndex).replace("{samples}", samples);
            agent(ActionListener.wrap(id -> invoke(id, prompt, ActionListener.wrap(answer -> {
                int from = answer.indexOf("<RCA_analysis>");
                int to = answer.indexOf("</RCA_analysis>", from);
                Object data = from < 0 ? null : MlAgentRunner.json(answer.substring(from + "<RCA_analysis>".length(), to < 0 ? answer.length() : to));
                listener.onResponse(MlCommons.json(data instanceof Map<?, ?> ? data : DEFAULT_RCA_RESULT));
            }, listener::onFailure)), listener::onFailure));
        }, listener::onFailure));
    }

    private void agent(ActionListener<String> listener) {
        var request = new MlActions.Request(Map.of("config_id", "os_index_insight_agent"), new byte[0]);
        ml.client().execute(MlAgentConfig.GET, request, ActionListener.wrap(doc -> {
            if (!(MlCommons.parse(doc.json).get("configuration") instanceof Map<?, ?> config)
                || !(config.get("agent_id") instanceof String id)) {
                throw new IllegalArgumentException("Config not found: os_index_insight_agent");
            }
            listener.onResponse(id);
        }, listener::onFailure));
    }

    private void invoke(String id, String prompt, ActionListener<String> listener) {
        MlAgentRunner.nested(ml, id, Map.of("parameters", Map.of("prompt", prompt)), chain, ActionListener.wrap(result -> {
            var first = (Map<?, ?>) ((List<?>) result.get("inference_results")).getFirst();
            var tensor = (Map<?, ?>) ((List<?>) first.get("output")).getFirst();
            String text = (String) tensor.get("result");
            if (text != null && text.startsWith("{") && MlAgentRunner.json(text) instanceof Map<?, ?> row) {
                String path = row.containsKey("choices") ? "$.choices[0].message.content"
                    : row.containsKey("content") ? "$.content[0].text" : "$.response";
                text = com.jayway.jsonpath.JsonPath.read(row, path);
            }
            listener.onResponse(text);
        }, listener::onFailure));
    }
}
