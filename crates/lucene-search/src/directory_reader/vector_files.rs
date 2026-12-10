use super::*;

pub(super) fn vector_format_attributes(info: &field_infos::FieldInfo) -> Option<(&str, &str)> {
    let attribute = |key: &str| {
        info.attributes
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    };
    Some((
        attribute("PerFieldKnnVectorsFormat.format")?,
        attribute("PerFieldKnnVectorsFormat.suffix")?,
    ))
}

fn matches_vector_format(files: &CodecFiles, format: &str, suffix: &str) -> bool {
    files
        .suffix
        .strip_prefix(format)
        .and_then(|rest| rest.strip_prefix('_'))
        == Some(suffix)
}

fn visit_vector_instance<'s>(files: &'s CodecFiles, mut visit: impl FnMut(&'s [u8])) {
    visit(&files.meta);
    visit(&files.data);
    if let Some(meta) = &files.graph_meta {
        visit(meta);
    }
    if let Some(index) = &files.index {
        visit(index);
    }
    if let Some(scalar) = &files.scalar_quantized {
        visit(&scalar.meta);
        visit(&scalar.data);
    }
    if let Some(codes) = &files.hnsw_codes {
        visit(&codes.meta);
        visit(&codes.data);
    }
    if let Some(ivf) = &files.ivf {
        visit(&ivf.meta);
        visit(&ivf.postings);
        visit(&ivf.vectors);
    }
    if let Some(disk) = &files.disk_hnsw {
        visit(&disk.meta);
        if let Some(codes) = disk.codes.eager() {
            visit(codes);
        }
        if let Some(nodes) = disk.nodes.eager() {
            visit(nodes);
        }
    }
    if let Some(faiss) = &files.faiss {
        for file in faiss.inputs() {
            visit(file);
        }
    }
}

