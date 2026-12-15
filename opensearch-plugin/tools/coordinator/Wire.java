import java.io.*;
import java.lang.management.ManagementFactory;
import java.net.Socket;
import java.nio.channels.SocketChannel;
import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.store.FSDirectory;

/** Same HTTP/1.1 body framing, page queries and loopback driver as wire.rs. */
final class Wire {
    static NetworkFrame frame;
    static volatile Object sink;
    static final com.sun.management.ThreadMXBean ALLOC =
        ManagementFactory.getPlatformMXBean(com.sun.management.ThreadMXBean.class);
    static final OutputStream DRAIN = new OutputStream() {
        public void write(int b) { sink = b; }
        public void write(byte[] b, int off, int len) { sink = b; }
    };
    static byte[] ascii(String s) { return s.getBytes(StandardCharsets.US_ASCII); }
    static final byte[] HEAD = ascii("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n");
    static final byte[] CHUNKED = ascii("transfer-encoding: chunked\r\n\r\n");
    static final byte[] CRLF = ascii("\r\n");
    static final byte[] END = ascii("0\r\n\r\n");

    static class Body extends OutputStream {
        final byte[] buffer = new byte[8192];
        OutputStream out;
        int used;
        public void write(int b) throws IOException {
            if (used == buffer.length) flush();
            buffer[used++] = (byte)b;
        }
        public void write(byte[] bytes, int start, int len) throws IOException {
            while (len > 0) {
                if (used == buffer.length) flush();
                int n = Math.min(len, buffer.length - used);
                System.arraycopy(bytes, start, buffer, used, n);
                used += n;
                start += n;
                len -= n;
            }
        }
        public void flush() throws IOException {
            if (used == 0) return;
            out.write(ascii(Integer.toHexString(used) + "\r\n"));
            out.write(buffer, 0, used);
            out.write(CRLF);
            used = 0;
        }
    }
    static class Materialized extends ByteArrayOutputStream {
        Materialized() { super(8192); }
        int capacity() { return buf.length; }
    }

    static int send(byte[] body, IndexSearcher[] engines, OutputStream wire, Body chunker) throws IOException {
        var request = LocalSearch.parse(body, 4096, 4096);
        if (frame != null) {
            frame.begin();
            LocalSearch.serialize(engines, 8, request.query(), request.from(), request.size(),
                                  new LocalSearch.Source(frame));
            frame.finish();
            return frame.capacity();
        }
        if (chunker == null) {
            var materialized = new Materialized();
            LocalSearch.search(engines, 8, request.query(), request.from(), request.size(), new LocalSearch.Source(materialized));
            wire.write(HEAD);
            wire.write(ascii("content-length: " + materialized.size() + "\r\n\r\n"));
            materialized.writeTo(wire);
            wire.flush();
            return materialized.capacity();
        }
        chunker.out = wire;
        wire.write(HEAD);
        wire.write(CHUNKED);
        LocalSearch.search(engines, 8, request.query(), request.from(), request.size(), new LocalSearch.Source(chunker));
        wire.write(END);
        wire.flush();
        return chunker.buffer.length;
    }

    static void decode(Path dir) throws IOException {
        for (String kind : new String[]{"short", "long", "escaped", "unicode"}) {
            byte[][] inputs = new byte[8][];
            for (int i = 0; i < 8; i++) {
                inputs[i] = Files.readAllBytes(dir.resolve(kind + "-" + i + ".json"));
                var q = LocalSearch.parse(inputs[i]);
                LocalSearch.require(q.from() == 0 && q.size() == 10 && q.query().getTerm().text().equals(
                    Files.readString(dir.resolve(kind + "-" + i + ".txt"))));
            }
            for (int j = 0; j < 4000; j++) for (var bytes : inputs) sink = LocalSearch.parse(bytes);
            for (int j = 0; j < 21; j++) {
                long start = System.nanoTime();
                for (int i = 0; i < 2048; i++) for (var bytes : inputs) sink = LocalSearch.parse(bytes);
                System.out.println("parse " + kind + " " + (System.nanoTime()-start)/16384);
            }
            long before = ALLOC.getCurrentThreadAllocatedBytes();
            for (var bytes : inputs) sink = LocalSearch.parse(bytes);
            long delta = ALLOC.getCurrentThreadAllocatedBytes() - before;
            System.out.println("memory " + kind + " " + delta / 8);
        }
    }

