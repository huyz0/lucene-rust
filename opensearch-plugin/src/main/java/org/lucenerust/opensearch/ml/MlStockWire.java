/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;

import java.io.IOException;
import org.opensearch.commons.authuser.User;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The stream layout of stock ml-commons' prediction action ({@code MLPredictionTaskRequest} and
 * {@code MLTaskResponse}, 3.9.0), so a stock node can send a prediction to this plugin's node and this
 * node can send one to a stock node that holds the model. The request carries the model id and an
 * {@code MLInput}: text documents ({@code TEXT_DOCS}), a query with documents ({@code TEXT_SIMILARITY}) or
 * a remote model's parameters ({@code REMOTE}); the answer is a {@code ModelTensorOutput}. Enums travel
 * as their ordinals, so the order of every name list here is stock's.
 */
final class MlStockWire {
    private MlStockWire() {}

    /** {@code FunctionName}. */
    static final List<String> FUNCTIONS = List.of(
        "LINEAR_REGRESSION", "KMEANS", "AD_LIBSVM", "SAMPLE_ALGO", "LOCAL_SAMPLE_CALCULATOR", "FIT_RCF", "BATCH_RCF",
        "ANOMALY_LOCALIZATION", "RCF_SUMMARIZE", "LOGISTIC_REGRESSION", "TEXT_EMBEDDING", "METRICS_CORRELATION", "REMOTE",
        "SPARSE_ENCODING", "SPARSE_TOKENIZE", "TEXT_SIMILARITY", "QUESTION_ANSWERING", "AGENT", "CONNECTOR", "TOOL"
    );
    /** {@code MLInputDataType}. */
    static final List<String> INPUT_TYPES = List.of("SEARCH_QUERY", "DATA_FRAME", "TEXT_DOCS", "REMOTE", "TEXT_SIMILARITY", "QUESTION_ANSWERING");
    /** {@code MLOutputType}. */
    private static final int MODEL_TENSOR = 3;
    static final List<String> OUTPUT_TYPES = List.of(
        "TRAINING", "PREDICTION", "SAMPLE_ALGO", "MODEL_TENSOR", "MCORR_TENSOR", "ML_TASK_OUTPUT", "AGENT_V2"
    );
    /** {@code MLResultDataType}. */
    private static final List<String> DATA_TYPES = List.of(
        "FLOAT32", "FLOAT64", "FLOAT16", "UINT8", "INT32", "INT8", "INT64", "BOOLEAN", "UNKNOWN", "STRING", "BINARY", "UBINARY"
    );

    private static boolean floating(String type) {
        return type.equals("FLOAT32") || type.equals("FLOAT64") || type.equals("FLOAT16");
    }

    private static boolean integer(String type) {
        return type.equals("UINT8") || type.equals("INT32") || type.equals("INT8") || type.equals("INT64") || type.equals("BOOLEAN");
    }

    static String name(List<String> names, StreamInput in, String what) throws IOException {
        int ordinal = in.readVInt();
        if (ordinal < 0 || ordinal >= names.size()) {
            throw new IOException("unknown " + what + " ordinal [" + ordinal + "]");
        }
        return names.get(ordinal);
    }

    static void name(List<String> names, StreamOutput out, String value, String what) throws IOException {
        int ordinal = names.indexOf(value);
        if (ordinal < 0) {
            throw new IllegalArgumentException("unknown " + what + " [" + value + "]");
        }
        out.writeVInt(ordinal);
    }

    // ---- request ---------------------------------------------------------------------------

    /** What a stock prediction request holds, as this plugin's predict action takes it: the model and the input JSON. */
    private static final List<String> REMOTE_ACTIONS = List.of("PREDICT", "EXECUTE", "BATCH_PREDICT", "CANCEL_BATCH_PREDICT", "BATCH_PREDICT_STATUS");

