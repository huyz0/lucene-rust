/*
 * Copyright 2023 Aryn
 * Copyright OpenSearch Contributors
 * SPDX-License-Identifier: Apache-2.0
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 *     http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */
package org.lucenerust.opensearch.ml;

import java.io.IOException;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.Map;

import org.opensearch.action.search.SearchResponse;
import org.opensearch.action.search.SearchResponseSections;
import org.opensearch.core.common.io.stream.StreamInput;
import org.opensearch.core.common.io.stream.StreamOutput;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.search.SearchExtBuilder;
import org.opensearch.search.profile.SearchProfileShardResults;

/** Append the RAG answer to the existing response extensions in one ext object. */
public final class GenerativeSearchResponse extends SearchExtBuilder {
    private final Map<String, Object> values;

    public GenerativeSearchResponse(StreamInput in) throws IOException {
        values = in.readMap();
    }

    private GenerativeSearchResponse(String answer, String error, String message) {
        values = new LinkedHashMap<>();
        if (answer == null) {
            values.put("error", error);
        } else {
            values.put("answer", answer);
            if (message != null) {
                values.put("message_id", message);
            }
        }
    }

    static SearchResponse append(SearchResponse original, String answer, String error, String message) {
        return append(original, new GenerativeSearchResponse(answer, error, message));
    }

    static SearchResponse append(SearchResponse original, SearchExtBuilder extra) {
        var extensions = new ArrayList<SearchExtBuilder>();
        var existing = original.getInternalResponse().getSearchExtBuilders();
        if (existing != null) {
            for (SearchExtBuilder item : existing) {
                if (item instanceof InferenceExtension previous && extra instanceof InferenceExtension next) {
                    extra = previous.merge(next);
                } else {
                    extensions.add(item);
                }
            }
        }
        extensions.add(extra);
        var profiles = original.getProfileResults();
        var sections = new SearchResponseSections(original.getHits(), original.getAggregations(), original.getSuggest(),
            original.isTimedOut(), original.isTerminatedEarly(), profiles == null ? null : new SearchProfileShardResults(profiles),
            original.getNumReducePhases(), extensions);
        return new SearchResponse(sections, original.getScrollId(), original.getTotalShards(), original.getSuccessfulShards(),
            original.getSkippedShards(), original.getTook().millis(), original.getPhaseTook(), original.getShardFailures(),
            original.getClusters(), original.pointInTimeId());
    }

    @Override
    public String getWriteableName() {
        return RagProcessors.RESPONSE;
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
    public int hashCode() {
        return values.hashCode();
    }

    @Override
    public boolean equals(Object other) {
        return other instanceof GenerativeSearchResponse that && values.equals(that.values);
    }
}
