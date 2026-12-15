//! Remote models for the plugin's ml-commons port: the connector work of a
//! predict call, over [`lucene_ml::remote`], and the credential encryption
//! ml-commons stores connectors with.
//!
//! The plugin opens a deployed remote model's connector behind a model
//! handle ([`ffi_ml_remote_open`], closed with
//! [`crate::ml::ffi_ml_model_close`]) and drives each call through
//! [`ffi_ml_remote_call_alloc`], a JSON request and answer:
//!
//! - `{"op":"split","action":A,"input":I}` answers `{"inputs":[I, ...]}`,
//!   the inputs one request each;
//! - `{"op":"prepare","action":A,"algorithm":F,"input":I,"parameters":{..},
//!   "script_output":S?,"amz_date":D}` answers
//!   `{"request":{"method","url","headers":[[k,v],..],"body"},"parameters":{..}}`,
//!   or `{"script":{"source","params"}}` when a pre-process script must run
//!   first (prepare again with its result as `script_output`), or
//!   `{"payload":B,"parameters":{..}}` for JVM input processors. Resume with
//!   `op=finish`, the processed body, parameters, action and signing time;
//! - `{"op":"parse","action":A,"parameters":{..},"body":B,"script_output":S?}`
//!   reads a successful response, with the `parameters` its `prepare`
//!   answered, into `{"output":[tensor, ..]}` (as `ModelTensor` writes
//!   them), a script or `{"response":S,"tensors":bool}` for output processors.
//!
//! - `{"op":"s3_failure","region":R,"bucket":B,"job":J,"body":S,"amz_date":T}`
//!   prepares a signed S3 PUT for a batch failure.
//!
//! - `{"op":"google_token_request","now":T,"key":K?}`, for a `google_cloud`
//!   connector, answers `{"token_uri","body"}` (a service-account assertion
//!   to post, form-encoded) or, for application default credentials without
//!   a key file `K` (a service account's `private_key`, `client_email`,
//!   `token_uri`, or an `authorized_user`'s refresh token),
//!   `{"adc":true,"scope"}`.
//!
//! An input `I` is `{"text_docs":[..]}`, `{"query_text":q,"text_docs":[..]}`
//! or `{"question":q,"context":c}` or `{"parameters":{..}}`. Answers are UTF-8 JSON in a buffer to free with
//! [`crate::ffm_bridge::ffi_jvm_free_bytes`].

use std::sync::Arc;

use lucene_ml::remote::connector::{Connector, Input, Parsed, Prepared, Script};
use lucene_ml::remote::esdk;
use lucene_ml::remote::google;
use lucene_ml::remote::json::Json;
use lucene_ml::MlError;

use crate::error::{guard, set_last_error, FfiStatus};
use crate::ffm_bridge::{clear_out, give};
use crate::ml::{model, models, wrong_kind, Model};
use crate::raw::str_from_raw;
use crate::registry::lock_recovering;

/// A failure with ml-commons' own message, unprefixed (the plugin shows it
/// as stock does, unlike local models' errors): a caller's mistake as
/// [`FfiStatus::InvalidArgument`], anything else as [`FfiStatus::Search`].
fn ml_failure(e: MlError) -> FfiStatus {
    let (status, why) = match e {
        MlError::InvalidArgument(m) => (FfiStatus::InvalidArgument, m),
        MlError::Model(m) | MlError::Runtime(m) | MlError::Tokenizer(m) => (FfiStatus::Search, m),
    };
    set_last_error(why);
    status
}

fn invalid(why: impl Into<String>) -> FfiStatus {
    set_last_error(why.into());
    FfiStatus::InvalidArgument
}

/// Writes a new base64 master key to `*out_ptr`/`*out_len`.
///
/// # Safety
/// `out_ptr` and `out_len` must be valid for one write each.
#[no_mangle]
pub unsafe extern "C" fn ffi_ml_master_key_alloc(
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    guard(|| {
        // SAFETY: caller contract.
        unsafe { clear_out(out_ptr, out_len) }?;
        let key = esdk::generate_master_key().map_err(ml_failure)?;
        // SAFETY: caller contract.
        unsafe { give(key.into_bytes(), out_ptr, out_len) };
        Ok(())
    })
}

