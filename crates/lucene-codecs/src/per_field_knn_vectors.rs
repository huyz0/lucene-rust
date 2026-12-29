//! The write half of `org.apache.lucene.codecs.perfield.PerFieldKnnVectorsFormat`
//! for the KNN vector formats this port writes ([`KnnVectorsFormat`]):
//! `Lucene99HnswVectorsFormat(maxConn, beamWidth)`,
//! `Lucene104HnswScalarQuantizedVectorsFormat(encoding, maxConn, beamWidth)`
//! and the graph-less `Lucene104ScalarQuantizedVectorsFormat(encoding)`.
//!
//! `FieldsWriter.getInstance`: each field goes to the format its caller
//! routes it to (`getKnnVectorsFormatForField`); the first field of a format
//! instance opens that instance's writer under the next suffix number of the
//! format's *name*, so two HNSW instances with different graph parameters
//! are `Lucene99HnswVectorsFormat_0` and `_1`, and a quantized instance
//! beside them `Lucene104HnswBinaryQuantizedVectorsFormat_0` ([`group_fields`]).
//! Each field records its instance in its `PerFieldKnnVectorsFormat.format`/
//! `.suffix` attributes; each instance's files carry the codec suffix
//! `<name>_<n>` ([`Group::codec_suffix`]) in their names and headers.
//!
//! The order the writer first reaches a field in is the caller's: the order
//! a flush's documents first carry each vector field (`IndexingChain` calls
//! `addField` the first time it sees one), the merged `FieldInfos`
//! (field-number order) at a merge.
//!
//! What this does not model: Java keys instances by identity; a format here
//! is its settings, and equal settings share one group.

use lucene_util::quantization::ScalarEncoding;

use crate::hnsw;
use crate::scalar_quantized_vectors;

/// `PerFieldKnnVectorsFormat.PER_FIELD_FORMAT_KEY`.
pub const PER_FIELD_FORMAT_KEY: &str = "PerFieldKnnVectorsFormat.format";
/// `PerFieldKnnVectorsFormat.PER_FIELD_SUFFIX_KEY`.
pub const PER_FIELD_SUFFIX_KEY: &str = "PerFieldKnnVectorsFormat.suffix";
/// `Lucene99HnswVectorsFormat`'s SPI name.
pub const HNSW_NAME: &str = "Lucene99HnswVectorsFormat";
/// [`KnnVectorsFormat::Ivf`]'s SPI name.
pub const IVF_NAME: &str = "IvfVectorsFormat";
/// [`KnnVectorsFormat::IvfModel`]'s SPI name.
pub const IVF_MODEL_NAME: &str = "IvfModelVectorsFormat";
/// [`KnnVectorsFormat::HnswQuantized`]'s SPI name.
pub const HNSW_QUANTIZED_NAME: &str = "HnswQuantizedVectorsFormat";
/// [`KnnVectorsFormat::HnswDisk`]'s SPI name.
pub const HNSW_DISK_NAME: &str = "DiskHnswVectorsFormat";
/// [`KnnVectorsFormat::Faiss`]'s SPI name. The index files inside it are
/// Lucene's sandbox `FaissKnnVectorsFormat` ones (`.faissm`, `.faissd`); the
/// name is this engine's own because that class needs the Faiss library.
pub const FAISS_NAME: &str = "FaissEngineVectorsFormat";
/// The stock k-NN plugin's `NativeEngines990KnnVectorsFormat`: the name a
/// [`KnnVectorsFormat::Faiss`] with `stock` set records, whose Faiss indexes are
/// per-field `<segment>_<version>_<field>.faiss` files as stock writes them.
pub const STOCK_FAISS_NAME: &str = "NativeEngines990KnnVectorsFormat";
/// The Faiss build version stock names its index files with
/// (`<segment>_<version>_<field>.faiss`).
pub const STOCK_FAISS_VERSION: &str = "165";

/// [`KnnVectorsFormat::Ivf`]'s rerank vector encodings, by wire number:
/// `f32`, `f16`, `bf16` and 8-bit residuals (`lucene_ivf::VectorEncoding`).
pub const IVF_RERANK_ENCODINGS: [&str; 4] = ["f32", "f16", "bf16", "int8"];

/// The code quantizers of [`KnnVectorsFormat::Ivf`]'s clusters and of
/// [`KnnVectorsFormat::HnswQuantized`]'s graph walks, by wire number: `bbq`
/// (Lucene's 1-bit optimized scalar quantization with 4-bit queries),
/// `osq2`/`osq4`/`osq7` (the same quantizer at 2, 4 and 7 bits per
/// dimension), `erq2` to `erq8` (Extended RaBitQ at 2 to 8 bits) and
/// `rabitq` (1-bit RaBitQ: `bbq` after a random rotation); `auto` (IVF only:
/// picked per segment from the field's own vectors,
/// `lucene_ivf::AutoQuantizer`); `pq` (product quantization of the residual
/// against the cluster centroid) and `flat` (no codes, exact scores from the
/// vectors), both only for a field of a shared model
/// ([`is_model_quantizer`]). Entries 15 through 17 use global PQ4
/// codebooks with six, four and eight dimensions per group respectively.
/// `auto_disk` uses the same IVF candidates as `auto` with cold read costs.
/// `product` is Faiss-style product quantization whose sub-quantizer count
/// and bits per label the format carries ([`KnnVectorsFormat::product`]).
pub const IVF_QUANTIZERS: [&str; 20] = [
    "bbq",
    "osq2",
    "osq4",
    "osq7",
    "erq2",
    "erq3",
    "erq4",
    "erq5",
    "erq6",
    "erq7",
    "erq8",
    "rabitq",
    "auto",
    "pq",
    "flat",
    "pq4",
    "pq4_quality",
    "pq4_compact",
    "auto_disk",
    "product",
];

