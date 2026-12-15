/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import static org.junit.Assert.assertEquals;

import java.nio.charset.StandardCharsets;

import org.junit.Test;
import org.opensearch.core.common.bytes.BytesReference;

public class JsonOutTest {
    private static String text(JsonOut out) {
        return new String(BytesReference.toBytes(out.toBytes()), StandardCharsets.UTF_8);
    }

    @Test
    public void growsAndEncodesUtf8() {
        JsonOut out = new JsonOut(1);
        String mixed = "ascii é 日本 😀 end";
        for (int i = 0; i < 100; i++) {
            out.append(mixed).append(',').append(i);
        }
        StringBuilder expected = new StringBuilder();
        for (int i = 0; i < 100; i++) {
            expected.append(mixed).append(',').append(i);
        }
        assertEquals(expected.toString(), text(out));
        assertEquals(expected.toString().getBytes(StandardCharsets.UTF_8).length, out.length());
    }

    @Test
    public void sourceBytesAreCopiedAsTheyAre() {
        byte[] source = "{\"a\":\"é\"}".getBytes(StandardCharsets.UTF_8);
        JsonOut out = new JsonOut(8);
        out.append("{\"_source\":").append(source, 0, source.length).append('}');
        assertEquals("{\"_source\":{\"a\":\"é\"}}", text(out));
        assertEquals('}', out.last());
    }

    @Test
    public void jsonStringsAreEscapedAndKeepSurrogatePairs() {
        JsonOut out = new JsonOut(8);
        DirectResponse.json(out, "q\"b\\n\n\t\u0001é😀");
        assertEquals("\"q\\\"b\\\\n\\n\\t\\u0001é😀\"", text(out));
    }
}