/// Encrypts the credential value `plain` under the base64 master key `key`;
/// the stored (base64) value goes to `*out_ptr`/`*out_len`.
///
/// # Safety
/// Each pointer must be valid for its length; `out_ptr` and `out_len` for
/// one write each.
#[no_mangle]
pub unsafe extern "C" fn ffi_ml_credential_encrypt_alloc(
    key: *const u8,
    key_len: usize,
    plain: *const u8,
    plain_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    guard(|| {
        // SAFETY: caller contract.
        unsafe { clear_out(out_ptr, out_len) }?;
        // SAFETY: caller contract, for both.
        let (key, plain) = unsafe {
            (
                str_from_raw(key.cast(), key_len)?,
                str_from_raw(plain.cast(), plain_len)?,
            )
        };
        let stored = esdk::encrypt_credential(key, plain).map_err(ml_failure)?;
        // SAFETY: caller contract.
        unsafe { give(stored.into_bytes(), out_ptr, out_len) };
        Ok(())
    })
}

/// Decrypts the stored credential value `stored` under the base64 master key
/// `key`; the clear value goes to `*out_ptr`/`*out_len`.
///
/// # Safety
/// Each pointer must be valid for its length; `out_ptr` and `out_len` for
/// one write each.
#[no_mangle]
pub unsafe extern "C" fn ffi_ml_credential_decrypt_alloc(
    key: *const u8,
    key_len: usize,
    stored: *const u8,
    stored_len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    guard(|| {
        // SAFETY: caller contract.
        unsafe { clear_out(out_ptr, out_len) }?;
        // SAFETY: caller contract, for both.
        let (key, stored) = unsafe {
            (
                str_from_raw(key.cast(), key_len)?,
                str_from_raw(stored.cast(), stored_len)?,
            )
        };
        let plain = esdk::decrypt_credential(key, stored).map_err(ml_failure)?;
        // SAFETY: caller contract.
        unsafe { give(plain.into_bytes(), out_ptr, out_len) };
        Ok(())
    })
}

/// Opens the connector document `doc` (its `credential` values as stored,
/// decrypted here under the base64 master key `key`) as a remote model;
/// writes its handle to `*out_handle`.
///
/// # Safety
/// Each pointer must be valid for its length; `out_handle` for one write.
#[no_mangle]
pub unsafe extern "C" fn ffi_ml_remote_open(
    doc: *const u8,
    doc_len: usize,
    key: *const u8,
    key_len: usize,
    out_handle: *mut u64,
) -> i32 {
    guard(|| {
        if out_handle.is_null() {
            return Err(FfiStatus::NullPointer);
        }
        // SAFETY: caller contract, for both.
        let (doc, key) = unsafe {
            (
                str_from_raw(doc.cast(), doc_len)?,
                str_from_raw(key.cast(), key_len)?,
            )
        };
        let mut connector = Connector::from_json(doc).map_err(ml_failure)?;
        for value in connector.credential.values_mut() {
            *value = esdk::decrypt_credential(key, value).map_err(ml_failure)?;
        }
        let handle =
            lock_recovering(models()).insert_checked(Arc::new(Model::Remote(connector)))?;
        // SAFETY: caller contract.
        unsafe { *out_handle = handle };
        Ok(())
    })
}

/// Runs one step of a remote call (see the module doc) on the remote model
/// `handle`; the answer goes to `*out_ptr`/`*out_len`.
///
/// # Safety
/// `request` must be valid for `len` bytes; `out_ptr` and `out_len` for one
/// write each.
#[no_mangle]
pub unsafe extern "C" fn ffi_ml_remote_call_alloc(
    handle: u64,
    request: *const u8,
    len: usize,
    out_ptr: *mut *mut u8,
    out_len: *mut usize,
) -> i32 {
    guard(|| {
        // SAFETY: caller contract.
        unsafe { clear_out(out_ptr, out_len) }?;
        // SAFETY: caller contract.
        let request = unsafe { str_from_raw(request.cast(), len) }?;
        let model = model(handle)?;
        let Model::Remote(connector) = &*model else {
            return Err(wrong_kind("remote"));
        };
        let answer = call(connector, request)?;
        // SAFETY: caller contract.
        unsafe { give(answer.into_bytes(), out_ptr, out_len) };
        Ok(())
    })
}

fn request_json(r: &lucene_ml::remote::connector::Request) -> Result<Json, FfiStatus> {
    let body =
        String::from_utf8(r.body.clone()).map_err(|_| invalid("the request body is not UTF-8"))?;
    let headers = r
        .headers
        .iter()
        .map(|(k, v)| Json::Array(vec![Json::String(k.clone()), Json::String(v.clone())]))
        .collect();
    Ok(Json::Object(vec![
        ("method".into(), Json::String(r.method.clone())),
        ("url".into(), Json::String(r.url.clone())),
        ("headers".into(), Json::Array(headers)),
        ("body".into(), Json::String(body)),
    ]))
}

