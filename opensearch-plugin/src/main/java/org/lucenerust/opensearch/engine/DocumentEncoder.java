/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

import org.apache.lucene.analysis.Analyzer;
import org.apache.lucene.analysis.TokenStream;
import org.apache.lucene.analysis.tokenattributes.OffsetAttribute;
import org.apache.lucene.analysis.tokenattributes.PayloadAttribute;
import org.apache.lucene.analysis.tokenattributes.PositionIncrementAttribute;
import org.apache.lucene.analysis.tokenattributes.TermFrequencyAttribute;
import org.apache.lucene.analysis.tokenattributes.TermToBytesRefAttribute;
import org.apache.lucene.index.DocValuesType;
import org.apache.lucene.index.FieldInvertState;
import org.apache.lucene.index.IndexOptions;
import org.apache.lucene.index.IndexWriter;
import org.apache.lucene.index.IndexableField;
import org.apache.lucene.index.IndexableFieldType;
import org.apache.lucene.document.InvertableType;
import org.apache.lucene.document.StoredValue;
import org.apache.lucene.index.Term;
import org.apache.lucene.document.TextField;
import org.apache.lucene.document.Field;
import org.apache.lucene.document.KnnByteVectorField;
import org.apache.lucene.document.KnnFloatVectorField;
import org.apache.lucene.search.similarities.PerFieldSimilarityWrapper;
import org.apache.lucene.search.similarities.Similarity;
import org.lucenerust.opensearch.AnalyzerSpec;
import org.lucenerust.opensearch.NativeBridge;
import org.lucenerust.opensearch.NativeWriter;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.BytesRefHash;
import org.apache.lucene.util.IntsRefBuilder;
import org.apache.lucene.util.RecyclingByteBlockAllocator;

import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;

/**
 * Turns OpenSearch's Lucene documents into the operation blobs {@code writer_blob.rs} decodes.
 *
 * <p>Everything that decides <em>what</em> gets indexed happens here, in the JVM, with the shard's
 * own analyzer and similarity, exactly as Lucene's {@code IndexingChain} would: the per-document
 * field schema ({@code FieldSchema}), inversion ({@code PerField.invert}: positions, offsets, the
 * position and offset gaps between instances of one field, overlap counting), the per-term
 * frequencies ({@code FreqProxTermsWriterPerField}) and the norm ({@code PerField.finish}, which
 * calls {@link Similarity#computeNorm} on the same {@link FieldInvertState}). The Rust side only
 * lays the result out on disk. The error messages are Lucene's, since OpenSearch shows them to users.
 *
 * <p>Stateless apart from the registry, so any number of indexing threads can share it.
 */
final class DocumentEncoder {
    static final int OP_ADD = 0;
    static final int OP_SOFT_UPDATE = 1;
    /** {@link #OP_ADD} and {@link #OP_SOFT_UPDATE} carrying the documents' partition after the kind. */
    static final int OP_ADD_PARTITIONED = 2;
    static final int OP_SOFT_UPDATE_PARTITIONED = 3;
    static final int OP_PANIC = 0xFF;

    /** Answers whether the Rust writer lays out this field's formats; null means yes. */
    interface FormatCheck {
        String unsupported(String field, FieldSchema schema);
    }

    private final FieldRegistry registry;
    private final Analyzer analyzer;
    private final Similarity similarity;
    private final int indexCreatedVersionMajor;
    private final String softDeletesField;
    private final FormatCheck formats;
    /** Per field: its analyzer registered in Rust, or {@link #JAVA}; null when analysis stays in Java. */
    private final ConcurrentHashMap<String, NativeField> nativeFields;
    /**
     * {@link SeqNoSettings#DOC_VALUES_ONLY}: {@code _seq_no} goes in without its points and with a
     * doc-values skip index. Set before the first document.
     */
    private volatile boolean seqNoDocValuesOnly;

    /**
     * {@code accelerated.analysis=false} keeps every field's analysis in the JVM (the Rust
     * side then only lays out what Java inverted, as before).
     */
    static final boolean NATIVE_ANALYSIS = Boolean.parseBoolean(System.getProperty("accelerated.analysis", "true"));

    /** Field instances analyzed in Rust, and in Java, since startup (the plugin's stats). */
    static final AtomicLong ANALYZED_NATIVELY = new AtomicLong();
    static final AtomicLong ANALYZED_IN_JAVA = new AtomicLong();

    /** A field whose analysis runs in Rust: its registration and its similarity's overlap rule. */
    record NativeField(int id, boolean discountOverlaps) {}

    private static final NativeField JAVA = new NativeField(-1, false);

    /** Field {@code name}'s analysis in Rust, or null when it stays in the JVM. */
    NativeField nativeAnalysis(String name) {
        if (nativeFields == null) {
            return null;
        }
        NativeField f = nativeField(name);
        return f == JAVA ? null : f;
    }

