import java.io.*;
import java.lang.management.ManagementFactory;
import java.nio.file.*;
import java.util.Arrays;
import java.util.zip.CRC32C;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.common.xcontent.json.JsonXContent;
import org.opensearch.core.xcontent.*;

/** Isolated Java serialization boundary. No sockets, task or transport replacement. */
public final class StreamBench {
    static volatile long result;
    static final com.sun.management.ThreadMXBean BEAN =
        ManagementFactory.getPlatformMXBean(com.sun.management.ThreadMXBean.class);

    static final class Drain extends OutputStream {
        final CRC32C crc = new CRC32C();
        final ByteArrayOutputStream proof;
        Drain(boolean verify) { proof = verify ? new ByteArrayOutputStream() : null; }
        public void write(int b) {
            crc.update(b);
            if (proof != null) proof.write(b);
        }
        public void write(byte[] b, int off, int len) {
            crc.update(b, off, len);
            if (proof != null) proof.write(b, off, len);
        }
    }

    static long encode(SearchResponse response, int kind, Drain drain, byte[] scratch) throws IOException {
        drain.crc.reset();
        var buffer = kind == 0 ? new ByteArrayOutputStream() : null;
        OutputStream out = kind == 0 ? buffer : kind == 1 ? drain : new OutputStream() {
            int used;
            public void write(int b) throws IOException {
                scratch[used++] = (byte)b;
                if (used == scratch.length) flush();
            }
            public void write(byte[] b, int off, int len) throws IOException {
                while (len > 0) {
                    int size = Math.min(len, scratch.length - used);
                    System.arraycopy(b, off, scratch, used, size);
                    used += size;
                    off += size;
                    len -= size;
                    if (used == scratch.length) flush();
                }
            }
            public void flush() {
                if (used > 0) drain.write(scratch, 0, used);
                used = 0;
            }
            public void close() { flush(); }
        };
        try (var builder = new XContentBuilder(JsonXContent.jsonXContent, out)) {
            response.toXContent(builder, ToXContent.EMPTY_PARAMS);
        }
        if (buffer != null) buffer.writeTo(drain);
        return drain.crc.getValue();
    }

    static long parse(byte[] data) throws IOException {
        long count = 0;
        try (var p = JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY,
                DeprecationHandler.THROW_UNSUPPORTED_OPERATION, data)) {
            for (XContentParser.Token token; (token = p.nextToken()) != null;) {
                if (token == XContentParser.Token.VALUE_STRING) count += p.text().length();
                if (token == XContentParser.Token.VALUE_NUMBER) count += p.longValue();
                count++;
            }
        }
        return count;
    }

    interface Op { long call() throws IOException; }

    static void measure(String name, Op op, int n) throws IOException {
        long start = BEAN.getCurrentThreadAllocatedBytes();
        long time = System.nanoTime();
        long total = 0;
        for (int i = 0; i < n; i++) total += op.call();
        long elapsed = System.nanoTime() - time;
        result = total;
        System.out.println(name + "," + elapsed/n + "," + (BEAN.getCurrentThreadAllocatedBytes()-start)/n);
    }

    public static void main(String[] args) throws Exception {
        SearchResponse response;
        try (var parser = JsonXContent.jsonXContent.createParser(NamedXContentRegistry.EMPTY,
                DeprecationHandler.THROW_UNSUPPORTED_OPERATION, Files.readAllBytes(Path.of("page.json")))) {
            response = SearchResponse.fromXContent(parser);
        }
        var scratch = new byte[16384];
        var drain = new Drain(false);
        var proof = new Drain(true);
        encode(response, 0, proof, scratch);
        for (int kind : new int[]{1, 2}) {
            var actual = new Drain(true);
            encode(response, kind, actual, scratch);
            if (!Arrays.equals(proof.proof.toByteArray(), actual.proof.toByteArray())) throw new AssertionError();
        }
        System.out.println("case,ns,bytes");
        for (int rep = 0; rep < 6; rep++) {
            for (int i = 0; i < 3; i++) {
                int kind = (i + rep) % 3;
                measure("write" + kind, () -> encode(response, kind, drain, scratch), 512);
            }
            for (String name : args) {
                byte[] data = Files.readAllBytes(Path.of(name));
                measure(name, () -> parse(data), 20000);
            }
        }
    }
}
