/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.io.ByteArrayOutputStream;
import java.lang.reflect.Constructor;
import java.net.InetAddress;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;

import org.apache.lucene.document.InetAddressPoint;
import org.apache.lucene.search.MatchNoDocsQuery;
import org.apache.lucene.search.Query;
import org.apache.lucene.util.BytesRef;
import org.lucenerust.opensearch.NativeAggregationTree.Node;
import org.opensearch.common.geo.GeoBoundingBox;
import org.opensearch.common.geo.GeoDistance;
import org.opensearch.common.geo.GeoPoint;
import org.opensearch.common.unit.DistanceUnit;
import org.opensearch.index.mapper.IpFieldMapper;
import org.opensearch.search.DocValueFormat;
import org.opensearch.search.aggregations.AggregatorBase;
import org.opensearch.search.aggregations.AggregatorFactory;
import org.opensearch.search.aggregations.InternalAggregation;
import org.opensearch.search.aggregations.InternalAggregations;
import org.opensearch.search.aggregations.bucket.range.BinaryRangeAggregator;
import org.opensearch.search.aggregations.bucket.range.InternalBinaryRange;
import org.opensearch.search.aggregations.bucket.range.RangeAggregator;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;
import org.opensearch.search.internal.SearchContext;

import static org.lucenerust.opensearch.NativeAggregationTree.get;
import static org.lucenerust.opensearch.NativeAggregationTree.writeLong;
import static org.lucenerust.opensearch.NativeAggregationTree.writeString;

/** Spatial buckets over ordinary field values. OpenSearch still builds the final reduced response. */
final class NativeSpatialBuckets {
    private static final String GRID = "org.opensearch.geo.search.aggregations.bucket.geogrid.";
    static final String HASH = GRID + "GeoHashGridAggregatorFactory";
    static final String TILE = GRID + "GeoTileGridAggregatorFactory";

    private NativeSpatialBuckets() {}

    private static boolean points(ValuesSourceConfig config) {
        return NativeFieldMetrics.plain(config) && "geo_point".equals(config.fieldContext().fieldType().typeName());
    }

    static Node distance(AggregatorBase agg, AggregatorFactory f, ValuesSourceConfig config, List<Node> subs)
        throws ReflectiveOperationException {
        if (!points(config) || !(agg instanceof RangeAggregator) || get(f, "distanceType") != GeoDistance.ARC) {
            return null;
        }
        GeoPoint origin = (GeoPoint) get(f, "origin");
        double meters = ((DistanceUnit) get(f, "unit")).toMeters(1);
        RangeAggregator.Range[] ranges = (RangeAggregator.Range[]) get(agg, "ranges");
        return new NativeAggregationTree.RangeNode(agg, subs, config.fieldContext().field(), NativeAggregations.DOUBLE, ranges) {
            @Override
            void writeSource(ByteArrayOutputStream out) {
                out.write(NativeAggregationTree.GEO_DISTANCE);
                writeString(out, field);
                writeLong(out, Double.doubleToLongBits(origin.lat()));
                writeLong(out, Double.doubleToLongBits(origin.lon()));
                writeLong(out, Double.doubleToLongBits(meters));
            }
        };
    }

    private record Cell(long key, long docs) {}

