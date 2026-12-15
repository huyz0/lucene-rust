// SPDX-License-Identifier: Apache-2.0
package org.lucenerust.opensearch.ml;

import com.jayway.jsonpath.DocumentContext;
import com.jayway.jsonpath.JsonPath;
import com.jayway.jsonpath.PathNotFoundException;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.UnaryOperator;
import java.util.regex.Pattern;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.DeprecationHandler;
import org.opensearch.core.xcontent.NamedXContentRegistry;

/** The ordered processor lists used by ML Commons connectors and tool parsers. */
final class MlProcessors {
    private MlProcessors() {}

    static String text(Object value) {
        return value instanceof String s ? s : MlCommons.json(value);
    }

    static List<?> configs(Object config) {
        if (config instanceof String s) config = configValue(MlAgentRunner.json(s));
        return config instanceof List<?> list ? list : List.of();
    }

    // Stock decodes numbers as doubles only when parsing an untyped JSON configuration.
    private static Object configValue(Object value) {
        if (value instanceof Number n) return n.doubleValue();
        if (value instanceof List<?> list) return list.stream().map(MlProcessors::configValue).toList();
        if (value instanceof Map<?, ?> map) {
            var result = new java.util.LinkedHashMap<Object, Object>();
            map.forEach((key, item) -> result.put(key, configValue(item)));
            return result;
        }
        return value;
    }

    static Map<String, Object> finish(Map<String, Object> rendered, Map<String, Object> request) {
        var params = (Map<?, ?>) rendered.get("parameters");
        Object payload = apply(rendered.get("payload"), configs(params.get("input_processors")));
        return Map.of("op", "finish", "action", request.get("action"), "parameters", params,
            "body", text(payload), "amz_date", request.get("amz_date"));
    }

    static List<?> response(Map<String, Object> reply, Map<?, ?> params) {
        Object value = reply.get("response");
        if (params.get("response_filter") instanceof String path) {
            try {
                Object filtered = JsonPath.read((String) value, path);
                if (filtered != null) value = filtered;
            } catch (PathNotFoundException missing) {
                // Stock processes the full body when the response filter misses.
            }
        }
        value = apply(value, configs(params.get("output_processors")));
        if (Boolean.TRUE.equals(reply.get("tensors"))) {
            Object tensors = MlAgentRunner.json((String) value);
            return tensors instanceof List<?> list ? list : List.of(tensors);
        }
        if (value instanceof String s) {
            Object decoded = MlAgentRunner.json(s);
            if (decoded instanceof Map || decoded instanceof List) value = decoded;
        }
        Object result = value instanceof Map ? value : java.util.Collections.singletonMap("response", value);
        return List.of(Map.of("name", "response", "dataAsMap", result));
    }

    // ConnectorTool parses the bean representation of ModelTensorOutput, including null properties.
    static Object connectorOutput(List<?> rows) {
        var outputs = new ArrayList<>();
        for (Object row : rows) {
            var result = (Map<?, ?>) row;
            var tensors = new ArrayList<>();
            if (result.get("output") instanceof List<?> items) for (Object item : items) {
                var tensor = (Map<?, ?>) item;
                var fields = new java.util.LinkedHashMap<String, Object>();
                for (String key : List.of("byteBuffer", "data", "dataAsMap", "dataType", "fragment", "name", "result", "shape")) {
                    fields.put(key, tensor.get(key));
                }
                fields.put("fragment", false);
                if (tensor.containsKey("data_type")) fields.put("dataType", tensor.get("data_type"));
                tensors.add(fields);
            }
            var output = new java.util.LinkedHashMap<String, Object>();
            output.put("fragment", false);
            output.put("mlModelTensors", tensors);
            output.put("statusCode", result.get("status_code"));
            outputs.add(output);
        }
        var envelope = new java.util.LinkedHashMap<String, Object>();
        envelope.put("fragment", false);
        envelope.put("mlModelOutputs", outputs);
        return envelope;
    }

    static Object apply(Object input, List<?> config) {
        return compile(config).apply(input);
    }

    private static UnaryOperator<Object> compile(Object config) {
        var steps = new ArrayList<UnaryOperator<Object>>();
        for (Object item : config instanceof Map ? List.of(config) : configs(config)) {
            if (!(item instanceof Map<?, ?> spec)) throw new IllegalArgumentException("Expected processor configuration");
            steps.add(step(spec));
        }
        return input -> {
            Object result = input;
            for (var step : steps) {
                try {
                    result = step.apply(result);
                } catch (RuntimeException failure) {
                    // A runtime conversion failure leaves the current value intact.
                }
            }
            return result;
        };
    }

