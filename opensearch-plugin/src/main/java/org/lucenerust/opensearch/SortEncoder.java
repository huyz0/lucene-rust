/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.index.IndexReader;
import org.apache.lucene.index.LeafReaderContext;
import org.apache.lucene.search.FieldDoc;
import org.apache.lucene.search.Sort;
import org.apache.lucene.search.SortField;
import org.apache.lucene.search.SortedNumericSelector;
import org.apache.lucene.search.SortedNumericSortField;
import org.apache.lucene.search.SortedSetSelector;
import org.apache.lucene.search.SortedSetSortField;
import org.apache.lucene.util.BytesRef;
import org.apache.lucene.util.NumericUtils;
import org.opensearch.index.fielddata.IndexFieldData;
import org.opensearch.index.fielddata.IndexNumericFieldData;
import org.opensearch.index.fielddata.plain.NonPruningSortedSetOrdinalsIndexFieldData;
import org.opensearch.script.NumberSortScript;

import java.io.ByteArrayOutputStream;
import java.lang.reflect.Field;
import java.util.Arrays;
import java.util.List;
import java.nio.charset.StandardCharsets;

/**
 * Translates a search's {@link Sort} (and its {@code search_after} {@link FieldDoc}) into the sort
 * blob {@code decode_sort} in {@code crates/lucene-engine/src/reader_search.rs} reads, or says why it
 * cannot -- and turns the native search's per-hit values back into the {@link FieldDoc#fields}
 * Lucene's {@code TopFieldCollector} would have produced.
 *
 * <p>Encodable keys, in any number and order:
 *
 * <ul>
 *   <li>the score ({@link SortField.Type#SCORE}, either direction) and the document ({@link
 *       SortField.Type#DOC});
 *   <li>a {@link SortedNumericSortField} of type {@code LONG}, {@code INT}, {@code DOUBLE} or {@code
 *       FLOAT} with the {@code MIN} or {@code MAX} selector -- what OpenSearch builds for a {@code
 *       long}, {@code integer}, {@code short}, {@code byte}, {@code double}, {@code float} or {@code
 *       date} field sorted with {@code mode} {@code min}/{@code max} (the default);
 *   <li>a {@link SortedSetSortField} with the {@code MIN} or {@code MAX} selector and {@code
 *       STRING_FIRST}/{@code STRING_LAST} -- what OpenSearch builds for a {@code keyword} field
 *       sorted with {@code mode} {@code min}/{@code max} and {@code missing} {@code _first}/{@code
 *       _last}.
 * </ul>
 *
 * <p>Values cross the boundary as {@code long}s, each key's comparable form: the value for {@code
 * LONG}/{@code INT}, {@link NumericUtils#doubleToSortableLong} and {@link
 * NumericUtils#floatToSortableInt} for {@code DOUBLE}/{@code FLOAT} (which round-trip exactly), the
 * document id for {@code DOC}, and the float's bits for the score. A keyword key's values are
 * its terms instead, as {@link BytesRef}s ({@code null} for a document without one), both ways.
 */
public final class SortEncoder {
    static final byte SCORE = 0;
    static final byte DOC = 1;
    static final byte LONG = 2;
    static final byte INT = 3;
    static final byte DOUBLE = 4;
    static final byte FLOAT = 5;
    static final byte STRING = 6;
    /** A {@code _geo_distance} key ({@link GeoEncoder#sort}). */
    static final byte GEO = 7;
    /** {@code _shard_doc} ({@code ShardDocFieldComparatorSource}): its shard key prefix follows. */
    static final byte SHARD_DOC = 8;
    /** A {@code half_float} field ({@code HalfFloatValuesComparatorSource}). */
    static final byte HALF_FLOAT = 9;
    /** An {@code unsigned_long} field ({@code UnsignedLongValuesComparatorSource}). */
    static final byte UNSIGNED_LONG = 10;
    /** A Painless {@code _script} key of type {@code number} ({@link ExtendedEncoder#painlessSort}). */
    static final byte SCRIPT = 11;
    /** A {@code scaled_float} field ({@code DoubleValuesComparatorSource} over its scaled longs). */
    static final byte SCALED_FLOAT = 12;
    static final byte REVERSE = 1;
    static final byte MAX = 2;
    /** Key flags' mode field: OpenSearch's {@code MultiValueMode} for its own comparator sources. */
    static final byte MODE_SUM = 4;
    static final byte MODE_AVG = 8;
    static final byte MODE_MEDIAN = 12;
    /**
     * Key flags: a nested key -- its root filter and inner query (query blobs) and {@code
     * max_children} follow its missing value.
     */
    static final byte NESTED_KEY = 16;
    /** Key flag on a keyword key: the field's terms are read back from its postings (the {@code _id} field). */
    static final byte UNINVERTED_KEY = 32;
    static final byte NO_PRUNING_KEY = 64;
    /** Blob options: track the max score over every match (track_scores). */
    static final byte TRACK_MAX_SCORE = 1;
    static final byte TERMINATE_AFTER = 2;
    static final byte COUNT_SEGMENTS = 4;
    /** Blob options: per-segment index-sort prefix flags follow the slices. */
    static final byte INDEX_SORTED = 8;
    /** {@code MAX_SORT_KEYS} in {@code reader_search.rs}. */
    static final int MAX_KEYS = 16;

