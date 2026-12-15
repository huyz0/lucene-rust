# Query a managed index with Arrow Flight SQL

The experimental Flight SQL service runs in the OpenSearch JVM. It uses
OpenSearch's secure gRPC listener and the Security plugin. The service calls
a local OpenSearch action to acquire a searcher and pull bounded IPC fragments
from the native SQL engine. No second Java process, loopback HTTP requests,
shard mounts or additional KMS credentials are needed.

Flight SQL is disabled by default. The OpenSearch 3.9.0 integration test checks document filtering, hidden fields and
masking with both standard and accelerated engines on locally encrypted storage.
A disposable key provider checks rotation and revocation on both pinned and reopened readers.
External KMS integration still needs validation. Test your own roles,
storage and key lifecycle before allowing sensitive queries.

## Choose the data source

| Data source | Interface |
|---|---|
| Independent, stable copy of a committed index | [Local Arrow library](arrow.md) |
| One managed shard, JSON results | [OpenSearch SQL](sql.md) |
| One managed shard, streaming columnar results | Flight SQL service and an authorized node with a local shard copy |

The service currently accepts read-only statements against one concrete index
with one shard. Aliases, nested fields and realtime search are unsupported.
The service returns a single endpoint so global ordering and grouping stay in
one SQL execution. The native DataFusion table provider assigns segments to
up to 16 disjoint groups for an unfiltered scan. A pushed-down search uses one
partition for cross-segment pruning and nearest-neighbor selection. The SQL
plan combines partitions before returning globally ordered or aggregated
results. The service does not distribute a statement across nodes.

## Configure the node

Build the optional runtime with a Gradle-compatible JDK 21 and the JDK 25
toolchain. The dependency build checks the pinned Arrow jars. Install the zip
in place of the standard accelerated-search build. Use the full OpenSearch
distribution with the Security plugin and the bundled transport-grpc module.

```bash
scripts/opensearch-dist.sh
gradle -p opensearch-plugin bundlePlugin -Pflight
```

In `opensearch.yml`, enable the secure transport and Flight service. The
example binds loopback and requires client certificates. Replace the PEM
filenames with paths relative to the node's configuration directory. Use a
certificate with a matching subject alternative name and a PKCS#8 private key.

```yaml
aux.transport.types: [secure-transport-grpc]
aux.transport.secure-transport-grpc.port: 9400
grpc.host: 127.0.0.1
plugins.security.ssl.aux.secure-transport-grpc.enabled: true
plugins.security.ssl.aux.secure-transport-grpc.clientauth_mode: REQUIRE
plugins.security.ssl.aux.secure-transport-grpc.pemcert_filepath: flight.pem
plugins.security.ssl.aux.secure-transport-grpc.pemkey_filepath: flight-key.pem
plugins.security.ssl.aux.secure-transport-grpc.pemtrustedcas_filepath: client-ca.pem
plugins.accelerated.sql.arrow.enabled: true
plugins.accelerated.sql.arrow.tables: [orders, inventory]
```

The private runtime uses Arrow 19's independent memory allocator. Keep the
stock JDK 25 option `--add-opens=java.base/java.nio=ALL-UNNAMED` in place.
There is no need to change Netty allocator settings. The node shares its gRPC
API with the plugin while Arrow loads protobuf 4 separately from the node's
protobuf 3. Recheck this combination before upgrading either dependency.

