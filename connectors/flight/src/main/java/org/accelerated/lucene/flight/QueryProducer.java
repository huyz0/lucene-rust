/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import com.google.protobuf.Any;
import com.google.protobuf.ByteString;
import com.google.protobuf.InvalidProtocolBufferException;
import java.io.IOException;
import java.io.InputStream;
import java.security.SecureRandom;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import org.apache.arrow.flight.CallStatus;
import org.apache.arrow.flight.CancelFlightInfoRequest;
import org.apache.arrow.flight.CancelStatus;
import org.apache.arrow.flight.FlightDescriptor;
import org.apache.arrow.flight.FlightEndpoint;
import org.apache.arrow.flight.FlightInfo;
import org.apache.arrow.flight.FlightRuntimeException;
import org.apache.arrow.flight.Result;
import org.apache.arrow.flight.SchemaResult;
import org.apache.arrow.flight.sql.impl.FlightSql.ActionClosePreparedStatementRequest;
import org.apache.arrow.flight.sql.impl.FlightSql.ActionCreatePreparedStatementRequest;
import org.apache.arrow.flight.sql.impl.FlightSql.ActionCreatePreparedStatementResult;
import org.apache.arrow.flight.sql.impl.FlightSql.CommandPreparedStatementQuery;
import org.apache.arrow.flight.Ticket;
import org.apache.arrow.flight.sql.impl.FlightSql.CommandStatementQuery;
import org.apache.arrow.flight.sql.impl.FlightSql.TicketStatementQuery;
import org.apache.arrow.memory.BufferAllocator;
import org.apache.arrow.vector.ipc.ArrowStreamReader;
import org.apache.arrow.vector.types.pojo.Schema;

/** Read-only Flight SQL over an authenticated host's leased IPC streams. */
public final class QueryProducer extends FlightMetadata implements FlightMetricsMXBean {
    private final java.util.concurrent.atomic.LongAdder admissions = new java.util.concurrent.atomic.LongAdder();
    private final java.util.concurrent.atomic.LongAdder rejected = new java.util.concurrent.atomic.LongAdder();
    private final java.util.concurrent.atomic.LongAdder cancellations = new java.util.concurrent.atomic.LongAdder();
    private final java.util.concurrent.atomic.LongAdder completed = new java.util.concurrent.atomic.LongAdder();
    private final java.util.concurrent.atomic.LongAdder batches = new java.util.concurrent.atomic.LongAdder();
    private final java.util.concurrent.atomic.LongAdder rows = new java.util.concurrent.atomic.LongAdder();

    @Override public synchronized int getActiveLeases() { return queries.size(); }
    @Override public synchronized int getPreparedHandles() { return prepared.size(); }
    @Override public long getAllocatedBytes() { return allocator.getAllocatedMemory(); }
    @Override public long getAdmissions() { return admissions.sum(); }
    @Override public long getRejected() { return rejected.sum(); }
    @Override public long getCancelled() { return cancellations.sum(); }
    @Override public long getCompleted() { return completed.sum(); }
    @Override public long getBatches() { return batches.sum(); }
    @Override public long getRows() { return rows.sum(); }

    /** Tenant and principal must come from verified host credentials on every RPC. */
    public record Identity(String tenant, String principal) {
        public Identity {
            if (tenant == null || tenant.isBlank() || principal == null || principal.isBlank()) {
                throw CallStatus.UNAUTHENTICATED.toRuntimeException();
            }
        }
    }

    /** One cumulative query deadline. Check before starting each upstream operation. */
    public record Budget(long started, java.util.function.BooleanSupplier cancelled) {
        public java.time.Duration remaining() {
            if (cancelled.getAsBoolean()) throw CallStatus.CANCELLED.toRuntimeException();
            long left = TimeUnit.SECONDS.toNanos(60) - (System.nanoTime() - started);
            if (left <= 0) throw CallStatus.TIMED_OUT.toRuntimeException();
            return java.time.Duration.ofNanos(left);
        }
    }

    public interface Host {
        Identity authenticate(CallContext context);
        /** Bounded discovery candidates. Query authorization is still mandatory for each. */
        default List<String> candidates(CallContext context) { return List.of(); }
        /** Check the current caller against this exact lease before exposing even its schema. */
        void redeem(CallContext context, String sql, InputStream input, Budget budget) throws IOException;
        /**
         * Lease one authorized snapshot. Closing the input must cancel upstream work.
         * Report a truncated response as an IOException, never a clean EOF.
         */
        InputStream open(CallContext context, String sql, Budget budget) throws IOException;
    }

