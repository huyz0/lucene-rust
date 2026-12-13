/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import com.jayway.jsonpath.JsonPath;
import com.jayway.jsonpath.PathNotFoundException;
import org.opensearch.core.action.ActionListener;
import org.opensearch.ingest.ConfigurationUtils;

/** One immutable ml_inference configuration, shared by ingest and both search pipeline stages. */
final class InferenceMapping {
    static final String TYPE = "ml_inference";
    enum Stage { INGEST, REQUEST, RESPONSE }

    private static final Pattern VARIABLE = Pattern.compile("\\$\\{([^}]+)}");
    private final String model;
    private final String function;
    private final String modelInput;
    private final Map<String, Object> config;
    private final List<Map<String, String>> inputs;
    private final List<Map<String, String>> outputs;
    private final List<Map<String, String>> optionalInputs;
    private final List<Map<String, String>> optionalOutputs;
    private final boolean full;
    private final boolean ignoreMissing;
    final boolean override;
    final boolean oneToOne;
    final String queryTemplate;

    InferenceMapping(String tag, Map<String, Object> settings, Stage stage) {
        model = ConfigurationUtils.readStringProperty(TYPE, tag, settings, "model_id");
        function = ConfigurationUtils.readStringProperty(TYPE, tag, settings, "function_name", "REMOTE");
        modelInput = ConfigurationUtils.readOptionalStringProperty(TYPE, tag, settings, "model_input");
        boolean local = !function.equalsIgnoreCase("remote");
        if (local && modelInput == null) {
            throw new IllegalArgumentException("Please provide model input when using a local model in ML Inference Processor");
        }
        Map<String, Object> defaults = ConfigurationUtils.readOptionalMap(TYPE, tag, settings, "model_config");
        config = defaults == null ? Map.of() : defaults;
        inputs = mappings(tag, settings, "input_map");
        outputs = mappings(tag, settings, "output_map");
        optionalInputs = stage == Stage.INGEST ? List.of() : mappings(tag, settings, "optional_input_map");
        optionalOutputs = stage == Stage.INGEST ? List.of() : mappings(tag, settings, "optional_output_map");
        int count = Math.max(inputs.size(), optionalInputs.size());
        int outCount = Math.max(outputs.size(), optionalOutputs.size());
        if (stage == Stage.REQUEST && (count == 0 || outCount == 0)) {
            String key = count == 0 ? "input_map" : "output_map";
            throw new IllegalArgumentException("Please provide at least one non-empty " + key + " or optional_" + key
                + " for ML Inference Search Request Processor");
        }
        int max = ConfigurationUtils.readIntProperty(TYPE, tag, settings, "max_prediction_tasks", 10);
        if (count > max) {
            throw new IllegalArgumentException("The number of prediction task setting in this process is " + count
                + ". It exceeds the max_prediction_tasks of " + max + ". Please reduce the size of input_map or increase max_prediction_tasks.");
        }
        if (count > 0 && outCount > 0 && count != outCount) {
            throw new IllegalArgumentException("The length of output_map and the length of input_map do no match.");
        }
        full = ConfigurationUtils.readBooleanProperty(TYPE, tag, settings, "full_response_path", local);
        ignoreMissing = ConfigurationUtils.readBooleanProperty(TYPE, tag, settings, "ignore_missing", false);
        override = stage == Stage.REQUEST || ConfigurationUtils.readBooleanProperty(TYPE, tag, settings, "override", false);
        oneToOne = stage == Stage.RESPONSE && ConfigurationUtils.readBooleanProperty(TYPE, tag, settings, "one_to_one", false);
        queryTemplate = stage == Stage.REQUEST ? ConfigurationUtils.readOptionalStringProperty(TYPE, tag, settings, "query_template") : null;
    }

    private static List<Map<String, String>> mappings(String tag, Map<String, Object> settings, String key) {
        List<Map<String, String>> list = ConfigurationUtils.readOptionalList(TYPE, tag, settings, key);
        return list == null ? List.of() : list;
    }

    private static Map<String, String> at(List<Map<String, String>> list, int index) {
        return list.size() > index && list.get(index) != null ? list.get(index) : Map.of();
    }

