# Neural Search and ML Commons release checks

Compare accelerated-search with the bundled OpenSearch 3.9.0 plugins
(Neural Search and ML Commons 3.9.0.0). Each node has one implementation of
Neural Search. A passing comparison covers only the cases it executes.
The production release requires every generally available capability,
including optional production features. Track experimental features separately.

| Contract | Existing comparisons in scripts/ | Remaining evidence required |
| --- | --- | --- |
| Groups, models and tasks | check-ml-plugin.py groups, models, tasks, modelops and the secure tests below | Tenant-aware dispatch under Security |
| Local inference | encoding, sparse, similarity, asymmetric, torchscript, models, extractive, disk, limits | Interruption during native initialization and repeated local model measurements |
| Connectors and remote inference | remote, check-ml-batch.py and the secure rolling test | Live experimental streaming transport (separate from production) |
| Agents and memory | agents, check-ml-v2.py, check-ml-mcp.py | Tenant-aware operations and secured combinations of tools and processors |
| Ingest and search processors | check-neural-plugin.py | Additional tenant-scoped processor combinations |
| Retrieval and pipelines | check-hybrid.py, check-neural-plugin.py, check-sparse-plugin.py | Provider tool traces across mixed nodes |

### Production release checklist

Mark a row complete only with a pinned source reference, the command and
its observed result. Compare the same requests and deterministic provider
responses on both implementations. Record unexpected differences even
when both requests succeed.

- [ ] Inventory the 3.9.0.0 production routes, actions, settings, model
  formats, tools, processors and pipeline combinations against both source
  trees. Link each to a passing test or a specific gap below.
- [ ] Verify distributed registration, deployment and task accounting.
  Target stock and accelerated workers from every eligible coordinator.
  Assert task ownership, states, versions and predictions. Saturate one
  slot, interrupt a worker or coordinator, and verify retry, shared loads
  and capacity recovery without duplicate work.
- [ ] Verify tenant identity and metadata with Security enabled, including
  the external metadata client. Preserve IDs and enforce isolation across
  mixed reads, writes, task dispatch and rollback. Exercise implicit
  model groups and explicit grants, revocations and denials.
- [ ] Compare agent tools, provider traces and conversation memory with
  chained ingest, query translation, retrieval, reranking and mapped
  outputs. Replay through every coordinator and prove denied requests
  make zero provider calls.
- [ ] Verify remote inference and batch lifecycle with the same provider
  mocks. Include job polling, retries, cancellation, quota contention,
  membership changes and recovery of persisted jobs. Classify streaming
  endpoints by their stock feature status.
- [ ] Run the secured migration and restore matrix under Mixed nodes
  below. Require observed execution locations in both directions and
  unchanged requests, IDs, artifacts and access after rollback.
- [ ] Repeat the local model benchmark described under Release measurement.
  Report quality, errors, latency, CPU and memory with run variance.
- [ ] Check the final ledger and documentation, run the full gate, resolve
  independent review findings, verify CI and record the merged revision.

Track unrelated findings separately. The experimental streaming HTTP
transport has its own live test requirement outside production sign-off.
Only actual S3 delivery and real hosted model tests may be left for an
external environment. A mockable provider path stays on this checklist.

The default `sentences` comparison runs a small TorchScript model that echoes
sentence IDs on both nodes. It checks the returned text and offsets, including
Unicode, punctuation, whitespace and long contexts. The pretrained model and
the published semantic highlighter require separate downloads. Run those explicitly with `python3 scripts/check-ml-plugin.py
--only pretrained,highlighter` in a network-enabled environment.

### Native sparse fields

Run `python3 scripts/check-native-sparse.py --benchmark` on Linux. Stock
and accelerated nodes write the same documents in two segments. Compare
IDs and scores for the exact, shared and per-block layouts, including a
second field, a filter, deletion, force merge and restarts with each data
directory opened by the opposite implementation and then its original one.
Check default rejection and dynamic disablement on each node.

For each layout the benchmark alternates implementations in ABBA order.
Each pass warms 20 requests and measures 100 uncached searches, checking
every hit against stock. CPU and resident memory cover the whole node.
This small corpus checks execution overhead. It cannot establish large
index memory use or a production speedup.

Stock's `SparseAnnQueryBuilder.preprocessQueryTokens` folds tokens modulo
32768 before passing the raw query map to the native scorer. The live
comparison checks documents for 0, 32768, 32767 and 65535 separately.
The writer retains 16-bit posting IDs. Java copies the native buffer in
chunks of at most 64 KiB. Native encoding still builds the file in RAM.

In the 100 GB sandbox all 80 results matched across flush, deletion,
merge, exchanged implementations and rollback. Before passing the current
live mask to the scorer, deleting document 241 returned 120 in place of
230. Both nodes rejected disabled mapping, search and writes with HTTP 400.
The separate `check-sparse-plugin.py` run matched 216 exact queries and
268 request counts after deferring parser events on direct-search handoff
(previously 396 versus 264, before adding size and deletion probes).

For 242 documents on one shard, these are both passes in execution order
on each node. Times include HTTP. RSS is process-wide, in MiB.

| Layout | p95 ms stock | p95 ms accelerated | CPU ms/request stock | CPU ms/request accelerated | Median RSS stock | Median RSS accelerated |
| --- | --- | --- | --- | --- | --- | --- |
| Exact | 9.56 / 9.66 | 7.03 / 6.42 | 12.0 / 9.3 | 6.6 / 6.9 | 1447 / 1449 | 1347 / 1348 |
| Shared | 7.70 / 6.76 | 5.77 / 5.49 | 7.5 / 7.1 | 5.2 / 4.0 | 1452 / 1454 | 1349 / 1350 |
| Per block | 6.37 / 6.56 | 4.23 / 4.66 | 7.0 / 6.4 | 4.2 / 6.1 | 1456 / 1457 | 1351 / 1351 |