    DocumentEncoder(
        FieldRegistry registry,
        Analyzer analyzer,
        Similarity similarity,
        int indexCreatedVersionMajor,
        String softDeletesField,
        FormatCheck formats
    ) {
        this.registry = registry;
        this.analyzer = analyzer;
        this.similarity = similarity;
        this.indexCreatedVersionMajor = indexCreatedVersionMajor;
        this.softDeletesField = softDeletesField;
        this.formats = formats;
        this.nativeFields = NATIVE_ANALYSIS && analyzer != null ? new ConcurrentHashMap<>() : null;
    }

    void setSeqNoDocValuesOnly(boolean docValuesOnly) {
        this.seqNoDocValuesOnly = docValuesOnly;
    }

    boolean isSoftDeletesField(String name) {
        return name.equals(softDeletesField);
    }

    /** Whether {@code _seq_no} is written without its point: the setting this encoder was given. */
    boolean seqNoDocValuesOnly() {
        return seqNoDocValuesOnly;
    }

    /** The field numbers the shard's registry gives the fields of {@code doc}, by name: pass 1 of a document alone. */
    Map<String, Integer> numbers(Iterable<? extends IndexableField> doc) throws IOException {
        Workspace ws = WORKSPACE.get();
        try {
            schemas(ws, doc);
            Map<String, Integer> numbers = new HashMap<>();
            for (PerField pf : ws.order) {
                numbers.put(pf.schema.name, pf.number);
            }
            return numbers;
        } finally {
            ws.release();
        }
    }

    /** Whether {@code field} is {@code _seq_no}'s point, which a doc-values-only layout leaves out. */
    private boolean droppedSeqNoPoint(IndexableField field) {
        return seqNoDocValuesOnly
            && field.fieldType().pointDimensionCount() != 0
            && field.name().equals(org.opensearch.index.mapper.SeqNoFieldMapper.NAME);
    }

    /**
     * Field {@code name}'s analysis in Rust: its analyzer is one {@link AnalyzerSpec} describes
     * (and the Rust copy passed its probe check), and its similarity computes the norm as {@link
     * Similarity#computeNorm} itself does. Decided once per field.
     */
    private NativeField nativeField(String name) {
        NativeField f = nativeFields.get(name);
        if (f != null) {
            return f;
        }
        f = JAVA;
        try {
            Similarity s = similarity instanceof PerFieldSimilarityWrapper p ? p.get(name) : similarity;
            if (s != null
                && s.getClass().getMethod("computeNorm", FieldInvertState.class).getDeclaringClass() == Similarity.class) {
                AnalyzerSpec.Spec spec = AnalyzerSpec.describe(analyzer, name);
                int[] id = new int[1];
                if (spec.ok() && NativeWriter.analysisRegister(spec.blob(), String.valueOf(s), id) == NativeBridge.OK) {
                    f = new NativeField(id[0], s.getDiscountOverlaps());
                }
            }
        } catch (ReflectiveOperationException | RuntimeException | LinkageError e) {
            f = JAVA;
        }
        NativeField prior = nativeFields.putIfAbsent(name, f);
        return prior == null ? f : prior;
    }

    /** Whether Rust can analyze this instance: a plain text value its field's analyzer tokenizes. */
    private static boolean analyzableNatively(IndexableField field, IndexOptions options) {
        Class<?> c = field.getClass();
        if (c != Field.class && c != TextField.class) {
            return false;
        }
        IndexableFieldType type = field.fieldType();
        if (type.indexOptions() != options
            || type.tokenized() == false
            || type.storeTermVectors()
            || field.invertableType() != InvertableType.TOKEN_STREAM) {
            return false;
        }
        Field f = (Field) field;
        if (f.tokenStreamValue() != null || f.readerValue() != null) {
            return false;
        }
        String text = f.stringValue();
        return text != null && AnalyzerSpec.encodable(text);
    }

    /**
     * The size of the last document's blob: a new blob starts that large, so encoding a document
     * rarely regrows it. Read and written without synchronization; any recent value will do.
     */
    private int bytesPerDocument = 256;

    /** A thread keeps its blob if it has not grown past this; a larger one is dropped for a small one. */
    private static final int KEEP_BLOB_BYTES = 8 << 20;

    /**
     * The calling thread's blob, emptied: valid until the thread's next operation is encoded, which
     * is after the writer applied this one (the native call copies what it is given).
     */
    private Blob blob(int docs, int extra) {
        Workspace ws = WORKSPACE.get();
        Blob b = ws.blob;
        if (b == null || b.capacity() > KEEP_BLOB_BYTES) {
            b = ws.blob = new Blob(256);
        }
        return b.reset((int) Math.min((long) bytesPerDocument * docs + extra, 1 << 20));
    }

    private Blob sized(Blob b, int docs) {
        bytesPerDocument = Math.max(256, b.length() / docs);
        return b;
    }

    /** An add of {@code docs} as one block. */
    Blob add(List<? extends Iterable<? extends IndexableField>> docs) throws IOException {
        return add(null, docs);
    }

