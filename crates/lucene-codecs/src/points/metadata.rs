//! Field counts and bounds from the Lucene90 points metadata file.

use lucene_store::codec_util;
use lucene_store::data_input::{DataInput, SliceInput};

use super::{
    read_field_meta, Error, PointsField, Result, META_CODEC_NAME, VERSION_CURRENT, VERSION_START,
};

/// Parses the field counts and packed bounds from a Lucene90 `.kdm` file.
///
/// The metadata header, field records and footer receive the same validation
/// as [`super::open_meta`]. `.kdi` and `.kdd` are needed to traverse the point tree.
///
/// # Errors
/// Returns a decode error if the metadata file is truncated, corrupt or for
/// another segment or suffix.
pub fn parse_meta(
    kdm: &[u8],
    segment_id: &[u8; codec_util::ID_LENGTH],
    segment_suffix: &str,
) -> Result<Vec<(i32, PointsField)>> {
    let mut meta_input = SliceInput::new(kdm);
    codec_util::check_index_header(
        &mut meta_input,
        META_CODEC_NAME,
        VERSION_START,
        VERSION_CURRENT,
        segment_id,
        segment_suffix,
    )?;

    let mut fields = Vec::new();
    loop {
        let field_number = meta_input.read_i32()?;
        if field_number == -1 {
            break;
        }
        if field_number < 0 {
            return Err(Error::IllegalFieldNumber(field_number));
        }
        fields.push((field_number, read_field_meta(&mut meta_input)?));
    }
    let _index_length = meta_input.read_i64()?;
    let _data_length = meta_input.read_i64()?;
    codec_util::check_footer(&mut meta_input, kdm.len())?;

    Ok(fields)
}
