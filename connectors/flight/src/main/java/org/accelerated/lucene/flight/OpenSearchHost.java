/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import org.accelerated.lucene.flight.NodeSession.Page;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.concurrent.CancellationException;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicBoolean;
import org.apache.arrow.flight.CallStatus;
import org.apache.arrow.flight.FlightProducer.CallContext;
import org.apache.arrow.flight.FlightRuntimeException;

/** Every fragment runs through the authorized OpenSearch action on this node. */
public final class OpenSearchHost implements QueryProducer.Host {
    private final java.util.List<String> tables;

    public OpenSearchHost(java.util.List<String> candidates) {
        tables = candidates.stream().map(String::strip).filter(s -> !s.isEmpty()).distinct().sorted().toList();
        if (tables.size() > 128 || tables.stream().anyMatch(s -> s.length() > 255)) {
            throw new IllegalArgumentException("Flight discovery accepts at most 128 index names of up to 255 characters");
        }
    }

    @Override
    public java.util.List<String> candidates(CallContext context) {
        session();
        return tables;
    }

    private static NodeSession session() {
        NodeSession caller = NodeSession.CURRENT.get();
        if (caller == null) throw CallStatus.UNAUTHENTICATED.toRuntimeException();
        return caller;
    }

    @Override
    public QueryProducer.Identity authenticate(CallContext context) {
        return new QueryProducer.Identity(session().scope(), session().principal());
    }

    @Override
    public void redeem(CallContext context, String sql, InputStream input, QueryProducer.Budget budget) throws IOException {
        NodeSession current = session();
        if (!(input instanceof LocalStream stream) || !stream.caller.principal().equals(current.principal())
            || !stream.caller.scope().equals(current.scope()) || !stream.caller.grant().equals(current.grant()) || !stream.sql.equals(sql)) {
            throw CallStatus.UNAUTHORIZED.toRuntimeException();
        }
        stream.caller = current;
        page(current, sql, "CHECK", "", 0, stream, budget);
        // Consume no rows yet. Require one fresh, lease-bound NEXT under the current
        // policy before Flight can publish the schema already cached by GetFlightInfo.
        if (stream.offset != stream.data.length || !stream.availablePage(budget)) {
            throw new IOException("Invalid schema boundary");
        }
    }

    @Override
    public InputStream open(CallContext context, String sql, QueryProducer.Budget budget) throws IOException {
        NodeSession caller = session();
        page(caller, sql, "CHECK", "", 0, null, budget);
        Page first = page(caller, sql, "OPEN", "", 0, null, budget);
        if (!first.lease().matches("[A-Za-z0-9_-]{43}") || first.data().length == 0) {
            if (!first.lease().isEmpty()) caller.execute(sql, "CLOSE", first.lease(), 0);
            throw new IOException("Missing Arrow lease or schema");
        }
        return new LocalStream(caller, sql, first);
    }

    private Page page(NodeSession caller, String sql, String operation, String lease, long sequence,
                      LocalStream owner, QueryProducer.Budget budget)
        throws IOException {
        if (budget != null) budget.remaining();
        var pending = caller.execute(sql, operation, lease, sequence);
        boolean delivered = false;
        try {
            if (owner != null) {
                owner.inFlight = pending;
                if (owner.closed.get()) throw CallStatus.CANCELLED.toRuntimeException();
            }
            while (budget != null && !pending.isDone()) {
                long nanos = Math.min(TimeUnit.MILLISECONDS.toNanos(100), budget.remaining().toNanos());
                try {
                    pending.get(nanos, TimeUnit.NANOSECONDS);
                } catch (TimeoutException waiting) {
                    // Check the caller again while the node action is pending.
                }
            }
            Page result = pending.get(operation.equals("CLOSE") ? 5 : 60, TimeUnit.SECONDS);
            delivered = true;
            return result;
        } catch (ExecutionException e) {
            var status = switch (io.grpc.Status.fromThrowable(e.getCause()).getCode()) {
                case INVALID_ARGUMENT -> CallStatus.INVALID_ARGUMENT;
                case UNAUTHENTICATED -> CallStatus.UNAUTHENTICATED;
                case PERMISSION_DENIED -> CallStatus.UNAUTHORIZED;
                case NOT_FOUND -> CallStatus.NOT_FOUND;
                case DEADLINE_EXCEEDED -> CallStatus.TIMED_OUT;
                case RESOURCE_EXHAUSTED -> CallStatus.RESOURCE_EXHAUSTED;
                default -> CallStatus.UNAVAILABLE;
            };
            throw status.toRuntimeException();
        } catch (TimeoutException e) {
            throw CallStatus.TIMED_OUT.toRuntimeException();
        } catch (CancellationException e) {
            throw CallStatus.CANCELLED.toRuntimeException();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw CallStatus.CANCELLED.toRuntimeException();
        } finally {
            if (owner != null) owner.inFlight = null;
            if (!delivered && operation.equals("OPEN")) {
                // An action can publish the lease while cancellation unwinds this call.
                // Keep the response observable and close it on either side of that race.
                pending.thenAccept(first -> caller.execute(sql, "CLOSE", first.lease(), 0));
            } else if (!delivered) {
                pending.cancel(true);
            }
        }
    }

    private final class LocalStream extends InputStream {
        private volatile NodeSession caller;
        private final String sql;
        private final String lease;
        private final AtomicBoolean closed = new AtomicBoolean();
        private byte[] data;
        private int offset;
        private long sequence = 1;
        private boolean end;
        private volatile CompletableFuture<?> inFlight;

        LocalStream(NodeSession caller, String sql, Page first) {
            this.caller = caller;
            this.sql = sql;
            this.lease = first.lease();
            this.data = first.data();
        }

        @Override
        public int read() throws IOException {
            return availablePage(null) ? Byte.toUnsignedInt(data[offset++]) : -1;
        }

        @Override
        public int read(byte[] dest, int start, int length) throws IOException {
            java.util.Objects.checkFromIndexSize(start, length, dest.length);
            if (length == 0) return 0;
            if (!availablePage(null)) return -1;
            int n = Math.min(length, data.length - offset);
            System.arraycopy(data, offset, dest, start, n);
            offset += n;
            return n;
        }

        private boolean availablePage(QueryProducer.Budget budget) throws IOException {
            if (closed.get()) throw new IOException("Closed Arrow stream");
            if (offset < data.length) return true;
            if (end) return false;
            Page next = page(caller, sql, "NEXT", lease, sequence++, this, budget);
            if (closed.get() || !lease.equals(next.lease()) || next.data().length == 0) {
                throw new IOException("Incomplete Arrow stream");
            }
            data = next.data();
            offset = 0;
            // The host sends the IPC end marker as a separate, guarded fragment.
            end = data.length == 8 && Arrays.equals(data, new byte[] {-1, -1, -1, -1, 0, 0, 0, 0});
            return true;
        }

        @Override
        public void close() throws IOException {
            if (closed.compareAndSet(false, true)) {
                var pending = inFlight;
                if (pending != null) pending.cancel(true);
                try {
                    page(caller, sql, "CLOSE", lease, 0, null, null);
                } catch (FlightRuntimeException e) {
                    throw new IOException("Could not close Arrow lease", e);
                }
            }
        }
    }

}