/// The [`IVF_QUANTIZERS`] wire number of `pq`.
pub const IVF_PQ_QUANTIZER: u8 = 13;

/// The [`IVF_QUANTIZERS`] wire number of `flat`.
pub const IVF_FLAT_QUANTIZER: u8 = 14;

/// Whether `quantizer` is one only a field of a shared model uses (`pq`,
/// `flat`): a quantizer trained per segment needs no model, and these need
/// the model's codebooks or centroids.
pub fn is_model_quantizer(quantizer: u8) -> bool {
    matches!(quantizer, IVF_PQ_QUANTIZER | IVF_FLAT_QUANTIZER)
}

/// The [`IVF_QUANTIZERS`] wire number of `auto`, which picks an IVF field's
/// codes per segment and has no graph-walk form.
pub const IVF_AUTO_QUANTIZER: u8 = 12;

/// The wire number of IVF auto selection tuned for cold reads.
pub const IVF_DISK_AUTO_QUANTIZER: u8 = 18;

/// The [`IVF_QUANTIZERS`] wire number of `product`, whose parameters the
/// format holds ([`KnnVectorsFormat::with_product`]).
pub const IVF_PRODUCT_QUANTIZER: u8 = 19;

/// The most sub-quantizers a `product` code takes, as Faiss's mapping allows.
pub const PRODUCT_MAX_M: u16 = 1024;

/// A KNN vectors format a field can be routed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KnnVectorsFormat {
    /// `Lucene99HnswVectorsFormat(maxConn, beamWidth)`: raw vectors
    /// (`.vec`/`.vemf`) and an HNSW graph (`.vem`/`.vex`).
    Hnsw { max_conn: i32, beam_width: i32 },
    /// The OpenSearch k-NN plugin's `KNN9120HnswBinaryVectorsFormat(maxConn,
    /// beamWidth)` ([`crate::vectors::HAMMING_FORMAT_NAME`]): [`Self::Hnsw`]'s
    /// files over packed bit vectors, whose graph and searches score by
    /// Hamming distance.
    HnswHamming { max_conn: i32, beam_width: i32 },
    /// The OpenSearch k-NN plugin's `KNN1040HnswHalfFloatVectorsFormat(maxConn,
    /// beamWidth)` ([`crate::vectors::HALF_FLOAT_FORMAT_NAME`]): an HNSW graph
    /// over float vectors stored as half floats.
    HnswHalfFloat { max_conn: i32, beam_width: i32 },
    /// `Lucene104HnswScalarQuantizedVectorsFormat(encoding, maxConn,
    /// beamWidth)`: the raw vectors, their scalar-quantized codes
    /// (`.veq`/`.vemq`, `FLOAT32` fields only) and a graph.
    HnswScalarQuantized {
        encoding: ScalarEncoding,
        max_conn: i32,
        beam_width: i32,
    },
    /// `Lucene104ScalarQuantizedVectorsFormat(encoding)`: the raw vectors and
    /// their codes, no graph (every search is exhaustive).
    ScalarQuantized { encoding: ScalarEncoding },
    /// This engine's IVF index ([`IVF_NAME`], `lucene-ivf`): the raw vectors
    /// as every format stores them, plus clusters of about
    /// `target_cluster_size` vectors with [`IVF_QUANTIZERS`]`[quantizer]`
    /// codes (`.ivm`/`.ivp`) and the rerank vectors in cluster order
    /// (`.ivv`), encoded as [`IVF_RERANK_ENCODINGS`]`[rerank_encoding]`.
    /// Float fields only; a byte field gets the raw vectors alone.
    Ivf {
        target_cluster_size: u32,
        rerank_encoding: u8,
        quantizer: u8,
        /// `product` codes' (sub-quantizers, bits per label).
        product: Option<(u16, u8)>,
    },
    /// [`Self::Ivf`]'s files for fields clustered by a shared model (a
    /// `lucene_ivf::SharedModel` the writer holds by field name): the
    /// clustering is the model's, so the format names only the model's
    /// quantizer (`pq` or `flat`) and the rerank encoding. A segment's `.ivm`
    /// records the model id; a reader needs the model to open the field.
    IvfModel { rerank_encoding: u8, quantizer: u8 },
    /// This engine's quantized HNSW ([`HNSW_QUANTIZED_NAME`]): [`Self::Hnsw`]'s
    /// files, the graph built on the raw vectors, plus the
    /// [`IVF_QUANTIZERS`]`[quantizer]` code of every vector (`.vqm`/`.vqd`),
    /// which a search walks the graph on before reranking its candidates on
    /// the raw vectors. Float fields only; a byte field gets the graph alone.
    /// Any quantizer is valid here; the OpenSearch mapping offers `rabitq` and
    /// `erq2`-`erq8`, since Lucene's OSQ on HNSW is already the `lucene`
    /// engine's scalar-quantized format.
    HnswQuantized {
        quantizer: u8,
        max_conn: i32,
        beam_width: i32,
        /// `product` codes' (sub-quantizers, bits per label).
        product: Option<(u16, u8)>,
    },
    /// This engine's disk HNSW ([`HNSW_DISK_NAME`], `lucene-disk-hnsw`):
    /// [`Self::Hnsw`]'s files, plus a page-aligned copy of every node's
    /// neighbours and vector in one record (`.dhn`) and the
    /// [`IVF_QUANTIZERS`]`[quantizer]` code of every vector (`.dhm`/`.dhc`).
    /// A search ranks candidates on the codes and reads one record per
    /// expanded node, so it reads far fewer pages than stock HNSW when the
    /// index does not fit in memory. Float fields only; a byte field gets
    /// the graph alone. Only fixed, per-segment quantizers are valid.
    HnswDisk {
        quantizer: u8,
        max_conn: i32,
        beam_width: i32,
        /// `product` codes' (sub-quantizers, bits per label).
        product: Option<(u16, u8)>,
    },
    /// The `faiss` engine ([`FAISS_NAME`], `lucene-faiss`): the raw vectors
    /// as `Lucene99FlatVectorsFormat` writes them, plus a Faiss index per
    /// float field in Lucene's sandbox `.faissm`/`.faissd` files: `HNSW<m>`
    /// with `efConstruction = beam_width`, or `IVF<m>,Flat` when `ivf` (`m`
    /// then being the list count). A field of too few vectors for an index,
    /// and a byte field, are searched exhaustively.
    Faiss {
        ivf: bool,
        param: i32,
        beam_width: i32,
        /// The index files are the stock k-NN plugin's (one `.faiss` per
        /// field, under [`STOCK_FAISS_NAME`]) and not Lucene's sandbox
        /// `.faissm`/`.faissd`.
        stock: bool,
        /// Product encoder (subvector count, bits per code).
        pq: Option<(u16, u8)>,
        /// The `efSearch` an `HNSW` index records, which a Faiss reader
        /// searches with when a query names none; `None` records Faiss's
        /// default, 16. The stock k-NN plugin records the field's
        /// `ef_search` (100 unless mapped). Only [`Self::faiss_stock_hnsw`]
        /// sets it: IVF and product-quantized indexes, and the engine's
        /// `faiss_stock` wire spelling, keep 16.
        ef_search: Option<i32>,
    },
    /// A format that wraps `format` without changing its files
    /// (`AssertingKnnVectorsFormat`'s `Asserting`): fields record `name` and
    /// the instance's files carry it (`_0_Asserting_0.vec`). Readers find
    /// the files by their extensions, whatever the name.
    Named {
        name: &'static str,
        format: &'static KnnVectorsFormat,
    },
}

