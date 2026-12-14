#![forbid(unsafe_code)]
//! Local model inference for the plugin's port of OpenSearch ml-commons.
//!
//! ml-commons runs a deployed local model through DJL: a Hugging Face
//! tokenizer, an ONNX Runtime session, then pooling and normalization done
//! on DJL arrays. This crate does the same steps natively, with the same
//! tokenizer library and the same runtime, so a model zip registered on a
//! stock cluster gives the same vectors here.
//!
//! - [`runtime`] loads the ONNX Runtime shared library once per process.
//! - [`tokenizer`] builds the tokenizer the way DJL's `HuggingFaceTokenizer`
//!   configures it (truncation, padding).
//! - [`text_embedding`] is the `TEXT_EMBEDDING` function: one text at a time,
//!   as ml-commons' `TextEmbeddingModel` runs it, pooled by
//!   [`text_embedding::Pooling`].
//! - [`sparse_encoding`] (`SPARSE_ENCODING`) reads a model's vocabulary
//!   weights back as token weights; [`sparse_tokenize`] (`SPARSE_TOKENIZE`)
//!   weighs a text's tokens without a network.
//! - [`text_similarity`] (`TEXT_SIMILARITY`) scores a query against a
//!   document with a cross-encoder.
//! - `QUESTION_ANSWERING` selects an answer span with [`extractive`] or
//!   highlights relevant sentences with [`question_answering`].
//! - [`hf_analyzer`] is ml-commons' `bert-uncased` analyzer: a tokenizer
//!   read as a token stream with idf weights.
//! - [`onnx`] is the session the model functions share; [`torchscript`] is
//!   how they run TorchScript models, over a runtime the caller provides.

pub mod extractive;
pub mod hf_analyzer;
pub mod onnx;
pub mod question_answering;
pub mod remote;
pub mod runtime;
pub mod sparse_encoding;
pub mod sparse_tokenize;
pub mod text_embedding;
pub mod text_similarity;
pub mod tokenizer;
pub mod torchscript;

/// A failure loading or running a model.
#[derive(Debug, thiserror::Error)]
pub enum MlError {
    /// A runtime library (ONNX Runtime, libtorch) could not be loaded, or
    /// was not loaded yet.
    #[error("runtime: {0}")]
    Runtime(String),
    /// The tokenizer file could not be parsed, or a text could not be encoded.
    #[error("tokenizer: {0}")]
    Tokenizer(String),
    /// The model file was refused, or running it failed.
    #[error("model: {0}")]
    Model(String),
    /// A configuration value the model cannot use.
    #[error("{0}")]
    InvalidArgument(String),
}

/// This crate's result type.
pub type Result<T> = std::result::Result<T, MlError>;
