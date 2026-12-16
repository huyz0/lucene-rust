/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.io.IOException;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;
import org.opensearch.action.ActionRequest;
import org.opensearch.action.ActionRequestValidationException;
import org.opensearch.action.ActionType;
import org.opensearch.action.support.ActionFilters;
import org.opensearch.action.support.HandledTransportAction;
import org.opensearch.common.inject.Inject;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.action.ActionResponse;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.tasks.Task;
import org.opensearch.transport.TransportService;

/** Stock 3.9 MLForwardAction. The coordinator has already created the group and assigned the task. */
public final class MlRegistrationWire extends HandledTransportAction<MlRegistrationWire.Request, MlRegistrationWire.Result> {
    static final class Forward extends ActionType<Result> {
        static final Forward INSTANCE = new Forward();

        private Forward() {
            super(MlStockNodeActions.FORWARD, Result::new);
        }
    }

    @Inject
    public MlRegistrationWire(TransportService transport, ActionFilters filters) {
        super(Forward.INSTANCE.name(), transport, filters, Request::new);
    }

    @Override
    protected void doExecute(Task task, Request r, ActionListener<Result> listener) {
        var ml = MlCommons.get();
        MlTenant.receive(ml, r.tenant);
        if (!ml.setting(MlSettings.ML_COMMONS_LOCAL_MODEL_ENABLED)) {
            listener.onFailure(new IllegalArgumentException("Local models are disabled"));
            return;
        }
        String url = (String) r.body.get("url");
        if (url != null && (!ml.setting(MlSettings.ML_COMMONS_ALLOW_MODEL_URL)
            || !Pattern.compile(ml.setting(MlSettings.ML_COMMONS_TRUSTED_URL_REGEX)).matcher(url).find())) {
            listener.onFailure(new IllegalArgumentException("Untrusted model URL"));
            return;
        }
        ml.getDoc(MlIndices.TASK, r.id, ActionListener.wrap(hit -> {
            var doc = hit.getSourceAsMap();
            if (!hit.isExists() || !"REGISTER_MODEL".equals(doc.get("task_type")) || !r.function.equals(doc.get("function_name"))
                || !List.of(ml.localNodeId()).equals(doc.get("worker_node"))) {
                throw new IllegalArgumentException("Expected a registration assigned to this worker");
            }
            if (!"CREATED".equals(doc.get("state"))) {
                listener.onResponse(new Result());
                return;
            }
            // Only the delivery that claims this exact task revision may consume a slot or fail the task.
            var claim = new org.opensearch.action.update.UpdateRequest(MlIndices.TASK, r.id)
                .setIfSeqNo(hit.getSeqNo()).setIfPrimaryTerm(hit.getPrimaryTerm())
                .doc(Map.of("state", "RUNNING", "last_update_time", MlCommons.now()));
            MlIndices.system(ml.client(), l -> ml.client().update(claim, l),
                claimListener(() -> ml.activity.startRegistration(ml, r.id, () -> {
                    if (url == null) ml.registerPretrained(r.id, r.body, r.deploy);
                    else ml.register(r.id, r.function, r.body, r.deploy);
                }), listener));
        }, listener::onFailure));
    }

    static ActionListener<org.opensearch.action.update.UpdateResponse> claimListener(Runnable start, ActionListener<Result> listener) {
        return ActionListener.wrap(updated -> {
            start.run();
            listener.onResponse(new Result());
        }, e -> {
            if (org.opensearch.ExceptionsHelper.unwrapCause(e) instanceof org.opensearch.index.engine.VersionConflictEngineException) {
                listener.onResponse(new Result());
            } else {
                listener.onFailure(e);
            }
        });
    }

    private static Map<String, Object> readGuardrails(StreamInput in) throws IOException {
        String type = in.readString();
        Map<String, Object> guards = new LinkedHashMap<>();
        guards.put("type", type);
        for (String side : List.of("input_guardrail", "output_guardrail")) {
            if (!in.readBoolean()) continue;
            if (!"local_regex".equals(type)) throw new IOException("Unsupported guardrail type " + type);
            Map<String, Object> rules = new LinkedHashMap<>();
            if (in.readBoolean()) {
                int size = in.readInt();
                if (size < 0 || size > in.available() / 2) throw new IOException("Invalid stop word count");
                var words = new java.util.ArrayList<Map<String, Object>>();
                for (int i = 0; i < size; i++) {
                    words.add(Map.of("index_name", in.readString(), "source_fields", List.of(in.readStringArray())));
                }
                rules.put("stop_words", words);
            }
            var regex = in.readOptionalStringArray();
            if (regex != null) rules.put("regex", List.of(regex));
            guards.put(side, rules);
        }
        return guards;
    }

