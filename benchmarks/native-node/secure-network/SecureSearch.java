import io.grpc.*;
import io.grpc.netty.shaded.io.grpc.netty.GrpcSslContexts;
import io.grpc.netty.shaded.io.grpc.netty.NettyChannelBuilder;
import io.grpc.stub.MetadataUtils;
import java.io.File;
import java.util.Arrays;
import java.util.Base64;
import java.util.concurrent.TimeUnit;
import org.opensearch.protobufs.*;
import org.opensearch.protobufs.services.SearchServiceGrpc;
import org.opensearch.core.xcontent.*;
import org.opensearch.common.xcontent.json.JsonXContent;

public class SecureSearch {
    private static final SearchRequest QUERY = SearchRequest.newBuilder().addIndex("counts-pressure")
        .setRequestCache(false).setSearchRequestBody(SearchRequestBody.newBuilder().setSize(10)
        .setTrackTotalHits(TrackHits.newBuilder().setEnabled(true))).build();

    private static SearchServiceGrpc.SearchServiceBlockingStub client(Channel channel, String user) {
        var stub = SearchServiceGrpc.newBlockingStub(channel);
        if (user == null) return stub;
        var headers = new Metadata();
        var auth = user + ":" + System.getenv("PRESSURE_READER_PASSWORD");
        headers.put(Metadata.Key.of("authorization", Metadata.ASCII_STRING_MARSHALLER),
                    "Basic " + Base64.getEncoder().encodeToString(auth.getBytes(java.nio.charset.StandardCharsets.UTF_8)));
        return stub.withInterceptors(MetadataUtils.newAttachHeadersInterceptor(headers));
    }

    private static int verify(SearchResponse response) throws Exception {
        var hits = response.getHits();
        if (hits.hasTotal()) {
            var t = hits.getTotal();
            if ((t.hasTotalHits() ? t.getTotalHits().getValue() : t.getInt64()) != 32768)
                throw new AssertionError("DLS total");
        }
        for (var hit : hits.getHitsList()) {
            try (var parser = JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY,
                   DeprecationHandler.THROW_UNSUPPORTED_OPERATION, hit.getXSource().toByteArray())) {
                var source = parser.map();
                int n = ((Number)source.get("n")).intValue();
                if (n < 0 || n >= 32768 || source.containsKey("secret")
                    || !(source.get("private_id") instanceof String id) || id.isEmpty() || id.contains("plain-"))
                    throw new AssertionError("field security");
            }
        }
        return hits.getHitsCount();
    }

    public static void main(String[] args) throws Exception {
        var ssl = GrpcSslContexts.forClient().trustManager(new File(args[0])).build();
        for (int j = 1; j < args.length; j++) {
            int port = Integer.parseInt(args[j]);
            var ch = NettyChannelBuilder.forAddress("127.0.0.1", port).sslContext(ssl).build();
            try {
                for (String user : new String[]{null, "pressure_denied"}) {
                    try {
                        client(ch,user).withDeadlineAfter(10,TimeUnit.SECONDS).search(QUERY);
                        throw new AssertionError("unauthorized search succeeded");
                    } catch (StatusRuntimeException e) {
                        var code = e.getStatus().getCode();
                        if (code != (user == null ? io.grpc.Status.Code.UNAUTHENTICATED : io.grpc.Status.Code.PERMISSION_DENIED)) throw e;
                    }
                }
                var stub = client(ch,"pressure_reader");
                var times = new long[256];
                for (int i=-64; i<times.length; i++) {
                    long start=System.nanoTime();
                    var reply=stub.withDeadlineAfter(10,TimeUnit.SECONDS).search(QUERY);
                    if (i>=0) times[i]=System.nanoTime()-start;
                    if (!reply.getHits().hasTotal() || verify(reply)!=10) throw new AssertionError();
                }
                Arrays.sort(times);
                System.out.printf(java.util.Locale.ROOT,"grpc %d mean %.3f p95 %.3f p99 %.3f ms%n", port,
                    Arrays.stream(times).average().orElseThrow()/1e6,times[243]/1e6,times[253]/1e6);
                try {
                    var stream=stub.withDeadlineAfter(10,TimeUnit.SECONDS).serverStreamSearch(QUERY);
                    int count=0;
                    boolean total=false;
                    while(stream.hasNext()) {
                        var r=stream.next();
                        total |= r.getHits().hasTotal();
                        count+=verify(r);
                    }
                    if (!total || count!=10) throw new AssertionError("stream totals");
                    System.out.println("stream verified "+port);
                } catch (StatusRuntimeException e) {
                    if (e.getStatus().getCode()!=io.grpc.Status.Code.UNIMPLEMENTED) throw e;
                    System.out.println("stream UNIMPLEMENTED "+port);
                }
            } finally {
                ch.shutdownNow().awaitTermination(10,TimeUnit.SECONDS);
            }
        }
    }
}
