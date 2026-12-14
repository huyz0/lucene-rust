/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.engine;

/**
 * The {@code KnnVectorsFormat} a vector field is written with, as the {@code knn_vector} mapper
 * names it in the field attribute {@link #ATTRIBUTE}: {@code hnsw:<m>:<beam>} for {@code
 * Lucene99HnswVectorsFormat}, {@code hnsw_sq:<encoding>:<m>:<beam>} for {@code
 * Lucene104HnswScalarQuantizedVectorsFormat}, {@code sq:<encoding>} for {@code
 * Lucene104ScalarQuantizedVectorsFormat}, {@code hnsw_hamming:<m>:<beam>} for k-NN's {@code
 * KNN990HnswBinaryVectorsFormat} and {@code hnsw_half:<m>:<beam>} for its {@code
 * KNN1040HnswHalfFloatVectorsFormat}, and {@code ivf:<target cluster size>:<rerank encoding>} (1-bit
 * codes) or {@code ivf:<target cluster size>:<rerank encoding>:<quantizer>} for this engine's {@code
 * IvfVectorsFormat}, and {@code hnsw_rq:<quantizer>:<m>:<beam>} for its {@code
 * HnswQuantizedVectorsFormat}, and {@code hnsw_disk:<quantizer>:<m>:<beam>} for its {@code
 * DiskHnswVectorsFormat}, and {@code faiss:hnsw:<m>:<beam>} or {@code faiss:ivf:<nlist>:0} for its
 * {@code FaissEngineVectorsFormat} ({@code encoding} is {@code ScalarEncoding}'s wire number, the
 * rerank encoding's for {@code ivf} and the quantizer's for {@code hnsw_rq} and {@code hnsw_disk};
 * an IVF field's cluster size rides in {@code maxConn}, its quantizer in {@code beamWidth}).
 * The attribute stays in the segments' field infos, so a reopened writer merges the field in the
 * same format ({@code writer_blob.rs}'s {@code parse_vectors_format}).
 */
public record VectorsFormatSpec(int kind, int maxConn, int beamWidth, int encoding, int groups, int bits) {
    public VectorsFormatSpec(int kind, int maxConn, int beamWidth, int encoding) {
        this(kind, maxConn, beamWidth, encoding, 0, 0);
    }

    /** The PQ variants append the group count and label width to the flat schema. */
    public static VectorsFormatSpec faissPq(boolean stock, boolean ivf, int param, int beam, int groups, int bits) {
        return new VectorsFormatSpec(stock ? 12 : 11, param, ivf ? 0 : beam, ivf ? 1 : 0, groups, bits);
    }

    public static final String ATTRIBUTE = "accelerated.vectors_format";

    /** The codec's default, {@code Lucene99HnswVectorsFormat()}. */
    public static final VectorsFormatSpec DEFAULT = new VectorsFormatSpec(0, 0, 0, 0);

    /** {@code ScalarEncoding} wire numbers. */
    public static final int UNSIGNED_BYTE = 0;
    public static final int PACKED_NIBBLE = 1;
    public static final int SEVEN_BIT = 2;
    public static final int SINGLE_BIT = 3;
    public static final int DIBIT = 4;

    /**
     * Exclusive upper bound on wire numbers usable without parameters, including model-only slots 13
     * and 14; 19 ({@code product}) needs {@link #withProduct}.
     */
    static final int IVF_QUANTIZERS = 19;
    /** The wire number of {@code auto}: IVF only, an HNSW walk has no such codes. */
    public static final int IVF_AUTO_QUANTIZER = 12;
    /** Cold-read policy for automatic IVF selection. */
    public static final int IVF_DISK_AUTO_QUANTIZER = 18;
    /** The wire number of Faiss-style product codes, whose {@code m} and bits the spec carries. */
    public static final int IVF_PRODUCT_QUANTIZER = 19;

    private static boolean isSegmentQuantizer(int q) {
        return q >= 0 && q < IVF_QUANTIZERS && q != 13 && q != 14;
    }

    public static VectorsFormatSpec hnsw(int m, int beam) {
        return new VectorsFormatSpec(1, m, beam, 0);
    }

    public static VectorsFormatSpec hnswQuantized(int encoding, int m, int beam) {
        return new VectorsFormatSpec(2, m, beam, encoding);
    }

    public static VectorsFormatSpec quantized(int encoding) {
        return new VectorsFormatSpec(3, 0, 0, encoding);
    }

    public static VectorsFormatSpec hnswHamming(int m, int beam) {
        return new VectorsFormatSpec(4, m, beam, 0);
    }

    public static VectorsFormatSpec hnswHalfFloat(int m, int beam) {
        return new VectorsFormatSpec(5, m, beam, 0);
    }

    public static VectorsFormatSpec ivf(int targetClusterSize, int rerankEncoding, int quantizer) {
        return new VectorsFormatSpec(6, targetClusterSize, quantizer, rerankEncoding);
    }