impl Default for KnnVectorsFormat {
    /// `Lucene99HnswVectorsFormat()`.
    fn default() -> Self {
        KnnVectorsFormat::Hnsw {
            max_conn: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
        }
    }
}

/// Java's `IllegalArgumentException` from a format constructor.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{0}")]
pub struct InvalidFormat(pub String);

fn check_graph(max_conn: i32, beam_width: i32) -> Result<(), InvalidFormat> {
    if let Some(message) = hnsw::invalid_max_conn(max_conn) {
        return Err(InvalidFormat(message));
    }
    if beam_width <= 0 || beam_width > hnsw::MAXIMUM_BEAM_WIDTH {
        return Err(InvalidFormat(format!(
            "beamWidth must be positive and less than or equal to {}; beamWidth={beam_width}",
            hnsw::MAXIMUM_BEAM_WIDTH
        )));
    }
    Ok(())
}

impl KnnVectorsFormat {
    /// [`KnnVectorsFormat::Ivf`] with 1-bit (`bbq`) codes, checked as
    /// [`Self::ivf_quantized`] checks it.
    pub fn ivf(target_cluster_size: u32, rerank_encoding: u8) -> Result<Self, InvalidFormat> {
        Self::ivf_quantized(target_cluster_size, rerank_encoding, 0)
    }

    /// [`KnnVectorsFormat::Ivf`], checked: a cluster size of 16 to 65536
    /// vectors, a known rerank encoding and a known quantizer.
    pub fn ivf_quantized(
        target_cluster_size: u32,
        rerank_encoding: u8,
        quantizer: u8,
    ) -> Result<Self, InvalidFormat> {
        if !(16..=65_536).contains(&target_cluster_size) {
            return Err(InvalidFormat(format!(
                "target_cluster_size must be between 16 and 65536; got {target_cluster_size}"
            )));
        }
        if usize::from(rerank_encoding) >= IVF_RERANK_ENCODINGS.len() {
            return Err(InvalidFormat(format!(
                "unknown IVF rerank encoding {rerank_encoding}"
            )));
        }
        if usize::from(quantizer) >= IVF_QUANTIZERS.len() {
            return Err(InvalidFormat(format!("unknown IVF quantizer {quantizer}")));
        }
        if is_model_quantizer(quantizer) {
            return Err(InvalidFormat(format!(
                "IVF quantizer {} needs a shared model",
                IVF_QUANTIZERS[usize::from(quantizer)]
            )));
        }
        if quantizer == IVF_PRODUCT_QUANTIZER {
            return Err(InvalidFormat(
                "IVF quantizer product needs its parameters (with_product)".into(),
            ));
        }
        Ok(KnnVectorsFormat::Ivf {
            target_cluster_size,
            rerank_encoding,
            quantizer,
            product: None,
        })
    }

    /// [`KnnVectorsFormat::IvfModel`], checked: a known rerank encoding and a
    /// quantizer that lives in a shared model (`pq` or `flat`).
    pub fn ivf_model(rerank_encoding: u8, quantizer: u8) -> Result<Self, InvalidFormat> {
        if usize::from(rerank_encoding) >= IVF_RERANK_ENCODINGS.len() {
            return Err(InvalidFormat(format!(
                "unknown IVF rerank encoding {rerank_encoding}"
            )));
        }
        if usize::from(quantizer) >= IVF_QUANTIZERS.len() || !is_model_quantizer(quantizer) {
            return Err(InvalidFormat(format!(
                "IVF quantizer {quantizer} does not live in a shared model"
            )));
        }
        Ok(KnnVectorsFormat::IvfModel {
            rerank_encoding,
            quantizer,
        })
    }

    /// The `(rerank_encoding, quantizer)` of an [`KnnVectorsFormat::IvfModel`]
    /// format, `None` for any other.
    pub fn ivf_model_params(&self) -> Option<(u8, u8)> {
        match *self.files_format() {
            KnnVectorsFormat::IvfModel {
                rerank_encoding,
                quantizer,
            } => Some((rerank_encoding, quantizer)),
            _ => None,
        }
    }

