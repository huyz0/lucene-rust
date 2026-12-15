import java.net.InetSocketAddress;
import java.nio.channels.SocketChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.concurrent.Executors;
import java.util.concurrent.Future;
import org.apache.lucene.index.DirectoryReader;
import org.apache.lucene.search.IndexSearcher;
import org.apache.lucene.store.FSDirectory;

/** Blocking workers sharing one searcher per shard. */
final class ConcurrentWire {
    static void serve(byte[] body, IndexSearcher[] engines, int port) throws Exception {
        var frame = new NetworkFrame("direct");
        var times = new ArrayList<Long>();
        try (var channel = SocketChannel.open(new InetSocketAddress("127.0.0.1", port))) {
            channel.socket().setTcpNoDelay(true);
            frame.channel = channel;
            frame.meter = true;
            var input = channel.socket().getInputStream();
            int trigger;
            while ((trigger = input.read()) > 0) {
                frame.writeNs = 0;
                var req = LocalSearch.parse(body, 4096, 4096);
                frame.begin();
                LocalSearch.serialize(engines, engines.length, req.query(), req.from(), req.size(),
                                      new LocalSearch.Source(frame));
                frame.finish();
                if (trigger == 2) times.add(frame.writeNs);
            }
        }
        System.out.println(times);
    }

    public static void main(String[] args) throws Exception {
        var root = Path.of(args[0]);
        int count = Integer.parseInt(args[1]);
        int port = Integer.parseInt(args[2]);
        byte[] body = Files.readAllBytes(root.resolve("wire-4000.json"));
        var dirs = new FSDirectory[8];
        var engines = new IndexSearcher[8];
        for (int i = 0; i < engines.length; i++) {
            dirs[i] = FSDirectory.open(root.resolve("" + i));
            engines[i] = new IndexSearcher(DirectoryReader.open(dirs[i]));
            engines[i].setQueryCache(null);
        }
        try (var pool = Executors.newFixedThreadPool(count)) {
            var jobs = new ArrayList<Future<Void>>();
            for (int i = 0; i < count; ++i) jobs.add(pool.submit(() -> {
                serve(body, engines, port);
                return null;
            }));
            for (var job : jobs) job.get();
        } finally {
            for (int i = 0; i < engines.length; i++) {
                engines[i].getIndexReader().close();
                dirs[i].close();
            }
        }
    }
}
