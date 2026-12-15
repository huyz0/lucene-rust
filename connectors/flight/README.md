# Arrow Flight SQL transport

OpenSearch owns the secure gRPC listener. The `-Pflight` build loads Arrow and protobuf 4 in a private class loader inside the node JVM. The producer in this directory takes a host
that authenticates each RPC, authorizes statements, and supplies a leased
Arrow IPC input stream. It accepts no filesystem paths from clients.

For a standalone or serverless host, implement `SnapshotHost.Authority`
and `SnapshotHost.Storage`. The adapter rejects identity mismatches, checks
authorization before and after pulling each bounded IPC fragment, and closes
the acquired snapshot once. The loopback test supplies runnable fixtures for
both interfaces.

See the [node guide](../../site/src/guides/flight.md) for startup, permissions and limits.

## Check the Java transport

Install OpenSSL and the Python clients with `python -m pip install -r connectors/flight/requirements-test.txt`. Set `FLIGHT_PYTHON` to that interpreter. Run `bash scripts/verify-arrow-flight-clients.sh` with JDK 25 available as
`JAVA_HOME_25_X64` or `JAVA_HOME_25_ARM64` and a Gradle-compatible JDK as
`JAVA_HOME`. The script resolves the flight group through the repository's
verified dependency project and starts an ephemeral loopback test server.

The Java Flight SQL client reads two batches, including a value above the
32-bit integer range. The fixture checks tenant isolation, single-use tickets,
permission changes between planning and retrieval, cancellation, and release
of both host leases and Arrow allocations.

This test uses a synthetic identity provider and a fixed IPC payload. It
does not establish compatibility with the OpenSearch Security plugin, BYOK
or external TLS connections. A second test exercises mTLS with a synthetic node session and an ephemeral OpenSSL certificate. It runs the standalone JDBC driver in a separate JVM and verifies a real ADBC result through PyArrow, DuckDB and Polars.

## Query lifetime

GetFlightInfo opens the host stream to obtain the result schema and reserves
its snapshot. DoGet checks the authenticated tenant and principal and asks
the host to validate the exact lease again. The OpenSearch adapter requires
identical credentials and fetches one bounded, policy-checked fragment before
sending the cached schema. An opaque ticket can be claimed
once. Clients read one endpoint on the same connection. Query execution and
pending tickets share a 60-second budget. The producer admits at most 16
queries in total and four per identity. It limits each child allocator to
256 MiB and stops waiting after 30 seconds of outbound backpressure.

The host must honor cancellation on input close and surface an interrupted
IPC stream as an error. The host controls its own upstream deadlines, index
selection, reader lifetime and access policy. A caller must never substitute
a filesystem reader for a managed shard.

Run `bash scripts/verify-arrow-flight.sh` with the packaged plugin for the
real-node checks. The test obtains the schema before changing the disposable
wrapping key, compares an active reader with a cold reopen and checks a
separate index under the new key. It also checks that changing an effective
document filter invalidates the old lease while the role name stays constant.
See [key lifecycle results](../../site/src/guides/flight.md#what-revocation-stops).