fn call(connector: &Connector, request: &str) -> Result<String, FfiStatus> {
    let req = Json::parse(request).ok_or_else(|| invalid("the remote call request is not JSON"))?;
    let text = |k: &str| match req.get(k) {
        Some(Json::String(s)) => Some(s.as_str()),
        _ => None,
    };
    let action = text("action").unwrap_or("predict");
    let answer = match text("op") {
        Some("s3_failure") => {
            let required = |k: &str| text(k).ok_or_else(|| invalid("missing batch failure field"));
            let request = lucene_ml::remote::sigv4::batch_failure(
                required("region")?,
                required("bucket")?,
                required("job")?,
                required("body")?,
                &connector.credential,
                required("amz_date")?,
            )
            .ok_or_else(|| invalid("invalid S3 destination or missing batch credentials"))?;
            request_json(&request)?
        }
        Some("split") => {
            let inputs = connector
                .split(action, input(req.get("input"))?)
                .map_err(ml_failure)?;
            Json::Object(vec![(
                "inputs".into(),
                Json::Array(inputs.iter().map(input_json).collect()),
            )])
        }
        Some("prepare" | "finish") => {
            let extra = params(req.get("parameters"));
            let date = text("amz_date").unwrap_or("");
            let prepared = if text("op") == Some("finish") {
                connector.finish_request(
                    action,
                    extra.into_iter().collect(),
                    text("body").map(str::to_owned),
                    date,
                )
            } else {
                connector.prepare(
                    action,
                    text("algorithm").unwrap_or("REMOTE"),
                    &input(req.get("input"))?,
                    &extra,
                    text("script_output"),
                    date,
                )
            }
            .map_err(ml_failure)?;
            let (first, parameters) = match prepared {
                Prepared::Script(s) => return Ok(script_json(&s).to_compact()),
                Prepared::Process {
                    payload,
                    parameters,
                } => (
                    ("payload".into(), payload.map_or(Json::Null, Json::String)),
                    parameters,
                ),
                Prepared::Call(c) => (("request".into(), request_json(&c.request)?), c.parameters),
            };
            let mut parameters: Vec<_> = parameters
                .into_iter()
                .map(|(k, v)| (k, v.map_or(Json::Null, Json::String)))
                .collect();
            parameters.sort_by(|a, b| a.0.cmp(&b.0));
            Json::Object(vec![first, ("parameters".into(), Json::Object(parameters))])
        }
        Some("parse") => {
            let parameters = params(req.get("parameters")).into_iter().collect();
            let call = lucene_ml::remote::connector::Call {
                request: lucene_ml::remote::connector::Request {
                    method: String::new(),
                    url: String::new(),
                    headers: Vec::new(),
                    body: Vec::new(),
                },
                parameters,
            };
            let body = text("body").unwrap_or("");
            match connector
                .parse(action, &call, body, text("script_output"))
                .map_err(ml_failure)?
            {
                Parsed::Script(s) => script_json(&s),
                Parsed::Process { response, tensors } => Json::Object(vec![
                    ("response".into(), Json::String(response)),
                    ("tensors".into(), Json::Bool(tensors)),
                ]),
                Parsed::Tensors(t) => Json::Object(vec![(
                    "output".into(),
                    Json::Array(t.iter().map(|t| t.to_json()).collect()),
                )]),
            }
        }
        Some("google_token_request") => google_token_request(connector, &req)?,
        _ => return Err(invalid("unknown remote call op")),
    };
    Ok(answer.to_compact())
}