    record Predict(String modelId, String function, Map<String, Object> body, User user, boolean batch) {
        Map<String, String> params() {
            Map<String, String> result = new LinkedHashMap<>();
            if (batch) result.put("action_type", "batch_predict");
            if (modelId != null) result.put("model_id", modelId);
            if (function != null) result.put("algorithm", function);
            return result;
        }
    }

    /** {@code MLPredictionTaskRequest(StreamInput)} after the parent task id: {@code MLTaskRequest}'s request id and dispatch flag, then the request's own fields. */
    static Predict readRequest(StreamInput in) throws IOException {
        in.readString();
        in.readBoolean();
        String modelId = in.readOptionalString();
        String function = name(FUNCTIONS, in, "function");
        if (MlTraining.ALGORITHMS.contains(function)) {
            return readCaller(in, modelId, function, MlTrainingWire.readInput(in, function), false);
        }
        Map<String, Object> body = new LinkedHashMap<>();
        boolean batch = false;
        Map<String, Object> parameters = null;
        if (in.readBoolean()) {
            // MLAlgoParams: only the text-embedding family carries any.
            if (function.equals("TEXT_EMBEDDING") == false && function.equals("SPARSE_ENCODING") == false && function.equals("SPARSE_TOKENIZE") == false) {
                throw new IOException("unsupported algorithm parameters for [" + function + "]");
            }
            parameters = new LinkedHashMap<>();
            String contentType = in.readOptionalString();
            String format = in.readOptionalString();
            if (contentType != null) {
                parameters.put("content_type", contentType);
            }
            if (format != null) {
                parameters.put("sparse_embedding_format", format);
            }
        }
        if (in.readBoolean()) {
            String type = name(INPUT_TYPES, in, "input data type");
            switch (type) {
                case "TEXT_DOCS" -> {
                    int size = in.readInt();
                    List<String> docs = new ArrayList<>(size);
                    for (int i = 0; i < size; i++) {
                        docs.add(in.readOptionalString());
                    }
                    body.put("text_docs", docs);
                    if (in.readBoolean()) {
                        Map<String, Object> filter = new LinkedHashMap<>();
                        filter.put("return_bytes", in.readBoolean());
                        filter.put("return_number", in.readBoolean());
                        List<String> target = in.readOptionalStringList();
                        if (target != null) {
                            filter.put("target_response", target);
                        }
                        if (in.readBoolean()) {
                            int n = in.readInt();
                            List<Integer> positions = new ArrayList<>(n);
                            for (int i = 0; i < n; i++) {
                                positions.add(in.readInt());
                            }
                            filter.put("target_response_positions", positions);
                        }
                        body.put("result_filter", filter);
                    }
                }
                case "QUESTION_ANSWERING" -> {
                    // Stock replaces the algorithm with the deployed model's function
                    // during dispatch. Its dataset still carries the original QA input.
                    if ("REMOTE".equals(function)) function = type;
                    body.put("question", in.readString());
                    body.put("context", in.readString());
                }
                case "TEXT_SIMILARITY" -> {
                    body.put("query_text", in.readString());
                    int size = in.readInt();
                    List<String> docs = new ArrayList<>(size);
                    for (int i = 0; i < size; i++) {
                        docs.add(in.readString());
                    }
                    body.put("text_docs", docs);
                }
                case "REMOTE" -> {
                    if (in.readBoolean()) {
                        body.put("parameters", new LinkedHashMap<>(in.readMap(StreamInput::readString, StreamInput::readOptionalString)));
                    }
                    if (in.readBoolean()) {
                        String action = name(REMOTE_ACTIONS, in, "remote action");
                        batch = "BATCH_PREDICT".equals(action);
                        if (!batch && !"PREDICT".equals(action)) throw new IOException("Unsupported prediction action " + action);
                    }
                    if (in.readBoolean()) {
                        body.put("dlq", in.readMap(StreamInput::readString, StreamInput::readString));
                    }
                }
                default -> throw new IOException("unsupported input data type [" + type + "]");
            }
        }
        in.readInt();
        if (in.readBoolean()) {
            name(FUNCTIONS, in, "function");
        }
        if (parameters != null) body.put("parameters", parameters);
        return readCaller(in, modelId, function, body, batch);
    }