### Semantic highlights and hybrid gRPC

`python3 scripts/check-ml-plugin.py --only sentences` also compares search
fragments and the actual request bodies sent to a local HTTP service.
The fetch phase runs one inference per hit. The system response processor
runs after user processors and batches the field texts on the coordinator.
Enable `semantic-highlighter` in `cluster.search.enabled_system_generated_factories`
and use either `ext.semantic_highlighting_batch` or the field option
`batch_inference`. Only remote models support batches. The accelerated
processor rejects a nonpositive batch size so each slice makes progress.
Stock 3.9 resolves the first target's model ID for the whole batch. The
accelerated processor groups top-level and inner hits by model and verifies
all model types before sending any text. Each model receives only its
own fields. Empty results retain their positions, including leading nulls.

`python3 scripts/check-hybrid-grpc.py` uses the OpenSearch distribution's
Java client to send protobuf searches to two disposable loopback nodes.
It checks the order of two weighted hits, a filtered page, and the error
codes for zero and six clauses. It does not exercise TLS or other gRPC
services. The test assigns a default pipeline to the index. In the
sandbox, specifying it only in the protobuf request left stock hits
unnormalized. The accelerated node must discover the hybrid converter
through the transport module's Java service registry.

The Linux sandbox passed 66 comparisons and a zero-size rejection check,
including single and batch counters, HTML encoding, custom tags, nested
inner hits, the no-match snippet and a two-plus-one batch split. The
previous build failed 11 comparisons. A build without the gRPC service
entry rejected the first valid query. With the entry present, both nodes
returned IDs 1 and 2, then only 2 after filtering, and returned
`INVALID_ARGUMENT` for both invalid queries.

Before comparing updates to a deployed predictor, `modelops` requires
a completed task and a model marked `DEPLOYED` with one active worker.
A stock version conflict once left the task completed before the routing
state settled. Updating the model during that interval left the worker's
rate limiter unchanged. The test waits up to 30 seconds for placement
before the first update and compares every prediction status.

Online embedding comparisons exercise step sizes of one, two, eight and
the maximum signed Java integer with four and five documents. The mock
delays the first chunk. The test compares each request body and requires
the returned vectors in input order. A rejected middle chunk must return
the provider error for the entire request. The test checks that zero, negative and
out-of-range steps fail before the mock receives any documents.

Remote blueprint comparisons allow up to 25 seconds for routing to
reconcile a failed deployment that still reports active workers. They
compare the final state and worker counts even on timeout.
The explicit deployment and undeployment comparison temporarily sets
`plugins.ml_commons.sync_up_job_interval_in_seconds` to zero on the two
single-node fixtures. This isolates the model state written by each API
from periodic routing updates. The tests restore the prior transient
setting before testing refusals. Use the rolling tests below to verify
routing synchronization across nodes.

### Local result filters and failed deployments

The asymmetric, encoding and torchscript sections compare top-level and
nested filters on two documents. They cover projection by name or position,
overlap, missing targets, metadata-only results, byte buffers, string
coercion and malformed inputs. Stock 3.9 returns HTTP 500 for a scalar
instead of a target list. Invalid flags and nonnumeric positions return
HTTP 400. The expanded suite initially found 30 differences in 247 checks.

At stage two of the secure rolling test, a new ONNX model targets one
worker. With deployment slots set to zero, the task must fail on that
worker and the model must have no active routes. After restoring the
setting, the test deploys the same model ID on the same worker. Each
coordinator checks four filters as a peer against the initial stock
responses and requires HTTP 403 for an unrelated user. The test repeats
this for both worker types and checks that undeployment clears routing.

The remote model limits check also submits two explicit loads together.
It requires distinct tasks and a successful load. If the other load loses
admission, its error must identify the duplicate on that worker. A warm
hit may also complete. A new explicit deployment and prediction must succeed.

### Interrupted local deployments

Run `python3 scripts/check-ml-deployment.py` by itself on a disposable
Linux host. It uses ports 19266 through 19269 and 19366 through 19369.
First on stock and then on accelerated nodes, the test pauses a dedicated
ML worker, submits a pinned deployment, waits for the other data node to
see `DEPLOYING` and kills the worker. This interrupts dispatch before
the worker can finish loading. With automatic redeployment off and an
eight-second task timeout, the task changes from `RUNNING` to `FAILED`
with the timeout error. The model reaches `DEPLOY_FAILED`. Both surviving
coordinators predict after retrying the same ID on the spare. The original
task must still be failed.

The `interrupted` section of `scripts/check-ml-plugin.py` also seeds
deployment metadata on each test node. A fresh record is protected for
20 seconds when no worker is serving. Old and far-future timestamps
expire. A worker serving the model restores the deployed state. The manager
requires the same sequence number and primary term on two scans in its
current term. It counts only workers in an explicit plan and uses a
conditional update so a replacement plan wins over stale reports.

The coordinator-loss test adds a fourth, coordinating-only node and
stops it after it acknowledges the request while the worker is paused.
The paused worker can delay cluster-state publication. Before resuming
it, the test waits for the manager to start the node departure task or for
the departure to appear in the local cluster view. When the worker resumes,
it discards the load if it observes that all waiting coordinators have gone.
Completion before disconnect detection can still publish a model.
The model reaches `DEPLOY_FAILED` with zero workers. The original task
remains `CREATED` even after the configured timeout and a successful retry.
All three survivors reject prediction with HTTP 400 before retry and
return a 32-value embedding afterwards. The retry targets the same worker
with one deployment slot. The mixed case registers through a stock
coordinator and deploys on an accelerated worker.