impl SegmentReader {
    /// The bytes of this segment's vector files that a search reads at
    /// random (`.vec`, `.vex`, scalar-quantized and HNSW codes, IVF
    /// vectors, disk-HNSW nodes) and that are small next to the memory this
    /// process may use ([`lucene_store::read_advice::fits_warm`]): what the
    /// open reads in whole when [`lucene_store::read_advice::warm_random`] is
    /// on. A caller that turned that off hands these ranges, of every
    /// segment, to [`lucene_store::prefetch`] when its first vector search
    /// starts, so a store read by range fetches them in one batch and a
    /// search that never reads a vector fetches none. Empty for a segment
    /// with no vectors.
    pub fn vector_warm_ranges(&self) -> Vec<&[u8]> {
        fn add<'a>(ranges: &mut Vec<&'a [u8]>, input: &'a Input) {
            let bytes: &[u8] = input;
            if !bytes.is_empty() && lucene_store::read_advice::fits_warm(bytes.len() as u64) {
                ranges.push(bytes);
            }
        }
        let mut ranges: Vec<&[u8]> = Vec::new();
        for files in &self.vectors {
            add(&mut ranges, &files.data);
            if let Some(index) = &files.index {
                add(&mut ranges, index);
            }
            if let Some(scalar) = &files.scalar_quantized {
                add(&mut ranges, &scalar.data);
            }
            if let Some(codes) = &files.hnsw_codes {
                add(&mut ranges, &codes.data);
            }
            if let Some(ivf) = &files.ivf {
                add(&mut ranges, &ivf.vectors);
            }
            if let Some(nodes) = files.disk_hnsw.as_ref().and_then(|disk| disk.nodes.eager()) {
                add(&mut ranges, nodes);
            }
        }
        ranges
    }

    /// Visits all ANN search ranges, including unnamed vector instances
    /// reached by the fallback scan. Deferred Disk HNSW payloads keep their
    /// own local staging admission.
    pub fn visit_vector_search_ranges<'s>(&'s self, mut visit: impl FnMut(&'s [u8])) {
        for files in &self.vectors {
            visit_vector_instance(files, &mut visit);
        }
    }

    /// Visits the input ranges ANN can read for the fields selected by `includes`, including
    /// lazy-open metadata, postings, and large files omitted from
    /// [`Self::vector_warm_ranges`]. A caller can hold these ranges through
    /// traversal with [`lucene_store::prefetch_pinned`].
    ///
    /// Older field records can omit the instance attributes. In that case
    /// the search reader tries each vectors instance, so all are visited.
    /// Deferred Disk HNSW payloads use their own local staging admission.
    pub fn visit_vector_search_ranges_for<'s>(
        &'s self,
        mut includes: impl FnMut(&str) -> bool,
        mut visit: impl FnMut(&'s [u8]),
    ) {
        for files in &self.vectors {
            let selected = self.field_infos.fields.iter().any(|info| {
                info.vector_dimension > 0
                    && !self.hides_index(info.number)
                    && includes(&info.name)
                    && vector_format_attributes(info)
                        .is_none_or(|(format, suffix)| matches_vector_format(files, format, suffix))
            });
            if !selected {
                continue;
            }
            visit_vector_instance(files, &mut visit);
        }
    }

    /// Whether a selected field needs the reader's fallback scan across
    /// other vector instances. Call after holding the ranges of
    /// [`Self::visit_vector_search_ranges_for`], so metadata opens remain local.
    ///
    /// # Errors
    /// The selected instance's flat vector files do not decode.
    pub fn vector_search_needs_fallback(
        &self,
        mut includes: impl FnMut(&str) -> bool,
    ) -> crate::Result<bool> {
        for info in &self.field_infos.fields {
            if info.vector_dimension == 0 || self.hides_index(info.number) || !includes(&info.name)
            {
                continue;
            }
            let Some((format, suffix)) = vector_format_attributes(info) else {
                // The held ranges already cover every instance for this field.
                continue;
            };
            let Some(files) = self
                .vectors
                .iter()
                .find(|files| matches_vector_format(files, format, suffix))
            else {
                return Ok(true);
            };
            if self.open_flat_vectors(files)?.field(info.number).is_none() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// One instance's flat vectors, each field's similarity taken from this
    /// segment's `FieldInfos` where its `.vemf` records none.
    pub(super) fn open_flat_vectors<'s>(
        &'s self,
        f: &'s CodecFiles,
    ) -> crate::Result<lucene_codecs::vectors::FlatVectorsReader<'s>> {
        if let Some(flat) = f.flat_reader.get() {
            return Ok(flat.attach(&f.data));
        }
        // A failed open is not kept: the next read tries again.
        let mut flat = lucene_codecs::vectors::FlatVectorsReader::open(
            &f.meta,
            &f.data,
            &self.segment_id,
            &f.suffix,
        )?;
        flat.resolve_similarities_from(&self.field_infos.fields)?;
        Ok(f.flat_reader
            .get_or_init(|| flat.detached())
            .attach(&f.data))
    }

    /// `f`'s HNSW graph reader, opened once; `None` without a graph.
    pub(super) fn graph_reader<'s>(
        &self,
        f: &'s CodecFiles,
    ) -> crate::Result<Option<&'s lucene_codecs::hnsw_vectors::HnswVectorsReader<'static>>> {
        if let Some(graph) = f.graph_reader.get() {
            return Ok(graph.as_ref());
        }
        let graph = match (&f.graph_meta, &f.index) {
            (Some(meta), Some(index)) => Some(
                lucene_codecs::hnsw_vectors::HnswVectorsReader::open(
                    meta,
                    index,
                    &self.segment_id,
                    &f.suffix,
                )?
                .detached(),
            ),
            _ => None,
        };
        Ok(f.graph_reader.get_or_init(|| graph).as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lucene_codecs::field_infos::{FieldInfo, VectorEncoding, VectorSimilarityFunction};
    use lucene_codecs::per_field_knn_vectors::KnnVectorsFormat;
    use lucene_index::index_writer::{DocumentVector, ExplicitDocument, IndexWriter};
    use lucene_index::segment_info::LuceneVersion;
    use lucene_store::FsDirectory;
    use lucene_util::test_support::TempDir;

    #[test]
    fn stale_vector_suffix_keeps_the_fallback_instance_reachable() {
        let tmp = TempDir::new("ann-prefetch-fallback");
        let dir = FsDirectory::open(&tmp);
        let mut writer = IndexWriter::open(
            &dir,
            Vec::new(),
            "Lucene104",
            LuceneVersion {
                major: 10,
                minor: 5,
                bugfix: 0,
            },
        )
        .unwrap();
        writer.enable_explicit_documents().unwrap();
        writer
            .register_field(FieldInfo::new("v", 0).with_vectors(
                3,
                VectorEncoding::Float32,
                VectorSimilarityFunction::Euclidean,
            ))
            .unwrap();
        writer.set_knn_vectors_format_for_field("v", KnnVectorsFormat::hnsw(16, 100).unwrap());
        writer
            .add_explicit_documents_with_vectors(
                None,
                vec![ExplicitDocument::default()],
                vec![vec![DocumentVector::float32("v", vec![0.1, 0.2, 0.3])]],
            )
            .unwrap();
        writer.commit().unwrap();
        writer.close().unwrap();
        let reader = DirectoryReader::open(&dir).unwrap();
        let mut segment = reader.segment_readers()[0].clone();
        let field = Arc::make_mut(&mut segment.field_infos)
            .fields
            .iter_mut()
            .find(|field| field.name == "v")
            .unwrap();
        let number = field.number;
        let suffix = field
            .attributes
            .iter_mut()
            .find(|(key, _)| key == "PerFieldKnnVectorsFormat.suffix")
            .unwrap();
        suffix.1 = "42".to_owned();

        segment.visit_vector_search_ranges_for(|name| name == "v", |_| panic!("missing instance"));
        assert!(segment
            .vector_search_needs_fallback(|name| name == "v")
            .unwrap());
        let mut has_fallback_ranges = false;
        segment.visit_vector_search_ranges(|_| has_fallback_ranges = true);
        assert!(has_fallback_ranges);
        assert!(segment.knn_vectors_for(number).unwrap().is_some());
    }
}
