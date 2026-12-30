/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.knn;

import org.apache.lucene.document.FieldType;
import org.apache.lucene.document.KnnByteVectorField;
import org.apache.lucene.document.KnnFloatVectorField;
import org.apache.lucene.document.StoredField;
import org.apache.lucene.index.IndexableField;
import org.apache.lucene.util.BytesRef;
import org.lucenerust.opensearch.engine.AcceleratedEngineSupport;
import org.opensearch.common.collect.Tuple;
import org.opensearch.common.io.stream.BytesStreamOutput;
import org.opensearch.common.regex.Regex;
import org.opensearch.common.settings.Settings;
import org.opensearch.common.xcontent.XContentHelper;
import org.opensearch.common.xcontent.XContentType;
import org.opensearch.common.xcontent.support.XContentMapValues;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.index.shard.ShardId;
import org.opensearch.core.xcontent.MediaType;
import org.opensearch.core.xcontent.MediaTypeRegistry;
import org.opensearch.core.xcontent.XContentBuilder;
import org.opensearch.index.IndexSettings;
import org.opensearch.index.engine.Engine;
import org.opensearch.index.mapper.DocumentMapper;
import org.opensearch.index.mapper.FieldMapper;
import org.opensearch.index.mapper.MappedFieldType;
import org.opensearch.index.mapper.MapperService;
import org.opensearch.index.mapper.ParseContext;
import org.opensearch.index.mapper.SourceFieldMapper;
import org.opensearch.index.shard.IndexingOperationListener;
import org.opensearch.search.fetch.subphase.FetchSourceContext;
import org.opensearch.search.internal.SearchContext;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.Iterator;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.function.Function;

/**
 * k-NN's derived source on this node's writes: in an index that turns it on, each vector field's
 * values are masked in the stored {@code _source} ({@link #MASK}) and read back from the vector
 * files, a nested field's from its child documents in order. Every vector field of such an index
 * carries {@link #FIELD_ATTRIBUTE}, which the Rust writer lists in the segment's
 * {@code derived_vector_fields} or {@code nested_derived_vector_fields}, and {@link Listener} masks
 * only listed fields ({@link MaskedFloat}, {@link MaskedByte}), so every reader -- this node's
 * native fetch and Lucene codec, and stock k-NN's -- puts the vectors back. A listed field left
 * whole (a {@code copy_to} source) reads back the same vector.
 *
 * <p>Only the Rust engine lists the fields, so only its indexes are masked. With realtime search, a
 * buffered document's vectors are put back from the buffer when its {@code _source} is read, which
 * reads JSON only: a {@code _source} in another content type is stored whole there.
 */
public final class DerivedSource {
    /** The field attribute the Rust writer lists a field for ({@code writer_blob.rs}). */
    public static final String FIELD_ATTRIBUTE = "accelerated.derived_source";
    /** {@code KNN10010DerivedSourceStoredFieldsWriter.MASK}. */
    static final Byte MASK = 0x1;

    private DerivedSource() {}

    /**
     * {@code IndexUtil.isDerivedEnabledForIndex}, for an index this node masks: k-NN's setting on,
     * core's own derived source off, no node-to-node segment replication, served by the Rust engine.
     */
    public static boolean forIndex(Settings settings) {
        return KnnSettings.KNN_INDEX.get(settings)
            && KnnSettings.DERIVED_SOURCE.get(settings)
            && IndexSettings.INDEX_DERIVED_SOURCE_SETTING.get(settings) == false
            && segRepLocal(settings) == false
            && AcceleratedEngineSupport.servedByRust(settings);
    }

    private static boolean segRepLocal(Settings settings) {
        return "SEGMENT".equalsIgnoreCase(settings.get(org.opensearch.cluster.metadata.IndexMetadata.SETTING_REPLICATION_TYPE))
            && settings.getAsBoolean(org.opensearch.cluster.metadata.IndexMetadata.SETTING_REMOTE_STORE_ENABLED, false) == false;
    }