With two deployment slots, the same test queues two explicit tasks for
one model on a paused worker and stops the first coordinator. Stock
3.9.0.0 `MLModelCacheHelper.initModelState` rejects a duplicate explicit
deployment while the model is loading. The surviving request can also
win admission and complete with one worker. Both outcomes occurred on
stock. A duplicate carries the worker ID and `Duplicate deploy model task`.
Stock sometimes reported `RUNNING` with that error after 30 seconds.
The accelerated coordinator reports `FAILED`. An immediate retry also
hit the duplicate error on stock, so the overlap test undeploys before
retrying. It requires successful predictions from all three survivors.

`MlLimitsTest.retryDuringNativeCleanupKeepsItsOwnCompletion` fixes the
admission order and checks that the duplicate cannot keep an abandoned
load alive. Automatic loads can still share completion. These tests do
not interrupt native initialization mid-call.

### Registration across nodes

The four-node cases in `scripts/check-ml-deployment.py` restrict ML execution
to a dedicated worker. Check the worker ID in the registration task even
when registration returns a successful response. The first attempt has no
available registration slots. With one slot, the test holds a model download
open while the other three coordinators submit competing registrations.
Each task fails on the assigned worker without another download. Releasing
the first request allows the original and a retry to complete with distinct
model IDs and one download each. This passed on all four topologies against
3.9.0.0 `MLModelManager.registerMLModel` and its running task check.
Both mixed directions
and both homogeneous clusters must return the same custom ID, rate limit,
enabled flag, regex guardrail definition and deployment settings. A
duplicate ID must fail with the same message and leave the model enabled.
The same test round-trips `WEIGHTED_MEAN` and `LAST_TOKEN` and sends
a numeric rate limit. Stock accepts a 256-byte model ID at validation
but fails to create its cache directory on Linux. The accelerated-only
boundary test registers, deploys and removes that ID using a hashed
directory name. Use shorter IDs for stock rollback.
The reverse mixed case forwards registration to a stock worker, which also
coordinates the deployment. It checks predictions on all four nodes.

`MlRegistrationWire` reads 3.9.0.0 `MLForwardInput` with a nested task
and `MLRegisterModelInput`. A stock coordinator creates the group and
task. The receiving worker checks the task type, function, state and
assignment before starting the upload. An accelerated coordinator outside
the eligible roles routes the public registration action to an eligible
node. These tests cover transport and stored metadata. They do not prove
runtime guardrail enforcement or remote metadata storage.

`scripts/check-ml-plugin.py --only remote` checks custom remote model IDs,
conflicts, reserved IDs and a subsequent prediction through the original
connector. The remote failure counter follows `MLPredictTaskRunner` and
excludes argument errors and HTTP 4xx responses. Run `--only
remote,limits,modelops` to repeat the cross-suite check. In the sandbox
stock sometimes initialized a remote model twice on automatic deployment.
After one undeploy it reported a positive deployed count despite an empty
live profile and no model documents. The model operations test prints
that starting offset, checks the live profiles and the accelerated
absolute count at both ends, and requires the stock offset to stay
unchanged. The raw stock and accelerated counters can differ in this case.

### Local question answering and disk limits

Run `python3 scripts/check-ml-plugin.py --only extractive,disk,limits` with
both libtorch paths configured. The tiny models select tokens three
and one of the encoded pair. Both implementations must return tokens
one through three, join continuations, keep punctuation and unknown
tokens and reject an out-of-range span. This measures translator behavior
with fixed logits. It does not measure model quality.

On each disposable node the disk test raises the transient
`plugins.ml_commons.disk_free_space_threshold` above the capacity of
the sandbox. Prediction must return 429. Deployment and registration
must finish with failed tasks. The test clears the pressure, checks that
the same model serves predictions again and restores the original setting.

The worker tests set `max_register_model_tasks_per_node` and
`max_deploy_model_tasks_per_node` to zero separately. Local tasks fail
with the same worker error as stock. Synchronous remote registration
returns HTTP 500 with `m_l_limit_exceeded_exception`. Raising each
limit to one permits new work. At zero deployment slots, repeating a
successful deployment keeps the model available. The first remote prediction
can deploy its model unless the cluster or model disables automatic deployment. The unit test also lowers a limit while
jobs are running and checks that releasing a slot twice cannot admit a
second job.

## Training and batch jobs

Run `python3 scripts/check-ml-training.py` and `python3 scripts/check-ml-batch.py`
on the disposable host with the built plugin zip. Reserve HTTP ports 19255
and 19256 and transport ports 19355 and 19356. Each script reopens one
data directory in stock, accelerated and stock order with Security disabled.

The training test creates seven models per implementation from data frames
and an eighth with asynchronous K-means over an index. It replays predictions
by the original model IDs after each restart. It also compares independent
training outputs for linear and logistic regression and AD_LIBSVM.
Randomized algorithms can choose different representatives or trees.
The forest tests require a positive score after warmup. The test checks each saved model against its own results.
Training uses the distribution's Tribuo, libsvm and Random Cut Forest
libraries. The accelerated plugin implements the handlers and storage.

The training script starts two accelerated nodes and then a stock and
an accelerated node on HTTP ports
19263 and 19264 and transport ports 19363 and 19364. It excludes each
coordinator from ML execution in turn, checks the asynchronous task's
worker ID and compares predictions through both coordinators. The
mixed pair exercises the stock train, train-and-predict and prediction
actions with data frames and index-backed training. Independent worker
predictions must agree for a polynomial SVM with explicit parameters and
one-epoch regressions with a 64-bit seed. A second seed must change at
least one logistic classification. The rolling test's
Java fixture also checks the parameter layouts with the bundled 3.9
classes. The concurrent batch limit test runs on the accelerated pair.