    /** An add of {@code docs} as one block, in {@code partition} when it is not null. */
    Blob add(String partition, List<? extends Iterable<? extends IndexableField>> docs) throws IOException {
        Blob b = blob(docs.size(), 16);
        if (partition == null) {
            b.u8(OP_ADD);
        } else {
            b.u8(OP_ADD_PARTITIONED).string(partition);
        }
        return sized(documents(b, docs), docs.size());
    }

    /**
     * {@code softUpdateDocuments(term, docs, softDeletes)}: live documents matching {@code term} get
     * {@code softDeletes}' value, and {@code docs} are added, atomically.
     */
    Blob softUpdate(String partition, Term term, List<? extends Iterable<? extends IndexableField>> docs, IndexableField softDeletes)
        throws IOException {
        if (softDeletes.name().equals(softDeletesField) == false || softDeletes.numericValue() == null) {
            throw new IllegalArgumentException("a soft update needs a numeric [" + softDeletesField + "] value");
        }
        Blob b = blob(docs.size(), 64);
        if (partition == null) {
            b.u8(OP_SOFT_UPDATE);
        } else {
            b.u8(OP_SOFT_UPDATE_PARTITIONED).string(partition);
        }
        b.string(term.field()).bytes(term.bytes());
        b.string(softDeletes.name()).i64(softDeletes.numericValue().longValue());
        return sized(documents(b, docs), docs.size());
    }

    private Blob documents(Blob b, List<? extends Iterable<? extends IndexableField>> docs) throws IOException {
        if (docs.isEmpty()) {
            throw new IllegalArgumentException("no documents");
        }
        b.i32(docs.size());
        List<List<IndexableField>> vectors = null;
        for (int i = 0; i < docs.size(); i++) {
            List<IndexableField> v = document(b, docs.get(i));
            if (v != null) {
                if (vectors == null) {
                    vectors = new ArrayList<>(docs.size());
                }
                while (vectors.size() < i) {
                    vectors.add(List.of());
                }
                vectors.add(v);
            }
        }
        if (vectors != null) {
            // writer_blob.rs's decode_op: each document's KNN vectors, after the documents.
            while (vectors.size() < docs.size()) {
                vectors.add(List.of());
            }
            for (List<IndexableField> v : vectors) {
                b.i32(v.size());
                for (IndexableField field : v) {
                    vector(b, field);
                }
            }
        }
        return b;
    }

    /** One {@code KnnFloatVectorField} or {@code KnnByteVectorField}: writer_blob.rs's document_vector. */
    private static void vector(Blob b, IndexableField field) {
        b.string(field.name());
        if (field instanceof KnnFloatVectorField f) {
            float[] v = f.vectorValue();
            b.u8(0).i32(v.length);
            for (float x : v) {
                b.i32(Float.floatToRawIntBits(x));
            }
        } else if (field instanceof KnnByteVectorField f) {
            byte[] v = f.vectorValue();
            b.u8(1).i32(v.length);
            b.raw(v);
        } else {
            throw new IllegalArgumentException(
                "field [" + field.name() + "]: a vector field must be a KnnFloatVectorField or a KnnByteVectorField"
            );
        }
    }

    /** One field name's state within one document. */
    private static final class PerField {
        final FieldSchema schema = new FieldSchema(null);
        int number;
        final List<IndexableField> instances = new ArrayList<>(1);
        /** The workspace document that last took this state. */
        long document = -1;
        Inverted inverted;
        /** Set when Rust analyzes every instance; then {@link #texts} holds them, in order. */
        NativeField nativeField;
        IndexOptions nativeOptions;
        final List<String> texts = new ArrayList<>(1);

        void reset(String name) {
            schema.reset(name);
            number = 0;
            inverted = null;
            nativeField = null;
            nativeOptions = null;
        }

        /** Drops the document's fields and values, so the reused state keeps none of them alive. */
        void clear() {
            instances.clear();
            texts.clear();
            inverted = null;
        }
    }

    /**
     * Per indexing thread, the inversion state reused from field to field and document to document.
     * A fresh {@link BytesRefHash} takes a new 32 KB block for its first term, which for the
     * single-term fields most documents carry ({@code _id}, keywords, {@code _field_names}) was most of
     * the cost of encoding a document; the blocks are recycled here instead.
     */
    private static final class Workspace {
        /** Blocks kept between documents: a few per field a document inverts in Java. */
        final RecyclingByteBlockAllocator blocks = new RecyclingByteBlockAllocator(32);
        final List<Inverted> pool = new ArrayList<>();
        int used;
        /** The document's fields by name, and in the order each name first appears. */
        final Map<String, PerField> fields = new HashMap<>();
        final List<PerField> order = new ArrayList<>();
        /** The current document's number, so a {@link PerField} kept from an earlier one is told from one taken by this. */
        long document;
        /** Per kind, the entries written into the operation after the inverted fields, already in wire form. */
        final Blob numericDv = new Blob(64);
        final Blob binaryDv = new Blob(64);
        final Blob points = new Blob(64);
        int numericDvCount;
        int binaryDvCount;
        int pointCount;
        /** The operation's buffer, emptied per operation. */
        Blob blob;
        /** The last stream an untokenized field gave, reused for the next one (as Lucene's IndexingChain does). */
        TokenStream untokenized;

