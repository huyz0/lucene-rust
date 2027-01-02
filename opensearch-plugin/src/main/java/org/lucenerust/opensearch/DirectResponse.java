/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.io.IOException;
import java.util.Map;
import java.util.function.Function;

import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.index.StoredFieldDataInput;
import org.apache.lucene.index.StoredFieldVisitor;
import org.apache.lucene.index.IndexReader;
import org.apache.lucene.index.StoredFields;
import org.apache.lucene.util.BytesRef;
import org.opensearch.common.xcontent.XContentHelper;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.xcontent.MediaTypeRegistry;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.index.mapper.Uid;
import org.opensearch.search.fetch.subphase.FetchSourceContext;

/** The JSON a direct search answers with: what a search response carries for a single shard, hit by hit. */
final class DirectResponse {
    private static final String NULL_MAX_SCORE = "null";
    /** What the request asked of the response. */
    record Shape(FetchSourceContext fetch, boolean totalAsInt, boolean ids) {
        boolean source() {
            return fetch == null || fetch.fetchSource();
        }

        Function<Map<String, ?>, Map<String, Object>> filter() {
            return fetch != null && fetch.fetchSource() && (fetch.includes().length > 0 || fetch.excludes().length > 0) ? fetch.getFilter() : null;
        }

        /** {@link #filter} for native code ({@link NativeSourceFilter}), or null. */
        byte[] nativeFilter() {
            return filter() == null ? null : NativeStoredFieldsReader.sourceFilter(fetch.includes(), fetch.excludes());
        }
    }

    /** The hits found: documents, scores (or the sort members) and the counts the native search returned. */
    record Hits(int[] docs, float[] scores, long[] counts, String[] sort, String maxScore, String aggregations, DirectFields fields,
                org.apache.lucene.search.FieldDoc[] fieldDocs, org.opensearch.search.sort.SortAndFormats sorted) {
        Hits(int[] docs, float[] scores, long[] counts, String[] sort, String maxScore) {
            this(docs, scores, counts, sort, maxScore, null, null, null, null);
        }

        Hits(int[] docs, float[] scores, long[] counts, String[] sort, String maxScore, String aggregations) {
            this(docs, scores, counts, sort, maxScore, aggregations, null, null, null);
        }

        Hits withFields(DirectFields fields) {
            return new Hits(docs, scores, counts, sort, maxScore, aggregations, fields, fieldDocs, sorted);
        }
    }

    private DirectResponse() {}

    /** The response's JSON as UTF-8 bytes, or null when a hit holds something a direct search leaves to OpenSearch. */
    static BytesReference write(String index, IndexReader reader, long start, DirectWindow window, Hits hits, Shape shape) throws IOException {
        return write(index, reader, start, window, hits, shape, null);
    }