    /** A quantized HNSW field: the graph walked on {@code quantizer}'s codes ({@code IVF_QUANTIZERS} wire number). */
    public static VectorsFormatSpec hnswRq(int quantizer, int m, int beam) {
        return new VectorsFormatSpec(7, m, beam, quantizer);
    }

    /** A disk HNSW field: the graph, and a page-aligned copy of its nodes ranked on {@code quantizer}'s codes. */
    public static VectorsFormatSpec hnswDisk(int quantizer, int m, int beam) {
        return new VectorsFormatSpec(8, m, beam, quantizer);
    }

    /** A {@code faiss} engine field: Faiss's {@code HNSW<m>} with {@code beam} as {@code efConstruction}. */
    public static VectorsFormatSpec faissHnsw(int m, int beam) {
        return new VectorsFormatSpec(9, m, beam, 0);
    }

    /** A {@code faiss} engine field: Faiss's {@code IVF<nlist>,Flat}. */
    public static VectorsFormatSpec faissIvf(int nlist) {
        return new VectorsFormatSpec(9, nlist, 0, 1);
    }

    /** A {@code faiss} engine field written as the stock k-NN plugin writes it: one {@code .faiss} file per field. */
    public static VectorsFormatSpec faissStock(boolean ivf, int param, int beam) {
        return new VectorsFormatSpec(10, param, ivf ? 0 : beam, ivf ? 1 : 0);
    }

    /**
     * This {@code ivf}, {@code hnsw_rq} or {@code hnsw_disk} spec with Faiss-style product codes
     * ({@code PQ<groups>x<bits>}) in place of its quantizer.
     */
    public VectorsFormatSpec withProduct(int groups, int bits) {
        return switch (kind) {
            case 6 -> new VectorsFormatSpec(6, maxConn, IVF_PRODUCT_QUANTIZER, encoding, groups, bits);
            case 7, 8 -> new VectorsFormatSpec(kind, maxConn, beamWidth, IVF_PRODUCT_QUANTIZER, groups, bits);
            default -> throw new IllegalArgumentException("format kind " + kind + " has no product codes");
        };
    }

    private boolean product() {
        return (kind == 6 || kind == 7 || kind == 8) && groups > 0;
    }

    private String productSuffix() {
        return product() ? ":pq:" + groups + ":" + bits : "";
    }

    private static boolean validProduct(int groups, int bits) {
        return groups >= 1 && groups <= 1024 && bits >= 1 && bits <= 8;
    }

    /** Whether this is a {@code faiss} field in either file layout. */
    public boolean isFaiss() {
        return kind >= 9 && kind <= 12;
    }

    /** The attribute value. */
    public String attribute() {
        return switch (kind) {
            case 1 -> "hnsw:" + maxConn + ":" + beamWidth;
            case 2 -> "hnsw_sq:" + encoding + ":" + maxConn + ":" + beamWidth;
            case 3 -> "sq:" + encoding;
            case 4 -> "hnsw_hamming:" + maxConn + ":" + beamWidth;
            case 5 -> "hnsw_half:" + maxConn + ":" + beamWidth;
            case 6 -> "ivf:" + maxConn + ":" + encoding + (beamWidth == 0 && !product() ? "" : ":" + beamWidth) + productSuffix();
            case 7 -> "hnsw_rq:" + encoding + ":" + maxConn + ":" + beamWidth + productSuffix();
            case 8 -> "hnsw_disk:" + encoding + ":" + maxConn + ":" + beamWidth + productSuffix();
            case 9 -> "faiss:" + (encoding == 1 ? "ivf" : "hnsw") + ":" + maxConn + ":" + beamWidth;
            case 10 -> "faiss_stock:" + (encoding == 1 ? "ivf" : "hnsw") + ":" + maxConn + ":" + beamWidth;
            case 11, 12 -> (kind == 12 ? "faiss_stock:" : "faiss:") + (encoding == 1 ? "ivf" : "hnsw")
                + ":" + maxConn + ":" + beamWidth + ":pq:" + groups + ":" + bits;
            default -> "default";
        };
    }

