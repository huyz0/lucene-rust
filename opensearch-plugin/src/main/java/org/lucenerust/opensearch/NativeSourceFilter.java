/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

/**
 * A {@code _source} with the members its request's filter drops left out, natively, before
 * OpenSearch's filter parses what is left ({@code source_filter.rs}): for a source that is not in
 * a fetch's native frames, such as the direct search's.
 */
final class NativeSourceFilter {
    private static final String SYMBOL = "ffi_source_prefilter";
    private static final MethodHandle PREFILTER = NativeLibrary.lookup().find(SYMBOL).isEmpty() ? null
        : NativeCall.bind(SYMBOL, FunctionDescriptor.of(JAVA_INT, ADDRESS, JAVA_LONG, ADDRESS, JAVA_LONG, ADDRESS, JAVA_LONG, ADDRESS));

    private NativeSourceFilter() {}

    /**
     * {@code length} bytes of {@code source} from {@code offset} with what {@code filter} ({@link
     * NativeStoredFieldsReader#sourceFilter(String[], String[])}) drops left out, or null to filter
     * the source as it is.
     */
    static byte[] prefilter(byte[] filter, byte[] source, int offset, int length) {
        if (PREFILTER == null || filter == null) {
            return null;
        }
        try (NativeCall.Scratch s = NativeCall.Scratch.open()) {
            MemorySegment f = s.alloc(filter.length);
            MemorySegment.copy(filter, 0, f, ValueLayout.JAVA_BYTE, 0, filter.length);
            MemorySegment in = s.alloc(Math.max(1, length));
            MemorySegment.copy(source, offset, in, ValueLayout.JAVA_BYTE, 0, length);
            MemorySegment out = s.alloc(Math.max(1, length));
            MemorySegment len = s.alloc(Long.BYTES);
            int rc;
            try {
                rc = (int) PREFILTER.invokeExact(f, (long) filter.length, in, (long) length, out, (long) length, len);
            } catch (Throwable t) {
                throw NativeCall.rethrow(t);
            }
            long n = len.get(JAVA_LONG, 0);
            if (rc != NativeBridge.OK || n < 0 || n > length) {
                return null;
            }
            return out.asSlice(0, n).toArray(ValueLayout.JAVA_BYTE);
        }
    }
}
