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
        ml.getTask(r.id, ActionListener.wrap(doc -> {
            if (!"REGISTER_MODEL".equals(doc.get("task_type")) || !"CREATED".equals(doc.get("state"))
                || !r.function.equals(doc.get("function_name")) || !List.of(ml.localNodeId()).equals(doc.get("worker_node"))) {
                throw new IllegalArgumentException("Expected a new registration task assigned to this worker");
            }
            ml.activity.startRegistration(ml, r.id, () -> {
                if (url == null) ml.registerPretrained(r.id, r.body, r.deploy);
                else ml.register(r.id, r.function, r.body, r.deploy);
            });
            listener.onResponse(new Result());
        }, listener::onFailure));
    }

    static final class Request extends ActionRequest {
        private static final List<String> FRAMEWORKS = List.of("HUGGINGFACE_TRANSFORMERS", "SENTENCE_TRANSFORMERS",
            "HUGGINGFACE_TRANSFORMERS_NEURON");
        private static final List<String> POOLING = List.of("mean", "mean_sqrt_len", "max", "weightedmean", "cls", "lasttoken", "none");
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
            if (targets != null && targets.length > 0) throw new IOException("Unsupported registration deployment targets");
            if (in.readBoolean() || in.readOptionalString() != null) throw new IOException("Unexpected connector");
            if (in.readBoolean()) in.readOptionalStringList();
            in.readOptionalBoolean();
            if (in.readBoolean()) in.readVInt(); // group access mode already applied
            in.readOptionalBoolean(); // doesVersionCreateModelGroup
            put("is_enabled", in.readOptionalBoolean());
            if (in.readBoolean()) throw new IOException("Unsupported registration rate limiter");
            put("is_hidden", in.readOptionalBoolean());
            if (in.readBoolean() || in.readBoolean()) throw new IOException("Unsupported guardrails or deployment settings");
            if (in.readBoolean()) put("interface", in.readMap(StreamInput::readString, StreamInput::readString));
            tenant = in.readOptionalString();
            put("provisioned_by", in.readOptionalString());
            if (in.readOptionalString() != null || in.readBoolean()) throw new IOException("Unsupported custom ID or batch settings");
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