    private static String required(Map<?, ?> spec, String key) {
        if (spec.get(key) instanceof String value && !value.isBlank()) return value;
        throw new IllegalArgumentException("Expected nonempty processor " + key);
    }

    private static UnaryOperator<Object> step(Map<?, ?> spec) {
        String type = required(spec, "type").toLowerCase(Locale.ROOT);
        Object fallback = spec.get("default");
        return switch (type) {
            case "to_string" -> Boolean.TRUE.equals(spec.get("escape_json")) ? input -> escape(text(input)) : MlProcessors::text;
            case "extract_json" -> {
                String kind = spec.get("extract_type") instanceof String k ? k.toLowerCase(Locale.ROOT) : "auto";
                if (!List.of("auto", "object", "array").contains(kind)) throw new IllegalArgumentException("Invalid extract_type");
                yield input -> extract(input, kind, fallback);
            }
            case "jsonpath_filter" -> {
                String path = required(spec, "path");
                yield input -> {
                    try {
                        return JsonPath.read(text(input), path);
                    } catch (RuntimeException failure) {
                        return fallback == null ? input : fallback;
                    }
                };
            }
            case "remove_jsonpath" -> {
                if (!(spec.get("paths") instanceof List<?> paths) || paths.isEmpty()) throw new IllegalArgumentException("Expected paths");
                for (var path : paths) {
                    if (!(path instanceof String s) || s.isBlank()) throw new IllegalArgumentException("Invalid path");
                }
                yield input -> {
                    var ctx = JsonPath.parse(text(input));
                    for (var path : paths) {
                        try {
                            ctx.delete((String) path);
                        } catch (RuntimeException missing) {
                            // Later paths may still match.
                        }
                    }
                    return ctx.json();
                };
            }
            case "set_field" -> {
                String path = required(spec, "path");
                boolean copy = spec.containsKey("source_path");
                if (copy == spec.containsKey("value") || !copy && spec.containsKey("default")) {
                    throw new IllegalArgumentException("Expected either value or source_path");
                }
                String source = copy ? required(spec, "source_path") : null;
                yield input -> {
                    var ctx = JsonPath.parse(text(input));
                    Object value = spec.get("value");
                    if (source != null) {
                        try {
                            value = ctx.read(source);
                        } catch (RuntimeException missing) {
                            value = fallback;
                        }
                        if (value == null && !spec.containsKey("default")) return input;
                    }
                    return set(ctx, path, value);
                };
            }
            case "process_and_set", "for_each" -> {
                String path = required(spec, "path");
                Object nested = spec.get("processors");
                if (!(nested instanceof Map) && configs(nested).isEmpty()) throw new IllegalArgumentException("Expected processors");
                var chain = compile(nested);
                if (type.equals("process_and_set")) yield input -> set(JsonPath.parse(text(input)), path, chain.apply(input));
                String target = path.endsWith("[*]") ? path.substring(0, path.length() - 3) : path;
                yield input -> {
                    var ctx = JsonPath.parse(text(input));
                    if (!(ctx.read(path) instanceof List<?> items) || items.isEmpty()) return input;
                    ctx.set(target, items.stream().map(chain).toList());
                    return ctx.json();
                };
            }
            case "regex_capture", "regex_replace" -> regex(type, spec);
            case "conditional" -> conditional(spec);
            default -> throw new IllegalArgumentException("Unknown processor type " + type);
        };
    }

    private static Object set(DocumentContext ctx, String path, Object value) {
        try {
            ctx.set(path, value);
        } catch (PathNotFoundException missing) {
            int dot = path.lastIndexOf('.');
            if (dot <= path.lastIndexOf('[')) throw missing;
            ctx.put(path.substring(0, dot), path.substring(dot + 1), value);
        }
        return ctx.json();
    }

