/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch;

import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodHandle;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicLong;

import static java.lang.foreign.ValueLayout.ADDRESS;
import static java.lang.foreign.ValueLayout.JAVA_INT;
import static java.lang.foreign.ValueLayout.JAVA_LONG;

/** One listener's verifier and policy. Never pass a principal name from a request to the search check. */
final class NativeSearchSecurity implements AutoCloseable {
    // Match security.rs and bound native scratch even if the surrounding node increases its HTTP header limit.
    static final int MAX_CREDENTIAL_BYTES = 8192;
    static final int MAX_POLICY_BYTES = 1048576;
    private static final MethodHandle OPEN = NativeCall.bind("ffi_security_open",
        FunctionDescriptor.of(JAVA_INT, JAVA_INT, ADDRESS, JAVA_LONG, ADDRESS, JAVA_LONG, ADDRESS));
    private static final MethodHandle APPLY = NativeCall.bind("ffi_security_apply",
        FunctionDescriptor.of(JAVA_INT, JAVA_LONG, JAVA_INT, JAVA_LONG, ADDRESS, JAVA_LONG));
    private static final MethodHandle CLOSE = NativeCall.bind("ffi_security_close", FunctionDescriptor.of(JAVA_INT, JAVA_LONG));

    private final AtomicLong handle = new AtomicLong();

    /** Consumes the verifier or fingerprint. Policy bytes contain grants only. */
    private NativeSearchSecurity(int mode, byte[] config, byte[] policy) {
        try (Arena arena = Arena.ofConfined()) {
            if (config.length == 0 || config.length > MAX_CREDENTIAL_BYTES || policy.length == 0 || policy.length > MAX_POLICY_BYTES) {
                throw new IllegalArgumentException("invalid search security configuration size");
            }
            MemorySegment data = arena.allocateFrom(java.lang.foreign.ValueLayout.JAVA_BYTE, config);
            try {
                MemorySegment grants = arena.allocateFrom(java.lang.foreign.ValueLayout.JAVA_BYTE, policy);
                MemorySegment out = arena.allocate(JAVA_LONG);
                int status = (int) OPEN.invokeExact(mode, data, data.byteSize(), grants, grants.byteSize(), out);
                if (status != 0) throw new IllegalArgumentException("invalid search security configuration");
                handle.set(out.get(JAVA_LONG, 0));
            } finally {
                data.fill((byte) 0);
            }
        } catch (Throwable t) {
            throw NativeCall.rethrow(t);
        } finally {
            Arrays.fill(config, (byte) 0);
        }
    }

    static NativeSearchSecurity basic(byte[] config, byte[] policy) {
        return new NativeSearchSecurity(1, config, policy);
    }

    static NativeSearchSecurity proxy(byte[] fingerprint, byte[] policy) {
        return new NativeSearchSecurity(2, fingerprint, policy);
    }

    private boolean apply(int op, long generation, byte[] input) {
        long id = handle.get();
        if (id == 0 || input.length == 0 || input.length > (op == 3 ? MAX_POLICY_BYTES : MAX_CREDENTIAL_BYTES)) return false;
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment bytes = arena.allocateFrom(java.lang.foreign.ValueLayout.JAVA_BYTE, input);
            try {
                return (int) APPLY.invokeExact(id, op, generation, bytes, bytes.byteSize()) == 0;
            } finally {
                bytes.fill((byte) 0);
            }
        } catch (Throwable t) {
            throw NativeCall.rethrow(t);
        }
    }

    /** The caller supplies a private decoded copy. It is always cleared here. */
    Subject authenticate(byte[] decoded) {
        try {
            if (!apply(1, 0, decoded)) return null;
            int end = 0;
            while (end < decoded.length && decoded[end] != ':') end++;
            return new Subject(new String(decoded, 0, end, StandardCharsets.US_ASCII));
        } finally {
            Arrays.fill(decoded, (byte) 0);
        }
    }

    /** The digest must come from the authenticated TLS session. */
    Subject fromProxy(byte[] peer, String user) {
        if (peer.length != 32 || user.length() > MAX_CREDENTIAL_BYTES) return null;
        byte[] name = user.getBytes(StandardCharsets.UTF_8);
        byte[] data = Arrays.copyOf(peer, Math.addExact(peer.length, name.length));
        System.arraycopy(name, 0, data, peer.length, name.length);
        return apply(2, 0, data) ? new Subject(user) : null;
    }

    boolean publish(byte[] policy) {
        return apply(3, 0, policy);
    }

    final class Subject {
        private final String user;

        private Subject(String user) {
            this.user = user;
        }

        String user() {
            return user;
        }

        /** The identity for this call is fixed by the successful authentication that created the subject. */
        boolean permits(String index, String uuid, long generation, boolean shard) {
            return check(shard ? 5 : 4, index, uuid, generation);
        }

        boolean permitsIndex(String index, String uuid, long generation) {
            return check(6, index, uuid, generation);
        }

        private boolean check(int operation, String index, String uuid, long generation) {
            if (index.indexOf(0) >= 0 || uuid.indexOf(0) >= 0 || generation <= 0) return false;
            return apply(operation, generation, (user + '\0' + index + '\0' + uuid).getBytes(StandardCharsets.UTF_8));
        }
    }

    @Override
    public void close() {
        long id = handle.getAndSet(0);
        if (id == 0) return;
        try {
            int status = (int) CLOSE.invokeExact(id);
            if (status != 0) throw new IllegalStateException("cannot close search security handle");
        } catch (Throwable t) {
            throw NativeCall.rethrow(t);
        }
    }
}