The batch test records requests to a loopback HTTP provider, checks the job
ID, remote metadata and limit rejection, and verifies text and image input
and the stored vector in an ingest simulation. The provider receives no
status or cancellation calls because both operations require a public
destination. Explicit GET and cancellation requests also consult the
provider for terminal tasks. The test checks that a rejected manual
request leaves a completed job unchanged. In a fully accelerated cluster the
manager polls up to 100 running or cancelling tasks once a minute, rotating
through the active task list. Stock handles polling while any stock nodes
remain. After eleven failed background requests the task becomes
`UNREACHABLE`. The test seeds three jobs at ten failures and checks the
next scheduled poll and rollback. Before killing the accelerated node, it
waits for the task shard's persisted local checkpoint to cover all three
updates. After rollback, each task must retain its sequence number,
`UNREACHABLE` state and retry count of eleven.
The test covers an HTTP refusal, a missing
provider action and a missing model. Manual requests leave the retry
count unchanged.

`MlBatchProviderCheck.java` compares derived actions against the bundled
ML Commons classes for SageMaker, OpenAI, Cohere, Bedrock and Vertex AI.
It exercises state transitions using stock settings, validates connector
mappings and compares error cases. Response fixtures check that
cancellation accepts HTTP 200 and rejects 202, 204 and missing model
outputs, following stock's `CancelBatchJobTransportAction`. The live loopback submission checks
Bedrock's processed job ARN on both nodes. A successful
provider status change and cancellation are tested at the response
handler boundary. `StockBatchReply.java` invokes the bundled task handlers
and `MlBatchReplyCheck.java` runs the same seven status and four cancellation
replies through the accelerated handlers with simulated storage. The checks
compare returned and persisted states and remote metadata. Live loopback
calls still exercise the stock refusal to fetch status or cancel against a
private address.

Run `python3 scripts/check-ml-batch.py --failover` separately on a disposable
host with HTTP ports 19266-19268 and transport ports 19366-19368 free. It
starts three stock nodes, then three accelerated nodes. It interrupts the
sole eligible worker while the provider holds a submission open. The
acknowledged job must survive, the interrupted request must fail without
automatic replay, and the spare must accept the next submission under the
same limit. A provider may have accepted work before the worker died.
Reconcile that request with the provider before submitting it again.

The mixed training test also submits through each coordinator with its
peer as the only eligible worker. It checks the provider request, queue
metadata, task ID, worker and stored job through both nodes. The two-node training test submits six concurrent
batch requests across both coordinators with a two-job limit. It checks
that only the two accepted submissions reach the local provider.

The test then pins two other models to different workers and raises the
limit to three. The provider holds one submission. A request through the
other coordinator must return 429 before the held job is persisted and
again after it is visible. For accelerated workers, the eligible accelerated
node with the lowest ID reserves capacity across model plans. The selected
worker runs the provider call. The reservation lasts through the immediate
refresh of the task index. Reservations are in memory and assume a stable
set of eligible nodes. Stock workers still perform their own admission.

The streaming tests cover the disabled route, decoding OpenAI-compatible
SSE text and tool-call deltas, explicit provider errors and stream truncation.
The experimental streaming HTTP transport still needs a live proof.

The S3 dead-letter tests compare the same synthetic PUT signature with
the S3 signer in the bundled AWS SDK and the native bridge. They cover a
dotted bucket name, repeated slashes, escaped key characters and a session
token. JVM tests check the contents for failed and unreachable jobs.
The tests make no S3 request. Actual delivery, permissions and regional
endpoint behavior require a live bucket.

Stock 3.9 builds the failure key from `TransformJobName` or `job_name`.
Both implementations use `BatchJobFailure_null` when neither is set,
even when the provider supplies a `TransformJobArn` for polling. Such jobs
can overwrite one another's failure records. Include the job name in the
stored provider response to keep each key distinct.

**Training access on 3.9.** Both implementations save newly trained,
ungrouped tabular models without an owner. A user with the ML prediction
permission can predict by ID across backend roles. The security test checks
task reads, metadata and prediction for all three users. The accelerated
plugin continues to enforce the stored roles on older owner-protected models.

## Agent tools

Run `python3 scripts/check-ml-plugin.py --only agents` for saved chart
lookup, query planning, stored template selection and insight configuration.
The query planner uses a loopback model with separate selection and
generation requests. The suite compares response bodies and model calls.

`scripts/check-ml-v2.py` seeds an insight agent on stock with a loopback
connector. Stock and accelerated nodes each compute field statistics,
descriptions and log analysis for a fresh index. The next node must read
the same cached answers and timestamps without contacting the model.
The final stock restart checks both sets. The overlap test expires a running
claim and checks that the earlier request cannot replace the new result.
Recreating the source index forces a fresh calculation. Accelerated nodes
only persist insights for concrete indices without a caller identity.
The secured test in `opensearch-plugin/e2e/ml_access.py` verifies separate
results for two users with different document visibility. Wildcard mapping conflicts,
tenant-specific resources and combinations of restricted fields with tool
output processors need further tests.

### Connector and tool processors

The reply check in `scripts/check-ml-batch.py` runs `MlProcessorCheck` against
the bundled 3.9 ProcessorChain. It compares all ten processor types, including
nested chains. Run `scripts/check-ml-plugin.py --only remote,agents` to check
the HTTP payload captured by the mock, response filtering, tool results and
query planning on both implementations. These comparisons use loopback HTTP
and synthetic model responses.

### Local tenant metadata and rollback

Run `python3 opensearch-plugin/e2e/ml_tenant.py` after building the plugin.
It provisions nine metadata indices from the stock jar, including the
user and connector mapping fragments. Two tenants use the same model
group name and distinct synthetic connector values. The test compares
reads, searches and filtered counts for groups, models, tasks, agents,
connectors and memory containers. It checks missing tenant headers and
reads from a third tenant. Each implementation starts once with new data,
reopens the other implementation's data and reopens its original data on
rollback. Each stage checks opposite insight settings, deploys both models,
checks each loopback prediction and undeploys both models.