    @SuppressWarnings("unchecked")
    private static void writeGuardrails(StreamOutput out, Map<String, Object> guards) throws IOException {
        out.writeBoolean(guards != null);
        if (guards == null) return;
        out.writeString((String) guards.get("type"));
        for (String side : List.of("input_guardrail", "output_guardrail")) {
            var rules = (Map<String, Object>) guards.get(side);
            out.writeBoolean(rules != null);
            if (rules == null) continue;
            if (!"local_regex".equals(guards.get("type"))) throw new IOException("Unsupported guardrail type");
            var words = (List<Map<String, Object>>) rules.get("stop_words");
            out.writeBoolean(words != null && !words.isEmpty());
            if (words != null && !words.isEmpty()) {
                out.writeInt(words.size());
                for (var entry : words) {
                    out.writeString((String) entry.get("index_name"));
                    out.writeStringArray(((List<String>) entry.get("source_fields")).toArray(String[]::new));
                }
            }
            var regex = (List<String>) rules.get("regex");
            out.writeOptionalStringArray(regex == null ? null : regex.toArray(String[]::new));
        }
    }

    static ActionListener<Map<String, Object>> remoteListener(MlCommons ml, String taskId, Object modelId,
                                                               ActionListener<Map<String, Object>> listener) {
        return ActionListener.wrap(listener::onResponse, failure -> {
            Exception cause = registrationError(modelId, failure);
            ml.failTask(taskId, cause);
            listener.onFailure(cause);
        });
    }

    static Exception registrationError(Object id, Exception failure) {
        if (id != null && org.opensearch.ExceptionsHelper.unwrapCause(failure)
            instanceof org.opensearch.index.engine.VersionConflictEngineException) {
            return new org.opensearch.OpenSearchStatusException("model id '" + id + "' already exists", org.opensearch.core.rest.RestStatus.CONFLICT);
        }
        return failure;
    }

    static void validateId(Map<String, Object> body) {
        String id = (String) body.get("model_id");
        if (id == null) return;
        if (id.isBlank()) throw new IllegalArgumentException("model id is invalid");
        if (id.startsWith("_") || id.startsWith("-")) throw new IllegalArgumentException("model id must not start with '" + id.charAt(0) + "'");
        if (id.getBytes(java.nio.charset.StandardCharsets.UTF_8).length > 256) {
            throw new IllegalArgumentException("model id is too long, max length is 256");
        }
        if (!id.matches("[a-zA-Z0-9][a-zA-Z0-9_-]*")) {
            throw new IllegalArgumentException("model id must contain only letters, digits, underscores, and hyphens, and must start with a letter or digit");
        }
        if ("METRICS_CORRELATION".equalsIgnoreCase(id)) throw new IllegalArgumentException("model id must not be a reserved id: " + id);
        if (id.matches(".*_[0-9]+")) {
            throw new IllegalArgumentException("model id must not end with '_<number>'; that form is reserved for model chunk documents");
        }
    }

    @SuppressWarnings("unchecked")
    static Map<String, Object> localModel(Map<String, Object> body, String function, String groupId, String version) {
        Map<String, Object> model = new LinkedHashMap<>();
        model.put("name", body.get("name"));
        model.put("model_group_id", groupId);
        if (body.get("description") != null) {
            model.put("description", body.get("description"));
        }
        model.put("algorithm", function);
        model.put("model_version", version);
        model.put("model_format", String.valueOf(body.get("model_format")).toUpperCase(java.util.Locale.ROOT));
        model.put("model_state", "REGISTERING");
        Object config = body.get("model_config");
        if (config instanceof Map<?, ?> c) {
            model.put("model_config", MlCommons.modelConfig((Map<String, Object>) c));
        }
        if (body.get("model_content_hash_value") != null) {
            model.put("model_content_hash_value", body.get("model_content_hash_value"));
        }
        long t = MlCommons.now();
        model.put("created_time", t);
        model.put("last_updated_time", t);
        model.put("is_hidden", Boolean.TRUE.equals(body.get("is_hidden")));
        metadata(body, model, false);
        return model;
    }

