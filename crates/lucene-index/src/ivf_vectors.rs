//! The IVF files of a [`KnnVectorsFormat::Ivf`] instance (`.ivm`, `.ivp`,
//! `.ivv`, from `lucene-ivf`), written beside the instance's raw vectors at
//! flush and at merge. Only `FLOAT32` fields get an index; a byte field of
//! the instance has its raw vectors alone.
//!
//! A merge takes the merged raw vectors (exact, whatever the sources'
//! rerank encoding) and reuses the clusters of the source holding most of
//! them ([`lucene_ivf::MergeClustering::ReuseLargest`]).
//!
//! [`KnnVectorsFormat::Ivf`]: lucene_codecs::per_field_knn_vectors::KnnVectorsFormat::Ivf

use std::sync::Arc;

use lucene_codecs::field_infos::VectorSimilarityFunction;
use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
use lucene_codecs::scalar_quantized_vectors::util_similarity;
use lucene_ivf::{FieldVectors, IvfParams, IvfReader, IvfWriter, MergeSource, VectorEncoding};
use lucene_store::codec_util::ID_LENGTH;
use lucene_store::directory::Input;
use lucene_util::quantization::ScalarEncoding;
use lucene_vector_quant::flat::FlatFactory;
use lucene_vector_quant::osq::OsqFactory;
use lucene_vector_quant::pq::PqFactory;
use lucene_vector_quant::product::ProductFactory;
use lucene_vector_quant::rabitq::ExRabitqFactory;
use lucene_vector_quant::rotation::RotatedFactory;
use lucene_vector_quant::{QuantizerFactory, QuantizerRegistry};

type Result<T> = std::result::Result<T, lucene_ivf::Error>;

/// The IVF files' extensions, in the order a group lists them.
pub const EXTENSIONS: [&str; 3] = ["ivm", "ivp", "ivv"];

/// An instance's IVF files by extension.
pub(crate) type Files = Vec<(&'static str, Vec<u8>)>;

/// One float field of an IVF instance: its number, similarity, dimension,
/// documents (ascending) and vectors end to end.
pub(crate) struct IvfField<'a> {
    pub number: i32,
    pub similarity: VectorSimilarityFunction,
    pub dimension: usize,
    pub docs: &'a [i32],
    pub vectors: &'a [f32],
    /// The segment's partitions, when the writer clusters each on its own
    /// ([`crate::index_writer::IndexWriter::set_ivf_partition_clusters`]).
    pub partitions: Option<Partitions<'a>>,
}

/// A segment's documents grouped by partition, for IVF fields clustered per
/// partition.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Partitions<'a> {
    /// Each partition's first document, ascending.
    pub starts: &'a [i32],
    /// [`IvfParams::partition_min_vectors`].
    pub min_vectors: usize,
}

/// A source segment's IVF files, opened by a merge that writes the field
/// as IVF again ([`IvfInputs::open`]).
#[derive(Debug)]
pub struct IvfInputs {
    pub meta: Input,
    pub postings: Arc<Input>,
    pub vectors: Arc<Input>,
    pub segment_id: [u8; ID_LENGTH],
    pub suffix: String,
}

impl IvfInputs {
    /// The reader over these files.
    ///
    /// # Errors
    /// Files that do not decode.
    pub fn open(&self) -> Result<IvfReader> {
        open(
            &self.meta,
            self.postings.clone(),
            self.vectors.clone(),
            &self.segment_id,
            &self.suffix,
        )
    }
}

/// One merge source's IVF index of a field and its documents' new numbers
/// (`-1` for a dropped document).
pub(crate) struct IvfSource<'a> {
    pub reader: &'a IvfReader,
    pub doc_map: &'a [i32],
}

/// Writes one IVF instance's files, field by field.
pub(crate) struct IvfGroupWriter {
    writer: IvfWriter,
    params: IvfParams,
    factory: Box<dyn QuantizerFactory>,
    any: bool,
    /// Whether the instance is an [`KnnVectorsFormat::IvfModel`] one: every
    /// field then needs a model in `models`.
    model_format: bool,
    /// The shared model of each field number that has one.
    models: Vec<(i32, Arc<lucene_ivf::SharedModel>)>,
}