The accelerated run checks asynchronous K-means training through prediction,
a shared batch quota during submission and after persistence, and scheduled
retry exhaustion for both tenants without a task API read. The status
endpoint must reject loopback. The offline `MlBatchReplyCheck` compares
two successful scheduled completions with stock replies and checks context
restoration. When multi-tenancy is enabled, persisted training requires an
accelerated worker because the stock training payload lacks a tenant field.

The accelerated run also requires a foreign model group or agent deletion
to fail. Stock allowed a foreign group deletion in the local fixture with
security disabled. The accelerated implementation keeps the ownership check.
It rejects global aggregations and suggestions on scoped metadata searches.
This fixture supplies tenant headers directly. It does not establish identity
binding, external metadata service compatibility or mixed-node enforcement.

A rollback exposed a merge failure when all documents carrying a keyword
column had been deleted. The index merge test
`deleted_only_sorted_set_column_keeps_its_schema` checks that the new
segment preserves the sorted-set type and contains no deleted values.

### Conversational requests and tool outputs

The agents comparison also runs V1 requests with no `_llm_interface`.
It compares prompts, prior turns, tool observations, direct and fenced
responses, custom JSON paths and an immediate planner result. Bedrock
DeepSeek R1 uses the same local model server. Its tool response contains
a JSON string. The test compares the parsed fields because stock can
serialize keys in either order. No hosted inference is involved.
The accelerated parser checks exact tool names before substring matches.
It accepts a leading reasoning block before the DeepSeek text block.
Stock 3.9 returns HTTP 500 for that fixture. The test checks both outcomes.

With `include_token_usage`, V1 chat and planning return a `token_usage`
tensor. The agents suite compares per-turn counters and per-model totals
for OpenAI, Gemini, Bedrock Claude and DeepSeek R1. It checks the model ID
and resolved endpoint before masking run-specific values. A call without
a usage object adds no turn. A planner includes calls from its executor.
The suite exercises one and two iterations, including a filtered summary.
It compares verbose output independently of the stored traces and checks
`disable_trace` with verbose output enabled.

The V2 test checks partial OpenAI counts, explicit zero totals, cache
reads and Bedrock cache writes. A missing total is derived only when
both input and output counts are available. The mock supplies the counts.
These tests check reporting and aggregation, not a provider's billing.

For V1 agents registered with an `llm` and agentic memory, the V2 suite
also checks question-and-answer pairs. It creates local and remote
sessions on each implementation, resumes them across replacement and
rollback, and checks parent IDs, traces and the actual prior turns in the
next prompt. Remote writes use the configured memory service.

In multi-step flows, `output_filter` selects the value passed to the next
tool. An unmatched path passes through the full response. The suite checks
that behavior and the `return_data_as_map` wrapper, plus the single-tool
flow that bypasses both options. AG-UI history tests refresh the memory
index before submitting the second request.

## Structured conversations

Run `python3 scripts/check-ml-v2.py` on ports 19262 and 19362. Each distribution
registers a Conversational V2 agent with a unified model and an agentic
memory container. The test replaces the generated connector with a
loopback endpoint before execution. It checks the credential stays out of
GET responses, a tool round trip, token totals, stored message order and
resumption with `parameters.memory_id` across replacement and rollback.
The loopback provider speaks the OpenAI chat format. This test covers text
and multiple tool calls per round, the iteration limit, and the request format
for base64 and URL images. For conversational and V2 agents, a loopback
proxy records session creation, both history searches and every structured
write, then forwards them to the node's memory API. The test checks both
directions of replay and the session summary, sequence and user namespace.
It also checks retention defaults, explicit nulls, partial updates and session
pinning. A cluster-wide retention preview and a separate on-demand run
check session expiry, cascading deletion and exclusion of pinned data.

Run `python3 scripts/check-ml-retention.py --timer` on HTTP ports
19271-19273 and transport ports 19371-19373. The stock node and a
three-node accelerated cluster preview and delete 1,003 old orphans
per container. A recent orphan and records with a live session survive.
The test stops the elected manager between two containers and manually
retriggers the sweep after election. It then waits for a new fixture to
expire on the hourly schedule. Omit `--timer` to skip that hour.
This checks interruption between containers. It does not interrupt a
bulk delete in flight or imply automatic resumption of a manual scan.

A second pair of loopback endpoints returns session summaries, facts,
memory decisions and two-dimensional embeddings. Stock creates a semantic
fact, the accelerated node updates it and stock deletes it on rollback.
Another container travels in the other direction. The test checks history,
namespace, model calls, strategy identity and the original vector on a
decision update. It exercises GET and POST retrieval, namespace, tags,
query filters, the hybrid weighting rules and invalid requests. The first
connector opts into OpenAI-compatible structured output. Its extraction
request carries the facts schema, and later decisions omit it. A second
connector uses prompt instructions. The secured test checks that delete by
query cannot remove another owner's working memory in a shared container.
The rollback test checks isolation across containers sharing an index.
Two extra documents reverse order when BM25 and neural weights switch
between 95% and 5%. With semantic search at `k=1`, both engines return
no hits when another namespace has the closest vector. The outer filter
removes that hit after candidate selection.

The same suite deploys the tiny sparse ONNX model on stock and accelerated
nodes, extracts a fact and retrieves it through a scoped `neural_sparse`
query. Both 3.9 convenience endpoints pass `k` to that query and return
HTTP 500. The test checks the unsupported-field error separately.

The same three starts compare 35 template operations on each implementation.
`scripts/ml-templates-check.py` checks stored Mustache schema derivation,
explicit schemas, updates, pagination, conflicts, disabled state and errors.
The stock registrations survive replacement and stock reads the accelerated
updates on rollback. Fresh IDs keep the compared document versions aligned.
The provider log checks V1 tool truncation for named, inline and runtime
configurations. It checks a sliding window and a separate summary model
on structured history, including the final text delivered to the agent.