    private static Predict readCaller(StreamInput in, String modelId, String function, Map<String, Object> body, boolean batch) throws IOException {
        User user = in.readBoolean() ? new User(in) : null;
        String tenant = in.readOptionalString();
        if (tenant != null && !tenant.isEmpty()) {
            throw new IOException("tenant-scoped predictions are not supported across nodes");
        }
        return new Predict(modelId, function, body, user, batch);
    }

    /** {@code MLPredictionTaskRequest.writeTo} after the parent task id: {@code body} is the predict input as JSON. */
    static void writeRequest(StreamOutput out, String modelId, String function, Map<String, Object> body) throws IOException {
        writeRequest(out, modelId, function, body, null, false);
    }

    static void writeRequest(StreamOutput out, String modelId, String function, Map<String, Object> body, User user) throws IOException {
        writeRequest(out, modelId, function, body, user, false);
    }

    @SuppressWarnings("unchecked")
    static void writeRequest(StreamOutput out, String modelId, String function, Map<String, Object> body, User user, boolean batch) throws IOException {
        out.writeString(java.util.UUID.randomUUID().toString());
        out.writeBoolean(false);
        out.writeOptionalString(modelId);
        if (MlTraining.ALGORITHMS.contains(function)) {
            MlTrainingWire.writeInput(out, function, body);
            writeCaller(out, user);
            return;
        }
        name(FUNCTIONS, out, function, "function");
        Object params = body.get("parameters");
        boolean remote = function.equals("REMOTE");
        boolean similarity = function.equals("TEXT_SIMILARITY");
        boolean embedding = function.equals("TEXT_EMBEDDING") || function.equals("SPARSE_ENCODING") || function.equals("SPARSE_TOKENIZE");
        if (embedding && params instanceof Map<?, ?> p && p.isEmpty() == false) {
            out.writeBoolean(true);
            Object contentType = p.get("content_type");
            Object format = p.get("sparse_embedding_format");
            out.writeOptionalString(contentType == null ? null : contentType.toString().toUpperCase(java.util.Locale.ROOT));
            out.writeOptionalString(format == null ? null : format.toString().toUpperCase(java.util.Locale.ROOT));
        } else {
            out.writeBoolean(false);
        }
        out.writeBoolean(true);
        if (remote) {
            name(INPUT_TYPES, out, "REMOTE", "input data type");
            if (params instanceof Map<?, ?> p) {
                out.writeBoolean(true);
                Map<String, String> flat = new LinkedHashMap<>();
                for (Map.Entry<?, ?> e : p.entrySet()) {
                    flat.put(e.getKey().toString(), e.getValue() == null ? null : e.getValue() instanceof String s ? s : MlCommons.json(e.getValue()));
                }
                out.writeMap(flat, StreamOutput::writeString, StreamOutput::writeOptionalString);
            } else {
                out.writeBoolean(false);
            }
            out.writeBoolean(batch);
            if (batch) name(REMOTE_ACTIONS, out, "BATCH_PREDICT", "remote action");
            if (batch && body.get("dlq") instanceof Map<?, ?> queue) {
                out.writeBoolean(true);
                out.writeMap(queue, (o, k) -> o.writeString(k.toString()), (o, v) -> o.writeString(v.toString()));
            } else {
                out.writeBoolean(false);
            }
        } else if (function.equals("QUESTION_ANSWERING")) {
            var pair = MlInputs.questionAnsweringInput(body);
            name(INPUT_TYPES, out, "QUESTION_ANSWERING", "input data type");
            out.writeString(pair.getKey());
            out.writeString(pair.getValue());
        } else if (similarity) {
            name(INPUT_TYPES, out, "TEXT_SIMILARITY", "input data type");
            out.writeString(String.valueOf(body.get("query_text")));
            List<Object> docs = (List<Object>) body.get("text_docs");
            out.writeInt(docs.size());
            for (Object d : docs) {
                out.writeString(String.valueOf(d));
            }
        } else {
            name(INPUT_TYPES, out, "TEXT_DOCS", "input data type");
            List<Object> docs = (List<Object>) body.get("text_docs");
            out.writeInt(docs.size());
            for (Object d : docs) {
                out.writeOptionalString(d == null ? null : d.toString());
            }
            if (body.get("result_filter") instanceof Map<?, ?> f) {
                out.writeBoolean(true);
                out.writeBoolean(Boolean.TRUE.equals(f.get("return_bytes")));
                out.writeBoolean(f.get("return_number") == null || Boolean.TRUE.equals(f.get("return_number")));
                out.writeOptionalStringCollection(f.get("target_response") instanceof List<?> t ? t.stream().map(String::valueOf).toList() : null);
                if (f.get("target_response_positions") instanceof List<?> pos && pos.isEmpty() == false) {
                    out.writeBoolean(true);
                    out.writeInt(pos.size());
                    for (Object o : pos) {
                        out.writeInt(((Number) o).intValue());
                    }
                } else {
                    out.writeBoolean(false);
                }
            } else {
                out.writeBoolean(false);
            }
        }
        out.writeInt(1);
        out.writeBoolean(false);
        writeCaller(out, user);
    }

