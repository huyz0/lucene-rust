//! Segment doc-values producers and their per-field accessors.

use super::*;

impl SegmentReader {
    /// The segment's parsed `.dvm`, or `None` if it has no doc-values files
    /// at all. Each entry (`NumericEntry`/`BinaryEntry`/`SortedEntry`/etc.)
    /// already self-describes dense vs. sparse (`IndexedDISI`-backed); feed
    /// it and [`Self::doc_values_data`] straight into the existing
    /// `lucene_codecs::doc_values::{numeric_value, binary_value, sorted_ord,
    /// sorted_numeric_values}` readers, unchanged. A SimpleText segment's is
    /// the binary form [`DirectoryReader::open_segments`] builds, `None`
    /// before.
    pub fn doc_values_meta(&self) -> Option<&DocValuesMeta> {
        if let Some(core) = &self.simpletext {
            return core.search.built_doc_values().map(|form| &form.meta);
        }
        self.dv_meta.as_deref()
    }

    /// The segment's `.dvd`, or `None` if it has no doc-values files at all.
    pub fn doc_values_data(&self) -> Option<&[u8]> {
        if let Some(core) = &self.simpletext {
            return core.search.built_doc_values().map(|form| &*form.data);
        }
        // Two derefs: `Option<Arc<Input>>` -> `&Arc<Input>` -> `&[u8]`.
        self.dv_data.as_ref().map(|d| &***d)
    }