The agents comparison inspects PRE_LLM calls to OpenAI, Bedrock and
Gemini mocks. Stock reads activation rules from `config.activation`.
It stores the sibling `activation` field without applying it. At PRE_LLM,
message count measures saved history, which is empty in this hook even
after a tool call. The accelerated path deliberately omits the trailing
comma stock sends for an empty window, drops orphaned Gemini responses,
and formats summaries as native Bedrock content or Gemini parts.

A DeepSeek R1 interface override reads tool decisions from
`llm_response_filter`. The registered provider extracts the assistant
message from the original response. The tests cover missing paths, type
errors, excluded paths and tool decisions supplied as JSON objects and
strings. On a second request, Bedrock receives the tool result as a user
text block. The OpenAI parser drops this Bedrock-specific result. The
accelerated node rejects unsupported media before opening memory. The
suite checks stored turns and resumes the session after rejection.

The V2 test redirects Bedrock and Gemini connectors to the same local
HTTP service on both distributions. It compares complete requests for
base64 and S3 URI video and document blocks. The test checks stored
content and resumes Bedrock sessions across replacement and rollback.
OpenAI Chat Completions rejects both block types before inference.
Stock Gemini sends the request and then returns HTTP 500 because its
unified response parser is unimplemented. The accelerated parser also
checks the returned assistant text. These tests do not fetch S3 objects
or validate the provider's acceptance of the payload.

The V2 suite also signs the remote session and working-memory requests
with the synthetic AWS example key. The local service independently
checks the signature, request body and region for every call. It replays
sessions in both directions and confirms a rejected video reaches
neither memory nor inference. This covers static SigV4 credentials.
Live providers, role-based credentials, other provider schemas and
additional secured tool combinations remain open.
Registration tests compare the Bedrock, Gemini and OpenAI templates. They
never send inference requests to the generated provider endpoints. Undeploy
a model before replacing its inline connector and provide the complete new
connector, including credentials. Every node must confirm undeployment before replacement. A deployed
model or mixed cluster returns 409.

## Remote connector limits and client certificates

The remote section of `scripts/check-ml-plugin.py` sends four concurrent
predictions to a loopback service. It compares completed replies, call
counts and the maximum number of overlapping provider requests with
`client_config.max_connection` set to one and two. The limit applies
per deployed connector handle and includes a streaming response until
its body closes. Retries release the slot before sleeping.
The endpoint test enables private addresses and permits one URL on
the mock host. It checks both responses and the provider log. A unit
test supplies multiple resolved addresses, including a restricted one.

A second provider requires a client certificate signed by a disposable
test CA. The test compares the presented certificate with the fixture
for PEM and PKCS12 inputs. It exercises the cluster switch, unsupported
protocols and cleartext action URLs. It does not contact a public CA.

### MCP request headers

Stock 3.9 and accelerated-search leave
`plugins.ml_commons.mcp_header_passthrough_enabled` off by default.
Agent execution and its streaming endpoint reject MCP headers with
HTTP 400 while disabled. When enabled, the six nonempty caller headers
are applied to the agent's MCP session. They are `aws-region`,
`aws-service-name`, `aws-access-key-id`, `aws-secret-access-key`,
`aws-session-token` and `opensearch-url`. The connector configuration
is copied for that execution. HTTP redirects are disabled. Accelerated
search requires the configured origin for both the initial endpoint and
the SSE message endpoint.

The Docker sandbox ran 1,238 agent comparisons, including synthetic
values on streamable HTTP and SSE loopback mocks. Each transport
verified two distinct header sets, then a request without headers,
the absence of unrelated client headers and separate rejection of
each header while disabled. The mock records only a fixture label.
No real credentials were used.

## Hosted MCP and pipeline mappings

Run `python3 scripts/check-ml-mcp.py` on ports 19257 and 19357. It registers
a tool on stock, reopens and updates it on the accelerated node and checks
that stock can read the update and invoke the tool on rollback. The same script then starts a mixed pair on ports 19257 and 19258.
It registers, updates and removes tools from each coordinator. The
response must name only the coordinator, and the other node must see
the change immediately. It checks mapping and search results, omitted and extra
arguments and requests that mix valid and absent tool names. Stock
looks up all requested IDs before writing. This prevents partial
changes when an ID is already missing or duplicated. Concurrent changes
can still cause individual writes to fail after validation.
The secured access test exercises mean and max pooling during ingest and
response-level `ext.ml_inference` output alongside ordinary per-hit output.
Nested ingest writes update the object. In search responses a dotted
destination is a literal key. An absent field in an optional output map
still raises a model output error by default. With `ignore_missing`
enabled the destination receives the whole model output map. The
test compares these cases with two simultaneous ingest mappings and
a request processor followed by a per-hit response processor.

The registry checks do not cover interrupted jobs or pipeline combinations.
The secured tests below cover migration separately.

## Security-enabled resource checks

Run `python3 opensearch-plugin/e2e/ml_access.py` after building the plugin
zip. Reserve ports 19340, 19341, 19440 and 19441 on the disposable test
host. Each run installs demo TLS on two fresh distributions and runs the
nodes in sequence. Only the reference node has stock ML Commons and Neural
Search. Both nodes use the same action permissions for three test users.

The checks compare group visibility, role changes, model reads and search,
deployed remote prediction, standalone connector visibility,
conversation ownership and access to working memory in a shared container. The loopback
provider must receive exactly one request across an allowed prediction, a
denial and a revocation. These checks do not exercise mixed-node transport,
credential migration, task visibility or rollback. The controller comparison
creates, reads and raises a user limit to two, checks that a third prediction
returns 429 without contacting the provider, then removes the limit.

