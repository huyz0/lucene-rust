import java.io.FileInputStream;
import java.net.URI;
import java.net.http.*;
import java.security.KeyStore;
import java.security.cert.CertificateFactory;
import java.util.Base64;
import java.util.List;
import java.util.Map;
import javax.net.ssl.*;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.*;

public class HttpCheck {
    public static void main(String[] args) throws Exception {
        var trust = KeyStore.getInstance(KeyStore.getDefaultType());
        trust.load(null, null);
        try (var in = new FileInputStream(args[0])) {
            trust.setCertificateEntry("ca", CertificateFactory.getInstance("X.509").generateCertificate(in));
        }
        var tm = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
        tm.init(trust);
        var ssl = SSLContext.getInstance("TLS");
        ssl.init(null, tm.getTrustManagers(), null);
        try (var client = HttpClient.newBuilder().sslContext(ssl).version(HttpClient.Version.HTTP_2).build()) {
            for (int j = 1; j < args.length; j++) {
                var uri = URI.create("https://127.0.0.1:" + args[j] + "/counts-pressure/_search?request_cache=false");
                for (var user : new String[]{"", "pressure_denied", "pressure_reader"}) {
                    var req = HttpRequest.newBuilder(uri).timeout(java.time.Duration.ofSeconds(15))
                        .header("Content-Type","application/json")
                        .POST(HttpRequest.BodyPublishers.ofString("{\"size\":10,\"track_total_hits\":true}"));
                    if (!user.isEmpty()) {
                        var auth = user + ":" + System.getenv("PRESSURE_READER_PASSWORD");
                        req.header("Authorization", "Basic " + Base64.getEncoder().encodeToString(
                            auth.getBytes(java.nio.charset.StandardCharsets.UTF_8)));
                    }
                    var res = client.send(req.build(), HttpResponse.BodyHandlers.ofByteArray());
                    int expected = user.isEmpty() ? 401 : user.equals("pressure_denied") ? 403 : 200;
                    if (res.statusCode()!=expected) throw new AssertionError(res.statusCode());
                    if (expected!=200) continue;
                    try (var parser = JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY,
                            DeprecationHandler.THROW_UNSUPPORTED_OPERATION, res.body())) {
                        var hits = (Map<?,?>)parser.map().get("hits");
                        var total = (Map<?,?>)hits.get("total");
                        var docs = (List<?>)hits.get("hits");
                        if (!total.get("value").equals(32768) || !total.get("relation").equals("eq")
                                || docs.size()!=10) throw new AssertionError("total");
                        for (var doc : docs) {
                            var s = (Map<?,?>)((Map<?,?>)doc).get("_source");
                            int n = ((Number)s.get("n")).intValue();
                            if (n < 0 || n >= 32768 || s.containsKey("secret")
                                || !(s.get("private_id") instanceof String id) || id.isEmpty() || id.contains("plain-"))
                                throw new AssertionError("field security");
                        }
                    }
                    System.out.println(args[j]+" verified "+res.version()+" "+res.sslSession().orElseThrow().getProtocol());
                }
            }
        }
    }
}