    /// The IVF parameters `(target_cluster_size, rerank_encoding,
    /// quantizer)`, `None` for any other format.
    pub fn ivf_params(&self) -> Option<(u32, u8, u8)> {
        match *self.files_format() {
            KnnVectorsFormat::Ivf {
                target_cluster_size,
                rerank_encoding,
                quantizer,
                ..
            } => Some((target_cluster_size, rerank_encoding, quantizer)),
            _ => None,
        }
    }

    /// [`KnnVectorsFormat::HnswQuantized`], checked: graph parameters
    /// [`Self::hnsw`] accepts and a known quantizer.
    pub fn hnsw_quantized(
        quantizer: u8,
        max_conn: i32,
        beam_width: i32,
    ) -> Result<Self, InvalidFormat> {
        check_graph(max_conn, beam_width)?;
        if usize::from(quantizer) >= IVF_QUANTIZERS.len()
            || matches!(
                quantizer,
                IVF_AUTO_QUANTIZER | IVF_DISK_AUTO_QUANTIZER | IVF_PRODUCT_QUANTIZER
            )
            || is_model_quantizer(quantizer)
        {
            return Err(InvalidFormat(format!("unknown HNSW quantizer {quantizer}")));
        }
        Ok(KnnVectorsFormat::HnswQuantized {
            quantizer,
            max_conn,
            beam_width,
            product: None,
        })
    }

    /// The quantizer of a [`KnnVectorsFormat::HnswQuantized`] format, `None`
    /// for any other.
    pub fn hnsw_quantizer(&self) -> Option<u8> {
        match *self.files_format() {
            KnnVectorsFormat::HnswQuantized { quantizer, .. } => Some(quantizer),
            _ => None,
        }
    }

    /// [`KnnVectorsFormat::HnswDisk`], checked: graph parameters
    /// [`Self::hnsw`] accepts and a known quantizer.
    pub fn hnsw_disk(quantizer: u8, max_conn: i32, beam_width: i32) -> Result<Self, InvalidFormat> {
        check_graph(max_conn, beam_width)?;
        if usize::from(quantizer) >= IVF_QUANTIZERS.len()
            || matches!(
                quantizer,
                IVF_AUTO_QUANTIZER | IVF_DISK_AUTO_QUANTIZER | IVF_PRODUCT_QUANTIZER
            )
            || is_model_quantizer(quantizer)
        {
            return Err(InvalidFormat(format!(
                "unknown disk HNSW quantizer {quantizer}"
            )));
        }
        Ok(KnnVectorsFormat::HnswDisk {
            quantizer,
            max_conn,
            beam_width,
            product: None,
        })
    }

    /// The quantizer of a [`KnnVectorsFormat::HnswDisk`] format, `None` for
    /// any other.
    pub fn hnsw_disk_quantizer(&self) -> Option<u8> {
        match *self.files_format() {
            KnnVectorsFormat::HnswDisk { quantizer, .. } => Some(quantizer),
            _ => None,
        }
    }

    /// This IVF, quantized HNSW or disk HNSW format with Faiss-style product
    /// codes (`PQ<m>x<bits>`, [`IVF_PRODUCT_QUANTIZER`]) in place of its
    /// quantizer: `m` from 1 to [`PRODUCT_MAX_M`] sub-quantizers, which must
    /// divide the field's dimension when it is written, of 1 to 8 bits.
    pub fn with_product(self, m: u16, bits: u8) -> Result<Self, InvalidFormat> {
        if !(1..=PRODUCT_MAX_M).contains(&m) || !(1..=8).contains(&bits) {
            return Err(InvalidFormat(format!(
                "product codes need m in [1, {PRODUCT_MAX_M}] and 1 to 8 bits; got m={m}, bits={bits}"
            )));
        }
        let set = Some((m, bits));
        match self {
            KnnVectorsFormat::Ivf {
                target_cluster_size,
                rerank_encoding,
                ..
            } => Ok(KnnVectorsFormat::Ivf {
                target_cluster_size,
                rerank_encoding,
                quantizer: IVF_PRODUCT_QUANTIZER,
                product: set,
            }),
            KnnVectorsFormat::HnswQuantized {
                max_conn,
                beam_width,
                ..
            } => Ok(KnnVectorsFormat::HnswQuantized {
                quantizer: IVF_PRODUCT_QUANTIZER,
                max_conn,
                beam_width,
                product: set,
            }),
            KnnVectorsFormat::HnswDisk {
                max_conn,
                beam_width,
                ..
            } => Ok(KnnVectorsFormat::HnswDisk {
                quantizer: IVF_PRODUCT_QUANTIZER,
                max_conn,
                beam_width,
                product: set,
            }),
            other => Err(InvalidFormat(format!(
                "{} has no product codes",
                other.name()
            ))),
        }
    }

    /// The `(m, bits)` of a format's `product` codes, `None` for any other
    /// quantizer or format.
    pub fn product(&self) -> Option<(u16, u8)> {
        match *self.files_format() {
            KnnVectorsFormat::Ivf { product, .. }
            | KnnVectorsFormat::HnswQuantized { product, .. }
            | KnnVectorsFormat::HnswDisk { product, .. } => product,
            _ => None,
        }
    }

    /// [`KnnVectorsFormat::Faiss`], checked: graph parameters [`Self::hnsw`]
    /// accepts for `HNSW`, or a list count of 1 to 65536 for `IVF`.
    pub fn faiss(ivf: bool, param: i32, beam_width: i32) -> Result<Self, InvalidFormat> {
        if ivf {
            if !(1..=65_536).contains(&param) {
                return Err(InvalidFormat(format!(
                    "nlist must be in [1, 65536]; nlist={param}"
                )));
            }
        } else {
            check_graph(param, beam_width)?;
            if param < 2 {
                return Err(InvalidFormat("Faiss HNSW requires m >= 2".into()));
            }
        }
        Ok(KnnVectorsFormat::Faiss {
            ivf,
            param,
            beam_width,
            stock: false,
            pq: None,
            ef_search: None,
        })
    }