    /** An encoded sort, or the reason there is none (exactly one is non-null). */
    public record Encoded(byte[] blob, String fallbackReason) {}

    private SortEncoder() {}

    // getOptimizeSortWithIndexedData is deprecated in 10.5.0 but still read by
    // every comparator (it disables skipping), so a sort that set it must not
    // run on the always-skipping native side.
    public static Encoded encode(Sort sort, FieldDoc after) {
        return encode(sort, after, false);
    }

    /**
     * {@link #encode(Sort, FieldDoc)}, asking also for the max score over every match -- what
     * OpenSearch's {@code MaxScoreCollector} computes for {@code track_scores} when the score does
     * not lead the sort.
     */
    @SuppressWarnings("deprecation")
    public static Encoded encode(Sort sort, FieldDoc after, boolean trackMaxScore) {
        return encode(sort, after, trackMaxScore, new int[0][]);
    }

    /**
     * {@link #encode(Sort, FieldDoc, boolean)} for a concurrent segment search: {@code slices} as
     * {@link NativeAggregations#slices} returns them, each searched by its own collector and the
     * hits merged, as Lucene's concurrent {@code TopFieldCollectorManager} does.
     */
    @SuppressWarnings("deprecation")
    public static Encoded encode(Sort sort, FieldDoc after, boolean trackMaxScore, int[][] slices) {
        return encode(sort, after, trackMaxScore, slices, 0, false);
    }

    /**
     * {@link #encode(Sort, FieldDoc, boolean, int[][])} behind OpenSearch's {@code terminate_after}
     * ({@code terminateAfter} documents let through, {@code 0} for none): the native search collects
     * the query's first {@code terminateAfter} matches in index order, as a sequential search's
     * EarlyTerminatingCollector does, and keeps the top hits among them. With {@code
     * countSegments} the total is a {@code size: 0} search's instead: TotalHitCountCollector's,
     * which takes a whole segment's {@code Weight.count} where there is one.
     */
    @SuppressWarnings("deprecation")
    public static Encoded encode(
        Sort sort,
        FieldDoc after,
        boolean trackMaxScore,
        int[][] slices,
        int terminateAfter,
        boolean countSegments
    ) {
        return encode(sort, after, trackMaxScore, slices, terminateAfter, countSegments, null);
    }

    /** As the overload below, with what the request tells the encoders ({@link EncodeContext}). */
    @SuppressWarnings("deprecation")
    public static Encoded encode(
        Sort sort,
        FieldDoc after,
        boolean trackMaxScore,
        int[][] slices,
        int terminateAfter,
        boolean countSegments,
        byte[] indexSorted
    ) {
        return encode(sort, after, trackMaxScore, slices, terminateAfter, countSegments, indexSorted, EncodeContext.NONE);
    }