        /** The document's state for field {@code name}, taken on its first instance. */
        PerField perField(String name) {
            PerField pf = fields.get(name);
            if (pf == null) {
                if (fields.size() >= MAX_KNOWN_FIELDS) {
                    // Dynamic mappings can make field names without end: forget the ones the thread kept.
                    fields.clear();
                    for (int i = 0; i < order.size(); i++) {
                        fields.put(order.get(i).schema.name, order.get(i));
                    }
                }
                pf = new PerField();
                fields.put(name, pf);
            }
            if (pf.document != document) {
                pf.document = document;
                pf.reset(name);
                order.add(pf);
            }
            return pf;
        }

        /** The state of field {@code name} the current document has taken. */
        PerField taken(String name) {
            return fields.get(name);
        }

        Inverted inverted(String name, IndexableFieldType type) {
            Inverted postings = inverted(name, type.indexOptions());
            if (type.storeTermVectors()) {
                // TermVectorsConsumerPerField receives the same tokens, but has
                // independent frequencies, positions, offsets and payloads.
                postings.vectorFlags = Inverted.vectorOptions(type);
                IndexOptions vectorOptions = type.storeTermVectorOffsets()
                    ? IndexOptions.DOCS_AND_FREQS_AND_POSITIONS_AND_OFFSETS
                    : type.storeTermVectorPositions() ? IndexOptions.DOCS_AND_FREQS_AND_POSITIONS : IndexOptions.DOCS_AND_FREQS;
                postings.vector = inverted(name, vectorOptions);
            }
            return postings;
        }

        Inverted inverted(String name, IndexOptions options) {
            if (used == pool.size()) {
                pool.add(new Inverted(blocks));
            }
            Inverted inv = pool.get(used++);
            inv.reset(name, options);
            return inv;
        }

        /** Returns every state taken since the last release; their blocks go back to {@link #blocks}. */
        void release() {
            for (int i = 0; i < used; i++) {
                pool.get(i).terms.clear(true);
            }
            used = 0;
            for (int i = 0; i < order.size(); i++) {
                order.get(i).clear();
            }
            order.clear();
            numericDv.reset(0).trim(KEEP_STAGED);
            binaryDv.reset(0).trim(KEEP_STAGED);
            points.reset(0).trim(KEEP_STAGED);
            numericDvCount = 0;
            binaryDvCount = 0;
            pointCount = 0;
        }
    }

    /** Field names a thread's {@link Workspace} remembers. */
    private static final int MAX_KNOWN_FIELDS = 4096;

    /** The most a {@link Workspace}'s staging buffers keep between documents. */
    private static final int KEEP_STAGED = 1 << 20;

    private static final ThreadLocal<Workspace> WORKSPACE = ThreadLocal.withInitial(Workspace::new);

    /** Writes one document; returns its vector fields, written after the operation's documents, or null. */
    private List<IndexableField> document(Blob b, Iterable<? extends IndexableField> doc) throws IOException {
        Workspace ws = WORKSPACE.get();
        try {
            return document(b, doc, ws);
        } finally {
            ws.release();
        }
    }

    /** Pass 1 of a document: its schema per field name, checked against (or registered as) the shard's. */
    private void schemas(Workspace ws, Iterable<? extends IndexableField> doc) throws IOException {
        // Pass 1: the document's schema per field name, checked against (or registered as) the
        // shard's -- IndexingChain.processDocument's first loop.
        ws.document++;
        for (IndexableField field : doc) {
            if (droppedSeqNoPoint(field)) {
                continue;
            }
            PerField pf = ws.perField(field.name());
            pf.schema.absorb(field.fieldType());
            pf.instances.add(field);
        }
        for (int o = 0; o < ws.order.size(); o++) {
            PerField pf = ws.order.get(o);
            if (pf.schema.name.equals(softDeletesField)) {
                pf.schema.softDeletes = true;
            }
            if (seqNoDocValuesOnly
                && pf.schema.docValuesType == DocValuesType.NUMERIC
                && pf.schema.name.equals(org.opensearch.index.mapper.SeqNoFieldMapper.NAME)) {
                pf.schema.skipIndex = org.apache.lucene.index.DocValuesSkipIndexType.RANGE;
            }
            String unsupported = formats == null ? null : formats.unsupported(pf.schema.name, pf.schema);
            if (unsupported != null) {
                throw new IllegalArgumentException(unsupported);
            }
            pf.number = registry.resolve(pf.schema).number();
            if (nativeFields != null) {
                IndexOptions options = pf.instances.get(0).fieldType().indexOptions();
                boolean all = options != IndexOptions.NONE;
                for (int i = 0; all && i < pf.instances.size(); i++) {
                    all = analyzableNatively(pf.instances.get(i), options);
                }
                if (all) {
                    NativeField nf = nativeField(pf.schema.name);
                    if (nf != JAVA) {
                        pf.nativeField = nf;
                        pf.nativeOptions = options;
                    }
                }
            }
        }
    }