    /// [`Self::faiss`] writing the stock k-NN plugin's index files.
    pub fn faiss_stock(ivf: bool, param: i32, beam_width: i32) -> Result<Self, InvalidFormat> {
        match Self::faiss(ivf, param, beam_width)? {
            KnnVectorsFormat::Faiss {
                ivf,
                param,
                beam_width,
                ..
            } => Ok(KnnVectorsFormat::Faiss {
                ivf,
                param,
                beam_width,
                stock: true,
                pq: None,
                ef_search: None,
            }),
            other => Ok(other),
        }
    }

    /// [`Self::faiss_stock`] for `HNSW<m>` as the stock k-NN plugin writes
    /// a field mapped with `m`, `ef_construction` and `ef_search`: the index
    /// records `efSearch = ef_search`, which the plugin's reader searches
    /// with when a query gives no `ef_search` of its own.
    pub fn faiss_stock_hnsw(
        m: i32,
        ef_construction: i32,
        ef_search: i32,
    ) -> Result<Self, InvalidFormat> {
        if ef_search < 1 {
            return Err(InvalidFormat(format!(
                "ef_search must be positive; ef_search={ef_search}"
            )));
        }
        let mut format = Self::faiss_stock(false, m, ef_construction)?;
        if let Self::Faiss { ef_search: ef, .. } = &mut format {
            *ef = Some(ef_search);
        }
        Ok(format)
    }

    /// The `efSearch` a [`KnnVectorsFormat::Faiss`] `HNSW` index records, if
    /// not Faiss's default.
    pub fn faiss_ef_search(&self) -> Option<i32> {
        match *self.files_format() {
            Self::Faiss { ef_search, .. } => ef_search,
            _ => None,
        }
    }

    /// A Faiss index using a per-segment product quantizer.
    pub fn faiss_pq(
        stock: bool,
        ivf: bool,
        param: i32,
        beam: i32,
        m: i32,
        bits: u8,
    ) -> Result<Self, InvalidFormat> {
        if !(1..=1024).contains(&m) || !(1..=8).contains(&bits) || (!ivf && bits != 8) {
            return Err(InvalidFormat("invalid Faiss PQ groups or code size".into()));
        }
        let mut format = Self::faiss(ivf, param, beam)?;
        if let Self::Faiss {
            stock: layout, pq, ..
        } = &mut format
        {
            *layout = stock;
            *pq = Some((m as u16, bits));
        }
        Ok(format)
    }
    /// Product quantizer settings for the field.
    pub fn faiss_encoder(&self) -> Option<(u16, u8)> {
        match *self.files_format() {
            Self::Faiss { pq, .. } => pq,
            _ => None,
        }
    }

    /// Whether a [`KnnVectorsFormat::Faiss`] writes the stock k-NN plugin's
    /// per-field index files.
    pub fn faiss_is_stock(&self) -> bool {
        matches!(
            *self.files_format(),
            KnnVectorsFormat::Faiss { stock: true, .. }
        )
    }

    /// `(ivf, m or nlist, beam_width)` of a [`KnnVectorsFormat::Faiss`]
    /// format, `None` for any other.
    pub fn faiss_params(&self) -> Option<(bool, i32, i32)> {
        match *self.files_format() {
            KnnVectorsFormat::Faiss {
                ivf,
                param,
                beam_width,
                ..
            } => Some((ivf, param, beam_width)),
            _ => None,
        }
    }

    /// `new Lucene99HnswVectorsFormat(maxConn, beamWidth)`.
    pub fn hnsw(max_conn: i32, beam_width: i32) -> Result<Self, InvalidFormat> {
        check_graph(max_conn, beam_width)?;
        Ok(KnnVectorsFormat::Hnsw {
            max_conn,
            beam_width,
        })
    }

    /// `new KNN9120HnswBinaryVectorsFormat(maxConn, beamWidth)`.
    pub fn hnsw_hamming(max_conn: i32, beam_width: i32) -> Result<Self, InvalidFormat> {
        check_graph(max_conn, beam_width)?;
        Ok(KnnVectorsFormat::HnswHamming {
            max_conn,
            beam_width,
        })
    }

    /// `new KNN1040HnswHalfFloatVectorsFormat(maxConn, beamWidth)`.
    pub fn hnsw_half_float(max_conn: i32, beam_width: i32) -> Result<Self, InvalidFormat> {
        check_graph(max_conn, beam_width)?;
        Ok(KnnVectorsFormat::HnswHalfFloat {
            max_conn,
            beam_width,
        })
    }

    /// `new Lucene104HnswScalarQuantizedVectorsFormat(encoding, maxConn,
    /// beamWidth)`.
    pub fn hnsw_scalar_quantized(
        encoding: ScalarEncoding,
        max_conn: i32,
        beam_width: i32,
    ) -> Result<Self, InvalidFormat> {
        check_graph(max_conn, beam_width)?;
        Ok(KnnVectorsFormat::HnswScalarQuantized {
            encoding,
            max_conn,
            beam_width,
        })
    }

    /// `new Lucene104ScalarQuantizedVectorsFormat(encoding)`.
    pub fn scalar_quantized(encoding: ScalarEncoding) -> Self {
        KnnVectorsFormat::ScalarQuantized { encoding }
    }

    /// `format`'s files under a wrapping format's `name`
    /// ([`KnnVectorsFormat::Named`]).
    pub const fn named(name: &'static str, format: &'static KnnVectorsFormat) -> Self {
        KnnVectorsFormat::Named { name, format }
    }