    /**
     * {@link #encode(Sort, FieldDoc, boolean, int[][], int, boolean)} with, per segment, where the
     * sort sits in its index sort ({@link #indexSorted}; null for none): where the segment's
     * documents come in the sort's order, the collector ends it at the first one that does not
     * compete, as {@code TopFieldCollector} does.
     */
    @SuppressWarnings("deprecation")
    public static Encoded encode(
        Sort sort,
        FieldDoc after,
        boolean trackMaxScore,
        int[][] slices,
        int terminateAfter,
        boolean countSegments,
        byte[] indexSorted,
        EncodeContext cx
    ) {
        SortField[] fields = sort.getSort();
        if (fields.length == 0 || fields.length > MAX_KEYS) {
            return new Encoded(null, FallbackReason.SORT_KEYS.key());
        }
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(fields.length);
        for (SortField key : fields) {
            SortField f = unwrap(key);
            byte type = type(f);
            if (type < 0) {
                return new Encoded(null, FallbackReason.SORT_ANY.key() + f.getClass().getSimpleName() + "_" + f.getType() + customReason(f));
            }
            if (f.getOptimizeSortWithIndexedData() == false) {
                // The native comparator always skips with points; this one was told not to.
                return new Encoded(null, FallbackReason.SORT_UNOPTIMIZED.key());
            }
            if (type == GEO) {
                String reason = geoKey(f, out);
                if (reason != null) {
                    return new Encoded(null, reason);
                }
                continue;
            }
            if (type == SCRIPT) {
                String reason = scriptKey(cx, key, f, out);
                if (reason != null) {
                    return new Encoded(null, reason);
                }
                continue;
            }
            if (type == SHARD_DOC) {
                out.write(type);
                out.write(f.getReverse() ? REVERSE : 0);
                writeLong(out, shardKeyPrefix(f));
                continue;
            }
            // FieldValueHitQueue reverses by the key's own `reverse` field, which a
            // NonPruningSortField leaves false whatever its delegate's getReverse() says.
            byte flags = key == f && f.getReverse() ? REVERSE : 0;
            if (f instanceof SortedNumericSortField sn && sn.getSelector() == SortedNumericSelector.Type.MAX) {
                flags |= MAX;
            }
            Mode mode = mode(f);
            if (mode != null) {
                flags |= mode.flags();
            }
            if (f instanceof SortedSetSortField ss && ss.getSelector() == SortedSetSelector.Type.MAX) {
                flags |= MAX;
            }
            if (type == STRING && idSort(f)) {
                flags |= UNINVERTED_KEY;
            }
            if (type == STRING && key != f) {
                // The wildcard field's NonPruningSortField: Pruning.NONE, no competitive iterator
                // over a postings list that holds ngrams rather than the values.
                flags |= NO_PRUNING_KEY;
            }
            out.write(type);
            out.write(flags);
            if (type != SCORE && type != DOC) {
                byte[] name = f.getField().getBytes(StandardCharsets.UTF_8);
                writeInt(out, name.length);
                out.writeBytes(name);
                Object missing = f.getMissingValue();
                if (type == STRING) {
                    // TermOrdValComparator: last only for STRING_LAST, first otherwise.
                    writeLong(out, missing == SortField.STRING_LAST ? 1 : 0);
                } else if (mode != null) {
                    // What the comparator source hands its comparator: `missingObject`.
                    long missingBits = comparable(type, mode.missing());
                    // A nested unsigned_long key's values cross with the sign bit flipped, so the
                    // native side orders them as signed longs.
                    writeLong(out, type == UNSIGNED_LONG && mode.parents() != null ? missingBits ^ Long.MIN_VALUE : missingBits);
                    if (type == SCALED_FLOAT) {
                        writeLong(out, Double.doubleToRawLongBits(mode.inverseScale()));
                    }
                    if (mode.parents() != null) {
                        writeInt(out, mode.parents().length);
                        out.writeBytes(mode.parents());
                        writeInt(out, mode.children().length);
                        out.writeBytes(mode.children());
                        writeInt(out, mode.maxChildren());
                    }
                } else {
                    // Lucene's numeric comparators treat an unset missing value as 0.
                    writeLong(out, missing == null ? 0 : comparable(type, missing));
                }
            }
        }
        if (after == null) {
            out.write(0);
        } else {
            if (after.fields == null || after.fields.length != fields.length) {
                return new Encoded(null, FallbackReason.SEARCH_AFTER_FIELDS.key());
            }
            out.write(1);
            writeInt(out, after.doc);
            for (int i = 0; i < fields.length; i++) {
                // LatLonPointDistanceComparator.compareTop: the after value is the distance in
                // metres, which the native comparator compares with each document's own.
                if (type(unwrap(fields[i])) == STRING) {
                    // A missing term is a value of its own (TermOrdValComparator's null top).
                    if (after.fields[i] == null) {
                        out.write(0);
                    } else if (after.fields[i] instanceof BytesRef b) {
                        out.write(1);
                        writeInt(out, b.length);
                        out.write(b.bytes, b.offset, b.length);
                    } else {
                        return new Encoded(null, FallbackReason.SEARCH_AFTER_TYPE.key());
                    }
                    continue;
                }
                if (after.fields[i] == null) {
                    return new Encoded(null, FallbackReason.SEARCH_AFTER_NULL.key());
                }
                SortField key = unwrap(fields[i]);
                long bits = comparable(type(key), after.fields[i]);
                writeLong(out, unsignedNested(key) ? bits ^ Long.MIN_VALUE : bits);
            }
        }
        out.write(
            (trackMaxScore ? TRACK_MAX_SCORE : 0) | (terminateAfter > 0 ? TERMINATE_AFTER : 0) | (countSegments ? COUNT_SEGMENTS : 0)
                | (indexSorted != null ? INDEX_SORTED : 0)
        );
        if (terminateAfter > 0) {
            writeInt(out, terminateAfter);
        }
        NativeAggregations.writeSlices(out, slices);
        if (indexSorted != null) {
            writeInt(out, indexSorted.length);
            out.write(indexSorted, 0, indexSorted.length);
        }
        return new Encoded(out.toByteArray(), null);
    }

