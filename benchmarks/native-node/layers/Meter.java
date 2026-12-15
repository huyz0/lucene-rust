package bench;

import java.lang.management.ManagementFactory;
import java.util.Arrays;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicLong;

/** One closed-loop operation per worker. Worker setup and verification are outside latency. */
public final class Meter {
    public interface Op {
        void request() throws Exception;
        default void check() throws Exception {}
    }
    public interface Factory { Op create(int slot) throws Exception; }
    public static long cpu() {
        return ((com.sun.management.OperatingSystemMXBean)ManagementFactory.getOperatingSystemMXBean()).getProcessCpuTime();
    }
    public static String measure(int n,int millis,Factory factory,java.util.function.UnaryOperator<Runnable> context) throws Exception {
        long[] start = new long[2];
        var warmCalls=new java.util.concurrent.atomic.LongAdder();
        AtomicLong last = new AtomicLong();
        var gate = new CyclicBarrier(n, () -> {
            start[1] = cpu();
            start[0] = System.nanoTime();
        });
        var pool = Executors.newFixedThreadPool(n);
        var jobs = new java.util.ArrayList<FutureTask<long[]>>();
        try {
            for (int i=0; i<n; i++) {
                int slot=i;
                var job = new FutureTask<long[]>(() -> {
                    var op = factory.create(slot);
                    long[] times = new long[Math.max(8192, 2000000/n)];
                    long warm = System.nanoTime() + 600000000L;
                    long warmCount=0;
                    do { op.request(); op.check(); warmCount++; } while (System.nanoTime()<warm);
                    warmCalls.add(warmCount);
                    gate.await(30,TimeUnit.SECONDS);
                    long end = start[0] + millis*1000000L;
                    int size=0;
                    long t;
                    do {
                        long before = System.nanoTime();
                        op.request();
                        t = System.nanoTime();
                        if(size==times.length) times=Arrays.copyOf(times,size*2);
                        times[size++] = t-before;
                        op.check();
                    } while (t<end);
                    last.accumulateAndGet(t,Math::max);
                    return Arrays.copyOf(times,size);
                });
                jobs.add(job);
                pool.execute(context.apply(job));
            }
            var batches = new java.util.ArrayList<long[]>();
            for (var job: jobs) batches.add(job.get(Math.max(100L, millis/1000L + 60L),TimeUnit.SECONDS));
            long elapsed=last.get()-start[0], usage=cpu()-start[1];
            long[] times=batches.stream().flatMapToLong(Arrays::stream).sorted().toArray();
            int len=times.length;
            return len+","+elapsed+","+usage+","+Arrays.stream(times).sum()+","
                +times[(len*50-1)/100]+","+times[(len*95-1)/100]+","+times[(len*99-1)/100]+","+(warmCalls.sum()+len);
        } finally {
            pool.shutdownNow();
        }
    }
}
