/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.opensearch.index.fieldvisitor;

import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.util.BytesRef;

/** Compile-only signature. OpenSearch supplies the actual visitor at runtime. */
public abstract class FieldsVisitor {
    public abstract void ownedBinaryField(FieldInfo field, BytesRef value);
}
