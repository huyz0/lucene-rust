#![cfg(test)]
//! Tests for error propagation through the terms dictionary adapter.
#![allow(clippy::arithmetic_side_effects)]

use super::*;

#[test]
fn preserves_format_and_postings_failures() {
    use crate::blocktree::Error as ReadError;
    use crate::terms_dictionary::TermsDictionaryFormat;
    use lucene_store::codec_util::{index_header_length, write_footer, FOOTER_LENGTH};
    let corpus = Corpus::new();
    let suffix = "FST50_0";
    let state = corpus.read_state(suffix);
    let read = |files: &[&[u8]]| TermsDictionaryFormat::read(&FstPostingsFormat, files, &state);
    assert!(matches!(read(&[]), Err(ReadError::Unsupported(_))));
    assert!(matches!(read(&[b"short"]), Err(ReadError::Store(_))));

    // Recompute the checksum so the reader reaches the block-size check.
    let mut tfp = FstPostingsFormat
        .write(&corpus.inputs(), &[], &corpus.write_state(suffix))
        .unwrap()
        .tfp;
    let offset = index_header_length(fst_terms::TERMS_CODEC_NAME, suffix)
        + index_header_length(POSTINGS_TERMS_CODEC, suffix);
    tfp[offset] = 1;
    tfp.truncate(tfp.len() - FOOTER_LENGTH);
    write_footer(&mut tfp);
    assert!(
        matches!(read(&[&tfp]),Err(ReadError::ForeignDictionary{format,message}) if format==FstPostingsFormat::NAME && message.contains("BLOCK_SIZE"))
    );

    let terms: [&dyn postings_writer::TermSource; 2] = [&corpus.built[1][1], &corpus.built[1][0]];
    let input = FieldPostingsInput {
        field_number: 1,
        index_options: IndexOptions::DocsAndFreqs,
        doc_count: MAX_DOC,
        has_payloads: false,
        terms: &terms,
    };
    assert!(matches!(
        TermsDictionaryFormat::write(
            &FstPostingsFormat,
            &[input],
            &[],
            &postings_writer::WriteOptions::default(),
            &corpus.write_state(suffix)
        ),
        Err(postings_writer::Error::TermsNotSorted(1))
    ));
}

#[test]
fn surfaces_invalid_absolute_postings_metadata() {
    use crate::fst::InputType;
    use crate::fst_compiler::FstCompilerBuilder;
    use crate::terms_dictionary::TermsDictionaryFormat;
    use lucene_store::{codec_util, data_output::DataOutput};

    // Metadata in this dictionary is absolute, so a delta from a
    // previous singleton is invalid even for a one-document term.
    type Outputs = FstTermOutputs<false>;
    let mut compiler = FstCompilerBuilder::new(InputType::Byte1).build::<Outputs>();
    compiler
        .add_bytes(
            b"a",
            TermData {
                bytes: Some(vec![1]),
                doc_freq: 1,
                total_term_freq: 1,
            },
        )
        .unwrap();
    let dict = compiler.compile().unwrap().save::<Outputs>();

    let corpus = Corpus::new();
    let suffix = "FST50_0";
    let mut tfp = Vec::new();
    codec_util::write_index_header(
        &mut tfp,
        TERMS_CODEC_NAME,
        TERMS_VERSION_CURRENT,
        &ID,
        suffix,
    );
    postings_writer::write_postings_terms_header(&mut tfp, &ID, suffix);
    let start = tfp.len() as i64;
    tfp.write_vint(1); // one field
    tfp.write_vint(0); // DOCS
    tfp.write_vlong(1); // one term
    tfp.write_vlong(1); // sumDocFreq
    tfp.write_vint(1); // docCount
    tfp.extend_from_slice(&dict);
    tfp.write_i64(start);
    codec_util::write_footer(&mut tfp);
    assert!(matches!(
        TermsDictionaryFormat::read(&FstPostingsFormat, &[&tfp], &corpus.read_state(suffix)),
        Err(crate::blocktree::Error::Postings(
            crate::postings::Error::AbsoluteSingletonDelta
        ))
    ));
}