    /// The format whose files this one writes: itself, or a
    /// [`KnnVectorsFormat::Named`] wrapper's delegate.
    pub fn files_format(&self) -> &KnnVectorsFormat {
        match self {
            KnnVectorsFormat::Named { format, .. } => format.files_format(),
            other => other,
        }
    }

    /// `KnnVectorsFormat.getName()`: what `PerFieldKnnVectorsFormat.format`
    /// records and the suffix numbering is per.
    pub fn name(&self) -> &'static str {
        match self {
            KnnVectorsFormat::Named { name, .. } => name,
            KnnVectorsFormat::Hnsw { .. } => HNSW_NAME,
            KnnVectorsFormat::HnswHamming { .. } => crate::vectors::HAMMING_FORMAT_NAME,
            KnnVectorsFormat::HnswHalfFloat { .. } => crate::vectors::HALF_FLOAT_FORMAT_NAME,
            KnnVectorsFormat::HnswScalarQuantized { .. } => scalar_quantized_vectors::HNSW_NAME,
            KnnVectorsFormat::ScalarQuantized { .. } => scalar_quantized_vectors::NAME,
            KnnVectorsFormat::Ivf { .. } => IVF_NAME,
            KnnVectorsFormat::IvfModel { .. } => IVF_MODEL_NAME,
            KnnVectorsFormat::HnswQuantized { .. } => HNSW_QUANTIZED_NAME,
            KnnVectorsFormat::HnswDisk { .. } => HNSW_DISK_NAME,
            KnnVectorsFormat::Faiss { stock: true, .. } => STOCK_FAISS_NAME,
            KnnVectorsFormat::Faiss { .. } => FAISS_NAME,
        }
    }

    /// The graph parameters `(maxConn, beamWidth)`, `None` for a format
    /// without a graph.
    pub fn graph(&self) -> Option<(i32, i32)> {
        match *self.files_format() {
            KnnVectorsFormat::Hnsw {
                max_conn,
                beam_width,
            }
            | KnnVectorsFormat::HnswHamming {
                max_conn,
                beam_width,
            }
            | KnnVectorsFormat::HnswHalfFloat {
                max_conn,
                beam_width,
            }
            | KnnVectorsFormat::HnswScalarQuantized {
                max_conn,
                beam_width,
                ..
            }
            | KnnVectorsFormat::HnswQuantized {
                max_conn,
                beam_width,
                ..
            }
            | KnnVectorsFormat::HnswDisk {
                max_conn,
                beam_width,
                ..
            } => Some((max_conn, beam_width)),
            KnnVectorsFormat::ScalarQuantized { .. }
            | KnnVectorsFormat::Ivf { .. }
            | KnnVectorsFormat::IvfModel { .. }
            | KnnVectorsFormat::Faiss { .. }
            | KnnVectorsFormat::Named { .. } => None,
        }
    }

    /// The quantization, `None` for plain HNSW.
    pub fn quantization(&self) -> Option<ScalarEncoding> {
        match *self.files_format() {
            KnnVectorsFormat::Hnsw { .. }
            | KnnVectorsFormat::HnswHamming { .. }
            | KnnVectorsFormat::HnswHalfFloat { .. }
            | KnnVectorsFormat::Ivf { .. }
            | KnnVectorsFormat::IvfModel { .. }
            | KnnVectorsFormat::HnswQuantized { .. }
            | KnnVectorsFormat::HnswDisk { .. }
            | KnnVectorsFormat::Faiss { .. }
            | KnnVectorsFormat::Named { .. } => None,
            KnnVectorsFormat::HnswScalarQuantized { encoding, .. }
            | KnnVectorsFormat::ScalarQuantized { encoding } => Some(encoding),
        }
    }
}

/// The OpenSearch k-NN plugin's names for Lucene104's scalar-quantized
/// formats (its lucene engine's `sq` encoders and compression levels): the
/// same files under another format name.
const OPENSEARCH_KNN_FORMATS: [KnnVectorsFormat; 2] = [
    KnnVectorsFormat::named(
        "KNN1040HnswScalarQuantizedVectorsFormat",
        &KnnVectorsFormat::HnswScalarQuantized {
            encoding: ScalarEncoding::UnsignedByte,
            max_conn: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
        },
    ),
    KnnVectorsFormat::named(
        "KNN1040ScalarQuantizedVectorsFormat",
        &KnnVectorsFormat::ScalarQuantized {
            encoding: ScalarEncoding::UnsignedByte,
        },
    ),
];

static WRAPPERS: std::sync::RwLock<Vec<KnnVectorsFormat>> = std::sync::RwLock::new(Vec::new());

/// `KnnVectorsFormat`'s SPI for a [`KnnVectorsFormat::Named`] wrapper: makes
/// a segment's `<name>_<n>` instances readable as their delegate's files. A
/// later registration under a name replaces the earlier one; a format that
/// is not a wrapper is ignored (the built-in formats need none).
pub fn register_wrapper(format: KnnVectorsFormat) {
    if !matches!(format, KnnVectorsFormat::Named { .. }) {
        return;
    }
    let mut wrappers = WRAPPERS.write().unwrap_or_else(|e| e.into_inner());
    wrappers.retain(|w| w.name() != format.name());
    wrappers.push(format);
}