    /**
     * What Lucene's collector raises for a {@code search_after} it cannot take, or null when it
     * takes it: no sort at all behind a {@code search_after} ({@code Sort must contain at least one
     * field}), and a {@code null} after-value for a numeric key, which the comparator unboxes in
     * {@code setTopValue} (the first such key in sort order; the other key kinds' errors are not
     * reproduced here). Nothing is raised over a reader without segments, where no comparator is
     * ever set up.
     */
    static RuntimeException searchAfterRefusal(Sort sort, FieldDoc after, int size, IndexReader reader) {
        if (after == null || size == 0 || reader.leaves().isEmpty()) {
            return null;
        }
        if (sort == null) {
            return new IllegalArgumentException("Sort must contain at least one field.");
        }
        SortField[] fields = sort.getSort();
        if (after.fields == null || after.fields.length != fields.length) {
            return null;
        }
        for (int i = 0; i < fields.length; i++) {
            if (after.fields[i] != null) {
                continue;
            }
            String boxed = switch (type(unwrap(fields[i]))) {
                case LONG -> "Long.longValue";
                case INT, DOC -> "Integer.intValue";
                case DOUBLE -> "Double.doubleValue";
                case FLOAT, SCORE -> "Float.floatValue";
                default -> null;
            };
            if (boxed != null) {
                return new NullPointerException("Cannot invoke \"java.lang." + boxed + "()\" because \"value\" is null");
            }
        }
        return null;
    }

    /**
     * Appends {@code f}, a {@code _geo_distance} key, as {@code decode_geo_sort} reads it; returns
     * the reason it cannot run natively, or null.
     */
    private static String geoKey(SortField f, ByteArrayOutputStream out) {
        Object g = GeoEncoder.sort(f);
        if (!(g instanceof GeoEncoder.Sort geo)) {
            return g instanceof String reason ? reason : "sort_geo";
        }
        byte mode = switch (geo.mode()) {
            case MIN -> 0;
            case MAX -> MAX;
            case SUM -> MODE_SUM;
            case AVG -> MODE_AVG;
            case MEDIAN -> MODE_MEDIAN;
        };
        Object parts = null;
        if (geo.nested() != null) {
            try {
                parts = nestedParts(geo.nested());
            } catch (ReflectiveOperationException | RuntimeException | java.io.IOException e) {
                return FallbackReason.SORT_GEO_NESTED.key();
            }
            if (parts instanceof String) {
                return FallbackReason.SORT_GEO_NESTED.key();
            }
        }
        byte flags = (byte) ((f.getReverse() ? REVERSE : 0) | mode | (parts != null ? NESTED_KEY : 0));
        out.write(GEO);
        out.write(flags);
        byte[] name = geo.field().getBytes(StandardCharsets.UTF_8);
        writeInt(out, name.length);
        out.writeBytes(name);
        writeLong(out, 0);
        out.write(geo.lucene() ? 0 : geo.plane() ? 2 : 1);
        writeInt(out, geo.lats().length);
        for (int i = 0; i < geo.lats().length; i++) {
            writeLong(out, Double.doubleToRawLongBits(geo.lats()[i]));
            writeLong(out, Double.doubleToRawLongBits(geo.lons()[i]));
        }
        writeLong(out, Double.doubleToRawLongBits(geo.unitMeters()));
        if (parts != null) {
            Object[] p = (Object[]) parts;
            writeInt(out, ((byte[]) p[0]).length);
            out.writeBytes((byte[]) p[0]);
            writeInt(out, ((byte[]) p[1]).length);
            out.writeBytes((byte[]) p[1]);
            writeInt(out, (Integer) p[2]);
        }
        return null;
    }

    /**
     * Whether {@code f} sorts the {@code _id} field the way OpenSearch does, with the terms of its
     * uninverted fielddata ({@code BytesRefFieldComparatorSource}, no nested path): every document
     * has one id, so a mode and a missing value pick nothing.
     */
    static boolean idSort(SortField f) {
        if (f.getClass() != SortField.class || f.getType() != SortField.Type.CUSTOM || !"_id".equals(f.getField())) {
            return false;
        }
        Object src = f.getComparatorSource();
        if (src == null || !src.getClass().getName().equals(SOURCES + "BytesRefFieldComparatorSource")) {
            return false;
        }
        try {
            return NESTED != null && NESTED.get(src) == null;
        } catch (ReflectiveOperationException | RuntimeException e) {
            return false;
        }
    }