    private static Object extract(Object input, String kind, Object fallback) {
        if (!(input instanceof String s)) return input;
        int object = kind.equals("array") ? -1 : s.indexOf('{');
        int array = kind.equals("object") ? -1 : s.indexOf('[');
        int start = object < 0 ? array : array < 0 ? object : Math.min(object, array);
        if (start >= 0) {
            try (var parser = JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY,
                    DeprecationHandler.IGNORE_DEPRECATIONS, s.substring(start))) {
                if (start == array) return parser.listOrderedMap();
                return parser.mapOrdered();
            } catch (IOException | RuntimeException invalid) {
                // The first opening delimiter determines the extraction attempt.
            }
        }
        return fallback == null ? input : fallback;
    }

    private static UnaryOperator<Object> regex(String type, Map<?, ?> spec) {
        var pattern = Pattern.compile(required(spec, "pattern"), Pattern.DOTALL);
        if (type.equals("regex_replace")) {
            String replacement = spec.get("replacement") instanceof String s ? s : "";
            boolean all = !spec.containsKey("replace_all") || Boolean.TRUE.equals(spec.get("replace_all"));
            return input -> {
                var matcher = pattern.matcher(text(input));
                return all ? matcher.replaceAll(replacement) : matcher.replaceFirst(replacement);
            };
        }
        Object raw = spec.containsKey("groups") ? spec.get("groups") : "1";
        if (raw instanceof String s && s.trim().startsWith("[") && s.trim().endsWith("]")) {
            String trimmed = s.trim();
            raw = List.of(trimmed.substring(1, trimmed.length() - 1).split(","));
        }
        var groups = new ArrayList<Integer>();
        for (var group : raw instanceof List<?> list ? list : List.of(raw)) groups.add(Integer.parseInt(group.toString().trim()));
        if (groups.isEmpty()) throw new IllegalArgumentException("Expected capture groups");
        return input -> {
            var matcher = pattern.matcher(text(input));
            if (!matcher.find()) return input;
            var values = new ArrayList<String>();
            for (int index : groups) if (index >= 0 && index <= matcher.groupCount()) values.add(matcher.group(index));
            return values.isEmpty() ? input : values.size() == 1 ? values.getFirst() : values;
        };
    }

    private record Route(String condition, UnaryOperator<Object> chain) {}

    private static UnaryOperator<Object> conditional(Map<?, ?> spec) {
        var routes = new ArrayList<Route>();
        for (Object route : configs(spec.get("routes"))) {
            if (route instanceof Map<?, ?> choices) choices.forEach((k, v) -> routes.add(new Route((String) k, compile(v))));
        }
        if (routes.isEmpty()) throw new IllegalArgumentException("Expected conditional routes");
        var fallback = compile(spec.get("default"));
        return input -> {
            Object value = input;
            if (spec.get("path") instanceof String path && !path.isEmpty()) {
                try {
                    value = JsonPath.read(text(input), path);
                } catch (PathNotFoundException missing) {
                    value = null;
                } catch (RuntimeException invalid) {
                    value = input;
                }
            }
            for (var route : routes) if (matches(route.condition(), value)) return route.chain().apply(input);
            return fallback.apply(input);
        };
    }

    private static boolean matches(String condition, Object value) {
        if (value == null || value instanceof net.minidev.json.JSONArray a && a.isEmpty()) {
            return condition.equals("null") || condition.equals("not_exists");
        }
        String s = value.toString();
        if (condition.equals("exists") || s.equals(condition)) return true;
        if (condition.startsWith("contains:")) return s.contains(condition.substring(9));
        try {
            if (condition.startsWith("regex:")) return Pattern.matches(condition.substring(6), s);
            double number = Double.parseDouble(s);
            if (condition.startsWith("==")) return Math.abs(number - Double.parseDouble(condition.substring(2))) < 1e-10;
            if (condition.startsWith(">=")) return number >= Double.parseDouble(condition.substring(2));
            if (condition.startsWith("<=")) return number <= Double.parseDouble(condition.substring(2));
            if (condition.startsWith(">")) return number > Double.parseDouble(condition.substring(1));
            if (condition.startsWith("<")) return number < Double.parseDouble(condition.substring(1));
        } catch (IllegalArgumentException invalid) {
            return false;
        }
        return false;
    }

    private static String escape(String s) {
        var out = new StringBuilder();
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"', '\\', '/' -> out.append('\\').append(c);
                case '\b' -> out.append("\\b");
                case '\t' -> out.append("\\t");
                case '\n' -> out.append("\\n");
                case '\f' -> out.append("\\f");
                case '\r' -> out.append("\\r");
                default -> {
                    if (c < 32 || c > 127) out.append(String.format(Locale.ROOT, "\\u%04X", (int) c));
                    else out.append(c);
                }
            }
        }
        return out.toString();
    }
}