    static BytesReference write(String index, IndexReader reader, long start, DirectWindow window, Hits hits, Shape shape, SourceLease lease) throws IOException {
        int from = window.from();
        int size = window.size();
        long[] counts = hits.counts();
        int found = (int) counts[0];
        // Retained sources need only per-hit framing here. JsonOut still grows for long IDs and fields.
        JsonOut out = new JsonOut(512 + Math.max(found - from, 0) * (lease == null ? 512 : 256));
        out.append("{\"took\":").append((System.nanoTime() - start) / 1_000_000)
            .append(",\"timed_out\":false");
        if (hits.aggregations() != null && counts.length > 4 && counts[4] == 1) {
            out.append(",\"terminated_early\":true");
        }
        out.append(",\"_shards\":{\"total\":1,\"successful\":1,\"skipped\":0,\"failed\":0},\"hits\":{");
        org.apache.lucene.search.TotalHits total = window.total(counts[1], counts[2] == 1);
        if (total == null && shape.totalAsInt()) {
            out.append("\"total\":-1,");
        } else if (total != null) {
            boolean lowerBound = total.relation() == org.apache.lucene.search.TotalHits.Relation.GREATER_THAN_OR_EQUAL_TO;
            long value = total.value();
            if (shape.totalAsInt()) {
                out.append("\"total\":").append(value).append(',');
            } else {
                out.append("\"total\":{\"value\":").append(value).append(",\"relation\":\"").append(lowerBound ? "gte" : "eq").append("\"},");
            }
        }
        out.append("\"max_score\":").append(maxScore(hits, found, size)).append(",\"hits\":[");
        String[] fields = hits.fields() == null ? null : hits.fields().render(reader, hits.docs(), from, found);
        // StoredFields is thread-confined. Reuse its per-leaf readers only within this response.
        StoredFields stored = from < found && (shape.ids() || shape.source()) ? reader.storedFields() : null;
        HitFields visitor = stored == null ? null : new HitFields(shape.source());
        if (visitor != null && shape.source() && shape.filter() == null) {
            visitor.lease = lease;
            out.lease = lease;
        }
        byte[] nativeFilter = shape.nativeFilter();
        for (int i = from; i < found; i++) {
            if (i > from && out.last() != '[') {
                out.append(',');
            }
            if (hit(out, index, stored, visitor, hits, i, shape, fields == null ? null : fields[i - from], nativeFilter) == false) {
                return null;
            }
        }
        out.append("]}");
        if (hits.aggregations() != null) {
            out.append(',').append(hits.aggregations());
        }
        out.append('}');
        return out.toBytes();
    }

    private static String maxScore(Hits hits, int found, int size) {
        if (found == 0 || size == 0) {
            return NULL_MAX_SCORE;
        }
        return hits.sort() == null ? Float.toString(hits.scores()[0]) : hits.maxScore();
    }

    /** The stored fields of one hit, read into buffers the next hit reuses: no {@code Document} per hit. */
    static final class HitFields extends StoredFieldVisitor implements NativeStoredFieldsReader.SourceNeed {
        private final boolean wantSource;
        byte[] id = new byte[64];
        int idLength = -1;
        byte[] source = BytesRef.EMPTY_BYTES;
        int sourceLength = -1;
        SourceLease lease;
        java.nio.ByteBuffer nativeSource;
        String routing;
        java.util.ArrayList<String> ignored = new java.util.ArrayList<>(0);

        HitFields(boolean wantSource) {
            this.wantSource = wantSource;
        }

        @Override
        public boolean sourceWanted() {
            return wantSource;
        }

        /** A shard hit outlives this visitor. Detach its exact array before the next read. */
        byte[] takeSource() {
            if (sourceLength < 0 || nativeSource != null) throw new IllegalStateException("no heap source");
            byte[] result = source.length == sourceLength ? source : java.util.Arrays.copyOf(source, sourceLength);
            source = BytesRef.EMPTY_BYTES;
            sourceLength = -1;
            return result;
        }

        void reset() {
            idLength = -1;
            sourceLength = -1;
            nativeSource = null;
            routing = null;
            ignored.clear();
        }

        @Override
        public Status needsField(FieldInfo fieldInfo) {
            return switch (fieldInfo.name) {
                case "_id", "_routing", "_ignored" -> Status.YES;
                case "_source" -> wantSource ? Status.YES : Status.NO;
                default -> Status.NO;
            };
        }

        @Override
        public void binaryField(FieldInfo fieldInfo, StoredFieldDataInput value) throws IOException {
            int n = value.length();
            if ("_id".equals(fieldInfo.name)) {
                if (id.length < n) {
                    id = new byte[Math.max(n, id.length * 2)];
                }
                value.in().readBytes(id, 0, n);
                idLength = n;
            } else if ("_source".equals(fieldInfo.name)) {
                if (source.length < n) {
                    source = new byte[(int) Math.min(Integer.MAX_VALUE - 8L, Math.max((long) n, (long) source.length * 2))];
                }
                value.in().readBytes(source, 0, n);
                sourceLength = n;
            } else {
                value.in().skipBytes(n);
            }
        }

