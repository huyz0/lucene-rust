package bench;

import java.io.IOException;
import java.net.InetAddress;
import java.util.Map;
import java.lang.foreign.*;
import java.nio.file.Path;
import java.util.function.Supplier;
import org.opensearch.common.network.NetworkService;
import org.opensearch.common.settings.ClusterSettings;
import org.opensearch.common.settings.Settings;
import org.opensearch.core.common.transport.BoundTransportAddress;
import org.opensearch.core.common.transport.TransportAddress;
import org.opensearch.core.indices.breaker.CircuitBreakerService;
import org.opensearch.plugins.NetworkPlugin;
import org.opensearch.plugins.Plugin;
import org.opensearch.plugins.SecureAuxTransportSettingsProvider;
import org.opensearch.telemetry.tracing.Tracer;
import org.opensearch.threadpool.ThreadPool;
import org.opensearch.transport.AuxTransport;

/** Disposable loopback-only experiment. The original servers terminate both TLS sessions. */
public final class RelayPlugin extends Plugin implements NetworkPlugin {
    @Override
    public Map<String,Supplier<AuxTransport>> getSecureAuxTransports(Settings settings, ThreadPool pool,
            CircuitBreakerService breaker, NetworkService network, ClusterSettings cluster,
            SecureAuxTransportSettingsProvider provider, Tracer tracer) {
        return Map.of("secure-loopback", Relay::new);
    }

    static final class Relay extends AuxTransport {
        private final SymbolLookup relay = SymbolLookup.libraryLookup(Path.of("/tmp/hot/relay.so"), Arena.global());
        private boolean running;
        private void call(String name) {
            var handle = Linker.nativeLinker().downcallHandle(relay.find(name).orElseThrow(),
                FunctionDescriptor.of(ValueLayout.JAVA_INT));
            try {
                int status = (int)handle.invokeExact();
                if (status != 0) throw new IllegalStateException(name+" failed "+status);
            } catch (Throwable t) {
                throw new IllegalStateException(t);
            }
        }
        private BoundTransportAddress address;
        public String settingKey() { return "secure-loopback"; }
        public BoundTransportAddress getBoundAddress() { return address; }

        protected void doStart() {
            try {
                var local = InetAddress.getByName("127.0.0.1");
                var http = new TransportAddress(local, 19640);
                var grpc = new TransportAddress(local, 19641);
                call("bench_relay_start");
                running = true;
                address = new BoundTransportAddress(new TransportAddress[]{http,grpc},http);
            } catch (IOException e) {
                doStop();
                throw new IllegalStateException(e);
            }
        }
        protected void doStop() {
            if (running) {
                call("bench_relay_stop");
                running = false;
            }
        }
        protected void doClose() { doStop(); }
    }
}