    private final SecureRandom random = new SecureRandom();
    private final Map<ByteString, Query> queries = new HashMap<>();
    private final ScheduledExecutorService timer = Executors.newSingleThreadScheduledExecutor();
    private boolean closed;

    public QueryProducer(Host host, BufferAllocator allocator) {
        super(host, allocator);
        timer.scheduleWithFixedDelay(this::expire, 1, 1, TimeUnit.SECONDS);
    }

    private static final class Query {
        final Identity owner;
        final String sql;
        final ByteString id;
        final long started = System.nanoTime();
        volatile boolean cancelled;
        volatile InputStream input;
        volatile ServerStreamListener downstream;
        BufferAllocator memory;
        ArrowStreamReader reader;
        boolean pending;

        Query(Identity owner, String sql, ByteString id) {
            this.owner = owner;
            this.sql = sql;
            this.id = id;
        }

        void interrupt() {
            cancelled = true;
            InputStream in = input;
            if (in != null) {
                try {
                    in.close();
                } catch (IOException ignored) {
                    // The worker still owns the reader and allocator.
                }
            }
        }

        void release() {
            try {
                if (reader != null) {
                    reader.close();
                } else if (input != null) {
                    input.close();
                }
            } catch (IOException ignored) {
                // Even a failed upstream close must release the memory reservation.
            } finally {
                if (memory != null) {
                    memory.close();
                }
            }
        }
    }

    private synchronized Query reserve(Identity owner, String sql) {
        if (closed) throw CallStatus.UNAVAILABLE.toRuntimeException();
        if (queries.size() >= 16 || queries.values().stream().filter(q -> q.owner.equals(owner)).count() >= 4) {
            rejected.increment();
            throw CallStatus.RESOURCE_EXHAUSTED.toRuntimeException();
        }
        byte[] key = new byte[32];
        random.nextBytes(key);
        Query query = new Query(owner, sql, ByteString.copyFrom(key));
        queries.put(query.id, query);
        admissions.increment();
        return query;
    }

    private void finish(Query q) {
        synchronized (this) {
            if (!queries.remove(q.id, q)) return;
        }
        q.release();
    }

    private void cancel(Query q) {
        boolean dispose;
        synchronized (this) {
            if (queries.get(q.id) != q || q.cancelled) return;
            cancellations.increment();
            q.cancelled = true;
            dispose = q.pending;
        }
        if (dispose) finish(q);
        else q.interrupt();
    }

    private synchronized List<Query> snapshot() {
        return List.copyOf(queries.values());
    }

    private record Prepared(Identity owner, CommandStatementQuery statement, long created) {
        boolean expired() {
            return System.nanoTime() - created >= TimeUnit.MINUTES.toNanos(5);
        }
    }

    private final Map<ByteString, Prepared> prepared = new HashMap<>();

    private synchronized ByteString save(Identity owner, CommandStatementQuery statement) {
        if (closed) throw CallStatus.UNAVAILABLE.toRuntimeException();
        if (prepared.size() >= 256 || prepared.values().stream().filter(p -> p.owner.equals(owner)).count() >= 32) {
            rejected.increment();
            throw CallStatus.RESOURCE_EXHAUSTED.toRuntimeException();
        }
        byte[] key = new byte[32];
        random.nextBytes(key);
        ByteString id = ByteString.copyFrom(key);
        prepared.put(id, new Prepared(owner, statement, System.nanoTime()));
        return id;
    }

    private synchronized CommandStatementQuery statement(ByteString id, Identity caller, boolean remove) {
        Prepared p = prepared.get(id);
        if (p == null || !p.owner.equals(caller) || p.expired()) throw CallStatus.NOT_FOUND.toRuntimeException();
        if (remove) prepared.remove(id);
        return p.statement;
    }

