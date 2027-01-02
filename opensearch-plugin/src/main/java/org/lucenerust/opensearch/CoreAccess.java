/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.util.BytesRef;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.index.fieldvisitor.FieldsVisitor;

/** Class literals and unbound method references resolve once at plugin startup. */
final class CoreAccess {
    private CoreAccess() {}

    private static boolean hasDirectResponseClass() {
        try {
            // Older experimental cores lacked cleanup on a failed header.
            return org.opensearch.core.common.bytes.DirectResponseBytes.class != null
                && org.opensearch.http.PendingHttpResponse.class != null;
        } catch (NoClassDefFoundError missing) {
            String name = missing.getMessage();
            if (!"org/opensearch/core/common/bytes/DirectResponseBytes".equals(name)
                && !"org/opensearch/http/PendingHttpResponse".equals(name)) throw missing;
            return false;
        }
    }

    private static final ShardSource SHARD = ShardSource.link();
    private static final OwnedSource OWNED = OwnedSource.link();
    static final boolean DIRECT = hasDirectResponseClass();
    static final boolean STORED = OWNED != null;

    static void initialize() {
        // Force initialization before any searches run.
    }

    static void binary(FieldsVisitor visitor, FieldInfo field, BytesRef value) {
        if (STORED) OWNED.accept(visitor, field, value);
        else visitor.binaryField(field, value);
    }

    /** Only pass a detached array that the visitor will never reuse. */
    static BytesArray shardSource(byte[] source) {
        return SHARD == null ? new BytesArray(source) : SHARD.take(source);
    }

    static SourceLease lease() {
        return DIRECT ? new SourceLease() : null;
    }
}