    /**
     * {@code IndexUtil.isDerivedEnabledForField}: {@code _source} on and holding the field, and no
     * {@code copy_to}, which would read the masked value.
     */
    static boolean forField(String name, DocumentMapper mapper) {
        SourceFieldMapper source = mapper.metadataMapper(SourceFieldMapper.class);
        if (source == null || source.enabled() == false || excluded(name, source)) {
            return false;
        }
        if (mapper.mappers().getMapper(name) instanceof FieldMapper f) {
            return f.copyTo() == null || f.copyTo().copyToFields() == null || f.copyTo().copyToFields().isEmpty();
        }
        return true;
    }

    private static boolean excluded(String name, SourceFieldMapper source) {
        Collection<String> includes = source.getIncludes();
        if (includes != null && includes.isEmpty() == false && includes.stream().noneMatch(p -> covers(p, name))) {
            return true;
        }
        Collection<String> excludes = source.getExcludes();
        return excludes != null && excludes.stream().anyMatch(p -> covers(p, name));
    }

    /** Whether a {@code _source} filter pattern takes {@code name}: the field itself or one of its parent objects, as {@code XContentMapValues.filter} does. */
    private static boolean covers(String pattern, String name) {
        for (int dot = name.length(); dot > 0; dot = name.lastIndexOf('.', dot - 1)) {
            if (Regex.simpleMatch(pattern, name.substring(0, dot))) {
                return true;
            }
        }
        return false;
    }

    /** Per mapping, its {@code knn_vector} fields' paths ({@link #vectorPaths}). */
    private static final Map<DocumentMapper, String[]> VECTOR_PATHS = java.util.Collections.synchronizedMap(new java.util.WeakHashMap<>());

    /**
     * Whether a fetch phase's output never shows a k-NN vector from {@code _source}: it returns
     * {@code _source} through a filter that drops each {@code knn_vector} field of the mapping,
     * whatever its value. A derived {@code _source} then reads the same without its vectors put
     * back: they differ only in the values the filter drops.
     *
     * <p>As stock k-NN's derived-source reader, which skips a vector the hit's {@code _source}
     * includes and excludes drop, highlighting does not keep the vectors: it reads text fields of
     * that same hit {@code _source}, and a {@code knn_vector} field is not highlighted. These do:
     * script fields read {@code _source} through their own lookup, with the vectors (stock too);
     * {@code fields} reads the unfiltered hit {@code _source}, where a dropped vector would show
     * the stored mask; inner hits fetch nested documents from the root {@code _source} with no
     * filter.
     */
    public static boolean vectorsDropped(SearchContext context) {
        if (context.sourceRequested() == false
            || context.hasFetchSourceContext() == false
            || context.hasScriptFields()
            || context.fetchFieldsContext() != null
            || (context.innerHits() != null && context.innerHits().getInnerHits().isEmpty() == false)) {
            return false;
        }
        FetchSourceContext source = context.fetchSourceContext();
        if (source == null || source.fetchSource() == false || source.excludes().length == 0 && source.includes().length == 0) {
            return false;
        }
        String[] paths = vectorPaths(context.mapperService());
        return paths.length > 0 && dropped(source.getFilter(), paths);
    }

    /**
     * Whether a fetch that filters an index's stored {@code _source} bytes by {@code fetch}, as
     * the plugin's direct search does, returns what the search action would: the index's vectors
     * ({@code vectorPaths}) are stored whole, or {@code fetch} returns no {@code _source} or drops
     * them, masks and all.
     */
    public static boolean storedSourceServes(Settings settings, java.util.Collection<String> vectorPaths, FetchSourceContext fetch) {
        if (forIndex(settings) == false || vectorPaths.isEmpty() || fetch != null && fetch.fetchSource() == false) {
            return true;
        }
        if (fetch == null || fetch.includes().length == 0 && fetch.excludes().length == 0) {
            return false;
        }
        return dropped(fetch.getFilter(), vectorPaths.toArray(new String[0]));
    }

    /** Whether {@code filter} drops each of {@code paths}, holding a number or an array, under objects or arrays of them. */
    public static boolean dropped(Function<Map<String, ?>, Map<String, Object>> filter, String[] paths) {
        for (String path : paths) {
            String[] keys = path.split("\\.");
            for (Object value : new Object[] { 1, List.of(1.5, -2) }) {
                for (boolean arrays : new boolean[] { false, true }) {
                    if (holds(filter.apply(nest(keys, value, arrays)), keys, 0)) {
                        return false;
                    }
                }
            }
        }
        return true;
    }