/// `KnnVectorsFormat.forName(name)` among this release's formats: the three
/// built-in ones (a default instance of each; a reader takes the settings
/// from the files), the OpenSearch k-NN plugin's names for two of them, and
/// every registered wrapper ([`register_wrapper`]).
pub fn for_name(name: &str) -> Option<KnnVectorsFormat> {
    let builtin = [
        KnnVectorsFormat::default(),
        KnnVectorsFormat::HnswScalarQuantized {
            encoding: ScalarEncoding::UnsignedByte,
            max_conn: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
        },
        KnnVectorsFormat::ScalarQuantized {
            encoding: ScalarEncoding::UnsignedByte,
        },
        KnnVectorsFormat::HnswHamming {
            max_conn: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
        },
        KnnVectorsFormat::HnswHalfFloat {
            max_conn: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
        },
        KnnVectorsFormat::Ivf {
            target_cluster_size: 384,
            rerank_encoding: 1,
            quantizer: 0,
            product: None,
        },
        KnnVectorsFormat::IvfModel {
            rerank_encoding: 0,
            quantizer: IVF_FLAT_QUANTIZER,
        },
        KnnVectorsFormat::HnswQuantized {
            quantizer: 4,
            max_conn: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
            product: None,
        },
        KnnVectorsFormat::HnswDisk {
            quantizer: 0,
            max_conn: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
            product: None,
        },
        KnnVectorsFormat::Faiss {
            ivf: false,
            param: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
            stock: false,
            pq: None,
            ef_search: None,
        },
        KnnVectorsFormat::Faiss {
            ivf: false,
            param: hnsw::DEFAULT_MAX_CONN,
            beam_width: hnsw::DEFAULT_BEAM_WIDTH,
            stock: true,
            pq: None,
            ef_search: None,
        },
    ];
    if let Some(format) = builtin.into_iter().find(|f| f.name() == name) {
        return Some(format);
    }
    if let Some(format) = OPENSEARCH_KNN_FORMATS.iter().find(|f| f.name() == name) {
        return Some(*format);
    }
    let wrappers = WRAPPERS.read().unwrap_or_else(|e| e.into_inner());
    wrappers.iter().copied().find(|w| w.name() == name)
}

/// One format instance's share of a segment: its format, its suffix number
/// among the instances of the same name, and its fields' numbers in the
/// order the writer reached them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub format: KnnVectorsFormat,
    pub suffix: u32,
    pub field_numbers: Vec<i32>,
    /// The codec's `knnVectorsFormat()` itself, not a per-field instance
    /// ([`direct_group`]): no codec suffix, no per-field attributes.
    pub direct: bool,
}

impl Group {
    /// `PerFieldKnnVectorsFormat.getSuffix(formatName, suffix)`: the codec
    /// suffix this instance's files and headers carry; none for a
    /// [`direct`](Self::direct) group.
    pub fn codec_suffix(&self) -> String {
        if self.direct {
            String::new()
        } else {
            format!("{}_{}", self.format.name(), self.suffix)
        }
    }
}

/// A codec whose `knnVectorsFormat()` is `format` itself: every one of
/// `fields` (`(number, name)`) in one unsuffixed group, none when there are
/// no fields.
pub fn direct_group(fields: &[(i32, &str)], format: KnnVectorsFormat) -> Vec<Group> {
    if fields.is_empty() {
        return Vec::new();
    }
    vec![Group {
        format,
        suffix: 0,
        field_numbers: fields.iter().map(|&(number, _)| number).collect(),
        direct: true,
    }]
}