    static void metadata(Map<String, Object> source, Map<String, Object> target, boolean chunk) {
        for (String key : List.of("rate_limiter", "is_enabled", "interface", "guardrails")) {
            if (source.get(key) != null) target.put(key, source.get(key));
        }
        if (source.get("rate_limiter") instanceof Map<?, ?> rate && rate.get("limit") instanceof Number value) {
            var normalized = new LinkedHashMap<Object, Object>(rate);
            normalized.put("limit", value.toString());
            target.put("rate_limiter", normalized);
        }
        if (!chunk) {
            for (String key : List.of("deploy_setting", "batch_inference_config", "provisioned_by")) {
                if (source.get(key) != null) target.put(key, source.get(key));
            }
        }
    }

    static final class Request extends ActionRequest {
        private static final List<String> FRAMEWORKS = List.of("HUGGINGFACE_TRANSFORMERS", "SENTENCE_TRANSFORMERS",
            "HUGGINGFACE_TRANSFORMERS_NEURON");
        private static final List<String> POOLING = List.of("mean", "mean_sqrt_len", "max", "weighted_mean", "cls", "last_token", "none");
        final Map<String, Object> body = new LinkedHashMap<>();
        final String id;
        final String function;
        final String tenant;
        final boolean deploy;

        Request(StreamInput in) throws IOException {
            super(in);
            in.readOptionalString(); // MLForwardInput.taskId (registration carries the task itself)
            in.readOptionalString();
            in.readOptionalString();
            if (in.readVInt() != 1 || !in.readBoolean()) throw new IOException("Expected a forwarded registration task");
            id = MlStockNodeActions.readTaskId(in);
            if (id == null || in.readBoolean()) throw new IOException("Invalid registration task");
            in.readOptionalString();
            in.readOptionalStringArray();
            if (!in.readBoolean()) throw new IOException("Missing registration input");
            function = MlStockWire.name(MlStockWire.FUNCTIONS, in, "function");
            if (function.equals("REMOTE") || function.equals("METRICS_CORRELATION")) throw new IOException("Expected a local model");
            body.put("function_name", function);
            body.put("name", in.readString());
            String group = in.readOptionalString();
            if (group == null) throw new IOException("Missing assigned model group");
            body.put("model_group_id", group);
            put("version", in.readOptionalString());
            put("description", in.readOptionalString());
            put("url", in.readOptionalString());
            put("model_content_hash_value", in.readOptionalString());
            if (in.readBoolean()) body.put("model_format", MlStockWire.name(List.of("ONNX", "TORCH_SCRIPT"), in, "format"));
            if (in.readBoolean()) body.put("model_config", config(in));
            deploy = in.readBoolean();
            String[] targets = in.readOptionalStringArray();
            if (targets != null) body.put("model_node_ids", List.of(targets));
            if (in.readBoolean() || in.readOptionalString() != null) throw new IOException("Unexpected connector");
            if (in.readBoolean()) in.readOptionalStringList();
            in.readOptionalBoolean();
            if (in.readBoolean()) in.readVInt(); // group access mode already applied
            in.readOptionalBoolean(); // doesVersionCreateModelGroup
            put("is_enabled", in.readOptionalBoolean());
            if (in.readBoolean()) {
                Map<String, Object> rate = new LinkedHashMap<>();
                String limit = in.readOptionalString();
                if (limit != null) rate.put("limit", limit);
                if (in.readBoolean()) rate.put("unit", in.readEnum(java.util.concurrent.TimeUnit.class).name());
                put("rate_limiter", rate);
            }
            put("is_hidden", in.readOptionalBoolean());
            if (in.readBoolean()) put("guardrails", readGuardrails(in));
            if (in.readBoolean()) {
                Map<String, Object> settings = new LinkedHashMap<>();
                settings.put("is_auto_deploy_enabled", in.readOptionalBoolean());
                settings.put("model_ttl_minutes", in.readOptionalLong());
                settings.values().removeIf(java.util.Objects::isNull);
                put("deploy_setting", settings);
            }
            if (in.readBoolean()) put("interface", in.readMap(StreamInput::readString, StreamInput::readString));
            tenant = in.readOptionalString();
            put("provisioned_by", in.readOptionalString());
            put("model_id", in.readOptionalString());
            validateId(body);
            if (in.readBoolean()) {
                Map<String, Object> batch = new LinkedHashMap<>();
                batch.put("max_items_per_request", in.readInt());
                batch.put("max_bytes_per_request", in.readLong());
                if (in.readBoolean()) batch.put("dynamic_batching", Map.of("enabled", in.readBoolean(), "flush_timeout_ms", in.readLong()));
                put("batch_inference_config", batch);
            }
            String outerTenant = in.readOptionalString();
            if (outerTenant != null && !outerTenant.equals(tenant)) throw new IOException("Inconsistent registration tenant");
        }