    @Override
    public void createPreparedStatement(ActionCreatePreparedStatementRequest request, CallContext context, StreamListener<Result> listener) {
        try {
            if (request.hasTransactionId()) throw CallStatus.UNIMPLEMENTED.toRuntimeException();
            CommandStatementQuery sql = CommandStatementQuery.newBuilder().setQuery(request.getQuery()).build();
            Query q = open(sql, context);
            Schema result;
            try {
                result = schema(q);
            } finally {
                finish(q);
            }
            // Only the validated SQL is retained. Every execution reopens a
            // current, authorized snapshot and gets a distinct one-use ticket.
            var response = ActionCreatePreparedStatementResult.newBuilder()
                .setPreparedStatementHandle(save(q.owner, sql))
                .setDatasetSchema(ByteString.copyFrom(result.serializeAsMessage()))
                .setParameterSchema(ByteString.copyFrom(new Schema(List.of()).serializeAsMessage()))
                .build();
            listener.onNext(new Result(Any.pack(response).toByteArray()));
            listener.onCompleted();
        } catch (FlightRuntimeException e) {
            listener.onError(e);
        }
    }

    @Override
    public void closePreparedStatement(ActionClosePreparedStatementRequest request, CallContext context, StreamListener<Result> listener) {
        try {
            statement(request.getPreparedStatementHandle(), host.authenticate(context), true);
            listener.onCompleted();
        } catch (FlightRuntimeException e) {
            listener.onError(e);
        }
    }

    @Override
    public FlightInfo getFlightInfoPreparedStatement(CommandPreparedStatementQuery command, CallContext context, FlightDescriptor descriptor) {
        return getFlightInfoStatement(statement(command.getPreparedStatementHandle(), host.authenticate(context), false), context, descriptor);
    }

    @Override
    public SchemaResult getSchemaPreparedStatement(CommandPreparedStatementQuery command, CallContext context, FlightDescriptor descriptor) {
        return getSchemaStatement(statement(command.getPreparedStatementHandle(), host.authenticate(context), false), context, descriptor);
    }

    private void expire() {
        synchronized (this) { prepared.values().removeIf(Prepared::expired); }
        for (Query q : snapshot()) {
            // gRPC can serialize onCancel behind an in-progress DoGet.
            // Poll the transport flag independently while a host read is blocked.
            ServerStreamListener listener = q.downstream;
            if (!q.cancelled && ((listener != null && listener.isCancelled())
                || System.nanoTime() - q.started >= TimeUnit.SECONDS.toNanos(60))) {
                Thread.startVirtualThread(() -> cancel(q));
            }
        }
    }

    private Query open(CommandStatementQuery statement, CallContext context) {
        if (statement.hasTransactionId()) throw CallStatus.UNIMPLEMENTED.toRuntimeException();
        if (statement.getQueryBytes().size() > 65536 || statement.getQuery().isBlank()) {
            throw CallStatus.INVALID_ARGUMENT.toRuntimeException();
        }
        Identity owner = host.authenticate(context);
        if (owner == null) throw CallStatus.UNAUTHENTICATED.toRuntimeException();
        Query q = reserve(owner, statement.getQuery());
        boolean success = false;
        try {
            Budget budget = new Budget(q.started, () -> q.cancelled || context.isCancelled());
            budget.remaining();
            q.memory = allocator.newChildAllocator("query", 0, 256L << 20);
            q.input = host.open(context, q.sql, budget);
            budget.remaining();
            if (q.cancelled || context.isCancelled()) throw CallStatus.CANCELLED.toRuntimeException();
            q.reader = new ArrowStreamReader(q.input, q.memory);
            q.reader.getVectorSchemaRoot();
            success = true;
            return q;
        } catch (IOException e) {
            throw CallStatus.UNAVAILABLE.withDescription("Could not open the query stream").toRuntimeException();
        } finally {
            if (!success) finish(q);
        }
    }

    private static Schema schema(Query q) {
        try {
            return q.reader.getVectorSchemaRoot().getSchema();
        } catch (IOException e) {
            throw CallStatus.INTERNAL.toRuntimeException();
        }
    }

    @Override
    public SchemaResult getSchemaStatement(CommandStatementQuery statement, CallContext context, FlightDescriptor descriptor) {
        Query q = open(statement, context);
        try {
            return new SchemaResult(schema(q));
        } finally {
            finish(q);
        }
    }

