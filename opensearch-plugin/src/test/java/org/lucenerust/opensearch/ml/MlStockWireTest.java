/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;

import java.io.IOException;
import java.util.List;
import java.util.Map;
import org.junit.Test;
import org.opensearch.cluster.node.DiscoveryNode;
import org.opensearch.cluster.node.DiscoveryNodes;
import org.opensearch.core.common.transport.TransportAddress;
import org.opensearch.common.io.stream.BytesStreamOutput;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.common.io.stream.BytesStreamInput;

/** Stock ml-commons' prediction request and response layout ({@code MLPredictionTaskRequest}, {@code MLTaskResponse}, 3.9.0). */
public class MlStockWireTest {
    private static DiscoveryNode worker(String id, int port) {
        return new DiscoveryNode(id, id, new TransportAddress(java.net.InetAddress.getLoopbackAddress(), port),
            Map.of(), java.util.Set.of(), org.opensearch.Version.CURRENT);
    }

    @Test
    public void workerReportsExcludeUnloadedAndRestartedNodes() {
        var local = worker("local", 9300);
        var remote = worker("remote", 9301);
        var nodes = DiscoveryNodes.builder().add(local).add(remote).localNodeId("local").build();
        var routes = new MlStockNodes();
        var model = Map.<String, Object>of("model_state", "DEPLOYED", "planning_worker_nodes", List.of("remote", "local"));
        assertEquals(List.of("remote"), routes.predictionWorkers(nodes, "m", model));
        routes.publish(nodes, Map.of());
        assertEquals(List.of(), routes.predictionWorkers(nodes, "m", model));
        routes.publish(nodes, Map.of("m", List.of("local", "remote")));
        assertEquals(List.of("remote"), routes.predictionWorkers(nodes, "m", model));
        var restarted = DiscoveryNodes.builder().add(local).add(worker("remote", 9301)).localNodeId("local").build();
        assertEquals(List.of(), routes.predictionWorkers(restarted, "m", model));
        routes.publish(restarted, Map.of("m", List.of("remote")));
        assertEquals(List.of("remote"), routes.predictionWorkers(restarted, "m", model));
        assertEquals(List.of(), routes.predictionWorkers(restarted, "m", Map.of("model_state", "UNDEPLOYED")));
    }