    static Node grid(AggregatorBase agg, AggregatorFactory f, ValuesSourceConfig config) throws ReflectiveOperationException {
        if (!points(config) || !((GeoBoundingBox) get(f, "geoBoundingBox")).isUnbounded()) {
            return null;
        }
        boolean tile = TILE.equals(f.getClass().getName());
        int precision = (int) get(f, "precision");
        // Keep the complete key set bounded (32^3 hashes or 4^7 tiles).
        if (tile ? precision > 7 : precision > 3) {
            return null;
        }
        int shardSize = (int) get(agg, "shardSize");
        int size = (int) get(agg, "requiredSize");
        Class<? extends InternalAggregation> result = agg.buildEmptyAggregation().getClass();
        Constructor<? extends InternalAggregation> grid = result.getDeclaredConstructor(String.class, int.class, List.class, Map.class);
        Class<?> bucketClass = Class.forName(GRID + "Internal" + result.getSimpleName() + "Bucket", false, result.getClassLoader());
        Constructor<?> bucket = bucketClass.getDeclaredConstructor(long.class, long.class, InternalAggregations.class);
        grid.setAccessible(true);
        bucket.setAccessible(true);
        return new Node(agg, List.of()) {
            @Override
            void write(ByteArrayOutputStream out) {
                out.write(NativeAggregationTree.GEO_GRID);
                out.write(tile ? 1 : 0);
                out.write(precision);
                writeString(out, config.fieldContext().field());
            }

            @Override
            List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
                count(in, n);
                List<InternalAggregation> results = new ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    in.getLong(); // significant-terms collector's subset size
                    int total = in.getInt();
                    List<Cell> cells = new ArrayList<>(total);
                    for (int j = 0; j < total; j++) {
                        cells.add(new Cell(in.getLong(), in.getLong()));
                    }
                    // BucketPriorityQueue pops the lowest count, then lowest signed hash, first.
                    cells.sort(Comparator.comparingLong(Cell::docs).thenComparingLong(Cell::key).reversed());
                    List<Object> winners = new ArrayList<>(Math.min(total, shardSize));
                    for (Cell cell : cells.subList(0, Math.min(total, shardSize))) {
                        winners.add(bucket.newInstance(cell.key(), cell.docs(), InternalAggregations.EMPTY));
                    }
                    results.add(grid.newInstance(agg.name(), size, winners, agg.metadata()));
                }
                return results;
            }
        };
    }

    private record Band(String key, BytesRef from, BytesRef to) {}

    /** BinaryRangeAggregator's half-open bounds are encoded as inclusive point filters. */
    static Node ip(SearchContext ctx, AggregatorBase agg, ValuesSourceConfig config, List<Node> subs, Predicate<String> fieldOk)
        throws Exception {
        if (!NativeFieldMetrics.plain(config) || !(agg instanceof BinaryRangeAggregator)
            || !(config.fieldContext().fieldType() instanceof IpFieldMapper.IpFieldType type) || !type.isSearchable()) {
            return null;
        }
        BinaryRangeAggregator.Range[] ranges = (BinaryRangeAggregator.Range[]) get(agg, "ranges");
        DocValueFormat format = (DocValueFormat) get(agg, "format");
        boolean keyed = (boolean) get(agg, "keyed");
        List<Band> bands = new ArrayList<>(ranges.length);
        byte[][] filters = new byte[ranges.length][];
        for (int i = 0; i < ranges.length; i++) {
            BytesRef from = (BytesRef) get(ranges[i], "from");
            BytesRef to = (BytesRef) get(ranges[i], "to");
            bands.add(new Band((String) get(ranges[i], "key"), from, to));
            InetAddress lower = from == null ? InetAddressPoint.MIN_VALUE : InetAddressPoint.decode(BytesRef.deepCopyOf(from).bytes);
            InetAddress end = to == null ? null : InetAddressPoint.decode(BytesRef.deepCopyOf(to).bytes);
            Query query = InetAddressPoint.MIN_VALUE.equals(end) || (from != null && to != null && from.compareTo(to) >= 0)
                ? new MatchNoDocsQuery("empty IP range")
                : InetAddressPoint.newRangeQuery(type.name(), lower, end == null ? InetAddressPoint.MAX_VALUE : InetAddressPoint.nextDown(end));
            filters[i] = NativeAggregationTree.filterBlob(ctx, query, fieldOk);
            if (filters[i] == null) {
                return null;
            }
        }
        return new NativeAggregationTree.FiltersNode(agg, subs, filters, false) {
            @Override
            InternalAggregation build(long[] docs, List<InternalAggregations> children) {
                List<InternalBinaryRange.Bucket> buckets = new ArrayList<>(bands.size());
                for (int i = 0; i < bands.size(); i++) {
                    Band band = bands.get(i);
                    buckets.add(new InternalBinaryRange.Bucket(format, keyed, band.key(), band.from(), band.to(), docs[i], children.get(i)));
                }
                return new InternalBinaryRange(agg.name(), format, keyed, buckets, agg.metadata());
            }
        };
    }
}