        @Override
        public void stringField(FieldInfo fieldInfo, String value) {
            if ("_routing".equals(fieldInfo.name)) {
                routing = value;
            } else if ("_ignored".equals(fieldInfo.name)) {
                ignored.add(value);
            }
        }
    }

    private static boolean hit(JsonOut out, String index, StoredFields stored, HitFields visitor, Hits hits, int i, Shape shape, String fields, byte[] nativeFilter) throws IOException {
        if (stored != null) {
            visitor.reset();
            stored.document(hits.docs()[i], visitor);
            if (visitor.idLength < 0 || visitor.sourceLength < 0 && shape.source()) {
                return false;
            }
        }
        out.append("{\"_index\":");
        json(out, index);
        if (shape.ids()) {
            out.append(",\"_id\":");
            json(out, Uid.decodeId(visitor.id, 0, visitor.idLength));
        }
        out.append(",\"_score\":").append(hits.scores() == null ? "null" : Float.toString(hits.scores()[i]));
        String routing = shape.ids() ? visitor.routing : null;
        if (routing != null) {
            out.append(",\"_routing\":");
            json(out, routing);
        }
        java.util.List<String> ignored = shape.ids() ? visitor.ignored : java.util.List.of();
        if (ignored.isEmpty() == false) {
            out.append(",\"_ignored\":[");
            for (int k = 0; k < ignored.size(); k++) {
                if (k > 0) {
                    out.append(',');
                }
                json(out, ignored.get(k));
            }
            out.append(']');
        }
        if (fields != null) {
            out.append(",\"fields\":").append(fields);
        }
        if (shape.source()) {
            out.append(",\"_source\":");
            if (shape.filter() == null) {
                if (visitor.nativeSource != null) {
                    visitor.lease.source(out.length(), visitor.nativeSource);
                } else if (visitor.lease == null && out.retainSource(visitor.source, visitor.sourceLength)) {
                    visitor.source = BytesRef.EMPTY_BYTES;
                } else {
                    out.append(visitor.source, 0, visitor.sourceLength);
                }
            } else {
                out.append(source(new BytesRef(visitor.source, 0, visitor.sourceLength), shape.filter(), nativeFilter));
            }
        }
        if (hits.sort() != null) {
            out.append(',').append(hits.sort()[i]);
        }
        out.append('}');
        return true;
    }

    /** The stored source, filtered by {@code _source} includes and excludes as the fetch phase does. */
    private static String source(BytesRef bytes, Function<Map<String, ?>, Map<String, Object>> filter, byte[] nativeFilter)
        throws IOException {
        // What the filter is sure to drop, dropped natively first: the filter returns the same from what is left.
        byte[] kept = NativeSourceFilter.prefilter(nativeFilter, bytes.bytes, bytes.offset, bytes.length);
        if (kept != null) {
            bytes = new BytesRef(kept);
        }
        Map<String, Object> map = XContentHelper.convertToMap(new BytesArray(bytes.bytes, bytes.offset, bytes.length), true, MediaTypeRegistry.JSON).v2();
        try (XContentBuilder builder = JsonXContent.contentBuilder()) {
            builder.map(filter.apply(map));
            return builder.toString();
        }
    }

    /** {@code s} as a JSON string literal. */
    static void json(JsonOut out, String s) {
        out.append('"');
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"' -> out.append("\\\"");
                case '\\' -> out.append("\\\\");
                case '\n' -> out.append("\\n");
                case '\r' -> out.append("\\r");
                case '\t' -> out.append("\\t");
                default -> {
                    if (c < 0x20) {
                        out.append(String.format("\\u%04x", (int) c));
                    } else if (Character.isHighSurrogate(c) && i + 1 < s.length() && Character.isLowSurrogate(s.charAt(i + 1))) {
                        out.append(s.substring(i, i + 2));
                        i++;
                    } else {
                        out.append(c);
                    }
                }
            }
        }
        out.append('"');
    }
}