    @Test
    public void managerRestoresWithoutChangingCustomTargets() throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        new MlStockNodes.RestoreRequest("m", new String[] { "n" }).writeTo(out);
        var in = new BytesStreamInput(BytesReference.toBytes(out.bytes()));
        // ActionRequest parent task, request ID, dispatch, model, targets, async, user initiated, tenant.
        assertEquals("", in.readString());
        java.util.UUID.fromString(in.readString());
        assertEquals(true, in.readBoolean());
        assertEquals("m", in.readString());
        assertArrayEquals(new String[] { "n" }, in.readOptionalStringArray());
        assertEquals(false, in.readBoolean());
        assertEquals(false, in.readBoolean());
        assertEquals(null, in.readOptionalString());
        assertEquals(0, in.available());
    }

    @Test
    public void routingGatherPublishAndClearAreDistinct() throws IOException {
        routingRoundTrip(null);
        routingRoundTrip(Map.of("model", List.of("worker-1", "worker-2")));
        routingRoundTrip(Map.of());
    }

    private static void routingRoundTrip(Map<String, List<String>> table) throws IOException {
        var request = new MlStockNodeActions.SyncUpRequest(new String[] { "worker-1", "worker-2" }, table);
        BytesStreamOutput out = new BytesStreamOutput();
        new MlStockNodeActions.SyncUpNodeRequest(request).writeTo(out);
        var in = new BytesStreamInput(BytesReference.toBytes(out.bytes()));
        var parsed = new MlStockNodeActions.SyncUpNodeRequest(in).request;
        assertEquals(table == null, parsed.deployedModels);
        assertEquals(table, parsed.routing);
        assertEquals(0, in.available());
    }

    private static byte[] request(String model, String function, Map<String, Object> body) throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        MlStockWire.writeRequest(out, model, function, body);
        return BytesReference.toBytes(out.bytes());
    }

    private static MlStockWire.Predict read(byte[] b) throws IOException {
        return MlStockWire.readRequest(new BytesStreamInput(b));
    }

    @Test
    public void textDocsRequestIsStocksLayout() throws IOException {
        byte[] got = request("m1", "TEXT_EMBEDDING", Map.of("text_docs", List.of("a", "b")));
        BytesStreamInput in = new BytesStreamInput(got);
        in.readString();
        assertEquals(false, in.readBoolean());
        assertEquals("m1", in.readOptionalString());
        assertEquals(10, in.readVInt());
        assertEquals(false, in.readBoolean());
        assertEquals(true, in.readBoolean());
        assertEquals(2, in.readVInt());
        assertEquals(2, in.readInt());
        assertEquals("a", in.readOptionalString());
        assertEquals("b", in.readOptionalString());
        assertEquals(false, in.readBoolean());
        assertEquals(1, in.readInt());
        assertEquals(false, in.readBoolean());
        assertEquals(false, in.readBoolean());
        assertEquals(null, in.readOptionalString());
        assertEquals(0, in.available());
    }

    @Test
    public void tenantSurvivesPredictionTransport() throws IOException {
        var out = new BytesStreamOutput();
        MlStockWire.writeRequest(out, "m", "TEXT_EMBEDDING", Map.of("text_docs", List.of("hello")), null, false, "blue");
        var in = new BytesStreamInput(BytesReference.toBytes(out.bytes()));
        assertEquals("blue", MlStockWire.readRequest(in).tenant());
        assertEquals(0, in.available());
    }

    @Test
    public void stockUserSurvivesPredictionTransport() throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        var user = org.opensearch.commons.authuser.User.parse("owner|team1,team2|ml_test|");
        MlStockWire.writeRequest(out, "m", "TEXT_EMBEDDING", Map.of("text_docs", List.of("hello")), user);
        var in = new BytesStreamInput(BytesReference.toBytes(out.bytes()));
        var decoded = MlStockWire.readRequest(in);
        assertEquals("owner", decoded.user().getName());
        assertEquals(List.of("team1", "team2"), decoded.user().getBackendRoles());
        assertEquals(List.of("ml_test"), decoded.user().getRoles());
        assertEquals(0, in.available());
    }

    @Test
    public void requestsRoundTrip() throws IOException {
        MlStockWire.Predict docs = read(request("m", "TEXT_EMBEDDING", Map.of("text_docs", List.of("x", "y"), "parameters", Map.of("content_type", "query"))));
        assertEquals("m", docs.modelId());
        assertEquals("TEXT_EMBEDDING", docs.function());
        assertEquals(List.of("x", "y"), docs.body().get("text_docs"));
        assertEquals(Map.of("content_type", "QUERY"), docs.body().get("parameters"));

        MlStockWire.Predict sim = read(request("m", "TEXT_SIMILARITY", Map.of("query_text", "q", "text_docs", List.of("d1", "d2"))));
        assertEquals("q", sim.body().get("query_text"));
        assertEquals(List.of("d1", "d2"), sim.body().get("text_docs"));

        MlStockWire.Predict remote = read(request("m", "REMOTE", Map.of("parameters", Map.of("input", "[\"hi\"]", "n", 3))));
        assertEquals(Map.of("input", "[\"hi\"]", "n", "3"), remote.body().get("parameters"));
    }

    @Test
    public void stockRemoteHighlightKeepsTheQuestionAnsweringDataset() throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        out.writeString("request");
        out.writeBoolean(false);
        out.writeOptionalString("highlight");
        out.writeVInt(MlStockWire.FUNCTIONS.indexOf("REMOTE"));
        out.writeBoolean(false);
        out.writeBoolean(true);
        out.writeVInt(MlStockWire.INPUT_TYPES.indexOf("QUESTION_ANSWERING"));
        out.writeString("weather");
        out.writeString("Weather today.");
        out.writeInt(1);
        out.writeBoolean(true);
        out.writeVInt(MlStockWire.FUNCTIONS.indexOf("QUESTION_ANSWERING"));
        out.writeBoolean(false);
        out.writeOptionalString(null);
        var input = read(BytesReference.toBytes(out.bytes()));
        assertEquals("QUESTION_ANSWERING", input.params().get("algorithm"));
        assertEquals(Map.of("question", "weather", "context", "Weather today."), input.body());
    }

    @Test
    public void responseRoundTripsTensors() throws IOException {
        Map<String, Object> tensor = Map.of(
            "name", "sentence_embedding", "data_type", "FLOAT32", "shape", List.of(2), "data", List.of(0.5f, -1.0f)
        );
        Map<String, Object> other = Map.of("name", "response", "dataAsMap", Map.of("k", "v"));
        Map<String, Object> json = Map.of("inference_results", List.of(Map.of("output", List.of(tensor, other), "status_code", 200)));
        BytesStreamOutput out = new BytesStreamOutput();
        MlStockWire.writeResponse(out, json);
        Map<String, Object> back = MlStockWire.readResponse(new BytesStreamInput(BytesReference.toBytes(out.bytes())));
        BytesStreamOutput again = new BytesStreamOutput();
        MlStockWire.writeResponse(again, back);
        assertArrayEquals(BytesReference.toBytes(out.bytes()), BytesReference.toBytes(again.bytes()));
        List<?> results = (List<?>) back.get("inference_results");
        Map<?, ?> first = (Map<?, ?>) results.get(0);
        assertEquals(200, first.get("status_code"));
        Map<?, ?> t = (Map<?, ?>) ((List<?>) first.get("output")).get(0);
        assertEquals("FLOAT32", t.get("data_type"));
        assertEquals(List.of(0.5f, -1.0f), t.get("data"));
    }
}