    /** The blob type of {@code f}, or -1 when it has none. */
    static byte type(SortField f) {
        f = unwrap(f);
        if (GeoEncoder.luceneSort(f) || GeoEncoder.openSearchSort(f)) {
            return GEO;
        }
        if (f.getClass() == SortField.class) {
            return switch (f.getType()) {
                case SCORE -> SCORE;
                case DOC -> DOC;
                case CUSTOM -> {
                    if (shardKeyPrefix(f) != null) {
                        yield SHARD_DOC;
                    }
                    if (idSort(f)) {
                        yield STRING;
                    }
                    if (numberSortScript(f) != null) {
                        yield SCRIPT;
                    }
                    Mode mode = mode(f);
                    yield mode == null ? -1 : mode.type();
                }
                default -> -1;
            };
        }
        if (f.getClass() == SortedNumericSortField.class) {
            return switch (((SortedNumericSortField) f).getNumericType()) {
                case LONG -> LONG;
                case INT -> INT;
                case DOUBLE -> DOUBLE;
                case FLOAT -> FLOAT;
                default -> -1;
            };
        }
        if (f.getClass() == SortedSetSortField.class) {
            // MIN and MAX only: the MIDDLE_* selectors pick a median the native side does not.
            return switch (((SortedSetSortField) f).getSelector()) {
                case MIN, MAX -> STRING;
                default -> -1;
            };
        }
        return -1;
    }

    /**
     * A numeric key OpenSearch sorts with its own comparator source ({@code LongValuesComparatorSource}
     * and the {@code Int}, {@code Double} and {@code Float} ones) -- which it does for {@code mode}
     * {@code sum}, {@code avg} and {@code median}: its blob type, its mode flags and the missing value
     * its comparator is given.
     */
    record Mode(
        byte type,
        byte flags,
        Object missing,
        byte[] parents,
        byte[] children,
        int maxChildren,
        boolean unlikeSkipping,
        double inverseScale
    ) {}

    private static final String SOURCES = "org.opensearch.index.fielddata.fieldcomparator.";
    private static final Field SORT_MODE = field(IndexFieldData.XFieldComparatorSource.class, "sortMode");
    private static final Field MISSING = field(IndexFieldData.XFieldComparatorSource.class, "missingValue");
    private static final Field NESTED = field(IndexFieldData.XFieldComparatorSource.class, "nested");
    private static final Field SKIPPING = field(IndexFieldData.XFieldComparatorSource.class, "enableSkipping");

    /**
     * {@code f}'s {@link Mode}, or null when it is not such a key or not one the native comparator
     * reproduces: skipping disabled (the native comparator always skips with points), a converting
     * source ({@code numeric_type}), a comparator whose type is not the field's own (the native
     * side reads the stored values in the key's encoding), or a nested key whose filters the native
     * side cannot run or whose mode has no nested pick ({@code median}). A nested key ({@link
     * #NESTED_KEY}) is sent with
     * its root filter and inner query; the native side does not skip with it, so the searcher runs
     * one only where Lucene's comparator would not skip either ({@link #hasNested}).
     */
    static Mode mode(SortField f) {
        return modeOrReason(f) instanceof Mode m ? m : null;
    }

    /**
     * Stock can prune the leading comparator using individual indexed points
     * even though it orders documents by a reduction of several values.
     * Only the stock collector reproduces its skipped hits and iterator errors.
     */
    static boolean usesReducedNumericSort(Sort sort) {
        SortField[] fields = sort.getSort();
        if (fields.length == 0) {
            return false;
        }
        Mode m = mode(fields[0]);
        return m != null && (m.flags() == MODE_SUM || m.flags() == MODE_AVG || m.flags() == MODE_MEDIAN);
    }

    /** {@code ScriptSortBuilder}'s comparator source for a {@code number} script sort. */
    private static final String SCRIPT_SORT_SOURCE = "org.opensearch.search.sort.ScriptSortBuilder$";

    /** The number sort script a {@code _script} key of type {@code number} runs, or null for any other key. */
    static NumberSortScript.LeafFactory numberSortScript(SortField f) {
        Object src = f.getComparatorSource();
        if (f.getClass() != SortField.class || src == null || src.getClass().getName().startsWith(SCRIPT_SORT_SOURCE) == false) {
            return null;
        }
        try {
            Field script = Reflect.declared(src.getClass(), "val$numberSortScript");
            return script == null ? null : (NumberSortScript.LeafFactory) script.get(src);
        } catch (ReflectiveOperationException | ClassCastException e) {
            return null;
        }
    }

