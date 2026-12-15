/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.atomic.AtomicBoolean;
import org.apache.arrow.flight.CallStatus;
import org.apache.arrow.flight.FlightProducer.CallContext;
import org.accelerated.lucene.flight.QueryProducer.Identity;

/** Embeds Flight SQL in a service that already owns its identity and snapshot APIs. */
public final class SnapshotHost implements QueryProducer.Host {
    /** Immutable host decision. Use stable resource IDs and opaque policy revisions. */
    public record Grant(Identity owner, String resource, String policyRevision) {
        public Grant {
            Objects.requireNonNull(owner);
            if (resource == null || resource.isBlank() || policyRevision == null || policyRevision.isBlank()) {
                throw CallStatus.UNAUTHORIZED.toRuntimeException();
            }
        }
    }

    public interface Authority {
        Identity authenticate(CallContext context);
        default List<String> candidates(Identity owner) { return List.of(); }
        /** Resolve one read-only statement, enforce access and audit the decision. */
        Grant authorize(Identity owner, String sql);
        /** Refuse expired credentials, withdrawn access, unsupported or changed policy. */
        void revalidate(Grant grant);
    }

    @FunctionalInterface
    public interface Storage {
        /** Acquire one authorized generation atomically. Apply policy before planning. */
        Snapshot acquire(Grant grant, String sql) throws IOException;
    }

    public interface Snapshot extends AutoCloseable {
        /** Return schema, then IPC fragments, then a standalone eight-byte end marker.
         * Enforce the supplied byte budget while encoding and propagate storage failures. */
        byte[] pull(int maxBytes) throws IOException;
        /** Must unblock pull and release this snapshot even if invoked from another thread. */
        @Override void close() throws IOException;
    }

    private final Authority authority;
    private final Storage storage;

    public SnapshotHost(Authority authority, Storage storage) {
        this.authority = Objects.requireNonNull(authority);
        this.storage = Objects.requireNonNull(storage);
    }

    @Override public Identity authenticate(CallContext context) {
        Identity owner = authority.authenticate(context);
        if (owner == null) throw CallStatus.UNAUTHENTICATED.toRuntimeException();
        return owner;
    }

    @Override public List<String> candidates(CallContext context) {
        var names = authority.candidates(authenticate(context));
        if (names.size() > 128 || names.stream().anyMatch(name -> name.length() > 255)) {
            throw CallStatus.RESOURCE_EXHAUSTED.toRuntimeException();
        }
        return names.stream().distinct().sorted().toList();
    }

    private Grant resolve(CallContext context, String sql) {
        Identity owner = authenticate(context);
        Grant grant = authority.authorize(owner, sql);
        if (grant == null || !owner.equals(grant.owner())) throw CallStatus.UNAUTHORIZED.toRuntimeException();
        return grant;
    }

    @Override public void redeem(CallContext context, String sql, InputStream input, QueryProducer.Budget budget) {
        budget.remaining();
        if (!(input instanceof Stream stream) || !stream.grant.equals(resolve(context, sql))) {
            throw CallStatus.UNAUTHORIZED.toRuntimeException();
        }
        authority.revalidate(stream.grant);
    }

    @Override public InputStream open(CallContext context, String sql, QueryProducer.Budget budget) throws IOException {
        Grant grant = resolve(context, sql);
        budget.remaining();
        return new Stream(grant, Objects.requireNonNull(storage.acquire(grant, sql)));
    }

    private final class Stream extends InputStream {
        private static final int MAX_BYTES = 8 << 20;
        private static final byte[] END = {-1, -1, -1, -1, 0, 0, 0, 0};
        private final Grant grant;
        private final Snapshot snapshot;
        private final AtomicBoolean closed = new AtomicBoolean();
        private byte[] chunk = new byte[0];
        private int offset;
        private boolean end;

        Stream(Grant grant, Snapshot snapshot) {
            this.grant = grant;
            this.snapshot = snapshot;
        }

        private boolean ready() throws IOException {
            if (closed.get()) throw new IOException("Snapshot closed");
            if (offset < chunk.length) return true;
            if (end) return false;
            authority.revalidate(grant);
            byte[] next = snapshot.pull(MAX_BYTES);
            if (next == null || next.length == 0 || next.length > MAX_BYTES) {
                throw new IOException("Invalid snapshot fragment");
            }
            authority.revalidate(grant);
            if (closed.get()) throw new IOException("Snapshot closed");
            end = Arrays.equals(next, END);
            chunk = next;
            offset = 0;
            return true;
        }

        @Override public int read() throws IOException {
            return ready() ? Byte.toUnsignedInt(chunk[offset++]) : -1;
        }

        @Override public int read(byte[] target, int start, int size) throws IOException {
            Objects.checkFromIndexSize(start, size, target.length);
            if (size == 0) return 0;
            if (!ready()) return -1;
            int n = Math.min(size, chunk.length - offset);
            System.arraycopy(chunk, offset, target, start, n);
            offset += n;
            return n;
        }

        @Override public void close() throws IOException {
            if (closed.compareAndSet(false, true)) snapshot.close();
        }
    }
}