/// `FieldsWriter.getInstance` over `fields` (`(number, name)`) in the order
/// the writer reaches them: each field joins the group of `format_for(name)`,
/// a new format opening the next group, whose suffix is the number of groups
/// of the same format name opened before it.
pub fn group_fields(
    fields: &[(i32, &str)],
    format_for: &dyn Fn(&str) -> KnnVectorsFormat,
) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for &(number, name) in fields {
        let format = format_for(name);
        match groups.iter_mut().find(|g| g.format == format) {
            Some(group) => group.field_numbers.push(number),
            None => {
                let same_name = groups
                    .iter()
                    .filter(|g| g.format.name() == format.name())
                    .count();
                groups.push(Group {
                    format,
                    suffix: u32::try_from(same_name).unwrap_or(u32::MAX),
                    field_numbers: vec![number],
                    direct: false,
                });
            }
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffixes_are_numbered_per_format_name() {
        let small = KnnVectorsFormat::hnsw(8, 50).unwrap();
        let sq =
            KnnVectorsFormat::hnsw_scalar_quantized(ScalarEncoding::UnsignedByte, 16, 100).unwrap();
        let route = |name: &str| match name {
            "a" | "d" => KnnVectorsFormat::default(),
            "b" => sq,
            _ => small,
        };
        let groups = group_fields(&[(0, "b"), (1, "a"), (2, "c"), (3, "d")], &route);
        let got: Vec<(String, Vec<i32>)> = groups
            .iter()
            .map(|g| (g.codec_suffix(), g.field_numbers.clone()))
            .collect();
        assert_eq!(
            got,
            vec![
                (
                    "Lucene104HnswBinaryQuantizedVectorsFormat_0".to_string(),
                    vec![0]
                ),
                ("Lucene99HnswVectorsFormat_0".to_string(), vec![1, 3]),
                ("Lucene99HnswVectorsFormat_1".to_string(), vec![2]),
            ]
        );
        assert!(group_fields(&[], &route).is_empty());
        let direct = direct_group(&[(0, "b"), (2, "c")], small);
        assert_eq!(direct.len(), 1);
        assert_eq!(direct[0].codec_suffix(), "");
        assert_eq!(direct[0].field_numbers, vec![0, 2]);
        assert!(direct_group(&[], small).is_empty());
    }

    #[test]
    fn product_codes_replace_the_quantizer_of_the_three_code_formats() {
        let ivf = KnnVectorsFormat::ivf(384, 1).unwrap();
        let rq = KnnVectorsFormat::hnsw_quantized(4, 16, 100).unwrap();
        let disk = KnnVectorsFormat::hnsw_disk(0, 16, 100).unwrap();
        for format in [ivf, rq, disk] {
            assert_eq!(format.product(), None);
            let pq = format.with_product(96, 8).unwrap();
            assert_eq!(pq.product(), Some((96, 8)));
            assert_eq!(pq.name(), format.name());
            assert_ne!(pq, format.with_product(96, 4).unwrap());
            for (m, bits) in [(0, 8), (PRODUCT_MAX_M + 1, 8), (8, 0), (8, 9)] {
                assert!(format.with_product(m, bits).is_err());
            }
        }
        assert_eq!(
            ivf.with_product(8, 3).unwrap().ivf_params(),
            Some((384, 1, IVF_PRODUCT_QUANTIZER))
        );
        assert_eq!(
            rq.with_product(8, 3).unwrap().hnsw_quantizer(),
            Some(IVF_PRODUCT_QUANTIZER)
        );
        assert_eq!(
            disk.with_product(8, 3).unwrap().hnsw_disk_quantizer(),
            Some(IVF_PRODUCT_QUANTIZER)
        );
        // The wire number alone names no codes.
        assert!(KnnVectorsFormat::ivf_quantized(384, 1, IVF_PRODUCT_QUANTIZER).is_err());
        assert!(KnnVectorsFormat::hnsw_quantized(IVF_PRODUCT_QUANTIZER, 16, 100).is_err());
        assert!(KnnVectorsFormat::hnsw_disk(IVF_PRODUCT_QUANTIZER, 16, 100).is_err());
        assert!(KnnVectorsFormat::hnsw(16, 100)
            .unwrap()
            .with_product(8, 8)
            .is_err());
        assert_eq!(KnnVectorsFormat::hnsw(16, 100).unwrap().product(), None);
    }

    #[test]
    fn formats_validate_and_describe_themselves_as_java_does() {
        assert!(KnnVectorsFormat::hnsw(0, 100).is_err());
        assert!(KnnVectorsFormat::hnsw(1, 100).is_ok());
        assert!(KnnVectorsFormat::hnsw(2, 100).is_ok());
        assert!(KnnVectorsFormat::hnsw(513, 100).is_err());
        assert!(KnnVectorsFormat::hnsw(16, 0).is_err());
        assert!(KnnVectorsFormat::hnsw(16, 3201).is_err());
        assert!(
            KnnVectorsFormat::hnsw_scalar_quantized(ScalarEncoding::PackedNibble, 0, 1).is_err()
        );
        let d = KnnVectorsFormat::default();
        assert_eq!(d.graph(), Some((16, 100)));
        assert_eq!(d.quantization(), None);
        assert_eq!(d.name(), "Lucene99HnswVectorsFormat");
        let flat = KnnVectorsFormat::scalar_quantized(ScalarEncoding::SevenBit);
        assert_eq!(flat.graph(), None);
        assert_eq!(flat.quantization(), Some(ScalarEncoding::SevenBit));
        assert_eq!(flat.name(), "Lucene104ScalarQuantizedVectorsFormat");
        let sq =
            KnnVectorsFormat::hnsw_scalar_quantized(ScalarEncoding::UnsignedByte, 32, 64).unwrap();
        assert_eq!(sq.graph(), Some((32, 64)));
        assert_eq!(sq.quantization(), Some(ScalarEncoding::UnsignedByte));
    }

    #[test]
    fn disk_hnsw_is_an_hnsw_graph_with_its_own_name() {
        let disk = KnnVectorsFormat::hnsw_disk(0, 24, 200).unwrap();
        assert_eq!(disk.name(), HNSW_DISK_NAME);
        assert_eq!(disk.graph(), Some((24, 200)));
        assert_eq!(disk.quantization(), None);
        assert_eq!(disk.hnsw_disk_quantizer(), Some(0));
        assert_eq!(KnnVectorsFormat::default().hnsw_disk_quantizer(), None);
        assert!(KnnVectorsFormat::hnsw_disk(IVF_AUTO_QUANTIZER, 16, 100).is_err());
        assert!(KnnVectorsFormat::hnsw_disk(IVF_DISK_AUTO_QUANTIZER, 16, 100).is_err());
        assert!(KnnVectorsFormat::hnsw_quantized(IVF_DISK_AUTO_QUANTIZER, 16, 100).is_err());
        assert!(KnnVectorsFormat::hnsw_disk(99, 16, 100).is_err());
        assert!(KnnVectorsFormat::hnsw_disk(0, 0, 100).is_err());
        assert_eq!(
            for_name(HNSW_DISK_NAME).map(|f| f.name()),
            Some(HNSW_DISK_NAME)
        );
    }

    #[test]
    fn ivf_model_format_names_its_quantizer_and_has_no_cluster_size() {
        let pq = KnnVectorsFormat::ivf_model(1, IVF_PQ_QUANTIZER).unwrap();
        assert_eq!(pq.name(), IVF_MODEL_NAME);
        assert_eq!(pq.ivf_model_params(), Some((1, IVF_PQ_QUANTIZER)));
        // The shared model, not the format, holds the clustering.
        assert_eq!(pq.ivf_params(), None);
        assert_eq!(pq.graph(), None);
        assert_eq!(pq.quantization(), None);
        let flat = KnnVectorsFormat::ivf_model(0, IVF_FLAT_QUANTIZER).unwrap();
        assert_eq!(flat.ivf_model_params(), Some((0, IVF_FLAT_QUANTIZER)));
        assert_eq!(KnnVectorsFormat::default().ivf_model_params(), None);
        // Only a quantizer that lives in a model, and a known rerank encoding.
        assert!(KnnVectorsFormat::ivf_model(0, 0).is_err());
        assert!(KnnVectorsFormat::ivf_model(0, IVF_AUTO_QUANTIZER).is_err());
        assert!(KnnVectorsFormat::ivf_model(0, 99).is_err());
        assert!(KnnVectorsFormat::ivf_model(9, IVF_PQ_QUANTIZER).is_err());
        assert_eq!(
            for_name(IVF_MODEL_NAME).map(|f| f.name()),
            Some(IVF_MODEL_NAME)
        );
    }
}
