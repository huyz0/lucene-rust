//! `TermsEnum.seekExact(BytesRef)` on a positioned enum.

use super::{Result, TermsEnum};

impl TermsEnum<'_> {
    /// `TermsEnum.seekExact(BytesRef)`: positions on `target` if the field
    /// holds it. Unlike [`Self::try_seek_ceil`], a target outside the
    /// field's min and max term reads nothing, and the walk stops in the
    /// terms index once no block can hold the target, as Lucene's
    /// `SegmentTermsEnum.seekExact` does. A term a reader view hides
    /// ([`super::FieldTerms::term_hidden`]) is not found, as with
    /// [`super::FieldTerms::try_seek_exact`]. After `false` the enum is
    /// unpositioned: [`Self::term`] reads `None`.
    ///
    /// # Errors
    ///
    /// A terms block that does not decode.
    pub fn try_seek_exact(&mut self, target: &[u8]) -> Result<bool> {
        if self.field.term_hidden(target) {
            self.st.on_term = false;
            return Ok(false);
        }
        self.ste().seek_exact(target)
    }
}
