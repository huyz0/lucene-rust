//! Standard extractive question answering, matching ML Commons' QuestionAnsweringTranslator.

use crate::onnx::{self, Feed, OnnxModel};
use crate::tokenizer;
use crate::torchscript::{Engine, TorchScript};
use crate::{MlError, Result};
use std::path::Path;
use tokenizers::Tokenizer;

const INPUTS: &[(&str, Feed)] = &[
    ("input_ids", Feed::Ids),
    ("attention_mask", Feed::AttentionMask),
];

/// A model with separate start and end logits. Tokens belong to one request,
/// so two predictions can never reconstruct answers from each other's text.
pub struct ExtractiveModel {
    tokenizer: Tokenizer,
    engine: Engine,
}

impl ExtractiveModel {
    /// Load an ONNX model after initializing the inference runtime.
    pub fn load(model: &Path, json: &[u8]) -> Result<Self> {
        let tokenizer = tokenizer::load(json)?;
        let model = OnnxModel::load(model)?;
        let feeds = onnx::feeds_by_name(model.input_names())?;
        Ok(Self {
            tokenizer,
            engine: Engine::Onnx(model, feeds),
        })
    }

    /// Use a TorchScript module taking the paired input IDs and attention mask.
    pub fn torchscript(module: Box<dyn TorchScript>, json: &[u8]) -> Result<Self> {
        Ok(Self {
            tokenizer: tokenizer::load(json)?,
            engine: Engine::Torch(module, INPUTS),
        })
    }

    /// Return the inclusive span between the first maxima of both output arrays.
    pub fn answer(&self, question: &str, context: &str) -> Result<String> {
        let encoding = self
            .tokenizer
            .encode((question, context), true)
            .map_err(|e| MlError::Tokenizer(e.to_string()))?;
        let outputs = self
            .engine
            .unbatched(&tokenizer::from_encoding(&encoding))?;
        let [start, end, ..] = outputs.as_slice() else {
            return Err(MlError::Model("expected start and end logits".into()));
        };
        span(encoding.get_tokens(), &start.tensor.data, &end.tensor.data)
    }
}

fn argmax(logits: &[f32]) -> Result<usize> {
    logits
        .iter()
        .enumerate()
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
        .map(|(index, _)| index)
        .ok_or_else(|| MlError::Model("empty answer logits".into()))
}

fn span(tokens: &[String], start: &[f32], end: &[f32]) -> Result<String> {
    let a = argmax(start)?;
    let b = argmax(end)?;
    let selected = tokens
        .get(a.min(b)..=a.max(b))
        .ok_or_else(|| MlError::Model("answer span exceeds token count".into()))?;
    // DJL HuggingFaceTokenizer.buildSentence preserves punctuation spacing and
    // special tokens. Only continuation markers preceded by a space disappear.
    Ok(selected
        .join(" ")
        .replace(" ##", "")
        .trim_matches(|c: char| c <= ' ')
        .to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torchscript::{
        tests::{out, Fake},
        Data,
    };

    #[test]
    fn reversed_and_tied_spans() {
        let tokens = ["q", "##foo", "##bar", ",", "[UNK]"].map(String::from);
        assert_eq!(
            span(&tokens, &[0., 0., 0., 1.], &[0., 1., 1.]).unwrap(),
            "##foobar ,"
        );
        assert_eq!(span(&tokens, &[1.], &[1.]).unwrap(), "q");
        assert!(span(&tokens, &[], &[1.]).is_err());
        assert!(span(&[], &[1.], &[1.]).is_err());
    }

    #[test]
    fn pair_with_two_outputs() {
        let json = std::fs::read("../../fixtures/ml/tokenizer.json").unwrap();
        let logits = |i| {
            out(
                "logits",
                0,
                &[1, 4],
                Data::F32((0..4).map(|j| if j == i { 1. } else { 0. }).collect()),
            )
        };
        let module = Box::new(Fake::new(vec![logits(3), logits(1)]));
        let model = ExtractiveModel::torchscript(module, &json).unwrap();
        assert_eq!(model.answer("q", "a b c").unwrap(), "a b c");
        assert_eq!(model.answer("q", "xxx y z").unwrap(), "xxx");
        assert!(model.answer("q", "x").is_err());
        let short =
            ExtractiveModel::torchscript(Box::new(Fake::new(vec![logits(0)])), &json).unwrap();
        assert!(short.answer("q", "x").is_err());
    }
}
