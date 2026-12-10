//! The disk HNSW and Faiss instances' files of a segment and their readers, moved out of `directory_reader` unchanged.

use super::*;
use std::sync::Mutex;

#[derive(Debug)]
pub(super) enum DiskInput {
    Eager(Arc<Input>),
    Deferred(lucene_store::DeferredLocalInput),
}

impl DiskInput {
    /// An input available without staging any files.
    pub(super) fn eager(&self) -> Option<&Input> {
        match self {
            Self::Eager(input) => Some(input),
            Self::Deferred(_) => None,
        }
    }

    fn load(&self) -> Result<Arc<Input>> {
        match self {
            Self::Eager(input) => Ok(input.clone()),
            Self::Deferred(loader) => Ok(Arc::new(loader.load()?)),
        }
    }
}

pub(super) fn open_disk_input(
    dir: &dyn Directory,
    compound: Option<&CompoundArchive>,
    files: &[String],
    ext: &str,
) -> Result<Option<DiskInput>> {
    // A compound archive may already have been opened as a whole local input.
    // Use its ordinary member slices instead of staging a second copy.
    if compound.is_none() {
        if let Some(name) = find_file_ending(files, ext) {
            if let Some(loader) = dir.defer_local(&name, None)? {
                return Ok(Some(DiskInput::Deferred(loader)));
            }
        }
    }
    Ok(open_segment_file(dir, compound, files, ext)?.map(DiskInput::Eager))
}

/// A disk HNSW instance's `.dhm`, `.dhc` and `.dhn`, and the reader over
/// them, opened on first search and shared by every search after it.
#[derive(Debug)]
pub(super) struct DiskHnswFiles {
    pub(super) meta: Arc<Input>,
    pub(super) codes: DiskInput,
    pub(super) nodes: DiskInput,
    opened: OnceLock<OpenedDiskHnsw>,
    opening: Mutex<()>,
}

#[derive(Debug)]
struct OpenedDiskHnsw {
    codes: Arc<Input>,
    nodes: Arc<Input>,
    reader: Arc<lucene_disk_hnsw::DiskHnswReader>,
}

impl DiskHnswFiles {
    pub(super) fn new(meta: Arc<Input>, codes: DiskInput, nodes: DiskInput) -> Self {
        Self {
            meta,
            codes,
            nodes,
            opened: OnceLock::new(),
            opening: Mutex::new(()),
        }
    }

    fn load_graph(&self) -> Result<(Arc<Input>, Arc<Input>)> {
        if let (DiskInput::Deferred(codes), DiskInput::Deferred(nodes)) = (&self.codes, &self.nodes)
        {
            let (codes, nodes) = codes.load_pair(nodes)?;
            return Ok((Arc::new(codes), Arc::new(nodes)));
        }
        Ok((self.codes.load()?, self.nodes.load()?))
    }

    fn reader(
        &self,
        segment_id: &[u8; ID_LENGTH],
        suffix: &str,
    ) -> crate::Result<Arc<lucene_disk_hnsw::DiskHnswReader>> {
        if let Some(opened) = self.opened.get() {
            return Ok(opened.reader.clone());
        }
        let _opening = self
            .opening
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(opened) = self.opened.get() {
            return Ok(opened.reader.clone());
        }
        let open = if self.codes.eager().is_none() && self.nodes.eager().is_none() {
            lucene_index::disk_hnsw_vectors::open_local
        } else {
            lucene_index::disk_hnsw_vectors::open
        };
        let (codes, nodes) = self.load_graph()?;
        let reader = Arc::new(open(
            &self.meta,
            codes.clone(),
            nodes.clone(),
            segment_id,
            suffix,
        )?);
        Ok(self
            .opened
            .get_or_init(|| OpenedDiskHnsw {
                codes,
                nodes,
                reader,
            })
            .reader
            .clone())
    }

    pub(super) fn check_integrity(&self) -> Result<()> {
        let _opening = self
            .opening
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (codes, nodes) = match self.opened.get() {
            Some(opened) => (opened.codes.clone(), opened.nodes.clone()),
            None => self.load_graph()?,
        };
        for input in [self.meta.clone(), codes, nodes] {
            let end = input
                .len()
                .saturating_sub(lucene_store::codec_util::FOOTER_LENGTH);
            lucene_store::codec_util::check_whole_file_footer(&input, end)?;
        }
        Ok(())
    }
}

/// A Faiss instance's `.faissm` and `.faissd`, or the stock k-NN plugin's per-field `.faiss` files,
/// and the reader over them, opened on first search and shared by every search after it.
#[derive(Debug)]
pub(super) struct FaissFiles {
    /// The sandbox format's metadata and data files.
    pub(super) sandbox: Option<(Arc<Input>, Arc<Input>)>,
    /// `(field name, file)` of each `<segment>_<version>_<field>.faiss[c]` file stock wrote.
    pub(super) stock: Vec<(String, Arc<Input>)>,
    pub(super) reader: OnceLock<Arc<lucene_index::faiss_vectors::FaissReader>>,
}