    static String substitute(String template, Map<String, Object> values) {
        Matcher matcher = VARIABLE.matcher(template);
        return matcher.replaceAll(match -> {
            Object value = values.get(match.group(1));
            if (value == null) {
                return Matcher.quoteReplacement(match.group());
            }
            String json = MlCommons.json(value);
            if (inString(template, match.start())) {
                if (!(value instanceof String)) {
                    json = MlCommons.json(json);
                }
                json = json.substring(1, json.length() - 1);
            }
            return Matcher.quoteReplacement(json);
        });
    }

    private static boolean inString(String template, int end) {
        boolean quoted = false;
        for (int i = 0; i < end; i++) {
            if (template.charAt(i) == '\\') {
                i++;
            } else if (template.charAt(i) == '"') {
                quoted = !quoted;
            }
        }
        return quoted;
    }

    private Map<String, Object> payload(Map<String, Object> parameters) {
        if (modelInput == null) {
            return Map.of("parameters", parameters);
        }
        Map<String, Object> vars = new LinkedHashMap<>();
        config.forEach((k, v) -> vars.put("model_config." + k, v));
        parameters.forEach((k, v) -> {
            vars.put("input_map." + k, v);
            vars.put("ml_inference." + k, v);
        });
        vars.put("ml_inference.parameters", parameters);
        return MlCommons.parse(substitute(modelInput, vars).getBytes(StandardCharsets.UTF_8));
    }

    static Object read(Object source, String path, boolean optional) {
        if (path == null) {
            return source;
        }
        try {
            return JsonPath.read(source, path);
        } catch (PathNotFoundException e) {
            if (optional) {
                return null;
            }
            throw new IllegalArgumentException("Cannot find field name defined from input map: " + path, e);
        }
    }

    interface Input {
        Object get(String path, boolean optional);
        Map<String, Object> all();
        boolean exists(String path);
    }

    void infer(Input input, ActionListener<Map<String, Object>> listener) {
        predict(input, 0, new LinkedHashMap<>(), listener);
    }

    private void predict(Input input, int index, Map<String, Object> result, ActionListener<Map<String, Object>> listener) {
        try {
            int count = Math.max(1, Math.max(inputs.size(), optionalInputs.size()));
            if (index == count) {
                listener.onResponse(result);
                return;
            }
            Map<String, String> out = new LinkedHashMap<>(at(optionalOutputs, index));
            out.putAll(at(outputs, index));
            if (out.isEmpty()) {
                out.put("inference_results", null);
            }
            if (!override) {
                out.keySet().removeIf(input::exists);
            }
            if (out.isEmpty()) {
                predict(input, index + 1, result, listener);
                return;
            }
            Map<String, Object> params = new LinkedHashMap<>(config);
            if (inputs.isEmpty() && optionalInputs.isEmpty()) {
                params.putAll(input.all());
            }
            at(optionalInputs, index).forEach((key, path) -> {
                Object value = input.get(path, true);
                if (value != null) {
                    params.put(key, value);
                }
            });
            at(inputs, index).forEach((key, path) -> {
                Object value = input.get(path, ignoreMissing);
                if (value != null) {
                    params.put(key, value);
                }
            });
            MlActions.predictAsCaller(MlCommons.get(), function, model, payload(params), ActionListener.wrap(answer -> {
                out.forEach((key, path) -> {
                    Object value = output(answer, path, ignoreMissing || at(optionalOutputs, index).containsKey(key));
                    if (value != null) {
                        result.put(key, value);
                    }
                });
                predict(input, index + 1, result, listener);
            }, listener::onFailure));
        } catch (Exception e) {
            listener.onFailure(e);
        }
    }

    private Object output(Map<String, Object> answer, String path, boolean optional) {
        if (full || !(answer.get("inference_results") instanceof List<?> rows) || rows.isEmpty()
            || !(rows.getFirst() instanceof Map<?, ?> first) || !(first.get("output") instanceof List<?> tensors)) {
            return read(answer, path, optional);
        }
        List<Object> values = new ArrayList<>();
        for (Object item : tensors) {
            if (item instanceof Map<?, ?> tensor) {
                values.add(tensor.get("dataAsMap") instanceof Map<?, ?> data ? read(data, path, optional) : tensor.get("data"));
            }
        }
        return values.size() == 1 ? values.getFirst() : values;
    }
}