    private List<IndexableField> document(Blob b, Iterable<? extends IndexableField> doc, Workspace ws) throws IOException {
        schemas(ws, doc);

        // Pass 2, in document order: stored values, inversion, doc values, points.
        int storedAt = b.reserveI32();
        int stored = 0;
        List<IndexableField> vectors = null;
        for (IndexableField field : doc) {
            if (droppedSeqNoPoint(field)) {
                continue;
            }
            PerField pf = ws.taken(field.name());
            IndexableFieldType type = field.fieldType();
            if (type.vectorDimension() != 0) {
                if (vectors == null) {
                    vectors = new ArrayList<>(1);
                }
                for (IndexableField other : vectors) {
                    if (other.name().equals(field.name())) {
                        throw new IllegalArgumentException(
                            "VectorValuesField \"" + field.name() + "\" appears more than once in this document (only one value is allowed per field)"
                        );
                    }
                }
                vectors.add(field);
            }
            if (pf.nativeField != null) {
                pf.texts.add(field.stringValue());
            } else if (type.indexOptions() != IndexOptions.NONE) {
                if (pf.inverted == null) {
                    pf.inverted = ws.inverted(pf.schema.name, type);
                }
                invert(pf.inverted, field);
            }
            if (type.stored()) {
                storedValue(b, pf.number, field);
                stored++;
            }
            DocValuesType dv = type.docValuesType();
            if (dv != DocValuesType.NONE) {
                switch (dv) {
                    case NUMERIC, SORTED_NUMERIC -> {
                        Number n = field.numericValue();
                        if (n == null) {
                            throw new IllegalArgumentException("field=\"" + pf.schema.name + "\": null value not allowed");
                        }
                        ws.numericDv.i32(pf.number).u8(0).i64(n.longValue());
                        ws.numericDvCount++;
                    }
                    default -> {
                        ws.binaryDv.i32(pf.number).u8(1).bytes(field.binaryValue());
                        ws.binaryDvCount++;
                    }
                }
            }
            if (type.pointDimensionCount() != 0) {
                ws.points.i32(pf.number).bytes(field.binaryValue());
                ws.pointCount++;
            }
        }
        NativeIngest.Document ingested = doc instanceof NativeIngest.Document d ? d : null;
        stored += NativeIngest.splice(ingested, b, 0);
        b.patchI32(storedAt, stored);

        int invertedCount = 0;
        for (int o = 0; o < ws.order.size(); o++) {
            PerField pf = ws.order.get(o);
            if (pf.inverted != null || pf.nativeField != null) {
                invertedCount++;
            }
        }
        b.i32(invertedCount + NativeIngest.entries(ingested, 1));
        for (int o = 0; o < ws.order.size(); o++) {
            PerField pf = ws.order.get(o);
            if (pf.nativeField != null) {
                // writer_blob.rs's analyzed_field: Rust analyzes and inverts these values.
                int norm = pf.schema.omitNorms ? 0 : pf.nativeField.discountOverlaps() ? 1 : 2;
                b.i32(pf.number).u8(2).i32(pf.nativeField.id()).u8(pf.nativeOptions.ordinal()).u8(norm).string(pf.schema.name);
                b.i32(pf.texts.size());
                for (int t = 0; t < pf.texts.size(); t++) {
                    b.string(pf.texts.get(t));
                }
                b.analyzesNatively = true;
                ANALYZED_NATIVELY.addAndGet(pf.texts.size());
            } else if (pf.inverted != null) {
                pf.inverted.write(b, pf.number, pf.schema.omitNorms ? null : similarity, indexCreatedVersionMajor);
                if (analyzer != null && pf.instances.get(0).fieldType().tokenized()) {
                    ANALYZED_IN_JAVA.addAndGet(pf.instances.size());
                }
            }
        }

        NativeIngest.splice(ingested, b, 1);
        b.i32(ws.numericDvCount + ws.binaryDvCount + NativeIngest.entries(ingested, 2)).append(ws.numericDv).append(ws.binaryDv);
        NativeIngest.splice(ingested, b, 2);
        b.i32(ws.pointCount + NativeIngest.entries(ingested, 3)).append(ws.points);
        NativeIngest.splice(ingested, b, 3);
        return vectors;
    }