impl FaissFiles {
    /// Every file, for integrity checks and prefetch.
    pub(super) fn inputs(&self) -> impl Iterator<Item = &Arc<Input>> {
        self.sandbox
            .iter()
            .flat_map(|(meta, data)| [meta, data])
            .chain(self.stock.iter().map(|(_, file)| file))
    }
}

/// The field a stock k-NN index file belongs to: `file` is `<segment>_<version>_<field>.faiss` or
/// `.faissc` (the compound-segment variant).
pub(super) fn stock_field_name<'a>(file: &'a str, segment_name: &str) -> Option<&'a str> {
    let rest = file.strip_prefix(segment_name)?.strip_prefix('_')?;
    let (version, rest) = rest.split_once('_')?;
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.strip_suffix(".faissc")
        .or_else(|| rest.strip_suffix(".faiss"))
        .filter(|name| !name.is_empty())
}

impl SegmentReader {
    /// The disk HNSW layout of the instance field `field_number` was
    /// written with (`DiskHnswVectorsFormat`), opened once per segment;
    /// `None` when that instance has none or holds no layout for the field
    /// (a byte field, or a segment too small for a graph).
    ///
    /// # Errors
    /// Disk HNSW files that do not decode.
    pub fn disk_hnsw_for(
        &self,
        field_number: i32,
    ) -> crate::Result<Option<Arc<lucene_disk_hnsw::DiskHnswReader>>> {
        if self.hides_index(field_number) {
            return Ok(None);
        }
        let named = self.vectors_instance_of(field_number);
        for f in self
            .vectors
            .iter()
            .filter(|f| named.as_deref().is_none_or(|n| n == f.suffix))
        {
            let Some(disk) = &f.disk_hnsw else {
                continue;
            };
            let reader = disk.reader(&self.segment_id, &f.suffix)?;
            if reader.field(field_number).is_some() {
                return Ok(Some(reader));
            }
        }
        Ok(None)
    }

    /// The Faiss indexes of the instance field `field_number` was written
    /// with (`FaissEngineVectorsFormat`), opened once per segment; `None`
    /// when that instance has none or holds no index for the field (a byte
    /// field, or a segment too small for an index).
    ///
    /// # Errors
    /// Faiss files that do not decode.
    pub fn faiss_for(
        &self,
        field_number: i32,
    ) -> crate::Result<Option<Arc<lucene_index::faiss_vectors::FaissReader>>> {
        if self.hides_index(field_number) {
            return Ok(None);
        }
        let named = self.vectors_instance_of(field_number);
        for f in self
            .vectors
            .iter()
            .filter(|f| named.as_deref().is_none_or(|n| n == f.suffix))
        {
            let Some(faiss) = &f.faiss else {
                continue;
            };
            let reader = match faiss.reader.get() {
                Some(reader) => reader.clone(),
                // A failed open is not kept: the next search tries again.
                None => {
                    let infos = &self.field_infos.fields;
                    let similarity = |number: i32| {
                        infos
                            .iter()
                            .find(|i| i.number == number)
                            .map(|i| i.vector_similarity_function)
                    };
                    let opened = match &faiss.sandbox {
                        Some((meta, data)) => lucene_index::faiss_vectors::FaissReader::open(
                            meta,
                            data,
                            &self.segment_id,
                            &f.suffix,
                            &similarity,
                        )?,
                        None => {
                            let numbered: Vec<(i32, &[u8])> = faiss
                                .stock
                                .iter()
                                .filter_map(|(name, file)| {
                                    let number = infos.iter().find(|i| &i.name == name)?.number;
                                    Some((number, &file[..]))
                                })
                                .collect();
                            lucene_index::faiss_vectors::FaissReader::from_stock_files(
                                &numbered,
                                &similarity,
                            )?
                        }
                    };
                    faiss.reader.get_or_init(|| Arc::new(opened)).clone()
                }
            };
            if reader.field(field_number).is_some() {
                return Ok(Some(reader));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod stock_name_tests {
    use super::stock_field_name;

    #[test]
    fn a_stock_index_file_names_its_field() {
        assert_eq!(stock_field_name("_0_165_v.faissc", "_0"), Some("v"));
        assert_eq!(
            stock_field_name("_1a_2_my_field.faiss", "_1a"),
            Some("my_field")
        );
        assert_eq!(stock_field_name("_0_165_v.faissm", "_0"), None);
        assert_eq!(
            stock_field_name("_0_NativeEngines990KnnVectorsFormat_0.vec", "_0"),
            None
        );
        assert_eq!(stock_field_name("_01_165_v.faiss", "_0"), None);
        assert_eq!(stock_field_name("_0_x_v.faiss", "_0"), None);
    }
}
