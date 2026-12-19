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
import static org.junit.Assert.assertTrue;

public class MlPipelineTest {
    @Test
    public void scheduledJobsWaitForClusterStateAndManagerElection() {
        var beforeJoin = MlRoutingSync.scheduledState(false, () -> {
            throw new AssertionError("cluster state read before initialization");
        });
        org.junit.Assert.assertFalse(MlRoutingSync.localManager(beforeJoin));
        var empty = org.opensearch.cluster.ClusterState.EMPTY_STATE;
        org.junit.Assert.assertSame(empty, MlRoutingSync.scheduledState(true, () -> empty));
        org.junit.Assert.assertFalse(MlRoutingSync.localManager(empty));
    }

    @Test
    public void outputPathsDistinguishLiteralKeysAndFullResponse() {
        var values = Map.of("a.b", 1, "a", Map.of("b", 2));
        assertEquals(1, InferenceMapping.outputField(values, "a.b", false, false));
        assertEquals(2, InferenceMapping.outputField(values, "a.b", false, true));
        assertEquals(values, InferenceMapping.outputField(values, "missing", true, true));
        assertEquals(values, InferenceMapping.outputField(values, "missing", true, false));
        assertEquals(values, InferenceMapping.outputField(values, null, false, false));
        var ex = assertThrows(RuntimeException.class, () -> InferenceMapping.outputField(values, "missing", false, true));
        assertEquals("An unexpected error occurred: model inference output cannot find such json path: missing", ex.getMessage());
    }

    @Test
    public void endpointPolicyChecksAllAddressesBeforeDispatch() throws Exception {
        var service = java.net.URI.create("https://model.example/predict");
        var other = service.resolve("/other");
        var local = java.net.InetAddress.getByName("127.0.0.1");
        var publicAddress = java.net.InetAddress.getByName("192.0.2.1");
        var allowed = List.of(java.util.regex.Pattern.compile(java.util.regex.Pattern.quote(service.toString())));
        var policy = new MlEndpointPolicy(true, List.of(), allowed);
        policy.validate(service, local);
        policy.validate(other, publicAddress);
        assertThrows(IllegalArgumentException.class, () -> policy.validate(other, publicAddress, local));
        assertThrows(IllegalArgumentException.class, () -> MlEndpointPolicy.PUBLIC.validate(service, local));
        assertThrows(IllegalArgumentException.class, () -> MlEndpointPolicy.PUBLIC.check(java.net.URI.create("https:/missing")));
        var denied = new MlEndpointPolicy(true, List.of(java.util.regex.Pattern.compile("127[.]0[.]0[.]1")), allowed);
        var failure = assertThrows(IllegalArgumentException.class, () -> denied.validate(service, publicAddress, local));
        assertEquals("Remote inference host name has restricted ip address: model.example", failure.getMessage());
    }

    @Test
    public void hostedToolChecksNestedInputsBeforeDispatch() {
        var schema = Map.of("type", "object", "required", List.of("indices"), "additionalProperties", false,
            "properties", Map.of("indices", Map.of("type", "array", "items", Map.of("type", "string"))));
        org.junit.Assert.assertTrue(MlMcpServer.valid(schema, Map.of("indices", List.of("a"))));
        for (Object bad : List.of(Map.of(), Map.of("indices", "a"), Map.of("indices", List.of(1)),
            Map.of("indices", List.of(), "extra", true))) {
            org.junit.Assert.assertFalse(MlMcpServer.valid(schema, bad));
        }
    }

    @Test
    public void streamingDecodesEventsAcrossLinesAndRejectsTruncation() throws Exception {
        String events = ": ping\r\n\r\ndata: {\"choices\":\r\ndata: [{\"delta\":{\"content\":\"hello\\n\"}}]}\r\n\r\n"
            + "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0}]}}]}\n\n";
        List<String> chunks = new java.util.ArrayList<>();
        MlStreaming.consume(stream(events + "data: [DONE]\n\n"), chunks::add);
        assertEquals(List.of("hello\n", "[{\"index\":0}]"), chunks);
        assertThrows(java.io.IOException.class, () -> MlStreaming.consume(stream(events), chunks::add));
        assertThrows(java.io.IOException.class, () -> MlStreaming.consume(stream("data: {\"error\":true}\n\n"), chunks::add));
        assertThrows(java.io.IOException.class, () -> MlStreaming.consume(stream("data: " + "a".repeat(1048576)), chunks::add));
    }