    private static void storedValue(Blob b, int number, IndexableField field) throws IOException {
        StoredValue v = field.storedValue();
        if (v == null) {
            throw new IllegalArgumentException("Cannot store a null value");
        }
        b.i32(number);
        switch (v.getType()) {
            case STRING -> {
                String s = v.getStringValue();
                if (s.length() > IndexWriter.MAX_STORED_STRING_LENGTH) {
                    throw new IllegalArgumentException(
                        "stored field \"" + field.name() + "\" is too large (" + s.length() + " characters) to store"
                    );
                }
                b.u8(0).string(s);
            }
            case BINARY -> b.u8(1).bytes(v.getBinaryValue());
            case INTEGER -> b.u8(2).i32(4).i32(v.getIntValue());
            case LONG -> b.u8(3).i32(8).i64(v.getLongValue());
            case FLOAT -> b.u8(4).i32(4).i32(Float.floatToRawIntBits(v.getFloatValue()));
            case DOUBLE -> b.u8(5).i32(8).i64(Double.doubleToRawLongBits(v.getDoubleValue()));
            case DATA_INPUT -> {
                var in = v.getDataInputValue();
                byte[] bytes = new byte[in.getLength()];
                in.getDataInput().readBytes(bytes, 0, bytes.length);
                b.u8(1).bytes(bytes, 0, bytes.length);
            }
        }
    }

    /**
     * {@code PerField.invert}: one instance of an indexed field, appended to the field's state for
     * this document.
     */
    private void invert(Inverted inv, IndexableField field) throws IOException {
        if (inv.vector != null) {
            inv.checkVectorOptions(field.fieldType());
        }
        if (field.invertableType() == InvertableType.BINARY) {
            invertTerm(inv, field);
            return;
        }
        IndexableFieldType type = field.fieldType();
        boolean analyzed = type.tokenized() && analyzer != null;
        Workspace ws = WORKSPACE.get();
        TokenStream stream = field.tokenStream(analyzer, type.tokenized() ? null : ws.untokenized);
        if (type.tokenized() == false) {
            ws.untokenized = stream;
        }
        try {
            stream.reset();
            TermToBytesRefAttribute termAtt = stream.getAttribute(TermToBytesRefAttribute.class);
            PositionIncrementAttribute posIncrAtt = stream.addAttribute(PositionIncrementAttribute.class);
            OffsetAttribute offsetAtt = stream.addAttribute(OffsetAttribute.class);
            TermFrequencyAttribute termFreqAtt = stream.addAttribute(TermFrequencyAttribute.class);
            PayloadAttribute payloadAtt = stream.hasAttribute(PayloadAttribute.class) ? stream.getAttribute(PayloadAttribute.class) : null;
            while (stream.incrementToken()) {
                int posIncr = posIncrAtt.getPositionIncrement();
                inv.position += posIncr;
                if (inv.position < inv.lastPosition) {
                    if (posIncr == 0) {
                        throw new IllegalArgumentException("first position increment must be > 0 (got 0) for field '" + field.name() + "'");
                    } else if (posIncr < 0) {
                        throw new IllegalArgumentException(
                            "position increment must be >= 0 (got " + posIncr + ") for field '" + field.name() + "'"
                        );
                    } else {
                        throw new IllegalArgumentException(
                            "position overflowed Integer.MAX_VALUE (got posIncr="
                                + posIncr
                                + " lastPosition="
                                + inv.lastPosition
                                + " position="
                                + inv.position
                                + ") for field '"
                                + field.name()
                                + "'"
                        );
                    }
                } else if (inv.position > IndexWriter.MAX_POSITION) {
                    throw new IllegalArgumentException(
                        "position "
                            + inv.position
                            + " is too large for field '"
                            + field.name()
                            + "': max allowed position is "
                            + IndexWriter.MAX_POSITION
                    );
                }
                inv.lastPosition = inv.position;
                if (posIncr == 0) {
                    inv.numOverlap++;
                }
                int startOffset = inv.offset + offsetAtt.startOffset();
                int endOffset = inv.offset + offsetAtt.endOffset();
                if (startOffset < inv.lastStartOffset || endOffset < startOffset) {
                    throw new IllegalArgumentException(
                        "startOffset must be non-negative, and endOffset must be >= startOffset, and offsets must not go backwards "
                            + "startOffset="
                            + startOffset
                            + ",endOffset="
                            + endOffset
                            + ",lastStartOffset="
                            + inv.lastStartOffset
                            + " for field '"
                            + field.name()
                            + "'"
                    );
                }
                inv.lastStartOffset = startOffset;
                int termFreq = termFreqAtt.getTermFrequency();
                try {
                    inv.length = Math.addExact(inv.length, termFreq);
                } catch (ArithmeticException ae) {
                    throw new IllegalArgumentException("too many tokens for field \"" + field.name() + "\"", ae);
                }
                BytesRef payload = payloadAtt == null ? null : payloadAtt.getPayload();
                inv.add(termAtt.getBytesRef(), termFreq, startOffset, endOffset, payload, field.name());
            }
            stream.end();
            inv.position += posIncrAtt.getPositionIncrement();
            inv.offset += offsetAtt.endOffset();
        } finally {
            stream.close();
        }
        if (analyzed) {
            inv.position += analyzer.getPositionIncrementGap(inv.name);
            inv.offset += analyzer.getOffsetGap(inv.name);
        }
    }