    /** A {@code _script} key: its type, flags and script, or why it runs in Java. */
    private static String scriptKey(EncodeContext cx, SortField key, SortField f, ByteArrayOutputStream out) {
        try {
            if (NESTED == null || NESTED.get(f.getComparatorSource()) != null) {
                return FallbackReason.SORT_SCRIPT_NESTED.key();
            }
        } catch (ReflectiveOperationException e) {
            return FallbackReason.SORT_SCRIPT_NESTED.key();
        }
        out.write(SCRIPT);
        out.write(key == f && f.getReverse() ? REVERSE : 0);
        return ExtendedEncoder.painlessSort(cx, numberSortScript(f), out);
    }

    /**
     * Why a {@code CUSTOM} key has no {@link Mode}, as a suffix of its fallback reason ({@code
     * _<source>_<why>}), or empty for any other key.
     */
    static String customReason(SortField f) {
        Object r = f.getType() == SortField.Type.CUSTOM ? modeOrReason(f) : null;
        if (!(r instanceof String why)) {
            return "";
        }
        Object src = f.getComparatorSource();
        return "_" + (src == null ? "null" : src.getClass().getSimpleName()) + (why.isEmpty() ? "" : "_" + why);
    }

    /** {@link #mode}, or the reason there is none ({@link #customReason}). */
    private static Object modeOrReason(SortField f) {
        if (f.getClass() != SortField.class || f.getType() != SortField.Type.CUSTOM) {
            return "";
        }
        if (!(f.getComparatorSource() instanceof IndexFieldData.XFieldComparatorSource src)) {
            return "";
        }
        String name = src.getClass().getName();
        byte type = switch (name.startsWith(SOURCES) ? name.substring(SOURCES.length()) : "") {
            case "LongValuesComparatorSource" -> LONG;
            case "IntValuesComparatorSource" -> INT;
            case "DoubleValuesComparatorSource" -> DOUBLE;
            case "FloatValuesComparatorSource" -> FLOAT;
            case "HalfFloatValuesComparatorSource" -> HALF_FLOAT;
            case "UnsignedLongValuesComparatorSource" -> UNSIGNED_LONG;
            default -> -1;
        };
        if (type < 0 || SORT_MODE == null || MISSING == null || NESTED == null || SKIPPING == null) {
            return "";
        }
        try {
            // OpenSearch's own comparators run natively without skipping, which is exact here.
            boolean own = type == HALF_FLOAT || type == UNSIGNED_LONG;
            boolean skipping = SKIPPING.getBoolean(src);
            if (skipping == false && own == false) {
                return FallbackReason.NOSKIP.key();
            }
            Object nested = NESTED.get(src);
            byte[] parents = null;
            byte[] children = null;
            int maxChildren = Integer.MAX_VALUE;
            if (nested != null) {
                Object parts = nestedParts(nested);
                if (parts instanceof String reason) {
                    return reason;
                }
                Object[] p = (Object[]) parts;
                parents = (byte[]) p[0];
                children = (byte[]) p[1];
                maxChildren = (Integer) p[2];
            }
            Field data = Reflect.declared(src.getClass(), "indexFieldData");
            if (data == null || !(data.get(src) instanceof IndexNumericFieldData ifd)) {
                return FallbackReason.DATA.key();
            }
            boolean ownType = switch (ifd.getNumericType()) {
                case LONG, DATE -> type == LONG;
                case INT, SHORT, BYTE -> type == INT;
                case DOUBLE -> type == DOUBLE;
                case FLOAT -> type == FLOAT;
                case HALF_FLOAT -> type == HALF_FLOAT;
                case UNSIGNED_LONG -> type == UNSIGNED_LONG;
                default -> false;
            };
            if (ownType == false) {
                return FallbackReason.TYPE_ANY.key() + ifd.getNumericType();
            }
            // A scaled_float reports DOUBLE but stores its value times the scaling factor as a long:
            // the comparator's values (and the sort values it reports) are the scaled doubles, which
            // the native side does not divide out.
            double inverseScale = 0;
            if (type == DOUBLE && ifd.getClass().getName().contains("ScaledFloat")) {
                Field factor = Reflect.declared(ifd.getClass(), "scalingFactor");
                if (factor == null) {
                    return FallbackReason.SCALED_FLOAT.key();
                }
                inverseScale = 1d / factor.getDouble(ifd);
                type = SCALED_FLOAT;
            }
            if (type == LONG) {
                Field converter = Reflect.declared(src.getClass(), "converter");
                if (converter == null || converter.get(src) != null) {
                    return FallbackReason.CONVERTER.key();
                }
            }
            byte flags = switch (((Enum<?>) SORT_MODE.get(src)).name()) {
                case "MIN" -> 0;
                case "MAX" -> MAX;
                case "SUM" -> MODE_SUM;
                case "AVG" -> MODE_AVG;
                // MultiValueMode.MEDIAN has no nested pick.
                case "MEDIAN" -> nested != null ? -1 : MODE_MEDIAN;
                default -> -1;
            };
            if (flags < 0) {
                return FallbackReason.MODE_ANY.key() + ((Enum<?>) SORT_MODE.get(src)).name() + (nested != null ? "_nested" : "");
            }
            if (nested != null) {
                flags |= NESTED_KEY;
            }
            // Where the native answer is Lucene's only while Lucene's comparator does not skip: a
            // nested key and a SUM (see above), and OpenSearch's own comparators, which skip with
            // points the native ones do not read.
            // A scaled_float is exact natively whatever the mode: Lucene's comparator skips with the
            // field's points, which hold the scaled longs it reads as doubles, so its own answer past
            // the threshold drops documents that belong in the top hits.
            boolean unlike = inverseScale == 0 && (nested != null);
            return new Mode(type, flags, src.missingObject(MISSING.get(src), f.getReverse()), parents, children, maxChildren, unlike, inverseScale);
        } catch (ReflectiveOperationException | RuntimeException | java.io.IOException e) {
            return FallbackReason.ERROR.key();
        }
    }