        private void put(String key, Object value) {
            if (value != null) body.put(key, value);
        }

        private Map<String, Object> config(StreamInput in) throws IOException {
            Map<String, Object> c = new LinkedHashMap<>();
            c.put("model_type", in.readString());
            c.put("all_config", in.readOptionalString());
            boolean qa = function.equals("QUESTION_ANSWERING");
            if (!qa) {
                c.put("additional_config", in.readMap());
                c.put("embedding_dimension", in.readOptionalInt());
            }
            if (qa || in.readBoolean()) c.put("framework_type", MlStockWire.name(FRAMEWORKS, in, "framework"));
            if (!qa && in.readBoolean()) c.put("pooling_mode", MlStockWire.name(POOLING, in, "pooling"));
            c.put("normalize_result", in.readBoolean());
            c.put("model_max_length", in.readOptionalInt());
            if (!qa) {
                c.put("query_prefix", in.readOptionalString());
                c.put("passage_prefix", in.readOptionalString());
            }
            c.values().removeIf(java.util.Objects::isNull);
            return c;
        }

        @Override
        public ActionRequestValidationException validate() {
            return null;
        }

        @Override
        public void writeTo(StreamOutput out) {
            throw new UnsupportedOperationException("Only a stock coordinator sends this request");
        }
    }

    /** Keep caller authorization on the public action when a stock node must coordinate. */
    static final class StockRequest extends ActionRequest {
        final Map<String, Object> body;
        final String function;
        final boolean deploy;
        final String tenant;

        StockRequest(Map<String, Object> body, String function, boolean deploy, String tenant) {
            this.body = body;
            this.function = function;
            this.deploy = deploy;
            this.tenant = tenant;
        }

        @Override
        public ActionRequestValidationException validate() {
            return null;
        }