    /** {@code value} at {@code keys}, each object level inside a one-element array when {@code arrays}. */
    private static Map<String, Object> nest(String[] keys, Object value, boolean arrays) {
        Object at = value;
        for (int i = keys.length - 1; i >= 0; i--) {
            Map<String, Object> m = new HashMap<>();
            m.put(keys[i], at);
            at = arrays && i > 0 ? List.of(m) : m;
        }
        @SuppressWarnings("unchecked")
        Map<String, Object> root = (Map<String, Object>) at;
        return root;
    }

    /** Whether {@code node} still holds something at {@code keys} from {@code from} on. */
    private static boolean holds(Object node, String[] keys, int from) {
        if (from == keys.length) {
            return true;
        }
        if (node instanceof Map<?, ?> m) {
            return m.containsKey(keys[from]) && holds(m.get(keys[from]), keys, from + 1);
        }
        if (node instanceof List<?> l) {
            return l.stream().anyMatch(e -> holds(e, keys, from));
        }
        return false;
    }

    /** The paths of the mapping's {@code knn_vector} fields, this plugin's or stock k-NN's. */
    private static String[] vectorPaths(MapperService mapperService) {
        DocumentMapper mapper = mapperService.documentMapper();
        if (mapper == null) {
            return new String[0];
        }
        return VECTOR_PATHS.computeIfAbsent(mapper, m -> {
            List<String> out = new ArrayList<>();
            for (MappedFieldType ft : mapperService.fieldTypes()) {
                if (KnnVectorFieldMapper.CONTENT_TYPE.equals(ft.typeName())) {
                    out.add(ft.name());
                }
            }
            return out.toArray(String[]::new);
        });
    }

    /** A byte vector as the signed ints its {@code _source} holds. */
    public static int[] signed(byte[] b) {
        int[] out = new int[b.length];
        for (int i = 0; i < b.length; i++) {
            out[i] = b[i];
        }
        return out;
    }

    /** {@code type} with {@link #FIELD_ATTRIBUTE}: {@code nested} for a field of nested documents, else {@code true}. */
    static FieldType marked(FieldType type, boolean nested) {
        FieldType ft = new FieldType(type);
        ft.putAttribute(FIELD_ATTRIBUTE, nested ? "nested" : "true");
        ft.freeze();
        return ft;
    }

    /**
     * A vector the listener masks. Its type always carries {@link #FIELD_ATTRIBUTE}: every vector
     * field of a masking index is marked, whatever its mapping says later, so the writer,
     * which keeps a field's first attributes, lists every field a document may have masked.
     */
    static final class MaskedFloat extends KnnFloatVectorField {
        MaskedFloat(String name, float[] vector, FieldType type) {
            super(name, vector, type);
        }
    }

    /** {@link MaskedFloat} for byte vectors. */
    static final class MaskedByte extends KnnByteVectorField {
        MaskedByte(String name, byte[] vector, FieldType type) {
            super(name, vector, type);
        }
    }

    /**
     * {@code DerivedSourceIndexOperationListener}: before an index operation, the translog's source
     * takes each marked field's vector as indexed, and the stored {@code _source} field the mask. With a
     * recovery source (a filtered {@code _source}) the translog keeps the request's source, and the
     * stored one is still masked, as stock's codec writer masks it.
     */
    public static final class Listener implements IndexingOperationListener {
        /** Whether buffered documents are searched (realtime search), whose {@code _source} only JSON reads back. */
        private final boolean realtime;

        public Listener(boolean realtime) {
            this.realtime = realtime;
        }

