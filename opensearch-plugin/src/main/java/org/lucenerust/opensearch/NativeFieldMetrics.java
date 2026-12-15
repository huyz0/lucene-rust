/*
 * SPDX-License-Identifier: Apache-2.0
 */
package org.lucenerust.opensearch;

import java.io.ByteArrayOutputStream;
import java.lang.reflect.Constructor;
import java.nio.ByteBuffer;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

import org.opensearch.common.geo.GeoPoint;
import org.opensearch.search.DocValueFormat;
import org.opensearch.search.aggregations.AggregatorBase;
import org.opensearch.search.aggregations.AggregatorFactory;
import org.opensearch.search.aggregations.InternalAggregation;
import org.opensearch.search.aggregations.metrics.InternalGeoCentroid;
import org.opensearch.search.aggregations.metrics.InternalWeightedAvg;
import org.opensearch.search.aggregations.support.ValuesSourceConfig;

import static org.lucenerust.opensearch.NativeAggregationTree.get;
import static org.lucenerust.opensearch.NativeAggregationTree.writeString;

/** Field-backed metrics whose shard reduction needs more than a single number. */
final class NativeFieldMetrics {
    private NativeFieldMetrics() {}

    static boolean plain(ValuesSourceConfig config) {
        return config != null && config.fieldContext() != null && config.script() == null && config.missing() == null
            && NativeAggregations.hasOwnDocValues(config.fieldContext().fieldType());
    }

    static NativeAggregationTree.Node weighted(AggregatorBase agg, AggregatorFactory factory) throws ReflectiveOperationException {
        if (!(get(factory, "configs") instanceof Map<?, ?> configs)
            || !(configs.get("value") instanceof ValuesSourceConfig value)
            || !(configs.get("weight") instanceof ValuesSourceConfig weight)
            || !plain(value) || !plain(weight)) {
            return null;
        }
        byte v = NativeAggregations.valueKind(value.fieldContext().fieldType());
        byte w = NativeAggregations.valueKind(weight.fieldContext().fieldType());
        if (v < 0 || w < 0) {
            return null;
        }
        DocValueFormat format = (DocValueFormat) get(agg, "format");
        Constructor<InternalWeightedAvg> ctor = InternalWeightedAvg.class.getDeclaredConstructor(
            String.class, double.class, double.class, DocValueFormat.class, Map.class
        );
        ctor.setAccessible(true);
        return new NativeAggregationTree.Node(agg, List.of()) {
            @Override
            void write(ByteArrayOutputStream out) {
                out.write(NativeAggregationTree.WEIGHTED_AVG);
                out.write(v);
                writeString(out, value.fieldContext().field());
                out.write(w);
                writeString(out, weight.fieldContext().field());
            }

            @Override
            List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
                count(in, n);
                List<InternalAggregation> results = new ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    results.add(ctor.newInstance(agg.name(), in.getDouble(), in.getDouble(), format, agg.metadata()));
                }
                return results;
            }
        };
    }

    static NativeAggregationTree.Node geo(AggregatorBase agg, ValuesSourceConfig config) throws ReflectiveOperationException {
        if (!plain(config) || !"geo_point".equals(config.fieldContext().fieldType().typeName())) {
            return null;
        }
        // The bounds implementation lives in the geo module's class loader.
        InternalAggregation empty = agg.buildEmptyAggregation();
        boolean centroid = empty instanceof InternalGeoCentroid;
        Constructor<? extends InternalAggregation> bounds = centroid ? null : empty.getClass().getDeclaredConstructor(
            String.class, double.class, double.class, double.class, double.class, double.class, double.class, boolean.class, Map.class
        );
        if (bounds != null) {
            bounds.setAccessible(true);
        }
        boolean wrap = !centroid && (boolean) get(agg, "wrapLongitude");
        return new NativeAggregationTree.Node(agg, List.of()) {
            @Override
            void write(ByteArrayOutputStream out) {
                out.write(NativeAggregationTree.GEO_POINTS);
                writeString(out, config.fieldContext().field());
            }

            @Override
            List<InternalAggregation> read(ByteBuffer in, int n) throws ReflectiveOperationException {
                count(in, n);
                List<InternalAggregation> results = new ArrayList<>(n);
                for (int i = 0; i < n; i++) {
                    long points = in.getLong();
                    double lat = in.getDouble();
                    in.getDouble(); // latitude compensation
                    double lon = in.getDouble();
                    in.getDouble(); // longitude compensation
                    if (centroid) {
                        in.position(in.position() + 6 * Double.BYTES);
                        GeoPoint center = points == 0 ? null : new GeoPoint(lat / points, lon / points);
                        results.add(new InternalGeoCentroid(agg.name(), center, points, agg.metadata()));
                    } else {
                        results.add(bounds.newInstance(agg.name(), in.getDouble(), in.getDouble(), in.getDouble(), in.getDouble(),
                            in.getDouble(), in.getDouble(), wrap, agg.metadata()));
                    }
                }
                return results;
            }
        };
    }
}