static MODELS: std::sync::RwLock<Vec<Arc<lucene_ivf::SharedModel>>> =
    std::sync::RwLock::new(Vec::new());

/// Makes `model` the one fields naming its id are opened under, by every
/// reader in this process: a segment records only the model's id and
/// checksum, and a reader refuses the field when no model of that id and
/// checksum is registered. A later registration of an id replaces the
/// earlier one.
pub fn register_model(model: Arc<lucene_ivf::SharedModel>) {
    let mut models = MODELS.write().unwrap_or_else(|e| e.into_inner());
    models.retain(|m| m.id() != model.id());
    models.push(model);
}

/// The registered model of each of `names` (field number, field name) that
/// `configured` (field name, model id) routes to one.
pub(crate) fn models_for<'a>(
    configured: &[(String, String)],
    names: impl IntoIterator<Item = (i32, &'a str)>,
) -> Vec<(i32, Arc<lucene_ivf::SharedModel>)> {
    names
        .into_iter()
        .filter_map(|(number, name)| {
            let (_, id) = configured.iter().find(|(field, _)| field == name)?;
            Some((number, model(id)?))
        })
        .collect()
}

/// Forgets the model registered under `id`.
pub fn unregister_model(id: &str) {
    let mut models = MODELS.write().unwrap_or_else(|e| e.into_inner());
    models.retain(|m| m.id() != id);
}

/// The model registered under `id`.
pub fn model(id: &str) -> Option<Arc<lucene_ivf::SharedModel>> {
    let models = MODELS.read().unwrap_or_else(|e| e.into_inner());
    models.iter().find(|m| m.id() == id).cloned()
}

/// The quantizer factory of an [`IVF_QUANTIZERS`] wire number: OSQ at 1
/// (BBQ), 2, 4 or 7 bits, Extended RaBitQ at 2 to 8 bits, 1-bit RaBitQ
/// (BBQ after a random rotation), or a pick among them per segment
/// ([`lucene_ivf::AutoQuantizer`]); `None` for an unknown number.
///
/// [`IVF_QUANTIZERS`]: lucene_codecs::per_field_knn_vectors::IVF_QUANTIZERS
pub fn quantizer_factory(quantizer: u8) -> Option<Box<dyn QuantizerFactory>> {
    product_quantizer_factory(quantizer, None)
}

/// [`quantizer_factory`] for a format that may carry `product` codes'
/// `(m, bits)` ([`KnnVectorsFormat::product`]): `product` needs them.
pub fn product_quantizer_factory(
    quantizer: u8,
    product: Option<(u16, u8)>,
) -> Option<Box<dyn QuantizerFactory>> {
    let osq = |e| Some(Box::new(OsqFactory::new(e)) as Box<dyn QuantizerFactory>);
    match quantizer {
        0 => osq(ScalarEncoding::SingleBitQueryNibble),
        1 => osq(ScalarEncoding::DibitQueryNibble),
        2 => osq(ScalarEncoding::PackedNibble),
        3 => osq(ScalarEncoding::SevenBit),
        // ARITH: 4..=10 maps onto 2..=8 bits.
        #[allow(clippy::arithmetic_side_effects)]
        4..=10 => Some(Box::new(ExRabitqFactory::new(quantizer - 2))),
        11 => Some(Box::new(RotatedFactory::new(Arc::new(OsqFactory::bbq())))),
        12 | lucene_codecs::per_field_knn_vectors::IVF_DISK_AUTO_QUANTIZER => {
            Some(Box::new(lucene_ivf::AutoQuantizer::with_defaults()))
        }
        // Only a shared model's fields use these: `read` takes `m` from the
        // state, and `flat` has none.
        13 => Some(Box::new(PqFactory::new(1))),
        14 => Some(Box::new(FlatFactory)),
        15 => Some(Box::new(lucene_vector_quant::pq4::Pq4Factory::Balanced)),
        16 => Some(Box::new(lucene_vector_quant::pq4::Pq4Factory::Quality)),
        17 => Some(Box::new(lucene_vector_quant::pq4::Pq4Factory::Compact)),
        lucene_codecs::per_field_knn_vectors::IVF_PRODUCT_QUANTIZER => product.map(|(m, bits)| {
            Box::new(ProductFactory::new(usize::from(m), bits)) as Box<dyn QuantizerFactory>
        }),
        _ => None,
    }
}

