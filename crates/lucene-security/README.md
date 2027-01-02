# Search authorization policy

This crate evaluates exact grants for a verified principal and one concrete index.
It has no network listener or global state. Adding the crate
alone enables no access. An example policy is

```json
{
  "generation": 1,
  "grants": [
    {"realm": "basic", "user": "alice", "index": "logs", "uuid": "abc123"}
  ]
}
```

Both `basic` and `proxy` are supported. They are separate identity domains.
Each entry in `grants` permits full reads through the search and accelerated shard actions
only. Wildcard patterns, document and field restrictions, masking, extra keys,
duplicate keys and duplicate grants are rejected. An optional `index_grants` list uses the same shape for
explicit index and create operations on existing concrete indices. It grants
no reads. An omitted list grants no writes. Validate all items in a bulk before
dispatch. Updates, deletes, automatic index creation and pipelines are outside
this contract. Empty lists revoke both permissions. A generation is a positive integer that fits in a signed Java long.

An adapter must authenticate the caller, limit input before parsing, validate
the request shape and supply the local concrete index name and UUID. Exclude
aliases, hidden or system indices, cross-cluster operations and restricted
readers before calling. Never take a realm, generation or identity directly from
an untrusted request. Check authorization at both admission and shard execution.

Publish only complete, validated snapshots from a trusted policy authority.
Within an instance, a publication must advance the generation. A rejected update
leaves the previous snapshot intact. A check that has already returned does not
cancel running work. Generations alone do not prove that two machines have the
same policy. Deployment must ensure consistent contents per generation and
prevent rollback across restarts before allowing remote operations.

## Listener identity contract

A listener selects one account verifier or a dedicated mTLS proxy. The Java
adapter must bound verification concurrency, authenticate TLS, reject ambiguous
credential sources and validate any forwarding context before using this API.
The native handle is bound to one authentication realm. A permission check
expects a principal that has already been authenticated by this handle or a
trusted node. It does not validate an arbitrary name on its own.

Basic configuration contains a 16-byte random salt, a 32-byte PBKDF2-HMAC-SHA256
verifier (600,000 iterations) and one ASCII service account name, in that order.
It does not accept a password or an OpenSearch Security bcrypt database.
The first successful verification caches one HMAC tag under a fresh in-memory
key. Every later check verifies the whole password against that tag. Rotate by
replacing the handle, including its cache. Caller-owned credential arrays are
cleared on return. Never log headers, secrets, verifiers or native input.

Proxy configuration is a SHA-256 fingerprint of the trusted proxy leaf.
After normal mTLS chain and purpose validation, the adapter must obtain the
leaf from the actual TLS session and supply its digest. The only identity
assertion is a single username. No client-selected roles or policy generations
are accepted. The Java bridge limits credential buffers to 8 KiB and policy
documents to 1 MiB. It does not install a listener or a REST endpoint.
