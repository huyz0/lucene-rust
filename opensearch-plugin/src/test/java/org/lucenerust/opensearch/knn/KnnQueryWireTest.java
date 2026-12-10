/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn;

import static org.junit.Assert.assertArrayEquals;
import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertTrue;

import java.io.IOException;
import java.util.Map;
import org.junit.Test;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.common.io.stream.BytesStreamInput;
import org.opensearch.common.io.stream.BytesStreamOutput;

/**
 * The {@code knn} query's stream layout is stock k-NN's ({@code KNNQueryBuilderParser.streamOutput}, 3.9.0),
 * so a stock node reads what this node sends and the reverse.
 */
public class KnnQueryWireTest {
    private static byte[] bytes(KnnQueryBuilder q) throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        q.writeTo(out);
        return BytesReference.toBytes(out.bytes());
    }

    private static KnnQueryBuilder read(byte[] b) throws IOException {
        return new KnnQueryBuilder(new BytesStreamInput(b));
    }

    /** Stock's layout written by hand: boost, name, then the fields in {@code streamOutput}'s order. */
    private static BytesStreamOutput stockHeader() throws IOException {
        BytesStreamOutput out = new BytesStreamOutput();
        out.writeFloat(1.0f);
        out.writeOptionalString(null);
        return out;
    }

    @Test
    public void plainQueryIsStocksLayout() throws IOException {
        KnnQueryBuilder q = new KnnQueryBuilder("vec", new float[] { 1f, 2f }, 5);
        BytesStreamOutput expected = stockHeader();
        expected.writeString("vec");
        expected.writeFloatArray(new float[] { 1f, 2f });
        expected.writeOptionalInt(5);
        expected.writeOptionalNamedWriteable(null);
        expected.writeOptionalBoolean(false);
        expected.writeOptionalFloat(null);
        expected.writeOptionalFloat(null);
        expected.writeBoolean(false);
        expected.writeOptionalFloat(null);
        expected.writeOptionalBoolean(null);
        expected.writeOptionalVInt(null);
        assertArrayEquals(BytesReference.toBytes(expected.bytes()), bytes(q));
    }

    @Test
    public void roundTripKeepsEveryStockField() throws IOException {
        KnnQueryBuilder q = KnnQueryBuilder.builder()
            .fieldName("vec")
            .vector(new float[] { 0.5f, -1f, 3f })
            .k(7)
            .methodParameters(Map.of("ef_search", 64, "nprobes", 9))
            .rescoreContext(new RescoreContext(2.5f, true))
            .expandNested(true)
            .ignoreUnmapped(true)
            .build();
        KnnQueryBuilder back = read(bytes(q));
        assertEquals(q, back);
    }

    @Test
    public void methodParametersUseStocksFixedOrderThenTheGenericMap() throws IOException {
        KnnQueryBuilder q = KnnQueryBuilder.builder()
            .fieldName("v")
            .vector(new float[] { 1f })
            .k(3)
            .methodParameters(Map.of("ef_search", 11))
            .build();
        BytesStreamOutput expected = stockHeader();
        expected.writeString("v");
        expected.writeFloatArray(new float[] { 1f });
        expected.writeOptionalInt(3);
        expected.writeOptionalNamedWriteable(null);
        expected.writeOptionalBoolean(false);
        expected.writeOptionalFloat(null);
        expected.writeOptionalFloat(null);
        expected.writeBoolean(true);
        expected.writeString("ef_search");
        expected.writeGenericValue(11);
        expected.writeString("nprobes");
        expected.writeGenericValue(null);
        expected.writeMap(Map.of(), StreamOutputWriters.STRING, StreamOutputWriters.GENERIC);
        expected.writeOptionalFloat(null);
        expected.writeOptionalBoolean(null);
        expected.writeOptionalVInt(null);
        assertArrayEquals(BytesReference.toBytes(expected.bytes()), bytes(q));
    }

    @Test
    public void disabledRescoreIsStocksExplicitlyDisabledContext() throws IOException {
        KnnQueryBuilder q = KnnQueryBuilder.builder().fieldName("v").vector(new float[] { 1f }).k(3).rescoreContext(new RescoreContext(1.0f, false)).build();
        KnnQueryBuilder back = read(bytes(q));
        assertEquals(q, back);
    }

    @Test
    public void groupedSearchAndExplorationSlackRideInTheGenericMethodParameterMap() throws IOException {
        String json = "{\"vec\":{\"vector\":[1,2],\"k\":3,\"group_by\":\"g\",\"group_size\":2,"
            + "\"method_parameters\":{\"exploration_slack\":0.5}}}";
        KnnQueryBuilder q;
        try (org.opensearch.core.xcontent.XContentParser p = org.opensearch.common.xcontent.json.JsonXContent.jsonXContent.createParser(
            org.opensearch.core.xcontent.NamedXContentRegistry.EMPTY, org.opensearch.core.xcontent.DeprecationHandler.IGNORE_DEPRECATIONS, json)) {
            p.nextToken();
            q = KnnQueryBuilder.fromXContent(p);
        }
        assertEquals(q, read(bytes(q)));
        String text = new String(bytes(q), java.nio.charset.StandardCharsets.ISO_8859_1);
        assertTrue(text.contains("exploration_slack") && text.contains("group_by") && text.contains("group_size"));
    }

    /** The writers the generic map needs, as method references that read like stock's. */
    private static final class StreamOutputWriters {
        static final org.opensearch.core.common.io.stream.Writeable.Writer<String> STRING = org.opensearch.core.common.io.stream.StreamOutput::writeString;
        static final org.opensearch.core.common.io.stream.Writeable.Writer<Object> GENERIC = org.opensearch.core.common.io.stream.StreamOutput::writeGenericValue;
    }
}