    private static java.io.InputStream stream(String text) {
        return new java.io.ByteArrayInputStream(text.getBytes(StandardCharsets.UTF_8));
    }

    @Test
    public void poolingRequiresRectangularVectors() {
        var rows = List.of(List.of(-2, 3), List.of(-4, 5));
        assertEquals(List.of(-3f, 4f), InferenceMapping.pool(rows, true));
        assertEquals(List.of(-2f, 5f), InferenceMapping.pool(rows, false));
        for (Object bad : List.of("x", List.of(), List.of(1), List.of(List.of(1), 2), List.of(List.of(1), List.of()))) {
            assertThrows(IllegalArgumentException.class, () -> InferenceMapping.pool(bad, true));
        }
    }

    @Test
    public void extensionRoundTripsTheStockMap() throws Exception {
        var values = Map.<String, Object>of("prompt", "question", "dimensions", List.of(2, 3));
        var ext = new InferenceExtension(values);
        try (var bytes = new BytesStreamOutput()) {
            ext.writeTo(bytes);
            assertEquals(values, bytes.bytes().streamInput().readMap());
            assertEquals(ext, new InferenceExtension(bytes.bytes().streamInput()));
        }
        var settings = new LinkedHashMap<String, Object>();
        settings.put("model_id", "m");
        settings.put("one_to_one", true);
        settings.put("output_map", List.of(Map.of("ext.ml_inference.summary", "lower")));
        assertThrows(IllegalArgumentException.class, () -> new InferenceMapping("t", settings, InferenceMapping.Stage.RESPONSE));
    }

    @Test
    public void scratchpadRetainsNotesWithinOneRun() {
        Map<String, String> p = new LinkedHashMap<>();
        assertEquals("Scratchpad is empty.", MlAgentRunner.scratchpad(false, p));
        assertThrows(IllegalArgumentException.class, () -> MlAgentRunner.scratchpad(true, p));
        p.put("notes", "one");
        assertEquals("Wrote to scratchpad: one", MlAgentRunner.scratchpad(true, p));
        p.put("notes", "two");
        p.put("return_history", "true");
        assertEquals("Scratchpad updated. Full content:\n- one\n- two", MlAgentRunner.scratchpad(true, p));
        p.put("persistent_notes", "one");
        assertEquals("Notes from scratchpad:\n- one\n- two", MlAgentRunner.scratchpad(false, p));
        p.put("persistent_notes", "three");
        assertEquals("Notes from scratchpad:\n- one\n- two\n- three", MlAgentRunner.scratchpad(false, p));
    }

    @Test
    public void connectorStatusMappingOverridesDefaultFields() {
        var connector = Map.of("batch_job_status", Map.of("field_name", "phase", "mapping", Map.of("done", "COMPLETED")));
        assertEquals("COMPLETED", MlBatch.state(null, connector, Map.of("phase", "done", "status", "failed"), "RUNNING"));
        assertEquals("RUNNING", MlBatch.state(null, connector, Map.of("phase", "working"), "RUNNING"));
    }

    @Test
    public void incompleteControllerPatchesPreserveExistingBudgets() {
        var active = Map.of("limit", "3", "unit", "DAYS");
        var pending = Map.of("limit", "3");
        var users = Map.of("a", active, "b", pending);
        assertEquals(Map.of("a", active), MlControllers.completeRules(users));
        assertEquals(false, MlControllers.requiresDeployment(users, Map.of("a", pending)));
        assertEquals(false, MlControllers.requiresDeployment(users, Map.of("c", pending)));
        assertEquals(false, MlControllers.requiresDeployment(users, Map.of("b", Map.of("limit", "6"))));
        assertEquals(true, MlControllers.requiresDeployment(users, Map.of("b", Map.of("unit", "DAYS"))));
        assertEquals(true, MlControllers.requiresDeployment(users, Map.of("a", Map.of("limit", "6"))));
        assertEquals(true, MlControllers.requiresDeployment(users, Map.of("c", active)));
    }

