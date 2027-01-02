# Search authorization policy

This crate evaluates exact grants for a verified principal and one concrete index.
It has no network listener, credential verifier or global state. Adding the crate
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
Every grant permits full reads through the search and accelerated shard actions
only. Wildcard patterns, document and field restrictions, masking, extra keys,
duplicate keys and duplicate grants are rejected. An empty grant list revokes
all access. A generation is a positive integer that fits in a signed Java long.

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