    /** {@code PerField.invertTerm}, including its double {@code length} increment. */
    private void invertTerm(Inverted inv, IndexableField field) {
        BytesRef value = field.binaryValue();
        if (value == null) {
            throw new IllegalArgumentException(
                "Field " + field.name() + " returns TERM for invertableType() and null for binaryValue(), which is illegal"
            );
        }
        IndexableFieldType type = field.fieldType();
        if (type.tokenized()
            || type.indexOptions().compareTo(IndexOptions.DOCS_AND_FREQS_AND_POSITIONS) >= 0
            || type.storeTermVectorPositions()
            || type.storeTermVectorOffsets()
            || type.storeTermVectorPayloads()) {
            throw new IllegalArgumentException(
                "Fields that are tokenized or index proximity data must produce a non-null TokenStream, but "
                    + field.name()
                    + " did not"
            );
        }
        inv.position++;
        inv.length++;
        inv.length = Math.addExact(inv.length, 1);
        inv.add(value, 1, 0, 0, null, field.name());
    }

    /**
     * One field's inversion within one document: {@code FieldInvertState} plus the terms
     * {@code FreqProxTermsWriterPerField} would have buffered for it.
     */
    private static final class Inverted {
        String name;
        IndexOptions options;
        boolean hasFreq;
        boolean hasProx;
        boolean hasOffsets;
        Inverted vector;
        int vectorFlags;

        static int vectorOptions(IndexableFieldType type) {
            return (type.storeTermVectorPositions() ? 1 : 0) | (type.storeTermVectorOffsets() ? 2 : 0)
                | (type.storeTermVectorPayloads() ? 4 : 0);
        }

        void checkVectorOptions(IndexableFieldType type) {
            int changed = vectorFlags ^ vectorOptions(type);
            if (changed != 0) {
                String option = (changed & 1) != 0 ? "Positions" : (changed & 2) != 0 ? "Offsets" : "Payloads";
                throw new IllegalArgumentException(
                    "all instances of a given field name must have the same term vectors settings (storeTermVector"
                        + option + " changed for field=\"" + name + "\")"
                );
            }
        }
        int position;
        int length;
        int numOverlap;
        int offset;
        int maxTermFrequency;
        int uniqueTermCount;
        int lastStartOffset;
        int lastPosition;

        /** Empty between uses ({@link Workspace#release}). */
        final BytesRefHash terms;
        int[] freqs = new int[8];
        /** Per term: positions, and (start, end) offsets interleaved after them, when indexed. */
        IntsRefBuilder[] prox = new IntsRefBuilder[8];
        /**
         * Per term: each occurrence's payload, empty for one without, from the first occurrence that
         * has one on ({@code FreqProxTermsWriterPerField.writeProx}); null while none has.
         */
        Payloads[] payloads = new Payloads[8];

        /**
         * {@code DirectBytesStartArray} drops its array whenever the hash is cleared, so every field of every
         * document allocated one again; this keeps it (the entries are written before they are read).
         */
        private static final class KeptStarts extends BytesRefHash.BytesStartArray {
            private int[] starts;
            private final org.apache.lucene.util.Counter used = org.apache.lucene.util.Counter.newCounter();

            @Override
            public int[] init() {
                if (starts == null) {
                    starts = new int[org.apache.lucene.util.ArrayUtil.oversize(BytesRefHash.DEFAULT_CAPACITY, Integer.BYTES)];
                    used.addAndGet(starts.length * Integer.BYTES);
                }
                return starts;
            }

            @Override
            public int[] grow() {
                int before = starts.length;
                starts = org.apache.lucene.util.ArrayUtil.grow(starts, before + 1);
                used.addAndGet((long) (starts.length - before) * Integer.BYTES);
                return starts;
            }

            @Override
            public int[] clear() {
                return starts;
            }

            @Override
            public org.apache.lucene.util.Counter bytesUsed() {
                return used;
            }
        }

        /** One term's payloads in this document. */
        private static final class Payloads {
            final List<BytesRef> list = new ArrayList<>();
        }

        Inverted(RecyclingByteBlockAllocator blocks) {
            terms = new BytesRefHash(new org.apache.lucene.util.ByteBlockPool(blocks), BytesRefHash.DEFAULT_CAPACITY, new KeptStarts());
        }

        /** A fresh state for field {@code name}; {@link #terms} is already empty. */
        void reset(String name, IndexOptions options) {
            terms.reinit();
            vector = null;
            vectorFlags = 0;
            this.name = name;
            this.options = options;
            hasFreq = options.compareTo(IndexOptions.DOCS_AND_FREQS) >= 0;
            hasProx = options.compareTo(IndexOptions.DOCS_AND_FREQS_AND_POSITIONS) >= 0;
            hasOffsets = options.compareTo(IndexOptions.DOCS_AND_FREQS_AND_POSITIONS_AND_OFFSETS) >= 0;
            position = -1;
            length = 0;
            numOverlap = 0;
            offset = 0;
            maxTermFrequency = 0;
            uniqueTermCount = 0;
            lastStartOffset = 0;
            lastPosition = 0;
        }