    @Test
    public void controllerUsesPathIdAndValidatesEveryUserBudget() {
        var rule = Map.of("limit", "1", "unit", "DAYS");
        var body = Map.<String, Object>of("model_id", "ignored", "user_rate_limiter", Map.of("peer", rule));
        assertEquals(Map.of("model_id", "model", "user_rate_limiter", Map.of("peer", rule)), MlControllers.document("model", body));
        for (String part : rule.keySet()) {
            var patch = Map.of("peer", Map.of(part, rule.get(part)));
            assertEquals(patch, MlControllers.document("model", Map.of("user_rate_limiter", patch)).get("user_rate_limiter"));
        }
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
    public void agentResultUsesFirstFlowOutputAndVerboseChatTensors() {
        String dsl = "{\"query\":{\"term\":{\"version\":\"2.0\"}}}";
        var tools = List.of(Map.of("result", dsl), Map.of("result", "later"));
        var flow = AgentSearchClient.result(Map.of("inference_results", List.of(Map.of("output", tools))), true, "");
        assertEquals(dsl.replace("2.0", "2"), flow.dslQuery());
        for (String style : List.of("openai/v1/chat/completions", "bedrock/converse/claude")) {
            var args = Map.of("index_name", "products");
            var function = Map.of("name", "QueryPlanningTool", "arguments", MlCommons.json(args));
            var openai = Map.of("choices", List.of(Map.of("message", Map.of("content", "plan", "tool_calls", List.of(Map.of("function", function))))));
            var claude = Map.of("output", Map.of("message", Map.of("content", List.of(Map.of("text", "plan"),
                Map.of("toolUse", Map.of("name", "QueryPlanningTool", "input", args))))));
            var chat = List.of(Map.of("name", "memory_id", "result", "memory"),
                Map.of("name", "response", "result", "intermediate"),
                Map.of("name", "response", "result", MlCommons.json(style.startsWith("openai") ? openai : claude)),
                Map.of("name", "response", "result", "prefix {\"dsl_query\":" + dsl + "} suffix"));
            var result = AgentSearchClient.result(Map.of("inference_results", List.of(Map.of("output", chat))), false, style);
            assertEquals("memory", result.memoryId());
            assertEquals("products", result.selectedIndex());
            assertEquals("plan", result.agentStepsSummary());
            assertEquals(flow.dslQuery(), result.dslQuery());
        }
        assertThrows(IllegalArgumentException.class, () -> AgentSearchClient.result(Map.of(), true, ""));
        assertThrows(IllegalArgumentException.class, () -> AgentSearchClient.result(Map.of(), false, ""));
    }

    @Test
    public void lateWorkerReportsCannotConfirmAReplacementDeployment() {
        var initial = new MlRoutingSync.Revision(1, 8, 1);
        var replacement = new MlRoutingSync.Revision(1, 10, 1);
        Map<String, Object> plan = Map.of("planning_worker_nodes", List.of("B"));
        var late = List.of("A");
        assertEquals(-1, replacement.confirmedWorkers(initial, plan, late));
        assertEquals(-1, replacement.confirmedWorkers(null, plan, List.of("B")));
        assertEquals(-1, new MlRoutingSync.Revision(2, 10, 1).confirmedWorkers(replacement, plan, late));
        assertEquals(-1, new MlRoutingSync.Revision(1, 10, 2).confirmedWorkers(replacement, plan, late));
        assertEquals(0, replacement.confirmedWorkers(replacement, plan, late));
        assertEquals(1, replacement.confirmedWorkers(replacement, plan, List.of("A", "B")));
        assertEquals(2, replacement.confirmedWorkers(replacement, Map.of("deploy_to_all_nodes", true), List.of("A", "B")));
    }

    @Test
    public void deploymentGraceHasTwoStrictBounds() {
        long now = 1710000000000L;
        assertTrue(MlRoutingSync.inGrace(now - 19999, now));
        assertTrue(MlRoutingSync.inGrace(Long.toString(now + 19999), now));
        assertTrue(MlRoutingSync.inGrace(java.time.Instant.ofEpochMilli(now).toString(), now));
        for (Object stamp : List.of(now - 20000, now + 20000, "invalid", Long.MAX_VALUE, Long.MIN_VALUE)) {
            assertEquals(false, MlRoutingSync.inGrace(stamp, now));
        }
        assertEquals(false, MlRoutingSync.inGrace(null, now));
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