Run `python3 opensearch-plugin/e2e/security_parity.py` for the k-NN model
APIs, `semantic` fields and the hot tier under Security (ports 19360,
19361, 19460 and 19461). It compares a stock node with a plugin node, user
by user (k-NN read and full access, reader, none, document-level,
field-level, masked): model train, get, search and delete and direct reads
of the model index; neural, filtered and match-all searches, a masked terms
aggregation and gets over a `semantic` field; gets, mget, search and a terms
aggregation over rows held by the hot tier, before and after refresh. Set
`CACHE_DIR` to keep the stock side between runs. It prints the two cases
where the plugin is stricter on purpose and the stock delete race (stock's
`knn_full_access` delete sometimes fails on its metadata update).

## Processor registrations

The default Neural Search check now requires all 17 stock processor
registrations on every node. Run it separately with
`python3 scripts/check-neural-plugin.py --only processors --require-all-processors`.
The explicit flag remains accepted for existing automation.

Registration alone cannot establish compatibility. The Security-enabled
comparison exercises a flow agent, context returned in the response,
`ml_inference` during ingest and both search stages, and retrieval-augmented
generation using a loopback connector. The request processor
`question_rewrite` checks the feature setting and passes the request
through, matching 3.9.0.0.

### Agentic query translation and reranking

The secure access check chains two ingest processors. The second consumes
the first output and writes a nested field using a full tensor path. A flow
agent translates uppercase terms, a request processor normalizes them and
two response processors enrich the filtered source. The context retains the
original translated query. Another pipeline reranks all hits using model
output. A user with document and field restrictions sees two permitted
documents in score order and neither the hidden field nor the temporary
score field. The model uses an explicitly shared group.

Stock created a public, ownerless group in a separate admin registration
with an inline remote connector and no group ID. The accelerated node
created a private admin-owned group. Use an explicit group for consistent
permissions. No existing model permissions are changed by these tests.

The conversational translator reads verbose response tensors. A three-turn
test checks memory reuse, hits, omitted null fields and an escaped ampersand. A bare query
without the `dsl_query` wrapper and a `conversational_flow` translator both
return HTTP 400. The two default prompts in `agentic_prompts.json` are
from Neural Search 3.9.0.0. Unit tests cover OpenAI and Claude tool steps,
index selection and stock's decimal normalization inside keyword strings.

### Saved RAG prompts

The security test compares the connector input returned by the same loopback
model for plain text, OpenAI chat and Bedrock Converse. It seeds two turns,
requests one and then three, and reads back each saved plain answer by ID.
The first page starts at the oldest turn. Stock 3.9 reverses the flattened
messages for plain text, including the two roles within a turn. The
structured prompts reverse the turns and preserve each user-assistant pair.
Converse passes the system prompt separately. Without user instructions,
the first user message still contains the default instructions.

## Mixed nodes

Run `python3 opensearch-plugin/e2e/ml_rolling.py` on a disposable host with
ports 19480–19482 and 19580–19582 available. It starts three stock nodes
with Security enabled, changes one distribution at a time with the same
data paths and rolls back. Each of seven stages exercises all three
coordinators using the original group, connector, model and ingest pipeline.
Both surviving coordinators write while each node is stopped. After rollback
the test reads all 33 documents and restores snapshots of the ordinary index
from the initial stock and fully accelerated stages under new names.

The same run exercises pipelines created on stock through each of the 21
coordinator and stage combinations. Two ingest processors map a label into
a normalized field and a nested copy. Node ingest counters identify the
executing node. Each local shard copy returns all acknowledged documents
at every stage, ending with 21 after rollback. An owner and a peer see
only the two permitted labels in the provider trace and the reranked
hits. A third user can read those two documents but gets HTTP 403 on
inference with no provider calls. An administrator runs an MLModelTool
flow through query translation, inference, reranking and agent context.
The test compares the DSL, provider inputs and hit order and checks the
target shard's query counter on another node. Neural Search 3.9.0.0
`AgenticContextResponseProcessor.processResponse` omits the profile
section when attaching context, even for a profiled request.

Three owner conversations rotate through the coordinators. The test
checks 21 V2 turns, the provider request history, stored messages and
access by a peer and an unrelated user. It waits for each coordinator
to see the deployed chat model before temporarily restricting execution
to one worker. The mixed stages exercise both directions. Six additional
requests supply a previous tool call and its result. The mock holds the
response open while the test checks both the agent and prediction tasks
on the selected worker. It verifies the original call ID in the provider
payload and the stored tool result. The accelerated
manager restores missing remote deployments on eligible stock workers.
The accelerated coordinator prefers local execution when eligible and
otherwise dispatches to an eligible worker. Nested calls stay with the
parent to preserve recursion checks. `MlExecuteWireCheck.java` reads
and writes requests and responses with the bundled 3.9 classes. This
covers the AGENT function with and without a tenant ID. It does not cover
streaming transport or other ML execute functions.

The sandbox run also compared two disjoint document-level filters on a
single shard with two replicas. It used normalization and reciprocal rank
fusion, 12 tied or partially tied results per user, three four-hit pages
and an aggregation-only request. The test checks exact IDs, scores, counts
and sums against the initial stock response. The fixture flushes the original primary before creating replicas so
every copy starts with identical local document IDs for breaking ties.
Each coordinator queries a local copy and a designated copy during the six
changes. For highlights each coordinator requests the next node's copy,
comparing all three fragments and provider inputs both individually and
in one batch. Before the wire fix a stock coordinator could pass an empty
context to the provider through an accelerated worker.

In the second mixed stage an accelerated coordinator submits three
additional plans for a remote model. One selects an accelerated worker,
one selects a stock worker and one selects all nodes. Plans involving a
stock worker use a stock deployment coordinator to receive completion
reports. All-accelerated plans run independently. The test checks access
denial before deployment, worker profiles before and after individual and
batched requests and removal through the same coordinator.