    private static void writeCaller(StreamOutput out, User user) throws IOException {
        out.writeBoolean(user != null);
        if (user != null) {
            user.writeTo(out);
        }
        out.writeOptionalString(null);
    }

    // ---- response --------------------------------------------------------------------------

    /** {@code MLTaskResponse(StreamInput)}: the {@code ModelTensorOutput} as the JSON a predict call answers with. */
    static Map<String, Object> readResponse(StreamInput in) throws IOException {
        String type = name(OUTPUT_TYPES, in, "output type");
        if (type.equals("TRAINING") || type.equals("PREDICTION")) return MlTrainingWire.readOutput(in, type);
        if (type.equals("MODEL_TENSOR") == false) {
            throw new IOException("unsupported prediction output [" + type + "]");
        }
        return readTensors(in);
    }

    static Map<String, Object> readTensors(StreamInput in) throws IOException {
        List<Object> results = new ArrayList<>();
        if (in.readBoolean()) {
            int size = in.readInt();
            for (int i = 0; i < size; i++) {
                Map<String, Object> tensors = new LinkedHashMap<>();
                if (in.readBoolean()) {
                    int n = in.readInt();
                    List<Object> output = new ArrayList<>(n);
                    for (int j = 0; j < n; j++) {
                        output.add(readTensor(in));
                    }
                    tensors.put("output", output);
                }
                Integer status = in.readOptionalInt();
                if (status != null) {
                    tensors.put("status_code", status);
                }
                results.add(tensors);
            }
        }
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("inference_results", results);
        return out;
    }

    private static Map<String, Object> readTensor(StreamInput in) throws IOException {
        Map<String, Object> t = new LinkedHashMap<>();
        String name = in.readOptionalString();
        if (name != null) {
            t.put("name", name);
        }
        String dataType = null;
        if (in.readBoolean()) {
            dataType = name(DATA_TYPES, in, "data type");
            t.put("data_type", dataType);
        }
        if (in.readBoolean()) {
            long[] shape = in.readLongArray();
            List<Object> s = new ArrayList<>(shape.length);
            for (long v : shape) {
                s.add(v);
            }
            t.put("shape", s);
        }
        if (in.readBoolean()) {
            int size = in.readInt();
            List<Object> data = new ArrayList<>(size);
            if (dataType != null && floating(dataType)) {
                for (int i = 0; i < size; i++) {
                    data.add(in.readFloat());
                }
                t.put("data", data);
            } else if (dataType != null && integer(dataType)) {
                for (int i = 0; i < size; i++) {
                    data.add(in.readInt());
                }
                t.put("data", data);
            }
        }
        if (in.readBoolean()) {
            String order = in.readString();
            Map<String, Object> bb = new LinkedHashMap<>();
            bb.put("array", Base64.getEncoder().encodeToString(in.readByteArray()));
            bb.put("order", order);
            t.put("byte_buffer", bb);
        }
        String result = in.readOptionalString();
        if (result != null) {
            t.put("result", result);
        }
        if (in.readBoolean()) {
            t.put("dataAsMap", MlCommons.parse(in.readString().getBytes(StandardCharsets.UTF_8)));
        }
        return t;
    }