impl IvfGroupWriter {
    /// A writer for `format`'s IVF files (`None` for another format).
    ///
    /// # Errors
    /// A cluster size, rerank encoding or quantizer
    /// [`KnnVectorsFormat::ivf_quantized`] refuses.
    pub(crate) fn new(
        format: KnnVectorsFormat,
        segment_id: &[u8; ID_LENGTH],
        suffix: &str,
    ) -> Result<Option<Self>> {
        if let Some((rerank_encoding, quantizer)) = format.ivf_model_params() {
            KnnVectorsFormat::ivf_model(rerank_encoding, quantizer)
                .map_err(|e| lucene_ivf::Error::IllegalArgument(e.0))?;
            let factory = quantizer_factory(quantizer).ok_or_else(|| {
                lucene_ivf::Error::IllegalArgument(format!("unknown IVF quantizer {quantizer}"))
            })?;
            return Ok(Some(IvfGroupWriter {
                writer: IvfWriter::new(segment_id, suffix),
                params: IvfParams {
                    rerank_encoding: rerank_encoding_of(rerank_encoding),
                    ..IvfParams::default()
                },
                factory,
                any: false,
                model_format: true,
                models: Vec::new(),
            }));
        }
        let Some((target_cluster_size, rerank_encoding, quantizer)) = format.ivf_params() else {
            return Ok(None);
        };
        let product = format.product();
        if product.is_none() {
            KnnVectorsFormat::ivf_quantized(target_cluster_size, rerank_encoding, quantizer)
                .map_err(|e| lucene_ivf::Error::IllegalArgument(e.0))?;
        }
        let factory = product_quantizer_factory(quantizer, product).ok_or_else(|| {
            lucene_ivf::Error::IllegalArgument(format!("unknown IVF quantizer {quantizer}"))
        })?;
        let mut writer = IvfWriter::new(segment_id, suffix);
        writer.set_disk_auto(
            quantizer == lucene_codecs::per_field_knn_vectors::IVF_DISK_AUTO_QUANTIZER,
        );
        Ok(Some(IvfGroupWriter {
            writer,
            params: IvfParams {
                target_cluster_size: target_cluster_size as usize,
                rerank_encoding: rerank_encoding_of(rerank_encoding),
                ..IvfParams::default()
            },
            factory,
            any: false,
            model_format: false,
            models: Vec::new(),
        }))
    }

    /// Names the shared model of field `number`: its vectors are written
    /// against that model's centroids and quantizer, not clustered afresh.
    pub(crate) fn with_model(mut self, number: i32, model: Arc<lucene_ivf::SharedModel>) -> Self {
        self.models.retain(|(n, _)| *n != number);
        self.models.push((number, model));
        self
    }

