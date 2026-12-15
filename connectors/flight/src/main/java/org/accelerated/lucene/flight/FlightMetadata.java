/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.accelerated.lucene.flight;

import com.google.protobuf.Any;
import com.google.protobuf.Message;
import java.nio.charset.StandardCharsets;
import java.sql.Types;
import java.util.ArrayList;
import java.util.List;
import org.apache.arrow.flight.CallStatus;
import org.apache.arrow.flight.FlightDescriptor;
import org.apache.arrow.flight.FlightEndpoint;
import org.apache.arrow.flight.FlightRuntimeException;
import org.apache.arrow.flight.FlightStatusCode;
import org.apache.arrow.flight.Ticket;
import org.apache.arrow.flight.sql.BasicFlightSqlProducer;
import org.apache.arrow.flight.sql.impl.FlightSql.SqlInfo;
import org.apache.arrow.vector.UInt4Vector;
import org.apache.arrow.vector.complex.DenseUnionVector;
import org.apache.arrow.flight.sql.impl.FlightSql.CommandGetDbSchemas;
import org.apache.arrow.flight.sql.impl.FlightSql.CommandGetSqlInfo;
import org.apache.arrow.flight.sql.impl.FlightSql.CommandGetTables;
import org.apache.arrow.flight.sql.impl.FlightSql.CommandGetXdbcTypeInfo;
import org.apache.arrow.flight.sql.impl.FlightSql.CommandStatementQuery;
import org.apache.arrow.flight.sql.impl.FlightSql.SqlSupportedTransaction;
import org.apache.arrow.memory.BufferAllocator;
import org.apache.arrow.vector.BitVector;
import org.apache.arrow.vector.IntVector;
import org.apache.arrow.vector.VarBinaryVector;
import org.apache.arrow.vector.VarCharVector;
import org.apache.arrow.vector.VectorSchemaRoot;
import org.apache.arrow.vector.types.pojo.Schema;

/** Metadata tickets carry only a filter. Resolve visibility again at retrieval. */
@SuppressWarnings("try")
abstract class FlightMetadata extends BasicFlightSqlProducer {
    private static final String CATALOG = "opensearch";
    private static final String SCHEMA = "default";
    final QueryProducer.Host host;
    final BufferAllocator allocator;

    FlightMetadata(QueryProducer.Host host, BufferAllocator allocator) {
        this.host = host;
        this.allocator = allocator;
    }

    @Override
    protected <T extends Message> List<FlightEndpoint> determineEndpoints(T request, FlightDescriptor descriptor, Schema schema) {
        return List.of(new FlightEndpoint(new Ticket(Any.pack(request).toByteArray())));
    }

    private void authenticate(CallContext context) {
        if (host.authenticate(context) == null) throw CallStatus.UNAUTHENTICATED.toRuntimeException();
    }

