/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** Retention settings for memory containers. Omission inherits defaults, explicit null clears them. */
final class MlRetention {
    private MlRetention() {}

    static void configure(MlCommons ml, Map<String, Object> input, Map<String, Object> target, boolean create) {
        String key = "retention_policy";
        if (input.containsKey(key) && input.get(key) == null) {
            target.put(key, null);
            return;
        }
        Map<String, Object> policy = new LinkedHashMap<>();
        if (input.containsKey(key)) {
            if (!(input.get(key) instanceof Map<?, ?> rules)) throw new IllegalArgumentException("Expected a retention policy object");
            rules.forEach((name, rule) -> policy.put(name.toString(), rule(name.toString(), rule)));
        }
        if (!ml.setting(MlSettings.ML_COMMONS_MEMORY_RETENTION_ENABLED)) {
            if (!policy.isEmpty()) {
                throw new org.opensearch.OpenSearchStatusException(MlSettings.ML_COMMONS_MEMORY_RETENTION_DISABLED_MESSAGE,
                    org.opensearch.core.rest.RestStatus.FORBIDDEN);
            }
            return;
        }
        if (create && policy.isEmpty()) defaults(ml, policy);
        if (!policy.isEmpty()) target.put(key, policy);
    }

    static void defaults(MlCommons ml, Map<String, Object> policy) {
        Map<String, Object> sessions = new LinkedHashMap<>();
        int days = ml.setting(MlSettings.ML_COMMONS_MEMORY_DEFAULT_SESSION_RETENTION_DAYS);
        int count = ml.setting(MlSettings.ML_COMMONS_MEMORY_DEFAULT_SESSION_MAX_COUNT);
        if (days > 0) sessions.put("retention_days", days);
        if (count > 0) sessions.put("max_count", count);
        if (!sessions.isEmpty()) policy.put("sessions", sessions);
        int facts = ml.setting(MlSettings.ML_COMMONS_MEMORY_DEFAULT_LONG_TERM_MAX_COUNT);
        int history = ml.setting(MlSettings.ML_COMMONS_MEMORY_DEFAULT_HISTORY_MAX_COUNT);
        if (facts > 0) policy.put("long-term", Map.of("max_count", facts));
        if (history > 0) policy.put("history", Map.of("max_count", history));
    }

    private static Map<String, Object> rule(String name, Object value) {
        if (name.equals("working")) {
            throw new IllegalArgumentException("Working memory retention cannot be configured directly. Working memory is deleted when its parent session expires."
                + " To control message lifetime, configure retention on \"sessions\" instead.");
        }
        if (!List.of("sessions", "history", "long-term").contains(name)) throw new IllegalArgumentException("unknown memory type: " + name);
        if (!(value instanceof Map<?, ?> map)) throw new IllegalArgumentException("Expected a retention rule object");
        Map<String, Object> rule = new LinkedHashMap<>();
        for (String key : List.of("retention_days", "max_count")) {
            if (!map.containsKey(key)) continue;
            if (map.get(key) == null) {
                rule.put(key, null);
                continue;
            }
            int number = Integer.parseInt(map.get(key).toString());
            if (number <= 0) throw new IllegalArgumentException(key + " must be a positive integer or null");
            if (name.equals("history") && key.equals("retention_days")) {
                throw new IllegalArgumentException("retention_days is not supported for history memory type");
            }
            rule.put(key, number);
        }
        return rule;
    }
}
