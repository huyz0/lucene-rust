# ml-commons remote connectors

A remote model runs outside the OpenSearch process. Its connector describes
how to send a prediction request and interpret the response. To run a model-backed search, follow the connector from its definition to the prediction request below. The [ML Commons ledger](parity/ml-commons.md)
tracks the corresponding comparisons with stock.

## Splitting online embedding requests

Set `input_docs_processed_step_size` in the connector parameters to send
text documents in chunks. The step must fit a positive signed 32-bit integer.
Responses follow the input order even when a later chunk finishes first.
The remote comparison checks the actual documents sent for each chunk and
requires an oversized step to fail before any request reaches the provider.

## Request and response processors

The connector runs `input_processors` on the rendered request body before
final validation and signing. A change to the body therefore changes the
payload that gets signed. On the generic response path, `response_filter`
selects the input to `output_processors`. A missing path leaves the entire
response available to the chain. Built-in response handlers that return
tensors directly bypass this step.

Tool parsers can also specify `output_processors` in the tool parameters.
The chain runs in declaration order. A failed conversion at runtime retains
the current value for the next step. Invalid processor definitions can fail
during chain construction.

## ml-commons `Connector`, `HttpConnector`, `AwsConnector`, `ConnectorUtils`, `RemoteConnectorExecutor`

Rust: `lucene-ml/src/remote/connector.rs::{Connector, Protocol, Prepared, Tensor}`; `lucene-ml/src/remote/mod.rs`.

For a connector action with `supports_structured_output: true`, the native
request builder can set `response_format`, `generationConfig` and `toolConfig`
on a JSON object before signing. For each field, `_<field>_json` replaces
the object and `_<field>_additions_json` then merges its top-level keys.
Arrays and non-object values are ignored. The memory test checks the
OpenAI-compatible extraction schema with a loopback endpoint.

**rust-only** (port of ml-commons). Connector validation, `${parameters.*}`/`${credential.*}` substitution (StringSubstitutor's rules), commons-text `escapeJson`, payloads checked as lenient org.json reads them, built-in pre/post-process functions including `connector.post_process.bedrock.batch_job_arn`, `response_filter`, text_docs splitting by `input_docs_processed_step_size`; Painless pre/post scripts are handed back to the plugin. The plugin sends the requests (JDK client, HTTP/1.1) on stock's `opensearch_ml_predict_remote` pool, a split input's at once; `client_config` timeouts in seconds, retries on 429, 5xx and AWS's throttling header up to `max_retry_times` (-1: no limit) within `retry_timeout_seconds`. A deployed connector limits concurrent requests to `max_connection` (default 30). `MlMutualTls` uses the HTTP connector's encrypted PEM or PKCS12 client credentials and verifies the peer against its CA bundle or the system trust store. Agents use MCP connectors directly. `connector.restricted_ip_patterns` applies to every resolved address. Private addresses also require `connector.private_ip_enabled` and a match when `trusted_connector_private_endpoints_regex` is nonempty. The accelerated client continues to verify the server certificate even with `skip_ssl_verification`. Tests: unit tests; `scripts/check-ml-plugin.py` remote section (provider blueprints on a mock server: OpenAI, Azure OpenAI, Bedrock Titan and Claude, Anthropic Messages, Cohere embed and rerank, Gemini, DeepSeek, Mistral; Painless scripts, error statuses, retries, timeouts, the private-IP check).

## StringSubstitutor, Gson, org.json, Jayway JsonPath

Rust: `lucene-ml/src/remote/substitute.rs`, `lucene-ml/src/remote/json.rs`, `lucene-ml/src/remote/jsonpath.rs`.

**rust-only**. What connectors use: substitution with defaults and escapes; lenient parsing and Gson's escaping; JsonPath dot, bracket, index, wildcard and filter paths. Tests: unit tests.

## AWS SDK v2 `AwsV4HttpSigner`

Rust: `lucene-ml/src/remote/sigv4.rs::sign`.

**rust-only**. Path encoded twice, every header signed, `x-amz-content-sha256` always the payload hash, session token as `X-Amz-Security-Token`. Tests: signatures from the Java SDK; the remote section recomputes each signature.

## ml-commons `EncryptorImpl`, AWS Encryption SDK

Rust: `lucene-ml/src/remote/esdk.rs::{generate_master_key, encrypt_credential, decrypt_credential}`.

**rust-only**. Credentials stored as stock stores them (AES-256-GCM, HKDF-SHA384, ECDSA P-384 signature; master key in `.plugins-ml-config`), on aws-lc-rs (FIPS feature available). Tests: unit tests (decrypts a stock ciphertext).

## ml-commons `GoogleCredentialProvider`, google-auth-library `ServiceAccountCredentials`

Rust: `lucene-ml/src/remote/google.rs::{token_request, refresh_request, validate_token_uri}`.

**rust-only**. The `google_cloud` (Vertex AI) connector's service-account JWT bearer assertion (RS256) and token_uri checks; ADC from a `GOOGLE_APPLICATION_CREDENTIALS` file (service account or `authorized_user` refresh token) or the metadata server, in the plugin. Stock forces Google's token host, so only refusals are compared. Tests: unit tests (signature verified); remote section refusals.

## the plugin's FFM bridge

Rust: `lucene-ffi/src/ml_remote.rs::{ffi_ml_master_key_alloc, ffi_ml_credential_encrypt_alloc, ffi_ml_remote_open, ffi_ml_remote_call_alloc}`.

**rust-only**. A connector handle answering JSON requests (`split`, `prepare`, `parse`, `google_token_request`). Tests: unit tests.

Other features: [all features](../site/src/guides.md).

## Offline batch failures

A batch request can include `"dlq":{"bucket":"example-bucket","region":"us-east-1"}`.
When a scheduled poll changes the task to `FAILED` or exhausts the retry
budget and marks it `UNREACHABLE`, the worker that saved the update attempts
a single S3 PUT. Manual task reads and cancellation do not upload anything.

The object key is `BatchJobFailure_<name>`, using `TransformJobName` or
`job_name`. The body contains the remote job details without the queue
settings, or the final error for an unreachable job. The connector needs
AWS credentials with permission to put objects under that prefix. The
request uses the regional S3 HTTPS endpoint and supports temporary session
credentials. Delivery is best effort. An upload failure leaves the task
in its terminal state.