    /** {@code MLTaskResponse.writeTo} of the JSON a predict call answers with. */
    @SuppressWarnings("unchecked")
    static void writeResponse(StreamOutput out, Map<String, Object> json) throws IOException {
        if (json.containsKey("status") && !json.containsKey("inference_results")) {
            MlTrainingWire.writeOutput(out, json);
            return;
        }
        name(OUTPUT_TYPES, out, "MODEL_TENSOR", "output type");
        List<Object> results = json.get("inference_results") instanceof List<?> l ? (List<Object>) l : List.of();
        if (results.isEmpty()) {
            out.writeBoolean(false);
            return;
        }
        out.writeBoolean(true);
        out.writeInt(results.size());
        for (Object r : results) {
            Map<String, Object> tensors = (Map<String, Object>) r;
            List<Object> output = tensors.get("output") instanceof List<?> l ? (List<Object>) l : List.of();
            if (output.isEmpty()) {
                out.writeBoolean(false);
            } else {
                out.writeBoolean(true);
                out.writeInt(output.size());
                for (Object o : output) {
                    writeTensor(out, (Map<String, Object>) o);
                }
            }
            out.writeOptionalInt(tensors.get("status_code") instanceof Number n ? Integer.valueOf(n.intValue()) : null);
        }
    }

    @SuppressWarnings("unchecked")
    private static void writeTensor(StreamOutput out, Map<String, Object> t) throws IOException {
        out.writeOptionalString((String) t.get("name"));
        String dataType = (String) t.get("data_type");
        if (dataType != null) {
            out.writeBoolean(true);
            name(DATA_TYPES, out, dataType, "data type");
        } else {
            out.writeBoolean(false);
        }
        if (t.get("shape") instanceof List<?> shape) {
            out.writeBoolean(true);
            long[] s = new long[shape.size()];
            for (int i = 0; i < s.length; i++) {
                s[i] = ((Number) shape.get(i)).longValue();
            }
            out.writeLongArray(s);
        } else {
            out.writeBoolean(false);
        }
        if (t.get("data") instanceof List<?> data && dataType != null && dataType.equals("UNKNOWN") == false) {
            out.writeBoolean(true);
            out.writeInt(data.size());
            if (floating(dataType)) {
                for (Object n : data) {
                    out.writeFloat(((Number) n).floatValue());
                }
            } else if (integer(dataType)) {
                for (Object n : data) {
                    out.writeInt(n instanceof Boolean b ? (b ? 1 : 0) : ((Number) n).intValue());
                }
            }
        } else {
            out.writeBoolean(false);
        }
        if (t.get("byte_buffer") instanceof Map<?, ?> bb) {
            out.writeBoolean(true);
            out.writeString(String.valueOf(bb.get("order")));
            out.writeByteArray(Base64.getDecoder().decode(String.valueOf(bb.get("array"))));
        } else {
            out.writeBoolean(false);
        }
        out.writeOptionalString(t.get("result") == null ? null : t.get("result").toString());
        if (t.get("dataAsMap") != null) {
            out.writeBoolean(true);
            out.writeString(MlCommons.json(t.get("dataAsMap")));
        } else {
            out.writeBoolean(false);
        }
    }
}