    @Override
    public FlightInfo getFlightInfoStatement(CommandStatementQuery statement, CallContext context, FlightDescriptor descriptor) {
        Query q = open(statement, context);
        try {
            TicketStatementQuery key = TicketStatementQuery.newBuilder().setStatementHandle(q.id).build();
            FlightEndpoint endpoint = new FlightEndpoint(new Ticket(Any.pack(key).toByteArray()));
            FlightInfo info = new FlightInfo(schema(q), descriptor, List.of(endpoint), -1, -1);
            synchronized (this) {
                if (q.cancelled || context.isCancelled()) throw CallStatus.CANCELLED.toRuntimeException();
                q.pending = true;
            }
            return info;
        } catch (RuntimeException error) {
            finish(q);
            throw error;
        }
    }

    private synchronized Query lookup(ByteString id, Identity caller, boolean claim) {
        Query q = queries.get(id);
        if (q == null || q.cancelled || !q.owner.equals(caller) || (claim && !q.pending)) {
            throw CallStatus.NOT_FOUND.toRuntimeException();
        }
        if (claim) q.pending = false;
        return q;
    }

    @Override
    public void getStreamStatement(TicketStatementQuery ticket, CallContext context, ServerStreamListener listener) {
        Query q = null;
        try {
            q = lookup(ticket.getStatementHandle(), host.authenticate(context), true);
            Query active = q;
            q.downstream = listener;
            listener.setOnCancelHandler(() -> cancel(active));
            Budget budget = new Budget(q.started, () -> active.cancelled || context.isCancelled() || listener.isCancelled());
            host.redeem(context, q.sql, q.input, budget);
            budget.remaining();
            if (q.cancelled || context.isCancelled()) throw CallStatus.CANCELLED.toRuntimeException();
            listener.start(q.reader.getVectorSchemaRoot(), q.reader);
            Object ready = new Object();
            listener.setOnReadyHandler(() -> {
                synchronized (ready) { ready.notifyAll(); }
            });
            while (true) {
                long start = System.nanoTime();
                // Some transports serialize readiness callbacks behind this RPC.
                // Poll briefly after a write, then back off for genuinely slow readers.
                int pollMillis = 1;
                synchronized (ready) {
                    while (!listener.isReady() && !q.cancelled && !listener.isCancelled()) {
                        if (System.nanoTime() - start >= TimeUnit.SECONDS.toNanos(30)) {
                            throw CallStatus.TIMED_OUT.toRuntimeException();
                        }
                        ready.wait(pollMillis);
                        pollMillis = Math.min(100, pollMillis * 2);
                    }
                }
                if (q.cancelled || listener.isCancelled()) throw CallStatus.CANCELLED.toRuntimeException();
                boolean batch = q.reader.loadNextBatch();
                if (q.cancelled || listener.isCancelled()) throw CallStatus.CANCELLED.toRuntimeException();
                if (!batch) break;
                int count = q.reader.getVectorSchemaRoot().getRowCount();
                listener.putNext();
                batches.increment();
                rows.add(count);
            }
            // A client can submit its next query as soon as it observes completion.
            // Release both admission slots before that RPC can arrive.
            finish(q);
            listener.completed();
            completed.increment();
        } catch (FlightRuntimeException e) {
            listener.error(e);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            listener.error(CallStatus.CANCELLED.toRuntimeException());
        } catch (IOException | RuntimeException e) {
            listener.error(CallStatus.INTERNAL.withDescription("Query stream interrupted").toRuntimeException());
        } finally {
            if (q != null) finish(q);
        }
    }

    @Override
    public void cancelFlightInfo(CancelFlightInfoRequest request, CallContext context, StreamListener<CancelStatus> listener) {
        try {
            Identity caller = host.authenticate(context);
            for (FlightEndpoint endpoint : request.getInfo().getEndpoints()) {
                TicketStatementQuery ticket = Any.parseFrom(endpoint.getTicket().getBytes()).unpack(TicketStatementQuery.class);
                cancel(lookup(ticket.getStatementHandle(), caller, false));
            }
            listener.onNext(CancelStatus.CANCELLED);
            listener.onCompleted();
        } catch (InvalidProtocolBufferException e) {
            listener.onError(CallStatus.INVALID_ARGUMENT.toRuntimeException());
        } catch (FlightRuntimeException e) {
            listener.onError(e);
        }
    }

    @Override
    public void close() {
        synchronized (this) { closed = true; prepared.clear(); }
        timer.shutdownNow();
        snapshot().forEach(this::cancel);
    }
}
