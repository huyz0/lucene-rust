/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.opensearch.core.common.bytes;

import java.nio.ByteBuffer;

import org.apache.lucene.util.BytesRef;

/** Compile-only signatures for the optional transport contract. Never packaged. */
public abstract class DirectResponseBytes extends AbstractBytesReference {
    protected DirectResponseBytes(ByteBuffer[] parts) { throw new AssertionError(); }
    public abstract void retainTransport();
    public abstract void releaseTransport();

    @Override
    public final byte get(int index) { throw new AssertionError(); }
    @Override
    public final int length() { throw new AssertionError(); }
    @Override
    public final long ramBytesUsed() { throw new AssertionError(); }
    @Override
    public final BytesRef toBytesRef() { throw new AssertionError(); }
    @Override
    public final BytesReference slice(int from, int length) { throw new AssertionError(); }
}