    /// Keyword field `field`'s values as they arrived, for a segment of
    /// buffered documents whose doc values are kept as columns: read in
    /// place, with no doc values encoded. `None` for any other segment.
    pub fn keyword_run(
        &self,
        field: &str,
    ) -> Option<lucene_index::concurrent_writer::KeywordRun<'_>> {
        let lazy = self.lazy_doc_values.as_ref()?;
        let info = self.field_infos.fields.iter().find(|f| f.name == field)?;
        if self.is_masked(info.number) {
            // The run is the field's values as they arrived: the masked field shows none of them.
            return None;
        }
        lazy.source.keyword_run(info.number)
    }

    /// The `(meta, data)` pair holding **`field_number`'s current column**:
    /// `SegmentDocValuesProducer.dvProducersByField`. A field that has taken a
    /// doc-values update is served from the generation its newest `FieldInfo`
    /// names; every other field falls through to the base `.dvm`/`.dvd`.
    ///
    /// [`Self::doc_values_meta`]/[`Self::doc_values_data`] are the *base* pair
    /// and stay that way: a caller that has not been taught about generations
    /// keeps working for un-updated fields rather than silently reading a
    /// column that has been superseded for one field and not another.
    ///
    /// A masked field ([`Self::with_security_view`]) answers metadata whose terms dictionary and
    /// binary entries carry the field's mask ([`lucene_codecs::value_mask`]): the readers that
    /// open them show masked values, which is what makes this the one door a masked value goes
    /// out of.
    pub fn doc_values_for_field(&self, field_number: i32) -> Option<(&DocValuesMeta, &[u8])> {
        let (meta, data) = self.stored_doc_values_for_field(field_number)?;
        match self.masked.as_deref().and_then(|m| m.get(&field_number)) {
            None => Some((meta, data)),
            Some(field) => {
                let shown = field
                    .meta
                    .get_or_init(|| Arc::new(masked_meta(meta, field_number, &field.mask)));
                Some((&**shown, data))
            }
        }
    }

    /// [`Self::doc_values_for_field`] as stored, whatever the mask. Private: only the masking
    /// door above reads it.
    fn stored_doc_values_for_field(&self, field_number: i32) -> Option<(&DocValuesMeta, &[u8])> {
        if self.is_hidden(field_number) {
            return None;
        }
        if let Some(core) = &self.simpletext {
            return core
                .search
                .built_doc_values()
                .map(|form| (&form.meta, &*form.data));
        }
        self.doc_values_input_for_field(field_number)
            .map(|(meta, data)| (meta, &***data))
    }

    pub(crate) fn physical_doc_values_input_for_field(
        &self,
        field_number: i32,
    ) -> Option<(&DocValuesMeta, &Arc<Input>)> {
        if self.simpletext.is_some() || self.lazy_doc_values.is_some() {
            return None;
        }
        self.doc_values_input_for_field(field_number)
    }

    // The caller must obtain its entry through the mask-aware accessor.
    pub(crate) fn doc_values_input_for_field(
        &self,
        field_number: i32,
    ) -> Option<(&DocValuesMeta, &Arc<Input>)> {
        if self.is_hidden(field_number) {
            return None;
        }
        if let Some(lazy) = &self.lazy_doc_values {
            let gen = self.lazy_field(lazy, field_number)?;
            return Some((&*gen.meta, &gen.data));
        }
        if let Some(gen) = self
            .dv_generations
            .iter()
            .find(|g| g.field_number == field_number)
        {
            return Some((&gen.meta, &gen.data));
        }
        match (self.dv_meta.as_deref(), self.dv_data.as_ref()) {
            (Some(meta), Some(data)) => Some((meta, data)),
            _ => None,
        }
    }

    /// This segment with its doc values taken from `source`, each field's
    /// encoded when it is first read: a realtime segment written without
    /// them, which most searches read a field or two of.
    pub fn with_lazy_doc_values(
        mut self,
        source: lucene_index::index_writer::LazyDocValues,
    ) -> Self {
        let built = source.fields().map(|n| (n, OnceLock::new())).collect();
        self.lazy_doc_values = Some(Arc::new(LazyDocValues { source, built }));
        self
    }

    /// This segment with every field's doc values encoded now, their source
    /// let go: for a reader kept for later searches of just those fields.
    ///
    /// # Errors
    /// For values that do not encode, which only a bug makes.
    pub fn with_doc_values_encoded(mut self) -> crate::Result<Self> {
        let Some(lazy) = self.lazy_doc_values.take() else {
            return Ok(self);
        };
        for field in lazy.source.fields() {
            let encoded = self.encode_lazy(&lazy.source, field).ok_or_else(|| {
                crate::Error::IllegalArgument(format!("field {field}'s doc values do not encode"))
            })?;
            self.dv_generations.push(encoded);
        }
        Ok(self)
    }

    /// Bytes of the doc values [`Self::with_doc_values_encoded`] encoded.
    pub fn encoded_doc_values_bytes(&self) -> usize {
        let each = self.dv_generations.iter().map(|g| g.data.len());
        each.fold(0, usize::saturating_add)
    }

    /// Field `field_number` of `lazy`, encoded on its first use.
    fn lazy_field<'a>(
        &self,
        lazy: &'a LazyDocValues,
        field_number: i32,
    ) -> Option<&'a DocValuesGeneration> {
        let (_, built) = lazy.built.iter().find(|(n, _)| *n == field_number)?;
        built
            .get_or_init(|| self.encode_lazy(&lazy.source, field_number))
            .as_ref()
    }

    /// Field `field_number` as encoded in memory, when that has a skip index.
    fn encoded_with_skip_index(&self, field_number: i32) -> Option<&DocValuesGeneration> {
        let gen = match &self.lazy_doc_values {
            // Only for a field with one: this encodes the field.
            Some(lazy) => {
                let mut fields = self.field_infos.fields.iter();
                fields.find(|f| {
                    f.number == field_number
                        && f.doc_values_skip_index_type
                            != lucene_codecs::field_infos::DocValuesSkipIndexType::None
                })?;
                self.lazy_field(lazy, field_number)
            }
            None => {
                let mut encoded = self.dv_generations.iter();
                encoded.find(|g| g.field_number == field_number)
            }
        };
        gen.filter(|g| g.skip.is_some())
    }

    /// Field `field_number`'s doc values from `source`, `None` when it has
    /// none. The writer gives a source only when every field's column
    /// encodes as a written segment's would and no codec checks them, so the
    /// in-memory encode and its parse fail only on a bug, which a debug
    /// build stops at.
    fn encode_lazy(
        &self,
        source: &lucene_index::index_writer::LazyDocValues,
        field_number: i32,
    ) -> Option<DocValuesGeneration> {
        let encoded = source.encode(field_number, &self.segment_id);
        debug_assert!(encoded.is_ok(), "encoding buffered doc values: {encoded:?}");
        let encoded = encoded.ok()??;
        let field = self
            .field_infos
            .fields
            .iter()
            .find(|f| f.number == field_number)?;
        let only = FieldInfos {
            fields: vec![field.clone()],
        };
        let parsed = doc_values::parse_meta(
            &encoded.dvm,
            &self.segment_id,
            &encoded.segment_suffix,
            &only,
        );
        debug_assert!(parsed.is_ok(), "parsing buffered doc values: {parsed:?}");
        let (_, mut meta) = parsed.ok()?;
        if let Some(dvp) = encoded.dvp {
            meta.attach_disi(doc_values::DisiBytes::from_input(Arc::new(Input::Owned(
                dvp,
            ))));
        }
        let skip = meta.skipper_meta(field_number).map(|skipper| {
            let suffix = &encoded.segment_suffix;
            doc_values::parse_skip_index(&encoded.dvs, &self.segment_id, suffix, skipper)
        });
        debug_assert!(
            !matches!(skip, Some(Err(_))),
            "a buffered skip index: {skip:?}"
        );
        let skip = skip.transpose().ok()?;
        Some(DocValuesGeneration {
            field_number,
            meta: Arc::new(meta),
            data: Arc::new(Input::Owned(encoded.dvd)),
            skip,
        })
    }

    /// `DocValuesSkipper.docCount()` of the field's skip index, read from the
    /// `.dvm` alone.
    pub(crate) fn skipper_doc_count(&self, field_number: i32) -> Option<i32> {
        if self.is_masked(field_number) {
            return None;
        }
        // A field encoded in memory has a `.dvm` of its own.
        let meta = match self.encoded_with_skip_index(field_number) {
            Some(gen) => Some(&*gen.meta),
            None => self.doc_values_meta(),
        };
        let skipper = meta?.skipper_meta(field_number)?;
        Some(skipper.doc_count)
    }

    /// `LeafReader.getDocValuesSkipper(field)`'s index: the field's
    /// doc-values skip index (`.dvs`), `None` when it has none. Parsed for
    /// every field on first use. A field whose doc values were updated
    /// (served from a generation) reports none.
    pub fn doc_values_skip_index(
        &self,
        field_number: i32,
    ) -> crate::Result<Option<&doc_values::DocValuesSkipIndex>> {
        if self.hides_index(field_number) {
            return Ok(None);
        }
        if self
            .field_infos
            .fields
            .iter()
            .any(|f| f.number == field_number && f.doc_values_gen != -1)
        {
            return Ok(None);
        }
        if let Some(gen) = self.encoded_with_skip_index(field_number) {
            return Ok(gen.skip.as_ref());
        }
        if let Some(map) = self.skip_indexes.get() {
            return Ok(map.get(&field_number));
        }
        // SimpleText segments read the skip index of their binary doc-values
        // form; every other segment reads its own `.dvs` files.
        // `PerFieldDocValuesFormat`: each format instance's `.dvm` locates
        // its own fields' skip indexes in its own `.dvs`.
        let form = self
            .simpletext
            .as_ref()
            .and_then(|core| core.search.built_doc_values());
        let sources: Vec<(&[u8], &str, &DocValuesMeta)> = match form {
            Some(form) => vec![(&form.skip[..], "", &form.meta)],
            None if self.simpletext.is_some() => return Ok(None),
            None => self
                .dvs
                .iter()
                .map(|(dvs, suffix, meta)| (&dvs[..], suffix.as_str(), &**meta))
                .collect(),
        };
        if sources.is_empty() {
            return Ok(None);
        }
        let mut map = HashMap::new();
        for (dvs, suffix, meta) in sources {
            for field in &self.field_infos.fields {
                if let Some(skipper) = meta.skipper_meta(field.number) {
                    let index =
                        doc_values::parse_skip_index(dvs, &self.segment_id, suffix, skipper)?;
                    map.insert(field.number, index);
                }
            }
        }
        // A race loses nothing: both parsed the same bytes.
        let _ = self.skip_indexes.set(map);
        Ok(self.skip_indexes.get().and_then(|m| m.get(&field_number)))
    }
}
