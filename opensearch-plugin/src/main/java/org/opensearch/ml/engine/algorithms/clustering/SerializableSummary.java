/*
 * Copyright OpenSearch Contributors
 * SPDX-License-Identifier: Apache-2.0
 */
package org.opensearch.ml.engine.algorithms.clustering;

import com.amazon.randomcutforest.returntypes.SampleSummary;

/** Serialized field layout of ML Commons 3.9.0.0. The class name is part of the persisted format. */
public final class SerializableSummary implements java.io.Serializable {
    private static final long serialVersionUID = -885852268145663609L;
    public final float[][] summaryPoints;
    private final float[] mean;
    private final float[] median;
    private final float[] deviation;
    private final float[] lower;
    private final float[] upper;
    private final float[] relativeWeight;
    private final double weightOfSamples;

    public SerializableSummary(SampleSummary summary) {
        summaryPoints = summary.summaryPoints;
        mean = summary.mean;
        median = summary.median;
        deviation = summary.deviation;
        lower = summary.lower;
        upper = summary.upper;
        relativeWeight = summary.relativeWeight;
        weightOfSamples = summary.weightOfSamples;
    }
}