        /** {@code TermsHashPerField.add}: {@code newTerm} or {@code addTerm} for this document. */
        void add(BytesRef term, int termFreq, int startOffset, int endOffset, BytesRef payload, String fieldName) {
            if (vector != null) {
                vector.position = position;
                vector.add(term, termFreq, startOffset, endOffset, (vectorFlags & 4) != 0 ? payload : null, fieldName);
            }
            if (term.length > IndexWriter.MAX_TERM_LENGTH) {
                byte[] prefix = Arrays.copyOfRange(term.bytes, term.offset, term.offset + 30);
                throw new IllegalArgumentException(
                    "Document contains at least one immense term in field=\""
                        + fieldName
                        + "\" (whose UTF8 encoding is longer than the max length "
                        + IndexWriter.MAX_TERM_LENGTH
                        + "), all of which were skipped.  Please correct the analyzer to not produce such terms.  The prefix of "
                        + "the first immense term is: '"
                        + Arrays.toString(prefix)
                        + "...'"
                );
            }
            if (termFreq != 1 && hasProx) {
                throw new IllegalStateException(
                    "field \"" + fieldName + "\": cannot index positions while using custom TermFrequencyAttribute"
                );
            }
            int id = terms.add(term);
            if (id >= 0) {
                if (id >= freqs.length) {
                    freqs = org.apache.lucene.util.ArrayUtil.grow(freqs, id + 1);
                    prox = org.apache.lucene.util.ArrayUtil.grow(prox, id + 1);
                    payloads = org.apache.lucene.util.ArrayUtil.grow(payloads, id + 1);
                }
                freqs[id] = hasFreq ? termFreq : 1;
                maxTermFrequency = hasFreq ? Math.max(freqs[id], maxTermFrequency) : Math.max(1, maxTermFrequency);
                uniqueTermCount++;
                prox[id] = null;
                payloads[id] = null;
            } else {
                id = -id - 1;
                if (hasFreq == false) {
                    if (termFreq != 1) {
                        throw new IllegalStateException(
                            "field \"" + fieldName + "\": must index term freq while using custom TermFrequencyAttribute"
                        );
                    }
                } else {
                    freqs[id] = Math.addExact(freqs[id], termFreq);
                    maxTermFrequency = Math.max(maxTermFrequency, freqs[id]);
                }
            }
            if (hasProx) {
                if (prox[id] == null) {
                    prox[id] = new IntsRefBuilder();
                }
                int earlier = prox[id].length() / (hasOffsets ? 3 : 1);
                prox[id].append(position);
                if (hasOffsets) {
                    prox[id].append(startOffset);
                    prox[id].append(endOffset);
                }
                // Only a positional field stores payloads, as writeProx is only reached with prox.
                boolean hasPayload = payload != null && payload.length > 0;
                if (hasPayload && payloads[id] == null) {
                    payloads[id] = new Payloads();
                    for (int i = 0; i < earlier; i++) {
                        payloads[id].list.add(new BytesRef());
                    }
                }
                if (payloads[id] != null) {
                    payloads[id].list.add(hasPayload ? BytesRef.deepCopyOf(payload) : new BytesRef());
                }
            }
        }

        /** The field's entry of the blob, norm computed as {@code PerField.finish} does. */
        void write(Blob b, int number, Similarity similarity, int indexCreatedVersionMajor) {
            b.i32(number);
            if (vector != null && vector.terms.size() > 0) {
                b.u8(3).u8(vectorFlags);
                vector.writeTerms(b);
            }
            if (similarity == null) {
                b.u8(0);
            } else {
                long norm;
                if (length == 0) {
                    norm = 0;
                } else {
                    FieldInvertState state = new FieldInvertState(
                        indexCreatedVersionMajor,
                        name,
                        options,
                        position,
                        length,
                        numOverlap,
                        offset,
                        maxTermFrequency,
                        uniqueTermCount
                    );
                    norm = similarity.computeNorm(state);
                    if (norm == 0) {
                        throw new IllegalStateException("Similarity " + similarity + " return 0 for non-empty field");
                    }
                }
                b.u8(1).i64(norm);
            }
            writeTerms(b);
        }

        private void writeTerms(Blob b) {
            int n = terms.size();
            b.i32(n);
            BytesRef scratch = new BytesRef();
            for (int id = 0; id < n; id++) {
                b.bytes(terms.get(id, scratch));
                int freq = freqs[id];
                b.i32(freq);
                Payloads termPayloads = hasProx ? payloads[id] : null;
                b.u8((hasProx ? 1 : 0) | (hasOffsets ? 2 : 0) | (termPayloads != null ? 4 : 0));
                if (hasProx) {
                    int[] p = prox[id].ints();
                    int stride = hasOffsets ? 3 : 1;
                    for (int i = 0; i < freq; i++) {
                        b.i32(p[i * stride]);
                    }
                    if (hasOffsets) {
                        for (int i = 0; i < freq; i++) {
                            b.i32(p[i * 3 + 1]).i32(p[i * 3 + 2]);
                        }
                    }
                    if (termPayloads != null) {
                        for (BytesRef payload : termPayloads.list) {
                            b.bytes(payload);
                        }
                    }
                }
            }
        }
    }
}
