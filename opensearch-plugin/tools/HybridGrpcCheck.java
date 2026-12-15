/*
 * SPDX-License-Identifier: Apache-2.0
 */
import io.grpc.ManagedChannelBuilder;
import io.grpc.StatusRuntimeException;
import java.util.List;
import java.util.concurrent.TimeUnit;
import org.opensearch.protobufs.FieldValue;
import org.opensearch.protobufs.HybridQuery;
import org.opensearch.protobufs.MatchQuery;
import org.opensearch.protobufs.QueryContainer;
import org.opensearch.protobufs.SearchRequest;
import org.opensearch.protobufs.SearchRequestBody;
import org.opensearch.protobufs.services.SearchServiceGrpc;

/** Send protobuf messages using the transport module from the distribution under test. */
public class HybridGrpcCheck {
    private static QueryContainer match(String field, String term) {
        return QueryContainer.newBuilder()
            .setMatch(MatchQuery.newBuilder().setField(field).setQuery(FieldValue.newBuilder().setString(term)))
            .build();
    }

    private static void search(int port, HybridQuery.Builder query, List<String> expected) throws Exception {
        var channel = ManagedChannelBuilder.forAddress("127.0.0.1", port).usePlaintext().build();
        try {
            var body = SearchRequestBody.newBuilder()
                .setQuery(QueryContainer.newBuilder().setHybrid(query));
            var request = SearchRequest.newBuilder().addIndex("grpc-hybrid").setSearchRequestBody(body).build();
            var response = SearchServiceGrpc.newBlockingStub(channel).withDeadlineAfter(30, TimeUnit.SECONDS).search(request);
            var ids = response.getHits().getHitsList().stream().map(hit -> hit.getXId()).toList();
            if (expected == null || !ids.equals(expected)) {
                throw new AssertionError("Expected " + expected + ", got " + response);
            }
            System.out.println("hits " + ids);
        } catch (StatusRuntimeException e) {
            if (expected != null) throw e;
            System.out.println("rejected " + e.getStatus().getCode());
        } finally {
            channel.shutdownNow().awaitTermination(5, TimeUnit.SECONDS);
        }
    }

    public static void main(String[] args) throws Exception {
        int port = Integer.parseInt(args[0]);
        var hybrid = HybridQuery.newBuilder().addQueries(match("body", "rain")).addQueries(match("body", "sun"));
        search(port, hybrid, List.of("1", "2"));
        search(port, hybrid.clone().setFilter(match("city", "sydney")).setPaginationDepth(10), List.of("2"));
        search(port, HybridQuery.newBuilder(), null);
        var many = HybridQuery.newBuilder();
        for (int i = 0; i < 6; i++) many.addQueries(match("body", "sun"));
        search(port, many, null);
    }
}