    public static void main(String[] args) throws IOException {
        Path dir = Path.of(args[0]);
        if (args[1].equals("decode")) { decode(dir); return; }
        boolean batched = args[2].equals("batched");
        Body chunks = switch (args[2]) {
            case "buffered" -> null;
            case "batched", "chunked" -> new Body();
            case "large", "adaptive", "adaptive32", "vectored", "direct" -> {
                frame = new NetworkFrame(args[2]);
                yield null;
            }
            default -> throw new IllegalArgumentException(args[2]);
        };
        var dirs = new FSDirectory[8];
        var engines = new IndexSearcher[8];
        for (int i = 0; i < 8; i++) {
            dirs[i] = FSDirectory.open(dir.resolve("" + i));
            engines[i] = new IndexSearcher(DirectoryReader.open(dirs[i]));
            engines[i].setQueryCache(null);
        }
        for (int k : new int[]{10, 256, 4000}) {
            byte[] body = Files.readAllBytes(dir.resolve("wire-" + k + ".json"));
            int repeats = k == 10 ? 64 : k == 256 ? 8 : 1;
            for (int i = 0; i < 8 * repeats; i++) send(body, engines, DRAIN, chunks);
            for (int i = 0; i < 15; i++) {
                long start = System.nanoTime();
                for (int j = 0; j < repeats; j++) send(body, engines, DRAIN, chunks);
                System.out.println("encode " + k + " " + (System.nanoTime()-start)/repeats);
            }
            long before = ALLOC.getCurrentThreadAllocatedBytes();
            int capacity = send(body, engines, DRAIN, chunks) + (batched ? 32768 : 0);
            long delta = ALLOC.getCurrentThreadAllocatedBytes() - before;
            System.out.println("memory " + k + " " + delta + " " + capacity);
            var req = LocalSearch.parse(body, 4096, 4096);
            before = ALLOC.getCurrentThreadAllocatedBytes();
            var page = LocalSearch.reduce(engines, 8, req.query(), req.from(), req.size());
            long search = ALLOC.getCurrentThreadAllocatedBytes() - before;
            before = ALLOC.getCurrentThreadAllocatedBytes();
            var fields = new org.apache.lucene.index.StoredFields[8];
            var source = new LocalSearch.Source(DRAIN);
            for (var hit : page.scoreDocs) {
                int s = hit.shardIndex;
                if (fields[s] == null) fields[s] = engines[s].storedFields();
                fields[s].document(hit.doc, source);
            }
            long fetch = ALLOC.getCurrentThreadAllocatedBytes() - before;
            System.out.println("search " + k + " " + search);
            System.out.println("fetch " + k + " " + fetch);
            try (Socket socket = frame == null ? new Socket() : SocketChannel.open().socket()) {
                socket.connect(new java.net.InetSocketAddress("127.0.0.1", Integer.parseInt(args[3])));
                if (frame != null) frame.channel = socket.getChannel();
                socket.setTcpNoDelay(true);
                socket.setSoTimeout(60000);
                var out = socket.getOutputStream();
                if (batched) out = new BufferedOutputStream(out, 32768);
                int trigger;
                while ((trigger = socket.getInputStream().read()) > 0) {
                    if (trigger == 2) {
                        long start = ALLOC.getCurrentThreadAllocatedBytes();
                        send(body, engines, out, chunks);
                        long allocated = ALLOC.getCurrentThreadAllocatedBytes() - start;
                        System.out.println("socket_alloc " + k + " " + allocated);
                    } else send(body, engines, out, chunks);
                }
                if (frame != null) frame.channel = null;
            }
        }
        for (int i = 0; i < 8; i++) {
            engines[i].getIndexReader().close();
            dirs[i].close();
        }
    }
}