    /**
     * A nested key's root filter and inner query as query blobs, and its {@code max_children}, as
     * {@code Object[] {byte[], byte[], Integer}}; or the reason they cannot run natively.
     */
    static Object nestedParts(Object nested) throws ReflectiveOperationException, java.io.IOException {
        // XFieldComparatorSource.Nested: the root documents' BitSetProducer (the query it wraps),
        // the inner query, the searcher that rewrites it, max_children.
        if (!(nested instanceof IndexFieldData.XFieldComparatorSource.Nested n)) {
            return FallbackReason.NESTED.key();
        }
        Object producer = NativeAggregationTree.get(n, "rootFilter");
        org.apache.lucene.search.IndexSearcher searcher = (org.apache.lucene.search.IndexSearcher) NativeAggregationTree.get(n, "searcher");
        if (!(NativeAggregationTree.get(producer, "query") instanceof org.apache.lucene.search.Query parentQuery)) {
            return FallbackReason.NESTED_PARENTS.key();
        }
        byte[] parents = QueryEncoder.encode(searcher.rewrite(parentQuery), field -> true).blob();
        byte[] children = QueryEncoder.encode(searcher.rewrite(n.getInnerQuery()), field -> true).blob();
        if (parents == null || children == null) {
            return FallbackReason.NESTED_QUERY.key();
        }
        int maxChildren = n.getNestedSort() != null ? n.getNestedSort().getMaxChildren() : Integer.MAX_VALUE;
        return new Object[] { parents, children, maxChildren };
    }

    private static Field field(Class<?> c, String name) {
        try {
            Field f = c.getDeclaredField(name);
            f.setAccessible(true);
            return f;
        } catch (ReflectiveOperationException | RuntimeException e) {
            return null;
        }
    }

    /**
     * Per leaf of {@code reader}, where {@code sort} sits in the leaf's index sort: {@code 1} when
     * it is a prefix of it -- {@code TopFieldCollector.canEarlyTerminateOnPrefix}, field by field
     * with {@link SortField#equals} -- {@code 1 + p} when it is the index sort's keys from the
     * {@code p}th on, {@code 0} when neither; null when no leaf's is either. A search whose
     * required clauses pin the first {@code p} keys to one value each sees its matches in its
     * sort's order there too, which the native side checks per segment.
     */
    static byte[] indexSorted(IndexReader reader, Sort sort) {
        List<LeafReaderContext> leaves = reader.leaves();
        byte[] out = new byte[leaves.size()];
        boolean any = false;
        List<SortField> search = Arrays.asList(sort.getSort());
        for (int i = 0; i < out.length; i++) {
            Sort index = leaves.get(i).reader().getMetaData().sort();
            if (index == null) {
                continue;
            }
            List<SortField> keys = Arrays.asList(index.getSort());
            for (int p = 0; p + search.size() <= keys.size() && p < Byte.MAX_VALUE; p++) {
                if (search.equals(keys.subList(p, p + search.size()))) {
                    out[i] = (byte) (p + 1);
                    any = true;
                    break;
                }
            }
        }
        return any ? out : null;
    }

    /**
     * {@code f}, or the {@link SortedSetSortField} a {@code NonPruningSortField} (the wildcard
     * field's) delegates to, which Lucene's comparator runs with {@code Pruning.NONE}.
     */
    static SortField unwrap(SortField f) {
        if (f instanceof NonPruningSortedSetOrdinalsIndexFieldData.NonPruningSortField np
            && np.getDelegate() instanceof SortedSetSortField ss) {
            return ss;
        }
        return f;
    }

