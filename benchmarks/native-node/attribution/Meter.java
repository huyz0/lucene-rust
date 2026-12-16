package attribution;

import java.lang.management.ManagementFactory;
import java.nio.file.*;
import java.util.concurrent.atomic.LongAdder;

/** Benchmark only. Exclusive synchronous intervals, including time blocked on that thread. */
public final class Meter {
    static final String[] LABELS = ("unscoped http request_parse security coordinator dispatch reduce " +
        "reader translate query sorted fetch security_fields materialize serialize transport tls " +
        "json_write response direct plugin_bridge downcall search_queue other_queue submitted pair_frame deliver owned_array").split(" ");
    static final com.sun.management.ThreadMXBean THREADS =
        (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
    static final com.sun.management.OperatingSystemMXBean OS =
        (com.sun.management.OperatingSystemMXBean) ManagementFactory.getOperatingSystemMXBean();
    static final LongAdder[][] sums = new LongAdder[LABELS.length][6];
    static {
        for (var row : sums) for (int i = 0; i < row.length; i++) row[i] = new LongAdder();
    }
    static final class Stack {
        int top;
        final long[] childNs = new long[256], childCpu = new long[256], childBytes = new long[256];
        final int[] kind = new int[256];
        final long[] ns = new long[256], cpu = new long[256], bytes = new long[256];
    }
    static final ThreadLocal<Stack> LOCAL = ThreadLocal.withInitial(Stack::new);

    public static void enter(int kind) {
        Stack s = LOCAL.get();
        int i = ++s.top;
        s.kind[i] = kind;
        s.childNs[i] = s.childCpu[i] = s.childBytes[i] = 0;
        s.ns[i] = System.nanoTime();
        s.cpu[i] = THREADS.getCurrentThreadCpuTime();
        s.bytes[i] = THREADS.getCurrentThreadAllocatedBytes();
    }
    public static void leave() {
        Stack s = LOCAL.get();
        if (s.kind[s.top] == 21) pop();
        pop();
    }
    public static void pop() {
        Stack s = LOCAL.get();
        int i = s.top--;
        long bytes = THREADS.getCurrentThreadAllocatedBytes() - s.bytes[i];
        long cpu = THREADS.getCurrentThreadCpuTime() - s.cpu[i];
        long ns = System.nanoTime() - s.ns[i];
        var row = sums[s.kind[i]];
        row[0].increment();
        row[1].add(ns);
        row[2].add(cpu);
        row[3].add(bytes);
        if (i > 1) {
            // Children advance their parent's start by the exclusive cost of the
            // entire subtree. Keep the original timestamp for each ancestor.
            s.ns[i-1] += ns + s.childNs[i];
            s.cpu[i-1] += cpu + s.childCpu[i];
            s.bytes[i-1] += bytes + s.childBytes[i];
            s.childNs[i-1] += ns + s.childNs[i];
            s.childCpu[i-1] += cpu + s.childCpu[i];
            s.childBytes[i-1] += bytes + s.childBytes[i];
        }
    }
    public static void arraycopy(Object src, int from, Object dst, int to, int size) {
        System.arraycopy(src, from, dst, to, size);
        if (src instanceof byte[]) copied(size, 4);
    }
    public static void copy(Object src, int offset, java.lang.foreign.MemorySegment dest,
            java.lang.foreign.ValueLayout layout, long pos, int n) {
        java.lang.foreign.MemorySegment.copy(src, offset, dest, layout, pos, n);
        copied(n * layout.byteSize(), 5);
    }
    public static void copy(java.lang.foreign.MemorySegment src, java.lang.foreign.ValueLayout layout, long pos,
            Object dest, int offset, int n) {
        java.lang.foreign.MemorySegment.copy(src, layout, pos, dest, offset, n);
        copied(n * layout.byteSize(), 5);
    }
    public static void segment(long elements, int width) {
        copied(elements * width, 5);
    }
    static void copied(long n, int column) {
        Stack s = LOCAL.get();
        sums[s.kind[s.top]][column].add(n);
    }
    static final java.util.IdentityHashMap<Object, Long> starts = new java.util.IdentityHashMap<>();
    public static void submitted(Object task) {
        synchronized (starts) {
            if (starts.size() < 65536) starts.put(task, System.nanoTime());
        }
        sums[24][0].increment();
    }
    public static void starting(Object task) {
        long t = System.nanoTime();
        Long before;
        synchronized (starts) { before = starts.remove(task); }
        if (before == null || t < before) return;
        var row = sums[Thread.currentThread().getName().contains("[search") ? 22 : 23];
        row[0].increment();
        row[1].add(t - before);
    }
    public static void start() {
        if (!THREADS.isThreadCpuTimeEnabled() || !THREADS.isThreadAllocatedMemoryEnabled())
            throw new IllegalStateException("Thread counters unavailable");
        Thread.ofPlatform().daemon().name("attribution").start(() -> {
            String base = "/tmp/hot/snapshot-" + ProcessHandle.current().pid();
            Path req = Path.of(base + ".request");
            try {
                while (true) {
                    if (Files.exists(req)) {
                        StringBuilder out = new StringBuilder("process,1,").append(System.nanoTime())
                            .append(',').append(OS.getProcessCpuTime()).append(',')
                            .append(THREADS.getTotalThreadAllocatedBytes()).append(",0,0\n");
                        for (int i = 0; i < LABELS.length; i++) {
                            out.append(LABELS[i]);
                            for (var v : sums[i]) out.append(',').append(v.sum());
                            out.append('\n');
                        }
                        Files.writeString(Path.of(base + ".csv"), out);
                        Files.delete(req);
                    }
                    Thread.sleep(10);
                }
            } catch (Exception e) { e.printStackTrace(); }
        });
    }
}
