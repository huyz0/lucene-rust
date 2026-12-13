/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.junit.Test;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.commons.authuser.User;
import org.opensearch.common.io.stream.BytesStreamOutput;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.common.io.stream.BytesStreamInput;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertThrows;

public class MlPipelineTest {
    @Test
    public void controllerUsesPathIdAndValidatesEveryUserBudget() {
        var rule = Map.of("limit", "1", "unit", "DAYS");
        var body = Map.<String, Object>of("model_id", "ignored", "user_rate_limiter", Map.of("peer", rule));
        assertEquals(Map.of("model_id", "model", "user_rate_limiter", Map.of("peer", rule)), MlControllers.document("model", body));
        for (String invalid : List.of("Infinity", "NaN", "-1", "bad")) {
            var rules = Map.of("peer", rule, "other", Map.of("limit", invalid, "unit", "HOURS"));
            assertThrows(IllegalArgumentException.class, () -> MlControllers.document("model", Map.of("user_rate_limiter", rules)));
        }
        assertThrows(IllegalArgumentException.class, () -> MlControllers.document("model", Map.of()));
    }

    @Test
    public void templateSubstitutionPreservesJsonTypesAndEscapesStrings() {
        String template = "{\"message\":\"prefix " + "$" + "{v} suffix\",\"number\":" + "$" + "{n},\"list\":" + "$" + "{xs}}";
        String input = "two \"quotes\", a backslash \\ and $1";
        String json = InferenceMapping.substitute(template, Map.of("v", input, "n", 42, "xs", List.of("a", "b")));
        assertEquals(Map.of("message", "prefix " + input + " suffix", "number", 42, "list", List.of("a", "b")),
            MlCommons.parse(json.getBytes(StandardCharsets.UTF_8)));
    }

    @Test
    public void agentResultPreservesKeywordAndUsesFinalTool() {
        String dsl = "{\"query\":{\"term\":{\"version\":\"2.0\"}}}";
        var tools = List.of(Map.of("name", "first", "result", "intermediate"), Map.of("name", "last", "result", dsl));
        var flow = AgentSearchClient.result(Map.of("inference_results", List.of(Map.of("output", tools))), true);
        assertEquals(dsl, flow.dslQuery());
        var chat = List.of(Map.of("name", "memory_id", "result", "memory"),
            Map.of("name", "response", "dataAsMap", Map.of("response", "{\"dsl_query\":" + dsl + "}")));
        var result = AgentSearchClient.result(Map.of("inference_results", List.of(Map.of("output", chat))), false);
        assertEquals("memory", result.memoryId());
        assertEquals(dsl, result.dslQuery());
        assertThrows(IllegalArgumentException.class, () -> AgentSearchClient.result(Map.of(), true));
    }

    @Test
    public void resourceModesAndRevocation() {
        var owner = new MlResourceAccess(User.parse("owner|alpha|ml_test|"), false);
        var peer = new MlResourceAccess(User.parse("peer|alpha|ml_test|"), false);
        var other = new MlResourceAccess(User.parse("other|beta|ml_test|"), false);
        var admin = new MlResourceAccess(User.parse("admin|admin|all_access|"), false);
        Map<String, Object> group = new LinkedHashMap<>();
        owner.create(Map.of("owner", Map.of("name", "peer")), group);
        owner.check(group);
        admin.check(group);
        assertThrows(OpenSearchStatusException.class, () -> peer.check(group));
        assertThrows(IllegalArgumentException.class, () -> other.update(group, Map.of("access_mode", "public"), group));
        assertThrows(IllegalArgumentException.class, () -> owner.create(Map.of("backend_roles", List.of("beta")), group));
        assertThrows(IllegalArgumentException.class, () -> owner.create(Map.of("access_mode", "restricted"), group));
        assertThrows(IllegalArgumentException.class, () -> admin.create(Map.of("add_all_backend_roles", true), new LinkedHashMap<>()));
        owner.update(group, Map.of("add_all_backend_roles", true), group);
        peer.check(group);
        assertThrows(OpenSearchStatusException.class, () -> other.check(group));
        Map<String, Object> update = new LinkedHashMap<>();
        owner.update(group, Map.of("access_mode", "private"), update);
        assertEquals(List.of(), update.get("backend_roles"));
        group.putAll(update);
        assertThrows(OpenSearchStatusException.class, () -> peer.check(group));
    }

    @Test
    public void generativeParametersTransport() throws Exception {
        var params = new GenerativeQAParameters("memory", "mock", "question", "system", "user", 300, 2, 30, "answer");
        BytesStreamOutput out = new BytesStreamOutput();
        params.writeTo(out);
        var in = new BytesStreamInput(BytesReference.toBytes(out.bytes()));
        assertEquals(params, new GenerativeQAParameters(in));
        assertEquals(0, in.available());
        assertThrows(IllegalArgumentException.class, () -> new GenerativeQAParameters(null, "mock", null, null, null, 1, 1, 30, null));
    }
}
