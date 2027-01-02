/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.opensearch.core.common.bytes;

/** Compile-only signature for the optional outbound transport contract. Never packaged. */
public final class BytesArray {
    private BytesArray() {}

    public static BytesArray takeOwnership(byte[] bytes) { throw new AssertionError(); }
}