        @SuppressWarnings("unchecked")
        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            MlStockWire.name(MlStockWire.FUNCTIONS, out, function, "function");
            out.writeString((String) body.get("name"));
            for (String key : List.of("model_group_id", "version", "description", "url", "model_content_hash_value")) {
                out.writeOptionalString((String) body.get(key));
            }
            String format = (String) body.get("model_format");
            out.writeBoolean(format != null);
            if (format != null) MlStockWire.name(List.of("ONNX", "TORCH_SCRIPT"), out, format.toUpperCase(java.util.Locale.ROOT), "format");
            var config = (Map<String, Object>) body.get("model_config");
            out.writeBoolean(config != null);
            if (config != null) writeConfig(out, config);
            out.writeBoolean(deploy);
            var ids = (List<String>) body.get("model_node_ids");
            out.writeOptionalStringArray(ids == null ? null : ids.toArray(String[]::new));
            out.writeBoolean(false); // inline connector
            out.writeOptionalString(null);
            var roles = (List<String>) body.get("backend_roles");
            out.writeBoolean(roles != null);
            if (roles != null) out.writeOptionalStringCollection(roles);
            out.writeOptionalBoolean((Boolean) body.get("add_all_backend_roles"));
            String mode = (String) body.get("access_mode");
            out.writeBoolean(mode != null);
            if (mode != null) MlStockWire.name(List.of("public", "private", "restricted"), out, mode.toLowerCase(java.util.Locale.ROOT), "access");
            out.writeOptionalBoolean(null); // stock resolves the group
            out.writeOptionalBoolean((Boolean) body.get("is_enabled"));
            var limiter = (Map<String, Object>) body.get("rate_limiter");
            out.writeBoolean(limiter != null);
            if (limiter != null) {
                out.writeOptionalString(java.util.Objects.toString(limiter.get("limit"), null));
                out.writeBoolean(limiter.get("unit") != null);
                if (limiter.get("unit") != null) out.writeEnum(java.util.concurrent.TimeUnit.valueOf((String) limiter.get("unit")));
            }
            out.writeOptionalBoolean((Boolean) body.get("is_hidden"));
            writeGuardrails(out, (Map<String, Object>) body.get("guardrails"));
            var settings = (Map<String, Object>) body.get("deploy_setting");
            out.writeBoolean(settings != null);
            if (settings != null) {
                out.writeOptionalBoolean((Boolean) settings.get("is_auto_deploy_enabled"));
                Number ttl = (Number) settings.get("model_ttl_minutes");
                out.writeOptionalLong(ttl == null ? null : ttl.longValue());
            }
            var schema = (Map<String, Object>) body.get("interface");
            out.writeBoolean(schema != null);
            if (schema != null) out.writeMap(schema, StreamOutput::writeString,
                (stream, value) -> stream.writeString(value instanceof String s ? s : MlCommons.json(value)));
            out.writeOptionalString(tenant);
            out.writeOptionalString((String) body.get("provisioned_by"));
            out.writeOptionalString((String) body.get("model_id"));
            var batch = (Map<String, Object>) body.get("batch_inference_config");
            out.writeBoolean(batch != null);
            if (batch != null) {
                out.writeInt(((Number) batch.getOrDefault("max_items_per_request", -1)).intValue());
                out.writeLong(((Number) batch.getOrDefault("max_bytes_per_request", -1)).longValue());
                var dynamic = (Map<String, Object>) batch.get("dynamic_batching");
                out.writeBoolean(dynamic != null);
                if (dynamic != null) {
                    out.writeBoolean(Boolean.TRUE.equals(dynamic.get("enabled")));
                    out.writeLong(((Number) dynamic.getOrDefault("flush_timeout_ms", 50L)).longValue());
                }
            }
        }

        private void writeConfig(StreamOutput out, Map<String, Object> config) throws IOException {
            out.writeString((String) config.get("model_type"));
            out.writeOptionalString((String) config.get("all_config"));
            boolean qa = function.equals("QUESTION_ANSWERING");
            if (!qa) {
                out.writeGenericValue(config.get("additional_config"));
                out.writeOptionalInt((Integer) config.get("embedding_dimension"));
            }
            var framework = (String) config.get("framework_type");
            if (!qa) out.writeBoolean(framework != null);
            if (qa || framework != null) MlStockWire.name(Request.FRAMEWORKS, out,
                framework == null ? "HUGGINGFACE_TRANSFORMERS" : framework.toUpperCase(java.util.Locale.ROOT), "framework");
            if (!qa) {
                String pooling = (String) config.get("pooling_mode");
                out.writeBoolean(pooling != null);
                if (pooling != null) MlStockWire.name(Request.POOLING, out, pooling.toLowerCase(java.util.Locale.ROOT), "pooling");
            }
            out.writeBoolean(Boolean.TRUE.equals(config.get("normalize_result")));
            out.writeOptionalInt((Integer) config.get("model_max_length"));
            if (!qa) {
                out.writeOptionalString((String) config.get("query_prefix"));
                out.writeOptionalString((String) config.get("passage_prefix"));
            }
        }
    }

    static MlActions.Response stockResponse(StreamInput in) throws IOException {
        Map<String, Object> body = new LinkedHashMap<>();
        body.put("task_id", in.readString());
        body.put("status", in.readString());
        String model = in.readOptionalString();
        if (model != null) body.put("model_id", model);
        return new MlActions.Response(MlCommons.json(body).getBytes(java.nio.charset.StandardCharsets.UTF_8));
    }

    static final class Result extends ActionResponse {
        Result() {}

        Result(StreamInput in) throws IOException {
            super(in);
            in.readOptionalString();
            if (in.readBoolean()) throw new IOException("Unexpected registration result");
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            out.writeOptionalString("ok");
            out.writeBoolean(false);
        }
    }
}
