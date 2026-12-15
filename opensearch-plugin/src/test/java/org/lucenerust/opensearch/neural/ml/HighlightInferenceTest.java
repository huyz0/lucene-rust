/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.neural.ml;

import java.util.Arrays;
import java.util.List;
import java.util.Map;
import org.junit.Test;
import org.lucenerust.opensearch.neural.processor.highlight.SentenceHighlightingRequest;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertThrows;

public class HighlightInferenceTest {
    private static final Map<String, Object> SPAN = Map.of("start", 0, "end", 5);

    private static Map<String, Object> tensor(Object highlights) {
        return Map.of("dataAsMap", Map.of("highlights", highlights));
    }

    @Test
    public void singleAcceptsBothProviderShapes() {
        var answer = List.of(Map.of("highlights", List.of(SPAN)));
        assertEquals(answer, HighlightInference.single(List.of(tensor(List.of(SPAN)))));
        assertEquals(answer, HighlightInference.single(List.of(tensor(List.of(List.of(SPAN), List.of())))));
        assertEquals(List.of(Map.of("highlights", List.of())), HighlightInference.single(List.of()));
    }

    @Test
    public void batchesPreserveEmptySlotsAndDropIncompleteOffsets() {
        var spans = Arrays.asList(null, Map.of("start", 3), SPAN);
        var results = HighlightInference.batch(List.of(
            Map.of(), tensor(List.of()), tensor(Arrays.asList(List.of(), null, spans)), tensor(List.of(SPAN))
        ));
        assertEquals(List.of(List.of(), List.of(), List.of(), List.of(), List.of(SPAN), List.of(SPAN)), results);
    }

    @Test
    public void leadingNullDoesNotDiscardLaterRows() {
        assertEquals(List.of(List.of(), List.of(SPAN)),
            HighlightInference.batch(List.of(tensor(Arrays.asList(null, List.of(SPAN)))), 2));
        assertEquals(List.of(List.of(), List.of()),
            HighlightInference.batch(List.of(tensor(Arrays.asList(null, null))), 2));
        assertEquals(List.of(List.of(SPAN)),
            HighlightInference.batch(List.of(tensor(Arrays.asList(null, SPAN))), 1));
        assertEquals(List.of(List.of()),
            HighlightInference.batch(List.of(tensor(Arrays.asList(null, null))), 1));
    }

    @Test
    public void malformedProviderResultsFailBeforeApplication() {
        for (Object value : List.of(4, List.of(1), List.of(List.of(), 3), List.of(List.of("bad")))) {
            assertThrows(IllegalStateException.class, () -> HighlightInference.batch(List.of(tensor(value))));
        }
    }

    @Test
    public void requestsEscapeQueriesAndPreserveRowOrder() {
        var a = SentenceHighlightingRequest.builder().modelId("id").question("a?").context("one\ntwo").build();
        var b = SentenceHighlightingRequest.builder().modelId("id").question("\"b\"").context("three").build();
        assertEquals(Map.of("parameters", Map.of("inputs",
            "[{\"question\":\"a?\",\"context\":\"one\\ntwo\"},{\"question\":\"\\\"b\\\"\",\"context\":\"three\"}]")),
            HighlightInference.body(List.of(a, b)));
    }
}