    /** The spec an attribute value names; {@link #DEFAULT} for none. */
    public static VectorsFormatSpec of(String attribute) {
        if (attribute == null) {
            return DEFAULT;
        }
        String[] p = attribute.split(":");
        try {
            if (p.length == 7 && ("faiss".equals(p[0]) || "faiss_stock".equals(p[0])) && "pq".equals(p[4])) {
                int groups = Integer.parseInt(p[5]);
                int bits = Integer.parseInt(p[6]);
                boolean ivf = "ivf".equals(p[1]);
                if ((!ivf && !"hnsw".equals(p[1])) || groups < 1 || groups > 1024 || bits < 1 || bits > 8 || (!ivf && bits != 8)) {
                    return DEFAULT;
                }
                return faissPq("faiss_stock".equals(p[0]), ivf, Integer.parseInt(p[2]), Integer.parseInt(p[3]), groups, bits);
            }
            if (p.length == 7 && "pq".equals(p[4]) && ("ivf".equals(p[0]) || "hnsw_rq".equals(p[0]) || "hnsw_disk".equals(p[0]))) {
                int groups = Integer.parseInt(p[5]);
                int bits = Integer.parseInt(p[6]);
                int quantizer = Integer.parseInt("ivf".equals(p[0]) ? p[3] : p[1]);
                if (quantizer != IVF_PRODUCT_QUANTIZER || !validProduct(groups, bits)) {
                    return DEFAULT;
                }
                int a = Integer.parseInt(p[2]);
                int b = Integer.parseInt(p[3]);
                VectorsFormatSpec base = switch (p[0]) {
                    case "ivf" -> ivf(Integer.parseInt(p[1]), a, 0);
                    case "hnsw_rq" -> hnswRq(0, a, b);
                    default -> hnswDisk(0, a, b);
                };
                return base.withProduct(groups, bits);
            }
            return switch (p[0]) {
                case "hnsw" -> p.length == 3 ? hnsw(Integer.parseInt(p[1]), Integer.parseInt(p[2])) : DEFAULT;
                case "hnsw_sq" -> p.length == 4
                    ? hnswQuantized(Integer.parseInt(p[1]), Integer.parseInt(p[2]), Integer.parseInt(p[3]))
                    : DEFAULT;
                case "sq" -> p.length == 2 ? quantized(Integer.parseInt(p[1])) : DEFAULT;
                case "hnsw_hamming" -> p.length == 3 ? hnswHamming(Integer.parseInt(p[1]), Integer.parseInt(p[2])) : DEFAULT;
                case "hnsw_half" -> p.length == 3 ? hnswHalfFloat(Integer.parseInt(p[1]), Integer.parseInt(p[2])) : DEFAULT;
                case "hnsw_rq" -> {
                    int quantizer = p.length == 4 ? Integer.parseInt(p[1]) : -1;
                    yield isSegmentQuantizer(quantizer) && quantizer != IVF_AUTO_QUANTIZER && quantizer != IVF_DISK_AUTO_QUANTIZER
                        ? hnswRq(quantizer, Integer.parseInt(p[2]), Integer.parseInt(p[3]))
                        : DEFAULT;
                }
                case "hnsw_disk" -> {
                    int quantizer = p.length == 4 ? Integer.parseInt(p[1]) : -1;
                    yield isSegmentQuantizer(quantizer) && quantizer != IVF_AUTO_QUANTIZER && quantizer != IVF_DISK_AUTO_QUANTIZER
                        ? hnswDisk(quantizer, Integer.parseInt(p[2]), Integer.parseInt(p[3]))
                        : DEFAULT;
                }
                case "faiss" -> {
                    if (p.length != 4) {
                        yield DEFAULT;
                    }
                    yield switch (p[1]) {
                        case "hnsw" -> faissHnsw(Integer.parseInt(p[2]), Integer.parseInt(p[3]));
                        case "ivf" -> faissIvf(Integer.parseInt(p[2]));
                        default -> DEFAULT;
                    };
                }
                case "faiss_stock" -> {
                    if (p.length != 4) {
                        yield DEFAULT;
                    }
                    yield switch (p[1]) {
                        case "hnsw" -> faissStock(false, Integer.parseInt(p[2]), Integer.parseInt(p[3]));
                        case "ivf" -> faissStock(true, Integer.parseInt(p[2]), 0);
                        default -> DEFAULT;
                    };
                }
                case "ivf" -> {
                    int quantizer = p.length == 4 ? Integer.parseInt(p[3]) : 0;
                    yield (p.length == 3 || p.length == 4) && isSegmentQuantizer(quantizer)
                        ? ivf(Integer.parseInt(p[1]), Integer.parseInt(p[2]), quantizer)
                        : DEFAULT;
                }
                default -> DEFAULT;
            };
        } catch (NumberFormatException e) {
            return DEFAULT;
        }
    }

    /** {@code writer_blob.rs}'s {@code decode_vector_schema} format part. */
    void encode(Blob b) {
        b.u8(kind);
        if (kind == 1 || kind == 2 || kind == 4 || kind == 5) {
            b.i32(maxConn).i32(beamWidth);
        }
        if (kind == 2 || kind == 3) {
            b.u8(encoding);
        }
        if (kind == 6) {
            b.i32(maxConn).u8(encoding).u8(beamWidth);
        }
        if (kind == 7 || kind == 8 || isFaiss()) {
            b.i32(maxConn).i32(beamWidth).u8(encoding);
        }
        if (kind == 11 || kind == 12 || product()) {
            b.i32(groups).u8(bits);
        }
    }
}
