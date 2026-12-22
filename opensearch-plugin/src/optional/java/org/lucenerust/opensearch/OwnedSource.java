/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.apache.lucene.index.FieldInfo;
import org.apache.lucene.util.BytesRef;
import org.opensearch.index.fieldvisitor.FieldsVisitor;

/** Compiled against the optional visitor signature. Link once, before serving requests. */
interface OwnedSource {
    void accept(FieldsVisitor visitor, FieldInfo field, BytesRef value);

    static OwnedSource link() {
        try {
            return FieldsVisitor::ownedBinaryField;
        } catch (NoSuchMethodError missing) {
            return null;
        }
    }
}