Restart the node. Flight shares the gRPC port and its TLS policy with other
gRPC services. REST stays on its own port. HTTP/2 alone cannot route a Flight
call to a REST handler. The plugin rejects a plaintext gRPC transport when
Flight is enabled. Restrict network access to trusted clients. See the
[OpenSearch gRPC settings](https://docs.opensearch.org/3.9/api-reference/grpc-apis/).

The node requires the Security plugin. Flight checks the DLS mode resolved by
Security for the request. Filter-level DLS and term lookup policies are
unsupported. The native scan needs the restriction on the reader itself.
See the [OpenSearch DLS modes](https://docs.opensearch.org/latest/security/access-control/document-level-security/).

Use the same node for every RPC in a query. A load balancer that selects another
node between calls loses the prepared handle or ticket.

Grant the intended user the `indices:data/read/accelerated_arrow` action and
its shard subaction for the intended index only. The Security plugin checks
the requests, including subsequent pulls. Each pull applies the current
security wrapper to the pinned snapshot again. A change in visible documents,
fields or masks invalidates the old reader even if role names stay the same. A missing authenticated user context
causes a refusal. Configure document and field restrictions on OpenSearch.
Validate the resulting rows against an authorized search before enabling clients.

## Connect securely

Remove any old standalone listener and change clients to the node's secure
gRPC address. Clients must trust its certificate and use a matching host name.
Use the same Basic or Bearer authorization header on every RPC. Configure a
matching authentication backend in Security. The service requires a verified
user in the node thread context. Each action runs with the authenticated RPC
context. A long-running DoGet does not renegotiate credentials between batches.
Cancel active queries when revoking access urgently.

## Discover tables

Set `plugins.accelerated.sql.arrow.tables` on the node to a list of up to
128 concrete index names. An empty list disables listing. A discovery filter
only affects the list. It does not grant or remove query permissions.

The Flight SQL catalog is `opensearch` and the schema is `default`. For each
matching candidate, the service requests a zero-row projection under the
current caller's credentials. The node determines column visibility from the
authorized searcher. A forbidden or missing index contributes no metadata.
The driver can also request the table types and read-only SQL capabilities.

## Read the result

A statement such as the following returns a result schema and a single-use
ticket. Redeem it promptly on the same service with the same authenticated
identity and the identical authorization header. A refreshed token requires
a new execution even for the same principal. Before sending the cached schema
on DoGet, the service requests one bounded fragment from the pinned reader.
The node checks the current view against the original one. A field policy
change can therefore stop delivery before the client receives the schema on
that RPC. Use a new execution if the stream ends with an error and discard
partial results.

```sql
SELECT status, COUNT(*) AS requests
FROM logs
GROUP BY status
ORDER BY status
```

The host opens a searcher for the query. A refresh can make new documents
visible to a later query while this one keeps its original view. The service
requests one IPC fragment at a time. Each pull checks the user context, index
UUID, table, statement and page number. Completion, cancellation and idle expiry
release the worker and searcher. On node shutdown the plugin stops accepting
leases and waits up to five seconds for workers to drain. If a pull is still
running, the last worker releases the native reader callbacks after its cursor
has closed.

### Python ADBC, PyArrow, Polars and DuckDB

Install the versions used by the interoperability fixture with
`python -m pip install -r connectors/flight/requirements-test.txt`. Set
`FLIGHT_URI` to the service URI, for example `grpc+tls://localhost:9400`.
Set `FLIGHT_CA`, `FLIGHT_CERT` and `FLIGHT_KEY` to PEM file paths. Provide
`FLIGHT_AUTHORIZATION` through your credential manager as the complete
authorization header value. Omit the two mTLS options if the listener does
not request a client certificate.

```python
import os
from pathlib import Path

import duckdb
import polars as pl
from adbc_driver_flightsql import DatabaseOptions as Option, dbapi


def pem(name):
    return Path(os.environ[name]).read_text(encoding="ascii")


options = {
    Option.AUTHORIZATION_HEADER.value: os.environ["FLIGHT_AUTHORIZATION"],
    Option.TLS_ROOT_CERTS.value: pem("FLIGHT_CA"),
    Option.MTLS_CERT_CHAIN.value: pem("FLIGHT_CERT"),
    Option.MTLS_PRIVATE_KEY.value: pem("FLIGHT_KEY"),
}
with dbapi.connect(os.environ["FLIGHT_URI"], db_kwargs=options, autocommit=True) as conn:
    with conn.cursor() as cursor:
        cursor.execute("SELECT price FROM t")
        prices = cursor.fetch_arrow_table()

print(prices.schema)
print(pl.from_arrow(prices)["price"].sum())
with duckdb.connect() as db:
    db.register("prices", prices)
    print(db.execute("SELECT sum(price) FROM prices").fetchone())
```

This example materializes the result for reuse by both tools. For large results,
iterate over `cursor.fetch_record_batch()` inside the cursor's context and release
each batch before requesting more.

### Java

Use the Apache Arrow Java Flight SQL 19.0.0 client. Configure
`FlightClient.builder` with a TLS location, trusted CA and the optional client
certificate and key. Pass the same `HeaderCallOption` containing the authorization
header to both `FlightSqlClient.execute` and `getStream`. In a try-with-resources
block, call `FlightStream.next()` and process the current root before advancing.
The runnable example is `connectors/flight/src/test/java/org/accelerated/lucene/flight/NodeServiceTest.java`.
Its keys and identity are disposable fixtures.


### JDBC

Use the standalone `org.apache.arrow:flight-sql-jdbc-driver:19.0.0` jar in the
client JVM. The connection URL has the form
`jdbc:arrow-flight-sql://localhost:9400`. Pass the bearer token without
the scheme as the JDBC `token` property. Set `tlsRootCerts`, `clientCertificate`
and `clientKey` to the PEM file paths. The executable example lives in
`connectors/flight/src/test/java/org/accelerated/lucene/flight/JdbcClientTest.java`.

A prepared SELECT without parameters stores the validated statement for up to
five minutes. Execution rechecks access and opens a fresh snapshot. Close the
statement when done. At most 32 prepared handles per identity and 256 per
service can be live. Parameter binding, updates and transactions are unsupported.

## Discover schemas and types

Use Flight SQL `GetCatalogs`, `GetDbSchemas`, `GetTableTypes` and `GetTables`
to discover the `opensearch` catalog, `default` schema and accessible tables.
Request the schema in `GetTables` to see the Arrow fields allowed by the
current reader. A field absent from all visible segment field metadata can be
missing even if the index mapping defines it. Schema discovery opens a reader
for each matching candidate, so use narrow name patterns on busy nodes.

`GetSqlInfo` reports a read-only SQL service without transactions or bulk
ingestion. `GetXdbcTypeInfo` lists BIGINT, INTEGER, REAL, DOUBLE, VARCHAR and
BOOLEAN. Use the statement schema for computed values and complex types.

## Limits and errors

| Resource | Current limit |
|---|---|
| SQL statement | 64 KiB in UTF-8 |
| Query count | 16 per node, four per identity |
| Query lifetime | 60 seconds including time waiting for ticket redemption |
| Inactivity | 30 seconds between pulls or waiting for a client to accept data |
| Encoded IPC fragment | 8 MiB, including dictionaries in the fragment |
| Service Arrow allocations | 256 MiB per query within a 2 GiB root allocator |
| Host query | [SQL limits](../settings.md#sql), including the 10,000-row default and 30-second default deadline |

The first applicable limit wins. The Arrow allocator limit covers Arrow buffers.
Budget separately for the Java heap, TLS, gRPC, the OpenSearch request breaker
and pinned index segments. Use a narrower projection or a smaller result when
an IPC fragment exceeds the limit.

| Symptom | Check |
|---|---|
| TLS handshake fails | Certificate name, chain, expiry and client CA on the gRPC listener |
| Unauthenticated or forbidden | Authorization header on each RPC, Security plugin user context and index permissions |
| Missing ticket or lease | Node affinity, elapsed time, changed identity, duplicate use or index replacement |
| Arrow warns about AddWritableBuffer | OpenSearch uses shaded Netty. Arrow can use its copying path. Check throughput and CPU before sizing the service. |
| Capacity exhausted | Active readers, slow clients and per-user concurrency |
| Interrupted stream | Host timeout, breaker, shard closure, KMS availability and client cancellation |

## Monitor the service

Read the `flight` object in `GET /_plugins/accelerated/stats` on the serving
node. Counters reset on node restart and contain no query text, client
identities, credentials or ticket values.

| Attribute | Interpretation |
|---|---|
| `ActiveLeases` | Queries opening, awaiting redemption or streaming |
| `PreparedHandles` | Live prepared statements, including idle ones |
| `AllocatedBytes` | Current Arrow allocation against the service root limit |
| `Admissions` | Reserved query slots, including schema checks and prepares |
| `Rejected` | Query or prepared handle capacity refusals at the service |
| `Cancelled` | Leases cancelled by a client, expiry or shutdown |
| `Completed` | Query streams that finished sending successfully |
| `Batches`, `Rows` | Batches and rows handed to Flight, including partial streams |

If refusals rise while leases remain near 16, check client consumption and
OpenSearch latency. After draining traffic, check that leases return to zero.
Compare allocation against the configured root limit separately from process RSS.
Admissions can exceed completions during metadata discovery. Use Security audit
logs on the node to track access decisions. Protect audit storage and review
request-body logging before allowing queries that contain sensitive literals.

## Encryption and key changes

Use the host's [encrypted store](../learn/encryption.md). The native reader is
acquired from the OpenSearch searcher, and keys stay under the existing store
provider. TLS protects data in transit. Authorized clients receive decrypted
results and must protect them. KMS cache expiry alone does not establish a
deadline for stopping an already-open stream. Test active queries and fresh
queries separately during rotation and revocation.

### What revocation stops

In the local test the client obtained the schema, the operator changed the
provider state, then the client requested its first record batch. The test
used a two-document index with one document visible to the reader.

| Change | Observed result |
|---|---|
| Rotate the wrapping key | The existing lease returned the permitted row. The old index also reopened successfully. |
| Revoke the old key after schema delivery | The pinned reader returned the permitted row without another unwrap. |
| Close the index and reopen with the old key revoked | The provider denied the unwrap and Flight returned no rows. |
| Reopen the separate index written with the new key | The permitted row remained readable. |
| Change document access under the same role name | The next pull on the old lease was refused. |

A key revocation alone cannot guarantee immediate query cancellation. For
urgent containment, withdraw read permission and stop active streams. Treat
rows already delivered to a client as data outside the node's control.

### Rehearse a key change

1. Use a disposable encrypted index with the production provider type and a
   test key. Verify the same allowed rows through Flight and OpenSearch search.
2. Rotate the provider key. Write and flush another segment. Reopen the index
   and check that both generations remain readable to the same principal.
3. Measure what happens to a stream opened before revocation separately from
   a cold read. Already decrypted buffers and pinned readers can outlive key
   caches. Record when new unwraps stop and when existing streams end.
4. Verify the provider records a denial on a cold open of the revoked generation.
   A transport error by itself does not establish key enforcement. Check that
   a separate index encrypted only under the new key still reopens and reads.
   Restore access to any historical key required for test data recovery.

The automated fixture supplies an OpenSearch `CryptoKeyProviderPlugin` with
two temporary AES wrapping keys held in the node JVM. It sets both key cache
TTLs to zero and checks a provider denial on reopen. This exercises the store
interface without network, cloud IAM or a remote KMS. The fixture cannot
recover data after process exit. It is built only in the test harness.

## Embed the producer in another service

The bundled service uses `OpenSearchHost`. For a service with its own
identity and storage APIs, use `SnapshotHost` with a bounded Arrow allocator
and a TLS listener. The service provides an authority and a snapshot store.

```java
SnapshotHost host = new SnapshotHost(authority, storage);
QueryProducer producer = new QueryProducer(host, allocator);
```

Register the producer with your authenticated Flight server. Shut down the
server and producer before closing the allocator. Implement these interfaces
in the service.

* `SnapshotHost.Authority` authenticates each caller and authorizes the SQL.
  Return a `Grant` containing the verified identity, resolved resource ID and
  effective policy revision. Associate it with the credential expiry and
  authorization state in the host. Throw on denial. The adapter calls
  `revalidate` before and after each pull, including the schema.
* `SnapshotHost.Storage.acquire` atomically verifies the grant and pins one
  constrained snapshot. Apply filters and masking before the SQL engine
  plans the statement. The resource ID must resolve within the caller's
  tenant and cannot be a caller-selected directory.
* `SnapshotHost.Snapshot.pull` returns one bounded IPC fragment per call,
  starting with the schema and finishing with the eight-byte Arrow end
  marker in its own fragment. Respect the byte limit while encoding.
  `close` must interrupt pending reads and release resources. The host
  retains responsibility for cancellation and key-provider errors.

For hosts implementing `QueryProducer.Host` directly, the corresponding
contract is as follows.

| Call | Host responsibility |
|---|---|
| `authenticate(context)` | Validate the current RPC credentials and derive a stable tenant and principal from the verified identity. Reject missing or ambiguous identity. |
| `candidates(context)` | Return a bounded collection of candidate names for discovery. Return an empty list to disable discovery. |
| `open(context, sql, budget)` | Resolve a concrete resource and authorize the read while acquiring a snapshot. Apply document visibility, field filtering and masking before planning. Return one pull-driven IPC stream. Check `budget.remaining()` before each upstream call and bound the wait. |
| `redeem(context, sql, input, budget)` | Verify the caller and current effective policy against this exact stream before sending its cached schema. Refuse changed grants and unsupported controls. |

Install authentication middleware on **every** RPC, including metadata and
actions. Record authorization decisions in the host audit log. Ensure the
host binds each stream to the resource generation, identity and effective
policy. Recheck those conditions and storage access before publishing a batch.
If policy changes or the provider rejects a read, stop delivery and surface an
error. A truncated stream must raise an exception. Return the Arrow end marker
only for successful completion.

Keep the authorized reader pinned until the input closes. Closing it must be
safe during a blocked read, cancel outstanding work, release keys through the
host provider and release the reader exactly once. Enforce time, row, buffer and
concurrency limits at the host as well as the service. Never accept a filesystem
path from a managed SQL request.

For serverless deployments, keep the service instance and reader owner alive
for the entire request. Route ticket redemption, prepared statement operations
and cancellation to the same instance. Drain existing streams before scaling
down. An instance restart invalidates its tickets and handles. Reissue the
statement only if a fresh snapshot is acceptable. A retry can duplicate rows
already consumed from a partial stream.

The loopback fixture in `QueryProducerTest.java` exercises the adapter with
synthetic data. It changes authorization during a pull and verifies that no
fragment is returned. Replace the fixture authority and storage in production.

## Verify the transport

With OpenSSL and the Python dependencies above installed, run `bash scripts/verify-arrow-flight-clients.sh`.
The first Java client checks two batches, single-use tickets, tenant isolation,
authorization changes and cancellation. The second uses a temporary certificate,
mutual TLS and a synthetic node session with Java, JDBC and Python ADBC clients. Neither test exercises an actual encrypted shard.
To exercise a disposable local node, run `bash scripts/verify-arrow-flight.sh`
on Linux. It needs the plugin distribution, a local OpenSearch 3.9.0 installation
or access to its download, and room for a temporary node. The fixture creates
a restricted role with document and field restrictions and masking. It compares
ADBC output with authorized search results, verifies Java prepared reads and
metadata, checks the denied action in the Security audit log and holds a schema-only lease during
refresh, force merge and a concurrent count. The suite uses a local keystore
on both engines and the disposable provider for the key lifecycle check.

See [Flight SQL performance](../reference/benchmarks/arrow-flight.md) for
the secured ADBC workload and the [Arrow benchmark methodology](../reference/benchmarks/arrow-source.md)
for the separate in-process and Python transport baselines.
