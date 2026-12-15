package bench;

import io.grpc.*;
import io.grpc.netty.shaded.io.grpc.netty.*;
import io.grpc.stub.MetadataUtils;
import java.io.*;
import java.net.URI;
import java.net.http.*;
import java.nio.file.*;
import java.security.KeyStore;
import java.security.cert.CertificateFactory;
import java.time.Duration;
import java.util.*;
import java.util.concurrent.TimeUnit;
import javax.net.ssl.*;
import org.opensearch.protobufs.*;
import org.opensearch.protobufs.services.SearchServiceGrpc;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.*;

public class Wire {
    static final String INDEX="counts-pressure";
    static final String AUTH="Basic "+Base64.getEncoder().encodeToString(
        ("pressure_reader:"+System.getenv("PRESSURE_READER_PASSWORD")).getBytes(java.nio.charset.StandardCharsets.UTF_8));

    static SearchRequest proto(boolean page){
        var body=SearchRequestBody.newBuilder().setSize(page?100:0).setTrackTotalHits(TrackHits.newBuilder().setEnabled(true));
        if(!page) body.setQuery(QueryContainer.newBuilder().setBool(BoolQuery.newBuilder()
            .addFilter(QueryContainer.newBuilder().setTerm(TermQuery.newBuilder().setField("tag").setValue(FieldValue.newBuilder().setString("a"))))
            .addFilter(QueryContainer.newBuilder().setRange(RangeQuery.newBuilder()
                .setNumberRangeQuery(NumberRangeQuery.newBuilder().setField("price").setLt(32768))))));
        return SearchRequest.newBuilder().addIndex(INDEX).setRequestCache(false).setSearchRequestBody(body).build();
    }

    static Map<String,Object> json(byte[] bytes) throws Exception {
        try(var p=JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY,DeprecationHandler.THROW_UNSUPPORTED_OPERATION,bytes)){
            return p.map();
        }
    }
    static void verify(Object source,int i) throws Exception {
        if(!json(Files.readAllBytes(Path.of("doc-"+i))).equals(source)) throw new AssertionError("source "+i);
    }
    public static void main(String[] args) throws Exception {
        var ca=new File(args[0]);
        var trust=KeyStore.getInstance(KeyStore.getDefaultType());
        trust.load(null,null);
        try(var input=new FileInputStream(ca)){
            trust.setCertificateEntry("ca",CertificateFactory.getInstance("X.509").generateCertificate(input));
        }
        var tm=TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
        tm.init(trust);
        var ssl=SSLContext.getInstance("TLS");
        ssl.init(null,tm.getTrustManagers(),null);
        var grpc=NettyChannelBuilder.forAddress("127.0.0.1",19741).sslContext(GrpcSslContexts.forClient().trustManager(ca).build()).build();
        var headers=new Metadata();
        headers.put(Metadata.Key.of("authorization",Metadata.ASCII_STRING_MARSHALLER),AUTH);
        var stub=SearchServiceGrpc.newBlockingStub(grpc).withInterceptors(MetadataUtils.newAttachHeadersInterceptor(headers));
        try(var http=HttpClient.newBuilder().sslContext(ssl).version(HttpClient.Version.HTTP_2).build()){
            var in=new BufferedReader(new InputStreamReader(System.in));
            String line;
            while((line=in.readLine())!=null){
                var a=line.split(" ");
                boolean page=a[1].equals("page");
                int n=Integer.parseInt(a[2]),ms=Integer.parseInt(a[3]);
                int expected=page?65536:4680;
                String body=page?"{\"size\":100,\"track_total_hits\":true}":
                    "{\"size\":0,\"track_total_hits\":true,\"query\":{\"bool\":{\"filter\":[{\"term\":{\"tag\":\"a\"}},{\"range\":{\"price\":{\"lt\":32768}}}]}}}";
                var req=HttpRequest.newBuilder(URI.create("https://127.0.0.1:19840/"+INDEX+"/_search?request_cache=false"))
                    .timeout(Duration.ofSeconds(30)).header("Authorization",AUTH).header("Content-Type","application/json")
                    .POST(HttpRequest.BodyPublishers.ofString(body)).build();
                var proto=proto(page);
                Meter.Factory factory=a[0].equals("grpc") ? slot -> new Meter.Op() {
                    SearchResponse response;
                    boolean verified;
                    public void request(){response=stub.withDeadlineAfter(30,TimeUnit.SECONDS).search(proto);}
                    public void check() throws Exception {
                        var hits=response.getHits();
                        var total=hits.getTotal();
                        if((total.hasTotalHits()?total.getTotalHits().getValue():total.getInt64())!=expected
                            || hits.getHitsCount()!=(page?100:0)) throw new AssertionError("grpc");
                        if(!verified && page)for(int i=0;i<100;i++) verify(json(hits.getHits(i).getXSource().toByteArray()),i);
                        verified=true;
                    }
                } : slot -> new Meter.Op() {
                    HttpResponse<byte[]> response;
                    boolean verified;
                    public void request() throws Exception { response=http.send(req,HttpResponse.BodyHandlers.ofByteArray()); }
                    public void check() throws Exception {
                        if(response.statusCode()!=200 || response.version()!=HttpClient.Version.HTTP_2)
                            throw new AssertionError("http "+response.statusCode());
                        var result=json(response.body());
                        var h=(Map<?,?>)result.get("hits");
                        var total=(Map<?,?>)h.get("total");
                        var list=(List<?>)h.get("hits");
                        if(!Boolean.FALSE.equals(result.get("timed_out")) || !((Map<?,?>)result.get("_shards")).get("failed").equals(0)
                           || !total.get("value").equals(expected) || !"eq".equals(total.get("relation")) || list.size()!=(page?100:0))
                            throw new AssertionError("http result");
                        if(!verified && page)for(int i=0;i<100;i++) verify(((Map<?,?>)list.get(i)).get("_source"),i);
                        verified=true;
                    }
                };
                System.out.println("ROW "+Meter.measure(n,ms,factory,r->r));
            }
        } finally {grpc.shutdownNow();}
    }
}