/// A `google_cloud` connector's sign-in: `{"adc":true,"scope":S}` when it
/// uses application default credentials, else the token endpoint and the
/// form body to post there, signed at `now` (seconds since the epoch).
fn google_token_request(connector: &Connector, req: &Json) -> Result<Json, FfiStatus> {
    let scope = connector
        .parameters
        .get("scopes")
        .map_or(google::DEFAULT_SCOPE, String::as_str);
    let adc = connector
        .parameters
        .get("auth_mode")
        .is_some_and(|m| m.eq_ignore_ascii_case("adc"));
    // An application default credentials file's service account key, when
    // the plugin found one.
    let file = match req.get("key") {
        Some(Json::Object(m)) => Some(
            m.iter()
                .filter_map(|(k, v)| match v {
                    Json::String(s) => Some((k.clone(), s.clone())),
                    _ => None,
                })
                .collect::<std::collections::HashMap<_, _>>(),
        ),
        _ => None,
    };
    if adc && file.is_none() {
        return Ok(Json::Object(vec![
            ("adc".into(), Json::Bool(true)),
            ("scope".into(), Json::String(scope.into())),
        ]));
    }
    let source = file.as_ref().unwrap_or(&connector.credential);
    let get = |k: &str| source.get(k).map_or("", String::as_str);
    let token_uri = source
        .get("token_uri")
        .map_or(google::TOKEN_URI, String::as_str);
    if file.is_some() && get("type") == "authorized_user" {
        // A user's credentials (`gcloud auth application-default login`).
        let body =
            google::refresh_request(get("client_id"), get("client_secret"), get("refresh_token"));
        return Ok(Json::Object(vec![
            ("token_uri".into(), Json::String(token_uri.into())),
            ("body".into(), Json::String(body)),
        ]));
    }
    let now = req.get("now").and_then(Json::as_f64).unwrap_or(0.0) as u64;
    let body = google::token_request(
        get("private_key"),
        get("client_email"),
        token_uri,
        scope,
        now,
    )
    .map_err(ml_failure)?;
    google::validate_token_uri(token_uri).map_err(ml_failure)?;
    Ok(Json::Object(vec![
        ("token_uri".into(), Json::String(token_uri.into())),
        ("body".into(), Json::String(body)),
        (
            "client_email".into(),
            Json::String(get("client_email").into()),
        ),
    ]))
}

/// Parameters as the plugin sends them: a value that is not a string as its
/// JSON, as ml-commons' `getParameterMap` keeps it.
fn params(v: Option<&Json>) -> Vec<(String, Option<String>)> {
    match v {
        Some(Json::Object(m)) => m
            .iter()
            .map(|(k, v)| {
                let v = match v {
                    Json::Null => None,
                    Json::String(s) => Some(s.clone()),
                    other => Some(other.to_compact()),
                };
                (k.clone(), v)
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn input(v: Option<&Json>) -> Result<Input, FfiStatus> {
    let v = v.ok_or_else(|| invalid("the remote call has no input"))?;
    if let Some(p) = v.get("parameters") {
        return Ok(Input::Remote(params(Some(p))));
    }
    if let Some(Json::String(question)) = v.get("question") {
        let Some(Json::String(context)) = v.get("context") else {
            return Err(invalid("question answering requires context"));
        };
        return Ok(Input::QuestionAnswering {
            question: question.clone(),
            context: context.clone(),
        });
    }
    let docs: Vec<Option<String>> = match v.get("text_docs") {
        Some(Json::Array(a)) => a
            .iter()
            .map(|d| match d {
                Json::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    match v.get("query_text") {
        Some(Json::String(q)) => Ok(Input::TextSimilarity {
            query: q.clone(),
            docs: docs.into_iter().map(Option::unwrap_or_default).collect(),
        }),
        _ => Ok(Input::TextDocs(docs)),
    }
}

fn input_json(i: &Input) -> Json {
    let docs = |d: Vec<Json>| ("text_docs".to_string(), Json::Array(d));
    match i {
        Input::TextDocs(d) => Json::Object(vec![docs(
            d.iter()
                .map(|s| s.clone().map_or(Json::Null, Json::String))
                .collect(),
        )]),
        Input::TextSimilarity { query, docs: d } => Json::Object(vec![
            ("query_text".into(), Json::String(query.clone())),
            docs(d.iter().cloned().map(Json::String).collect()),
        ]),
        Input::QuestionAnswering { question, context } => Json::Object(vec![
            ("question".into(), Json::String(question.clone())),
            ("context".into(), Json::String(context.clone())),
        ]),
        Input::Remote(p) => Json::Object(vec![(
            "parameters".into(),
            Json::Object(
                p.iter()
                    .map(|(k, v)| (k.clone(), v.clone().map_or(Json::Null, Json::String)))
                    .collect(),
            ),
        )]),
    }
}

fn script_json(s: &Script) -> Json {
    Json::Object(vec![(
        "script".into(),
        Json::Object(vec![
            ("source".into(), Json::String(s.source.clone())),
            ("params".into(), Json::String(s.params.clone())),
        ]),
    )])
}

#[cfg(test)]
mod tests;
