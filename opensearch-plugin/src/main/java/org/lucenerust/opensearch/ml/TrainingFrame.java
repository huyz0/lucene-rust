/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.core.action.ActionListener;
import org.opensearch.search.builder.SearchSourceBuilder;

/** An ordered rectangular input. Index reads run as the requesting user. */
record TrainingFrame(String[] names, Object[][] rows) {
    TrainingFrame {
        if (names.length == 0 || rows.length == 0) throw new IllegalArgumentException("Empty training data");
        if (Arrays.stream(names).distinct().count() != names.length) throw new IllegalArgumentException("Duplicate column name");
        for (Object[] row : rows) {
            if (row.length != names.length) throw new IllegalArgumentException("Column count differs from row width");
        }
    }

    static TrainingFrame parse(Map<?, ?> input) {
        if (!(input.get("column_metas") instanceof List<?> columns) || !(input.get("rows") instanceof List<?> data)) {
            throw new IllegalArgumentException("Expected column_metas and rows");
        }
        String[] names = columns.stream().map(c -> {
            if (c instanceof Map<?, ?> column && column.get("name") instanceof String name) return name;
            throw new IllegalArgumentException("Missing column name");
        }).toArray(String[]::new);
        Object[][] rows = new Object[data.size()][];
        int index = 0;
        for (var item : data) {
            if (!(item instanceof Map<?, ?> row) || !(row.get("values") instanceof List<?> cells)) {
                throw new IllegalArgumentException("Expected row values");
            }
            rows[index++] = cells.stream().map(cell -> {
                if (cell instanceof Map<?, ?> value && value.get("value") != null) return value.get("value");
                throw new IllegalArgumentException("Missing column value");
            }).toArray();
        }
        return new TrainingFrame(names, rows);
    }

    static void load(MlCommons ml, Map<String, Object> body, org.opensearch.core.xcontent.NamedXContentRegistry registry,
                     ActionListener<TrainingFrame> listener) throws java.io.IOException {
        if (body.get("input_data") instanceof Map<?, ?> input) {
            listener.onResponse(parse(input));
            return;
        }
        Object indices = body.get("input_index");
        if (indices == null) {
            listener.onFailure(org.opensearch.action.ValidateActions.addValidationError("input data can't be null", null));
            return;
        }
        String[] targets = indices instanceof List<?> list ? list.toArray(String[]::new) : new String[] { indices.toString() };
        if (targets.length == 0) throw new IllegalArgumentException("Expected input_index");
        SearchSourceBuilder query = MlActions.Search.parseSource(registry, MlCommons.json(body.getOrDefault("input_query", Map.of())).getBytes(java.nio.charset.StandardCharsets.UTF_8));
        ml.client().search(new SearchRequest(targets).source(query), ActionListener.wrap(response -> {
            if (response.isTimedOut() || response.getFailedShards() != 0) throw new IllegalStateException("Incomplete training data");
            List<Map<String, Object>> docs = new ArrayList<>();
            for (var hit : response.getHits()) {
                Map<String, Object> doc = new LinkedHashMap<>();
                if (hit.hasSource()) doc.putAll(hit.getSourceAsMap());
                hit.getFields().forEach((k, v) -> doc.put(k, v.getValue()));
                docs.add(doc);
            }
            if (docs.isEmpty()) throw new IllegalArgumentException("Empty training data");
            String[] names = docs.getFirst().keySet().toArray(String[]::new);
            Object[][] data = docs.stream().map(doc -> Arrays.stream(names).map(doc::get).toArray()).toArray(Object[][]::new);
            listener.onResponse(new TrainingFrame(names, data));
        }, listener::onFailure));
    }

    int column(String name) {
        for (int i = 0; i < names.length; i++) if (names[i].equals(name)) return i;
        return -1;
    }

    double[] features(int row, int omit) {
        double[] result = new double[names.length - (omit < 0 ? 0 : 1)];
        int offset = 0;
        for (int i = 0; i < names.length; i++) {
            if (i == omit) continue;
            if (!(rows[row][i] instanceof Number number) || !Double.isFinite(number.doubleValue())) {
                throw new IllegalArgumentException("Expected numeric feature " + names[i]);
            }
            result[offset++] = number.doubleValue();
        }
        return result;
    }

    static Map<String, Object> output(String[] columns, List<Object[]> results) {
        List<Object> metadata = new ArrayList<>();
        List<Object> rows = new ArrayList<>();
        for (Object[] result : results) {
            List<Object> cells = new ArrayList<>();
            for (int i = 0; i < result.length; i++) {
                String type = switch (result[i]) {
                    case Integer ignored -> "INTEGER";
                    case Long ignored -> "LONG";
                    case Boolean ignored -> "BOOLEAN";
                    case String ignored -> "STRING";
                    default -> "DOUBLE";
                };
                if (rows.isEmpty()) metadata.add(Map.of("name", columns[i], "column_type", type));
                cells.add(Map.of("column_type", type, "value", result[i]));
            }
            rows.add(Map.of("values", cells));
        }
        return Map.of("status", "COMPLETED", "prediction_result", Map.of("column_metas", metadata, "rows", rows));
    }
}