    private static final String SHARD_DOC_SOURCE = "org.opensearch.search.sort.ShardDocFieldComparatorSource";

    /** The {@code shardKeyPrefix} of a {@code _shard_doc} key, or null for any other key. */
    static Long shardKeyPrefix(SortField f) {
        Object src = f.getComparatorSource();
        if (f.getClass() != SortField.class || src == null || !src.getClass().getName().equals(SHARD_DOC_SOURCE)) {
            return null;
        }
        try {
            Field p = Reflect.declared(src.getClass(), "shardKeyPrefix");
            return p == null ? null : p.getLong(src);
        } catch (ReflectiveOperationException | RuntimeException e) {
            return null;
        }
    }

    /** Whether any key of {@code fields} is a keyword key, whose terms come back as bytes. */
    static boolean hasTerms(SortField[] fields) {
        for (SortField f : fields) {
            if (type(f) == STRING) {
                return true;
            }
        }
        return false;
    }

    /**
     * The native search's {@code n} hits as {@link FieldDoc}s: {@code values} holds one {@code
     * long} per key per hit, and {@code terms} (null when no key is a keyword key) each keyword
     * key's term per hit, in order, as a little-endian {@code int} length ({@code -1} for none) and
     * the bytes.
     */
    static FieldDoc[] hits(SortField[] fields, int n, int[] docs, long[] values, byte[] terms) {
        FieldDoc[] hits = new FieldDoc[n];
        int pos = 0;
        for (int i = 0; i < n; i++) {
            Object[] row = new Object[fields.length];
            for (int k = 0; k < fields.length; k++) {
                if (type(fields[k]) != STRING) {
                    row[k] = value(fields[k], values[i * fields.length + k]);
                    continue;
                }
                int len = (terms[pos] & 0xff) | (terms[pos + 1] & 0xff) << 8 | (terms[pos + 2] & 0xff) << 16
                    | (terms[pos + 3] & 0xff) << 24;
                pos += 4;
                if (len >= 0) {
                    row[k] = new BytesRef(java.util.Arrays.copyOfRange(terms, pos, pos + len));
                    pos += len;
                }
            }
            hits[i] = new FieldDoc(docs[i], Float.NaN, row);
        }
        return hits;
    }

    /** Whether {@code f} is a nested {@code unsigned_long} key, whose native values have the sign bit flipped. */
    static boolean unsignedNested(SortField f) {
        Mode mode = type(f) == UNSIGNED_LONG ? mode(f) : null;
        return mode != null && mode.parents() != null;
    }

    /** A sort value as the native side compares it. */
    static long comparable(byte type, Object v) {
        return switch (type) {
            case SCORE -> Float.floatToIntBits(((Number) v).floatValue());
            case DOC, INT -> ((Number) v).intValue();
            case LONG -> ((Number) v).longValue();
            case DOUBLE, SCALED_FLOAT, GEO, SCRIPT -> NumericUtils.doubleToSortableLong(((Number) v).doubleValue());
            case FLOAT, HALF_FLOAT -> NumericUtils.floatToSortableInt(((Number) v).floatValue());
            case SHARD_DOC, UNSIGNED_LONG -> ((Number) v).longValue();
            default -> throw new IllegalArgumentException("sort type " + type);
        };
    }

    /** The {@link FieldDoc#fields} entry Lucene's comparator returns for a native value. */
    static Object value(SortField f, long v) {
        return switch (type(f)) {
            case SCORE -> Float.intBitsToFloat((int) v);
            case DOC, INT -> (int) v;
            case LONG -> v;
            case DOUBLE, SCALED_FLOAT, SCRIPT -> NumericUtils.sortableLongToDouble(v);
            case FLOAT, HALF_FLOAT -> NumericUtils.sortableIntToFloat((int) v);
            case SHARD_DOC -> v;
            case UNSIGNED_LONG -> new java.math.BigInteger(Long.toUnsignedString(unsignedNested(f) ? v ^ Long.MIN_VALUE : v));
            // Lucene's comparator holds the haversine sort key and reports its distance.
            case GEO -> GeoEncoder.luceneSort(f)
                ? GeoEncoder.haversin2(NumericUtils.sortableLongToDouble(v))
                : NumericUtils.sortableLongToDouble(v);
            default -> throw new IllegalArgumentException(f.toString());
        };
    }

    private static void writeInt(ByteArrayOutputStream out, int v) {
        for (int i = 0; i < 4; i++) {
            out.write(v >>> (8 * i));
        }
    }

    private static void writeLong(ByteArrayOutputStream out, long v) {
        for (int i = 0; i < 8; i++) {
            out.write((int) (v >>> (8 * i)));
        }
    }
}