    @Override
    public void getStreamSqlInfo(CommandGetSqlInfo request, CallContext context, ServerStreamListener listener) {
        authenticate(context);
        // Allocate all union children even for single-capability requests.
        // Unrequested or unknown IDs must not create rows with unset offsets.
        var capabilities = new java.util.LinkedHashMap<Integer, Object>();
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_NAME_VALUE, "Accelerated Search");
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_VERSION_VALUE, "0.1.0");
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_ARROW_VERSION_VALUE, "19.0.0");
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_READ_ONLY_VALUE, true);
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_SQL_VALUE, true);
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_CANCEL_VALUE, true);
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_SUBSTRAIT_VALUE, false);
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_BULK_INGESTION_VALUE, false);
        capabilities.put(SqlInfo.FLIGHT_SQL_SERVER_TRANSACTION_VALUE,
            SqlSupportedTransaction.SQL_SUPPORTED_TRANSACTION_NONE.getNumber());
        capabilities.put(SqlInfo.SQL_TRANSACTIONS_SUPPORTED_VALUE, false);
        if (request.getInfoCount() > 0) capabilities.keySet().retainAll(request.getInfoList());
        try (BufferAllocator memory = allocator.newChildAllocator("sql-info", 0, 16L << 20);
             VectorSchemaRoot root = VectorSchemaRoot.create(Schemas.GET_SQL_INFO_SCHEMA, memory)) {
            root.allocateNew();
            UInt4Vector keys = (UInt4Vector) root.getVector(0);
            DenseUnionVector values = (DenseUnionVector) root.getVector(1);
            int[] offsets = new int[4];
            int row = 0;
            for (var entry : capabilities.entrySet()) {
                keys.setSafe(row, entry.getKey());
                Object value = entry.getValue();
                // Flight SQL uses child 0 for text, 1 for flags and 3 for enums.
                byte tag = (byte) (value instanceof String ? 0 : value instanceof Boolean ? 1 : 3);
                int offset = offsets[tag]++;
                values.setTypeId(row, tag);
                values.setOffset(row++, offset);
                if (value instanceof String text) {
                    ((VarCharVector) values.getVectorByType(tag)).setSafe(offset, text.getBytes(StandardCharsets.UTF_8));
                } else if (value instanceof Boolean flag) {
                    ((BitVector) values.getVectorByType(tag)).setSafe(offset, flag ? 1 : 0);
                } else {
                    ((IntVector) values.getVectorByType(tag)).setSafe(offset, (Integer) value);
                }
            }
            root.setRowCount(row);
            listener.start(root);
            if (row > 0) listener.putNext();
            listener.completed();
        }
    }

    private void send(Schema schema, List<Object[]> rows, ServerStreamListener listener) {
        try (BufferAllocator memory = allocator.newChildAllocator("metadata", 0, 16L << 20);
             VectorSchemaRoot root = VectorSchemaRoot.create(schema, memory)) {
            root.allocateNew();
            int row = 0;
            for (Object[] values : rows) {
                for (int col = 0; col < values.length; col++) {
                    if (values[col] == null) {
                        root.getVector(col).setNull(row);
                    } else if (values[col] instanceof Integer number) {
                        ((IntVector) root.getVector(col)).setSafe(row, number);
                    } else if (values[col] instanceof Boolean flag) {
                        ((BitVector) root.getVector(col)).setSafe(row, flag ? 1 : 0);
                    } else if (values[col] instanceof byte[] data) {
                        ((VarBinaryVector) root.getVector(col)).setSafe(row, data);
                    } else {
                        ((VarCharVector) root.getVector(col)).setSafe(row, ((String) values[col]).getBytes(StandardCharsets.UTF_8));
                    }
                }
                row++;
            }
            root.setRowCount(row);
            listener.start(root);
            listener.putNext();
            listener.completed();
        }
    }

    private static Object[] type(String name, int code, Integer precision, Integer radix) {
        boolean text = code == Types.VARCHAR;
        String quote = text ? "'" : null;
        // Flight SQL XDBC codes 1 and 3 mean nullable and fully searchable.
        return new Object[] {name, code, precision, quote, quote, null, 1, text, text ? 3 : 2,
            radix == null ? null : false, false, false, name, null, null, code, null, radix, null};
    }

    @Override
    public void getStreamTypeInfo(CommandGetXdbcTypeInfo request, CallContext context, ServerStreamListener listener) {
        authenticate(context);
        // Sorted by XDBC data type. Complex Arrow fields are described in GetTables.
        List<Object[]> rows = List.of(
            type("BIGINT", Types.BIGINT, 19, 10),
            type("INTEGER", Types.INTEGER, 10, 10),
            type("REAL", Types.REAL, 24, 2),
            type("DOUBLE", Types.DOUBLE, 53, 2),
            type("VARCHAR", Types.VARCHAR, null, null),
            type("BOOLEAN", Types.BOOLEAN, 1, null)
        );
        send(Schemas.GET_TYPE_INFO_SCHEMA, rows.stream()
            .filter(row -> !request.hasDataType() || row[1].equals(request.getDataType())).toList(), listener);
    }

    @Override
    public void getStreamCatalogs(CallContext context, ServerStreamListener listener) {
        authenticate(context);
        send(Schemas.GET_CATALOGS_SCHEMA, List.<Object[]>of(new Object[] {CATALOG}), listener);
    }

    @Override
    public void getStreamTableTypes(CallContext context, ServerStreamListener listener) {
        authenticate(context);
        send(Schemas.GET_TABLE_TYPES_SCHEMA, List.<Object[]>of(new Object[] {"TABLE"}), listener);
    }

    @Override
    public void getStreamSchemas(CommandGetDbSchemas request, CallContext context, ServerStreamListener listener) {
        authenticate(context);
        boolean match = (!request.hasCatalog() || CATALOG.equals(request.getCatalog()))
            && (!request.hasDbSchemaFilterPattern() || matches(request.getDbSchemaFilterPattern(), SCHEMA));
        send(Schemas.GET_SCHEMAS_SCHEMA, match ? List.<Object[]>of(new Object[] {CATALOG, SCHEMA}) : List.of(), listener);
    }

    @Override
    public void getStreamTables(CommandGetTables request, CallContext context, ServerStreamListener listener) {
        authenticate(context);
        boolean match = (!request.hasCatalog() || CATALOG.equals(request.getCatalog()))
            && (!request.hasDbSchemaFilterPattern() || matches(request.getDbSchemaFilterPattern(), SCHEMA))
            && (request.getTableTypesCount() == 0 || request.getTableTypesList().contains("TABLE"));
        boolean include = request.getIncludeSchema();
        List<Object[]> rows = new ArrayList<>();
        if (match) {
            long bytes = 0;
            for (String table : host.candidates(context)) {
                if (context.isCancelled()) throw CallStatus.CANCELLED.toRuntimeException();
                if (request.hasTableNameFilterPattern() && !matches(request.getTableNameFilterPattern(), table)) continue;
                String sql = "SELECT * FROM \"" + table.replace("\"", "\"\"") + "\" LIMIT 0";
                try {
                    // Open the authorized reader even for a names-only request.
                    var query = CommandStatementQuery.newBuilder().setQuery(sql).build();
                    Schema schema = getSchemaStatement(query, context, FlightDescriptor.command(Any.pack(query).toByteArray())).getSchema();
                    if (include) {
                        byte[] encoded = schema.serializeAsMessage();
                        bytes += encoded.length;
                        if (bytes > 4L << 20) throw CallStatus.RESOURCE_EXHAUSTED.toRuntimeException();
                        rows.add(new Object[] {CATALOG, SCHEMA, table, "TABLE", encoded});
                    } else {
                        rows.add(new Object[] {CATALOG, SCHEMA, table, "TABLE"});
                    }
                } catch (FlightRuntimeException e) {
                    if (e.status().code() != FlightStatusCode.NOT_FOUND && e.status().code() != FlightStatusCode.UNAUTHORIZED) throw e;
                }
            }
        }
        send(include ? Schemas.GET_TABLES_SCHEMA : Schemas.GET_TABLES_SCHEMA_NO_SCHEMA, rows, listener);
    }

    /** SQL LIKE over Unicode code points. Backslash escapes the next character. */
    static boolean matches(String pattern, String value) {
        if (pattern.length() > 1024) throw CallStatus.INVALID_ARGUMENT.toRuntimeException();
        int[] text = value.codePoints().toArray();
        boolean[] ends = new boolean[text.length + 1];
        ends[0] = true;
        int[] tokens = pattern.codePoints().toArray();
        for (int i = 0; i < tokens.length; i++) {
            int c = tokens[i];
            if (c == '%') {
                for (int j = 1; j <= text.length; j++) ends[j] |= ends[j - 1];
            } else {
                boolean any = c == '_';
                if (c == '\\' && i + 1 < tokens.length) c = tokens[++i];
                for (int j = text.length; j > 0; j--) ends[j] = ends[j - 1] && (any || text[j - 1] == c);
                ends[0] = false;
            }
        }
        return ends[text.length];
    }
}
