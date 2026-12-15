package org.opensearch.search.query;

import java.nio.file.Path;
import java.nio.file.Files;
import java.lang.foreign.*;
import java.util.List;

public final class QueryPhaseHarness {
    static final byte[] data = new byte[2048];
    static void child(boolean fail) {
        if (fail) throw new IllegalStateException();
        System.arraycopy(data, 0, data, 1024, 1024);
    }
    static long parent(int i) {
        try { child(true); } catch (IllegalStateException expected) {}
        child(false);
        MemorySegment.copy(new int[4], 0, MemorySegment.ofArray(data), ValueLayout.JAVA_INT_UNALIGNED, 0, 4);
        return i;
    }

    public static void main(String[] args) throws Exception {
        for (int i=0;i<50;i++) if (parent(i)!=i) throw new AssertionError();
        var file=Path.of("snapshot-"+ProcessHandle.current().pid()+".request");
        Files.createFile(file);
        for(int i=0;i<1000 && Files.exists(file);i++) Thread.sleep(10);
        List<String> lines=Files.readAllLines(Path.of(file.toString().replace(".request",".csv")));
        String[] r=lines.stream().filter(s->s.startsWith("query,")).findFirst().orElseThrow().split(",");
        if (!r[1].equals("150") || !r[5].equals("51200") || !r[6].equals("800")) throw new AssertionError(String.join(",",r));
        System.out.println("Synthetic counters OK");
    }
}
