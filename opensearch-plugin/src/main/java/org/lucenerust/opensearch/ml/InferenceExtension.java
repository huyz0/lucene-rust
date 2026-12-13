/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.io.IOException;
import java.util.Map;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.core.xcontent.XContentParser;
import org.opensearch.search.SearchExtBuilder;
import org.opensearch.search.pipeline.PipelineProcessingContext;

/** The stock ml_inference extension uses a generic map on the wire. */
public final class InferenceExtension extends SearchExtBuilder {
    static final String PREFIX = "ext.ml_inference.";
    private final Map<String, Object> values;

    InferenceExtension(Map<String, Object> values) {
        this.values = values;
    }

    public InferenceExtension(StreamInput in) throws IOException {
        this(in.readMap());
    }

    public static InferenceExtension parse(XContentParser parser) throws IOException {
        return new InferenceExtension(parser.mapOrdered());
    }

    InferenceExtension merge(InferenceExtension next) {
        var merged = new java.util.LinkedHashMap<>(values);
        merged.putAll(next.values);
        return new InferenceExtension(merged);
    }

    void publish(PipelineProcessingContext context) {
        values.forEach((k, v) -> context.setAttribute(PREFIX + k, v));
    }

    @Override
    public String getWriteableName() {
        return InferenceProcessors.TYPE;
    }

    @Override
    public void writeTo(StreamOutput out) throws IOException {
        out.writeMap(values);
    }

    @Override
    public XContentBuilder toXContent(XContentBuilder builder, Params params) throws IOException {
        return builder.field(getWriteableName(), values);
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof InferenceExtension that && values.equals(that.values);
    }

    @Override
    public int hashCode() {
        return values.hashCode();
    }
}