    /// Writes `field`, clustered from the `sources` when one holds most of
    /// its vectors (none at a flush). Rerank vectors are half floats only
    /// when every value fits them, so a field with larger values keeps
    /// exact ones rather than failing.
    pub(crate) fn add(&mut self, field: &IvfField<'_>, sources: &[IvfSource<'_>]) -> Result<()> {
        let fit = self.fits_half(field.vectors);
        self.add_vectors(field, sources, false, fit)
    }

    /// [`IvfGroupWriter::add`] for `field.vectors` the caller has already
    /// normalized for a cosine field (`lucene_ivf::prepare_vectors`), so the
    /// writer reads them as they are instead of normalizing a copy.
    /// `fits_half` is [`IvfGroupWriter::fits_half`] of the vectors as they
    /// were before that. The files are those `add` writes for them.
    pub(crate) fn add_prepared(
        &mut self,
        field: &IvfField<'_>,
        sources: &[IvfSource<'_>],
        fits_half: bool,
    ) -> Result<()> {
        self.add_vectors(field, sources, true, fits_half)
    }

    /// Whether every value fits a half float, which is when a field asking
    /// for half-float rerank vectors can have them.
    pub(crate) fn fits_half(&self, vectors: &[f32]) -> bool {
        self.params.rerank_encoding != VectorEncoding::F16
            || vectors.iter().all(|v| v.abs() <= 65_504.0)
    }

    /// Writes `field` against its shared model: each vector goes to the
    /// model's nearest centroid and is coded by the model's quantizer, so a
    /// merge gathers lists rather than clustering.
    fn add_model_vectors(
        &mut self,
        field: &IvfField<'_>,
        model: &Arc<lucene_ivf::SharedModel>,
        fits_half: bool,
    ) -> Result<()> {
        let params = if self.params.rerank_encoding == VectorEncoding::F16 && !fits_half {
            IvfParams {
                rerank_encoding: VectorEncoding::F32,
                ..self.params
            }
        } else {
            self.params
        };
        self.writer.add_field_with_model(
            &FieldVectors {
                number: field.number,
                similarity: util_similarity(field.similarity),
                dimension: field.dimension,
                docs: field.docs,
                vectors: field.vectors,
            },
            model,
            &params,
        )?;
        self.any = true;
        Ok(())
    }

    fn add_vectors(
        &mut self,
        field: &IvfField<'_>,
        sources: &[IvfSource<'_>],
        prepared: bool,
        fits_half: bool,
    ) -> Result<()> {
        if let Some((_, model)) = self.models.iter().find(|(n, _)| *n == field.number) {
            let model = model.clone();
            return self.add_model_vectors(field, &model, fits_half);
        }
        if self.model_format {
            return Err(lucene_ivf::Error::IllegalArgument(format!(
                "field {} has no shared model",
                field.number
            )));
        }
        // A merge decodes the vectors once and its writer holds a second
        // copy besides its codes: about 2.5 times the vectors.
        let _admitted = (!sources.is_empty()).then(|| {
            lucene_util::memory::admit(
                field.vectors.len().saturating_mul(10),
                lucene_util::memory::ADMIT_WAIT,
            )
        });
        let params = if self.params.rerank_encoding == VectorEncoding::F16 && !fits_half {
            IvfParams {
                rerank_encoding: VectorEncoding::F32,
                ..self.params
            }
        } else {
            self.params
        };
        let maps: Vec<Box<dyn Fn(i32) -> Option<i32> + '_>> = sources
            .iter()
            .map(|s| {
                let map = s.doc_map;
                Box::new(move |doc: i32| {
                    usize::try_from(doc)
                        .ok()
                        .and_then(|d| map.get(d))
                        .copied()
                        .filter(|&d| d >= 0)
                }) as Box<dyn Fn(i32) -> Option<i32>>
            })
            .collect();
        let merge_sources: Vec<MergeSource<'_>> = sources
            .iter()
            .zip(&maps)
            .map(|(s, map)| MergeSource {
                reader: s.reader,
                doc_map: map.as_ref(),
            })
            .collect();
        let vectors = FieldVectors {
            number: field.number,
            similarity: util_similarity(field.similarity),
            dimension: field.dimension,
            docs: field.docs,
            vectors: field.vectors,
        };
        // Partitions are clustered afresh: a source's clusters mix the
        // partitions a merge brings together.
        match field.partitions {
            Some(partitions) => {
                let params = IvfParams {
                    partition_min_vectors: partitions.min_vectors,
                    ..params
                };
                if prepared {
                    self.writer.add_partitioned_prepared_field(
                        &vectors,
                        partitions.starts,
                        self.factory.as_ref(),
                        &params,
                    )?;
                } else {
                    self.writer.add_partitioned_field(
                        &vectors,
                        partitions.starts,
                        self.factory.as_ref(),
                        &params,
                    )?;
                }
            }
            None if prepared => lucene_ivf::merge_field_with_prepared_vectors(
                &mut self.writer,
                &vectors,
                &merge_sources,
                self.factory.as_ref(),
                &params,
            )?,
            None => lucene_ivf::merge_field_with_vectors(
                &mut self.writer,
                &vectors,
                &merge_sources,
                self.factory.as_ref(),
                &params,
            )?,
        }
        self.any = true;
        Ok(())
    }

    /// The clusters of the fields written so far.
    pub(crate) fn clusters(&self) -> &[lucene_ivf::FieldClusters] {
        self.writer.clusters()
    }

    /// Writes the `.ivv` file to `out` as it is built:
    /// [`IvfGroupWriter::finish_streamed`] hands it back.
    pub(crate) fn stream_vectors_to(&mut self, out: lucene_store::FsIndexOutput) {
        self.writer.stream_vectors_to(out);
    }

    /// `finish` for a writer given
    /// [`IvfGroupWriter::stream_vectors_to`]: all three files, the `.ivv` empty when its output is
    /// returned: that output, to close, holds the file.
    pub(crate) fn finish_streamed(self) -> Option<(Files, Option<lucene_store::FsIndexOutput>)> {
        self.any.then(|| {
            let (files, out) = self.writer.finish_streamed();
            // A streamed `.ivv` keeps its place with no bytes: the output
            // holds them.
            let written = vec![
                (EXTENSIONS[0], files.meta),
                (EXTENSIONS[1], files.postings),
                (EXTENSIONS[2], files.vectors),
            ];
            (written, out)
        })
    }

    /// The three files, `None` when no float field was written.
    #[cfg(test)]
    pub(crate) fn finish(self) -> Option<Files> {
        self.any.then(|| {
            let files = self.writer.finish();
            vec![
                (EXTENSIONS[0], files.meta),
                (EXTENSIONS[1], files.postings),
                (EXTENSIONS[2], files.vectors),
            ]
        })
    }
}

/// Each IVF field's clusters from the last flush that wrote it
/// ([`IndexingConfig::buffer_lists_for`]).
///
/// [`IndexingConfig::buffer_lists_for`]: crate::index_writer::IndexingConfig::buffer_lists_for
#[derive(Debug, Default)]
pub(crate) struct ClusterSink {
    fields: std::sync::Mutex<Vec<(i32, Arc<BufferRouter>)>>,
    /// Each field's shared model, by field name and model id
    /// ([`IndexWriter::set_ivf_model_for_field`]).
    ///
    /// [`IndexWriter::set_ivf_model_for_field`]: crate::index_writer::IndexWriter::set_ivf_model_for_field
    models: std::sync::Mutex<Vec<(String, String)>>,
}

impl ClusterSink {
    /// Routes `field` to the model registered as `id`.
    pub(crate) fn set_model(&self, field: &str, id: &str) {
        let mut models = self
            .models
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        models.retain(|(name, _)| name != field);
        models.push((field.to_string(), id.to_string()));
    }

    /// The `(field name, model id)` routes.
    pub(crate) fn models(&self) -> Vec<(String, String)> {
        self.models
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Keeps `clusters`, replacing their fields' earlier ones unless those
    /// have more than twice as many clusters: flushes finish in any order,
    /// and a small one (a refresh of a few documents) would leave later
    /// buffers little to prune by.
    pub(crate) fn record(&self, clusters: &[lucene_ivf::FieldClusters]) {
        let mut fields = self
            .fields
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for c in clusters.iter().filter(|c| !c.is_empty()) {
            let router = Arc::new(BufferRouter::new(c.clone()));
            match fields.iter_mut().find(|(n, _)| *n == c.number) {
                Some(slot) if slot.1.clusters.len() > c.len().saturating_mul(2) => {}
                Some(slot) => slot.1 = router,
                None => fields.push((c.number, router)),
            }
        }
    }

    /// Field `number`'s router, if a flush wrote its clusters.
    pub(crate) fn get(
        &self,
        number: i32,
    ) -> Option<Arc<dyn lucene_codecs::buffer_lists::ClusterRouter>> {
        let fields = self
            .fields
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        fields
            .iter()
            .find(|(n, _)| *n == number)
            .map(|(_, r)| Arc::clone(r) as Arc<dyn lucene_codecs::buffer_lists::ClusterRouter>)
    }
}

/// How far past its cluster's radius a buffered vector may be and still
/// join it: farther, it is an outlier every search scores.
const OUTLIER_RADII: f32 = 1.5;

/// A flushed field's clusters as a buffer routes to them: the reader's
/// router, and a vector beyond [`OUTLIER_RADII`] of its nearest cluster's
/// radius (or of the mean radius, for a cluster of one) left out.
#[derive(Debug)]
pub(crate) struct BufferRouter {
    clusters: lucene_ivf::FieldClusters,
    router: lucene_ivf::routing::Router,
    mean_radius: f32,
    nprobe: usize,
}

impl BufferRouter {
    fn new(clusters: lucene_ivf::FieldClusters) -> Self {
        let n = clusters.radii.len().max(1);
        let mean_radius = clusters.radii.iter().sum::<f32>() / n as f32;
        BufferRouter {
            router: clusters.router(),
            nprobe: clusters.nprobe(),
            mean_radius,
            clusters,
        }
    }
}

impl lucene_codecs::buffer_lists::ClusterRouter for BufferRouter {
    fn clusters(&self) -> usize {
        self.clusters.len()
    }

    fn assign(&self, v: &[f32]) -> Option<usize> {
        let normalized;
        let v = if self.clusters.similarity == lucene_ivf::Similarity::Cosine {
            let mut u = v.to_vec();
            // A zero vector has no direction and stays zero.
            let _ = lucene_util::vector_util::l2normalize(&mut u, false);
            normalized = u;
            &normalized[..]
        } else {
            v
        };
        let dim = self.clusters.dimension;
        let c = if self.clusters.similarity == lucene_ivf::Similarity::MaximumInnerProduct {
            // Its clusters are Euclidean (k-means' `L2` metric, its radii
            // L2 distances): the nearest centroid, not the best product.
            self.clusters
                .centroids
                .chunks_exact(dim.max(1))
                .map(|m| lucene_util::simd::square_distance_f32(v, m))
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(&b.1))?
                .0
        } else {
            *self.router.route(&self.clusters.centroids, v, 1).first()?
        };
        let centroid = self
            .clusters
            .centroids
            .get(c.checked_mul(dim)?..c.checked_add(1)?.checked_mul(dim)?)?;
        let radius = self
            .clusters
            .radii
            .get(c)
            .copied()
            .filter(|&r| r > 0.0)
            .unwrap_or(self.mean_radius);
        let far = OUTLIER_RADII * radius;
        (lucene_util::simd::square_distance_f32(v, centroid) <= far * far).then_some(c)
    }

    fn probe(&self, query: &[f32], nprobe: usize) -> Vec<usize> {
        self.router.route(&self.clusters.centroids, query, nprobe)
    }

    fn default_nprobe(&self) -> usize {
        self.nprobe
    }
}

fn rerank_encoding_of(wire: u8) -> VectorEncoding {
    match wire {
        1 => VectorEncoding::F16,
        2 => VectorEncoding::Bf16,
        3 => VectorEncoding::Int8,
        _ => VectorEncoding::F32,
    }
}

/// Opens an instance's IVF index from its three files; a field of a shared
/// model is opened under the one [`register_model`] holds.
///
/// # Errors
/// Files that do not decode.
pub fn open(
    meta: &Input,
    postings: Arc<Input>,
    vectors: Arc<Input>,
    segment_id: &[u8; ID_LENGTH],
    suffix: &str,
) -> Result<IvfReader> {
    IvfReader::open_with_models(
        meta,
        postings,
        vectors,
        segment_id,
        suffix,
        &QuantizerRegistry::with_builtins(),
        &model,
    )
}

#[cfg(test)]
mod tests {
    use lucene_codecs::per_field_knn_vectors::IVF_QUANTIZERS;

    use super::{quantizer_factory, IvfField, IvfGroupWriter};
    use lucene_codecs::field_infos::VectorSimilarityFunction;
    use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;

    #[test]
    fn buffer_assignment_uses_the_training_metric_and_radius() {
        use lucene_codecs::buffer_lists::ClusterRouter;
        use lucene_ivf::{FieldClusters, Similarity};
        let router = |similarity, centroids| {
            super::BufferRouter::new(FieldClusters {
                number: 0,
                dimension: 2,
                similarity,
                centroids,
                radii: vec![0.1, 0.1],
                probe_fraction: 0.5,
                tree_parents: None,
            })
        };
        let cosine = router(Similarity::Cosine, vec![1., 0., 0., 1.]);
        assert_eq!(cosine.assign(&[0., 100.]), Some(1));
        assert_eq!(cosine.assign(&[0., 0.]), None);
        // The second centroid has the larger dot product. Training and
        // assignment use Euclidean distance for these clusters.
        let mip = router(Similarity::MaximumInnerProduct, vec![1., 0., 4., 0.]);
        assert_eq!(mip.assign(&[1., 0.]), Some(0));
        assert_eq!(mip.assign(&[2., 0.]), None);
    }

    #[test]
    fn pq4_wire_profiles_preserve_model_slots() {
        assert_eq!(
            &IVF_QUANTIZERS[12..],
            &[
                "auto",
                "pq",
                "flat",
                "pq4",
                "pq4_quality",
                "pq4_compact",
                "auto_disk",
                "product"
            ]
        );
        for (wire, len) in [(15, 64), (16, 96), (17, 48)] {
            let factory = quantizer_factory(wire).unwrap();
            let q = factory
                .train(768, lucene_ivf::Similarity::Euclidean, &[0.; 768])
                .unwrap();
            assert_eq!(q.code_len(), len);
        }
    }

    #[test]
    fn every_ivf_quantizer_number_has_its_factory() {
        for (number, name) in IVF_QUANTIZERS.iter().enumerate() {
            if *name == "product" {
                // The format carries the codes' shape: the number alone has none.
                assert!(quantizer_factory(number as u8).is_none());
                let factory = super::product_quantizer_factory(number as u8, Some((4, 8))).unwrap();
                assert_eq!(factory.name(), "product");
                continue;
            }
            let factory = quantizer_factory(number as u8).expect(name);
            let want = if name.starts_with("erq") {
                "erq"
            } else if *name == "rabitq" {
                "rot-osq"
            } else if matches!(*name, "auto" | "auto_disk") {
                "auto"
            } else if name.starts_with("pq4") {
                "pq4"
            } else if matches!(*name, "pq" | "flat") {
                name
            } else {
                "osq"
            };
            assert_eq!(factory.name(), want, "{name}");
        }
        assert!(quantizer_factory(IVF_QUANTIZERS.len() as u8).is_none());
    }

    #[test]
    fn a_prepared_field_writes_the_files_add_writes() {
        let n = 700usize;
        let dim = 16usize;
        let docs: Vec<i32> = (0..n as i32).collect();
        let mut state = 0x2545_f491_u32;
        let vectors: Vec<f32> = (0..n * dim)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                ((state >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 90_000.0
            })
            .collect();
        // Values beyond a half float, so the rerank encoding falls back
        // to exact ones from the unnormalized values.
        for format in [
            KnnVectorsFormat::ivf_quantized(64, 0, 0).unwrap(),
            KnnVectorsFormat::ivf_quantized(64, 1, 0).unwrap(),
            KnnVectorsFormat::ivf_quantized(64, 1, 15).unwrap(),
            KnnVectorsFormat::ivf_quantized(64, 2, 16).unwrap(),
            KnnVectorsFormat::ivf_quantized(64, 3, 17).unwrap(),
        ] {
            let id = [3u8; 16];
            let mut by_copy = IvfGroupWriter::new(format, &id, "").unwrap().unwrap();
            by_copy
                .add(
                    &IvfField {
                        number: 0,
                        similarity: VectorSimilarityFunction::Cosine,
                        dimension: dim,
                        docs: &docs,
                        vectors: &vectors,
                        partitions: None,
                    },
                    &[],
                )
                .unwrap();
            let mut in_place = IvfGroupWriter::new(format, &id, "").unwrap().unwrap();
            let fit = in_place.fits_half(&vectors);
            let mut owned = vectors.clone();
            lucene_ivf::prepare_vectors(lucene_ivf::Similarity::Cosine, dim, &mut owned);
            in_place
                .add_prepared(
                    &IvfField {
                        number: 0,
                        similarity: VectorSimilarityFunction::Cosine,
                        dimension: dim,
                        docs: &docs,
                        vectors: &owned,
                        partitions: None,
                    },
                    &[],
                    fit,
                )
                .unwrap();
            assert_eq!(by_copy.finish(), in_place.finish());
        }
    }
}