The original stock controller limits a local embedding model to three
predictions per day per test user across three workers. Each of 21
coordinator probes uses a fresh user, checks one success followed by HTTP
429 and checks an unrestricted peer. A different worker can consume part
of the same user's allowance during stock dispatch. These probes check
enforcement on each coordinator, not a global count for a shared user.
In each of the seven stages, coordinator 0 raises the daily limit to six
and coordinator 2 restores three. Updates only supply the limit. Each
coordinator reads the retained time unit and verifies two successes then
HTTP 429, followed by one success then HTTP 429 after the second update.
During all four mixed stages, one implementation deletes the controller
and the other recreates identical rules. A worker stays idle between
removal and recreation, then must receive a fresh allowance. Final removal
restores access to all three users. Stock workers reload
limits on controller notifications. Before each rate change the test
stages a limit for a new user, confirms all three exhausted users still
receive HTTP 429, then adds the missing unit and verifies a fresh allowance.
Accelerated workers compare complete rules on each new document revision.
Partial rules alone leave active budgets intact. The test waits for the
stock model flag after controller creation and deletion.

The test leaves the sync interval at the stock default of ten seconds.
To stress the faster cadence, set `ML_ROLLING_SYNC_SECONDS=2`. In sandbox
runs at two seconds, a stock sync after the last node rolled back marked
a model partially deployed while a stock worker was loading it. The worker
then refused to finish because it required the deploying state. Both modes
require all three workers for each local model, with no manual redeployment.

The rolling test trains an ungrouped K-means model before replacement
and at every change. It checks the assigned worker and replays every
saved task and model through each coordinator as the owner, a peer and
a user in a different backend role with ML prediction permission.

The same local ONNX fixture is uploaded in two chunks on stock and again
on accelerated nodes. Both IDs must produce the original stock vector to
within 1e-5. This test does not restore system indices.

Run `MIXED_CLEANUP=1 python3 opensearch-plugin/e2e/mixed_cluster.py w` on a
disposable test host with unused nodectl names s1, s2, s3 and p1. Two
models use a loopback embedding service. One deploys exclusively on s1 and
the other on p1. Each coordinator checks the deployment before and after
the requests and queries both shard copies. This tests routing with a
single eligible worker. It does not trace the executing process or prove
authorization with Security enabled. Use part f for the semantic smoke test.

For the release test, start with populated stock nodes and Security enabled.
Replace one node at a time until every node runs accelerated-search, then
reverse the sequence. Repeat with each implementation as cluster manager.
At each step replay unchanged requests through every eligible coordinator.
Record the actual ingest, inference and shard execution nodes and require
both directions while mixed. Compare results, errors and permissions for
the owner, an allowed role and a denied user. A denial must make zero
provider calls. Verify all acknowledged writes, original IDs, pipelines,
model artifacts and credential usability after restart, rollback and restore.

## Performance after correctness

On Linux with the plugin zip built, run
`python3 scripts/bench-local-hybrid.py --docs 4000 --queries 400 --rounds 4`.
For a second run, add `--ef-search 4000` to increase the candidate search
budget on both nodes. Independent HNSW builds can select different candidates
with default settings. Report a ranking mismatch separately from latency.
The benchmark creates two temporary nodes, embeds the same generated corpus
on each, warms up on 20 queries and alternates the order of the nodes each
round. It measures one request at a time. Each request embeds the query,
combines lexical and vector results, then reranks with a local cross-encoder.
It stops on a ranking difference. Matching stock rankings establish agreement
on these inputs, not relevance on a production corpus.

CPU seconds come from the node process, including native workers and JVM
background activity. Resident memory includes mapped pages and shared
libraries. Sampling every 50 ms can miss brief peaks. Neither metric
isolates a single component. Use a quiet host for comparisons.

### Sandbox smoke run

On the 8-vCPU, 16 GiB Linux sandbox, `--docs 200 --queries 100 --rounds 2`
returned identical top-ten IDs in order for every query. The nodes used
1 GiB heaps, `OMP_NUM_THREADS=2` and `OPENBLAS_NUM_THREADS=1`. The JVM
used `-XX:-UseContainerSupport` because this sandbox reported zero
physical memory through cgroups. The accelerated node had fewer bundled
plugins, so the RSS difference includes differences in the loaded plugins.

| Round | Node | p95 ms | p99 ms | CPU ms/request | Median RSS MiB | Sampled peak MiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Stock | 64.65 | 99.32 | 282.8 | 1778 | 1783 |
| 1 | Accelerated | 37.63 | 139.65 | 192.3 | 1492 | 1494 |
| 2 | Accelerated | 27.49 | 42.74 | 146.5 | 1495 | 1496 |
| 2 | Stock | 63.99 | 67.57 | 226.7 | 1787 | 1791 |

The first round had higher p99 latency on the accelerated node. With only
100 requests per round the second slowest request sets p99. Repeat on a
larger corpus before using these observations to set performance targets.

### Higher-recall local models

In the Linux Docker sandbox, the first of four planned default-budget
rounds disagreed on the top-ten order for 14 of 400 queries. The benchmark
stopped at that point. Diagnostic queries showed different vector candidates
before reranking. Raising the candidate budget changes the workload.

With `--docs 4000 --queries 400 --rounds 4 --ef-search 4000`, all 1,600
rankings matched. The table gives the median across the four rounds at
concurrency one. Each JVM saw three CPUs. The accelerated node loaded fewer
plugins, so the resident memory comparison includes that difference.

| Node | p95 ms | p99 ms | CPU ms per success | Median RSS MiB |
| --- | ---: | ---: | ---: | ---: |
| Stock | 43.95 | 53.91 | 165.81 | 1716 |
| Accelerated | 15.18 | 18.90 | 39.21 | 1438 |

### Release measurement

Start with local embedding, hybrid retrieval and cross-encoder reranking.
Pin model and corpus hashes, query order, hardware, thread counts and
concurrency. Compare quality and successful request counts before comparing
p95 and p99 latency, CPU seconds per success, steady and peak node memory
including JVM and native allocations. Separate warmup from steady state.
Use repeated stock runs to quantify variance before setting improvement targets.
