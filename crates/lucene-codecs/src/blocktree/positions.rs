use super::*;

impl FieldTerms {
    /// [`Self::postings_with_flags`] for a term this field's dictionary
    /// already found: no second seek.
    pub fn postings_for_with_flags(
        &self,
        term: &SeekedTerm,
        doc_in: Option<&DocInput<'_>>,
        flags: postings::PostingsFlags,
    ) -> Result<Postings> {
        if term.stats.doc_freq == 1 {
            return Ok(postings::singleton_postings(
                term.meta,
                term.stats.total_term_freq,
            )?);
        }
        let doc_in = doc_in.ok_or(Error::Unsupported(
            "postings() needs an opened .doc file for docFreq > 1 terms",
        ))?;
        Ok(doc_in.read_postings_with_flags(
            term.meta,
            term.stats.doc_freq,
            self.index_options,
            self.has_payloads,
            flags,
        )?)
    }

    /// `TermsEnum.postings(reuse, PostingsEnum.POSITIONS)`: a lazy cursor over
    /// `term`'s documents that decodes a document's positions only when
    /// [`postings::PositionsCursor::next_position`] asks for them, stepping
    /// over everyone else's. `Ok(None)` when the term is absent.
    ///
    /// Needs a field indexed with positions.
    pub fn lazy_positions<'d>(
        &self,
        term: &[u8],
        doc_in: &DocInput<'d>,
        pos_in: &postings::PosInput<'d>,
    ) -> Result<Option<postings::PositionsCursor<'d>>> {
        let Some(state) = self.seek_term_state(term)? else {
            return Ok(None);
        };
        self.lazy_positions_for(&state, doc_in, pos_in).map(Some)
    }

    /// Open positions from this field's previously resolved term state.
    /// The same field and segment must supply the state and both inputs.
    pub fn lazy_positions_for<'d>(
        &self,
        state: &SeekedTerm,
        doc_in: &DocInput<'d>,
        pos_in: &postings::PosInput<'d>,
    ) -> Result<postings::PositionsCursor<'d>> {
        let SeekedTerm { stats, meta } = *state;
        if !matches!(
            self.index_options,
            IndexOptions::DocsAndFreqsAndPositions
                | IndexOptions::DocsAndFreqsAndPositionsAndOffsets
        ) {
            return Err(Error::Postings(postings::Error::Unsupported(
                "lazy_positions needs a field indexed with positions",
            )));
        }
        let flags = postings::PostingsFlags::Freqs;
        let docs = if stats.doc_freq == 1 {
            doc_in.singleton_cursor(
                meta,
                stats.total_term_freq,
                self.index_options,
                self.has_payloads,
                flags,
            )?
        } else {
            doc_in.lazy_cursor_with_flags(
                meta,
                stats.doc_freq,
                self.index_options,
                self.has_payloads,
                flags,
            )?
        };
        Ok(postings::PositionsCursor::new(
            docs,
            pos_in,
            meta,
            stats.total_term_freq,
            self.index_options == IndexOptions::DocsAndFreqsAndPositionsAndOffsets,
            self.has_payloads,
        )?)
    }
}
