#![cfg(test)]
//! Tests for error propagation through the terms dictionary adapter.

use super::*;

#[test]
fn preserves_error_causes_and_format_context() {
    use crate::blocktree::Error as ReadError;
    use crate::postings_writer::Error as WriteError;
    use crate::terms_dictionary::TermsDictionaryFormat;
    let fis = infos();
    let state = SegmentReadState {
        max_doc: 5,
        segment_id: &ID,
        segment_suffix: SUFFIX,
        field_infos: &fis,
    };
    assert!(matches!(
        DEFAULT_FORMAT.read(&[b"missing companion"], &state),
        Err(ReadError::Unsupported(_))
    ));

    let read_error = to_blocktree_error;
    let eof = || Error::Store(lucene_store::Error::Eof { offset: 7 });
    assert!(matches!(
        read_error(eof()),
        ReadError::Store(lucene_store::Error::Eof { offset: 7 })
    ));
    assert!(matches!(
        read_error(Error::Postings(
            crate::postings::Error::AbsoluteSingletonDelta
        )),
        ReadError::Postings(crate::postings::Error::AbsoluteSingletonDelta)
    ));
    assert!(
        matches!(read_error(Error::Unsupported("invalid encoding")), ReadError::ForeignDictionary{format,message} if format==BlockTreeOrdsPostingsFormat::NAME && message.contains("invalid encoding"))
    );

    assert!(matches!(
        to_writer_error(eof()),
        WriteError::Store(lucene_store::Error::Eof { offset: 7 })
    ));
    assert!(matches!(
        to_writer_error(Error::Write(WriteError::EmptyTerms)),
        WriteError::EmptyTerms
    ));
    assert!(
        matches!(to_writer_error(Error::Unsupported("invalid encoding")), WriteError::Dictionary(message) if message.contains("invalid encoding"))
    );
}