        @Override
        public Engine.Index preIndex(ShardId shardId, Engine.Index operation) {
            // Each field's vectors in document order: a nested field's are its child documents', in
            // the order its values appear in _source.
            Map<String, List<Object>> vectors = new HashMap<>();
            for (ParseContext.Document doc : operation.parsedDoc().docs()) {
                for (IndexableField f : doc) {
                    if (f instanceof MaskedFloat v) {
                        vectors.computeIfAbsent(f.name(), k -> new ArrayList<>()).add(v.vectorValue());
                    } else if (f instanceof MaskedByte v) {
                        vectors.computeIfAbsent(f.name(), k -> new ArrayList<>()).add(signed(v.vectorValue()));
                    }
                }
            }
            if (vectors.isEmpty()) {
                return operation;
            }
            boolean recovery = operation.parsedDoc().rootDoc().getField(SourceFieldMapper.RECOVERY_SOURCE_NAME) != null;
            BytesReference original = operation.parsedDoc().source();
            MediaType type = operation.parsedDoc().getMediaType();
            boolean json = type == XContentType.JSON;
            // Parsed at most once, and only when a source is not rewritten token by token.
            Map<String, Object> sourceMap = null;
            if (recovery == false) {
                BytesReference rewritten = json ? DerivedSourceRewrite.rewrite(original, vectors.keySet(), true, injector(vectors)) : null;
                if (rewritten == null) {
                    sourceMap = XContentHelper.convertToMap(original, true, type).v2();
                    Map<String, Function<Object, Object>> inject = new HashMap<>();
                    for (Map.Entry<String, List<Object>> e : vectors.entrySet()) {
                        Iterator<Object> it = e.getValue().iterator();
                        inject.put(e.getKey(), o -> o == null || it.hasNext() == false ? o : it.next());
                    }
                    // A copy: sourceMap stays the request's, for the mask below.
                    rewritten = write(type, XContentMapValues.transform(inject, false).apply(sourceMap), original.length() + 64);
                }
                operation.parsedDoc().setSource(rewritten, XContentType.valueOf(type.subtype().toUpperCase(Locale.ROOT)));
            }
            IndexableField stored = operation.parsedDoc().rootDoc().getField(SourceFieldMapper.NAME);
            if (stored instanceof StoredField f && f.storedValue() != null && (realtime == false || type == XContentType.JSON)) {
                // The stored _source may be filtered (_source includes/excludes): mask what is
                // stored, never the whole request source.
                BytesRef bytes = f.binaryValue();
                BytesReference masked = json
                    ? DerivedSourceRewrite.rewrite(new BytesArray(bytes), vectors.keySet(), false, path -> MASK)
                    : null;
                if (masked == null) {
                    Map<String, Function<Object, Object>> mask = new HashMap<>();
                    for (String key : vectors.keySet()) {
                        mask.put(key, o -> o == null ? null : MASK);
                    }
                    Map<String, Object> storedMap;
                    if (bytes.bytesEquals(original.toBytesRef())) {
                        if (sourceMap == null) {
                            sourceMap = XContentHelper.convertToMap(original, true, type).v2();
                        }
                        storedMap = sourceMap;
                    } else {
                        storedMap = XContentHelper.convertToMap(new BytesArray(bytes), true, type).v2();
                    }
                    masked = write(type, XContentMapValues.transform(mask, true).apply(storedMap), bytes.length + 64);
                }
                f.setBytesValue(masked.toBytesRef());
            }
            return operation;
        }

        /** Each field's next vector, in document order, for {@link DerivedSourceRewrite}. */
        private static DerivedSourceRewrite.Replacement injector(Map<String, List<Object>> vectors) {
            Map<String, Iterator<Object>> next = new HashMap<>();
            vectors.forEach((k, v) -> next.put(k, v.iterator()));
            return path -> {
                Iterator<Object> it = next.get(path);
                return it != null && it.hasNext() ? it.next() : null;
            };
        }

        /** {@code map} as {@code type}; {@code expected} bytes are reserved, where a default stream takes a 16 KiB page. */
        private static BytesReference write(MediaType type, Map<String, Object> map, int expected) {
            try (BytesStreamOutput out = new BytesStreamOutput(expected)) {
                XContentBuilder b = MediaTypeRegistry.contentBuilder(type, out).map(map);
                b.close();
                return out.bytes();
            } catch (IOException e) {
                throw new UncheckedIOException(e);
            }
        }
    }
}
