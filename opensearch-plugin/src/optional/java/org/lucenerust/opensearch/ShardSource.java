/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import org.opensearch.core.common.bytes.BytesArray;

/** Link once against the optional factory. Stock cores serialize the ordinary array. */
interface ShardSource {
    BytesArray take(byte[] source);

    static ShardSource link() {
        try {
            return BytesArray::takeOwnership;
        } catch (NoSuchMethodError missing) {
            return null;
        }
    }
}
