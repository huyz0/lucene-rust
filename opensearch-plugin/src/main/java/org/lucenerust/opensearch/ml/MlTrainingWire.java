/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;

/** ML Commons 3.9 MLTrainingTaskRequest, DataFrameInputDataset and non-tensor task outputs. */
final class MlTrainingWire {
    private MlTrainingWire() {}

    private enum Column { STRING, SHORT, INTEGER, LONG, DOUBLE, BOOLEAN, FLOAT, NULL }

    record Training(String function, boolean async, boolean assigned, Map<String, Object> body) {}

    static Training read(StreamInput in) throws IOException {
        in.readString();
        boolean dispatch = in.readBoolean();
        String function = MlStockWire.name(MlStockWire.FUNCTIONS, in, "function");
        if (!MlTraining.ALGORITHMS.contains(function)) throw new IOException("Unsupported training function " + function);
        Map<String, Object> body = readInput(in, function);
        return new Training(function, in.readBoolean(), !dispatch, body);
    }

    static void write(StreamOutput out, MlActions.Request request) throws IOException {
        out.writeString(UUID.randomUUID().toString());
        out.writeBoolean(false);
        writeInput(out, request.param("algorithm"), request.json());
        out.writeBoolean(Boolean.parseBoolean(request.param("async")));
    }

    static Map<String, Object> readInput(StreamInput in, String function) throws IOException {
        Map<String, Object> body = new LinkedHashMap<>();
        if (in.readBoolean()) body.put("parameters", MlTrainingParameters.read(in, function));
        if (in.readBoolean()) {
            switch (MlStockWire.name(MlStockWire.INPUT_TYPES, in, "training input")) {
                case "DATA_FRAME" -> body.put("input_data", readFrame(in));
                case "SEARCH_QUERY" -> {
                    body.put("input_query", MlCommons.parse(in.readString().getBytes(StandardCharsets.UTF_8)));
                    body.put("input_index", in.readStringList());
                }
                default -> throw new IOException("Unsupported training input");
            }
        }
        in.readInt();
        if (in.readBoolean()) MlStockWire.name(MlStockWire.FUNCTIONS, in, "caller");
        return body;
    }

    static void writeInput(StreamOutput out, String function, Map<String, Object> body) throws IOException {
        MlStockWire.name(MlStockWire.FUNCTIONS, out, function, "function");
        out.writeBoolean(body.get("parameters") instanceof Map);
        if (body.get("parameters") instanceof Map<?, ?> params) MlTrainingParameters.write(out, function, params);
        out.writeBoolean(true);
        if (body.get("input_data") instanceof Map<?, ?> data) {
            MlStockWire.name(MlStockWire.INPUT_TYPES, out, "DATA_FRAME", "training input");
            writeFrame(out, data);
        } else {
            Object indices = body.get("input_index");
            if (indices == null) throw new IllegalArgumentException("input data can't be null");
            MlStockWire.name(MlStockWire.INPUT_TYPES, out, "SEARCH_QUERY", "training input");
            out.writeString(MlCommons.json(body.getOrDefault("input_query", Map.of())));
            out.writeStringCollection(indices instanceof List<?> list ? list.stream().map(Object::toString).toList() : List.of(indices.toString()));
        }
        out.writeInt(1);
        out.writeBoolean(false);
    }

    private static Map<String, Object> readFrame(StreamInput in) throws IOException {
        if (in.readVInt() != 0) throw new IOException("Expected default data frame");
        List<Map<String, Object>> columns = in.readList(stream -> {
            Map<String, Object> column = new LinkedHashMap<>();
            column.put("name", stream.readOptionalString());
            column.put("column_type", stream.readEnum(Column.class).name());
            return column;
        });
        List<?> rows = in.readList(stream -> Map.of("values", stream.readList(MlTrainingWire::cell)));
        return Map.of("column_metas", columns, "rows", rows);
    }

    private static Map<String, Object> cell(StreamInput in) throws IOException {
        Column type = in.readEnum(Column.class);
        Object value = switch (type) {
            case STRING -> in.readString();
            case SHORT -> in.readShort();
            case INTEGER -> in.readInt();
            case LONG -> in.readLong();
            case DOUBLE -> in.readDouble();
            case BOOLEAN -> in.readBoolean();
            case FLOAT -> in.readFloat();
            case NULL -> null;
        };
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("column_type", type.name());
        result.put("value", value);
        return result;
    }

    private static void writeFrame(StreamOutput out, Map<?, ?> frame) throws IOException {
        out.writeVInt(0);
        List<?> columns = (List<?>) frame.get("column_metas");
        out.writeVInt(columns.size());
        for (Object entry : columns) {
            Map<?, ?> column = (Map<?, ?>) entry;
            out.writeOptionalString((String) column.get("name"));
            out.writeEnum(type(column));
        }
        List<?> rows = (List<?>) frame.get("rows");
        out.writeVInt(rows.size());
        for (Object row : rows) {
            List<?> values = (List<?>) ((Map<?, ?>) row).get("values");
            out.writeVInt(values.size());
            for (Object entry : values) {
                Map<?, ?> cell = (Map<?, ?>) entry;
                Column column = type(cell);
                out.writeEnum(column);
                Object value = cell.get("value");
                switch (column) {
                    case STRING -> out.writeString((String) value);
                    case SHORT -> out.writeShort(((Number) value).shortValue());
                    case INTEGER -> out.writeInt(((Number) value).intValue());
                    case LONG -> out.writeLong(((Number) value).longValue());
                    case DOUBLE -> out.writeDouble(((Number) value).doubleValue());
                    case BOOLEAN -> out.writeBoolean((Boolean) value);
                    case FLOAT -> out.writeFloat(((Number) value).floatValue());
                    case NULL -> { }
                }
            }
        }
    }

    private static Column type(Map<?, ?> entry) {
        return Column.valueOf(String.valueOf(entry.get("column_type")).toUpperCase(java.util.Locale.ROOT));
    }

    static Map<String, Object> readOutput(StreamInput in, String type) throws IOException {
        Map<String, Object> result = new LinkedHashMap<>();
        boolean training = "TRAINING".equals(type);
        if (training) result.put("model_id", in.readOptionalString());
        result.put("task_id", in.readOptionalString());
        result.put("status", in.readOptionalString());
        result.values().removeIf(java.util.Objects::isNull);
        if (!training) {
            if (in.readBoolean()) result.put("prediction_result", readFrame(in));
            if (in.readBoolean()) result.put("remote_job", in.readMap(StreamInput::readString, StreamInput::readGenericValue));
        }
        return result;
    }

    static void writeOutput(StreamOutput out, Map<String, Object> result) throws IOException {
        boolean prediction = result.containsKey("prediction_result") || result.containsKey("remote_job");
        MlStockWire.name(MlStockWire.OUTPUT_TYPES, out, prediction ? "PREDICTION" : "TRAINING", "output type");
        if (!prediction) out.writeOptionalString((String) result.get("model_id"));
        out.writeOptionalString((String) result.get("task_id"));
        out.writeOptionalString((String) result.get("status"));
        if (prediction) {
            out.writeBoolean(result.containsKey("prediction_result"));
            if (result.get("prediction_result") instanceof Map<?, ?> frame) writeFrame(out, frame);
            out.writeBoolean(result.containsKey("remote_job"));
            if (result.get("remote_job") instanceof Map<?, ?> job) {
                out.writeMap(job, (o, k) -> o.writeString(k.toString()), StreamOutput::writeGenericValue);
            }
        }
    }
}
