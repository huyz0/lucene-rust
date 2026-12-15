/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;

import java.io.IOException;
import java.time.Instant;
import java.util.List;
import java.util.Map;
import org.junit.Test;
import org.opensearch.action.support.nodes.BaseNodesRequest;
import org.opensearch.common.io.stream.BytesStreamOutput;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.common.io.stream.BytesStreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;

/** The node-level requests of stock ml-commons (3.9.0) as this node reads them, written here in stock's layout. */
public class MlStockNodeActionsTest {
    /** {@code MLDeployModelNodesRequest}: the nodes request, then {@code MLDeployModelInput} with its {@code MLTask}. */
    private static final class StockDeploy extends BaseNodesRequest<StockDeploy> {
        StockDeploy() {
            super(new String[] { "n1", "n2" });
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            out.writeString("model-1");
            out.writeString("task-1");
            out.writeOptionalString("hash");
            out.writeInt(3);
            out.writeString("coordinator");
            out.writeOptionalBoolean(true);
            // MLTask
            out.writeOptionalString("task-1");
            out.writeOptionalString("model-1");
            out.writeVInt(3);
            out.writeVInt(12);
            out.writeVInt(1);
            out.writeBoolean(false);
            out.writeOptionalFloat(null);
            out.writeOptionalString(null);
            out.writeStringCollection(List.of("n1", "n2"));
            out.writeInstant(Instant.ofEpochMilli(1000));
            out.writeInstant(Instant.ofEpochMilli(2000));
            out.writeOptionalString(null);
            out.writeBoolean(false);
            out.writeBoolean(false);
            out.writeBoolean(true);
            out.writeMap(Map.of("job", "j"), StreamOutput::writeString, StreamOutput::writeGenericValue);
            out.writeBoolean(false);
            out.writeOptionalString("tenant");
            out.writeOptionalString("tenant");
        }
    }

    @Test
    public void deployRequestIsRead() throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        new StockDeploy().writeTo(out);
        BytesStreamInput in = new BytesStreamInput(BytesReference.toBytes(out.bytes()));
        MlStockNodeActions.DeployRequest r = new MlStockNodeActions.DeployRequest(in);
        assertEquals("model-1", r.modelId);
        assertEquals("task-1", r.taskId);
        assertEquals("coordinator", r.coordinatingNodeId);
        assertEquals("tenant", r.tenantId);
        assertEquals(0, in.available());
    }

    /** A nodes request whose own fields are written by {@code body}. */
    private static final class Nodes extends BaseNodesRequest<Nodes> {
        private final java.util.function.Consumer<StreamOutput> body;

        Nodes(java.util.function.Consumer<StreamOutput> body) {
            super(new String[] { "n1" });
            this.body = body;
        }

        @Override
        public void writeTo(StreamOutput out) throws IOException {
            super.writeTo(out);
            body.accept(out);
        }
    }

    @Test
    public void undeployRequestIsRead() throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        new Nodes(o -> {
            try {
                o.writeOptionalStringArray(new String[] { "m1", "m2" });
                o.writeOptionalString(null);
            } catch (IOException e) {
                throw new java.io.UncheckedIOException(e);
            }
        }).writeTo(out);
        BytesStreamInput in = new BytesStreamInput(BytesReference.toBytes(out.bytes()));
        MlStockNodeActions.UndeployRequest r = new MlStockNodeActions.UndeployRequest(in);
        assertArrayEquals(new String[] { "m1", "m2" }, r.modelIds);
        BytesStreamOutput encoded = new BytesStreamOutput();
        r.writeTo(encoded);
        assertArrayEquals(BytesReference.toBytes(out.bytes()), BytesReference.toBytes(encoded.bytes()));
        assertEquals(0, in.available());
    }

    @Test
    public void syncUpRequestIsRead() throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        new Nodes(o -> {
            try {
                o.writeBoolean(true);
                o.writeBoolean(false);
                o.writeBoolean(false);
                o.writeBoolean(true);
                o.writeMap(Map.of("m1", java.util.Set.of("n1")), StreamOutput::writeString, StreamOutput::writeStringCollection);
                o.writeBoolean(true);
                o.writeMap(Map.of("t1", java.util.Set.of("n1")), StreamOutput::writeString, StreamOutput::writeStringCollection);
                o.writeBoolean(false);
                o.writeBoolean(false);
                o.writeBoolean(true);
            } catch (IOException e) {
                throw new java.io.UncheckedIOException(e);
            }
        }).writeTo(out);
        BytesStreamInput in = new BytesStreamInput(BytesReference.toBytes(out.bytes()));
        assertEquals(true, new MlStockNodeActions.SyncUpRequest(in).deployedModels);
        assertEquals(0, in.available());
    }

    @Test
    public void textDocumentsOfARemoteModelRunAsEmbeddings() {
        assertEquals("TEXT_EMBEDDING", RemoteModels.algorithm("REMOTE", Map.of("text_docs", List.of("a"))));
        assertEquals("TEXT_SIMILARITY", RemoteModels.algorithm("REMOTE", Map.of("text_docs", List.of("a"), "query_text", "q")));
        assertEquals("REMOTE", RemoteModels.algorithm("REMOTE", Map.of("parameters", Map.of())));
        assertEquals("REMOTE", RemoteModels.algorithm(null, Map.of()));
        assertEquals("TEXT_EMBEDDING", RemoteModels.algorithm("TEXT_EMBEDDING", Map.of("text_docs", List.of("a"))));
    }
}
