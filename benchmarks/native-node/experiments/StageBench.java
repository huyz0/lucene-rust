package org.lucenerust.opensearch;

import java.io.*;
import java.lang.management.ManagementFactory;
import java.nio.file.Path;
import java.util.*;
import org.apache.lucene.analysis.standard.StandardAnalyzer;
import org.apache.lucene.document.*;
import org.apache.lucene.index.*;
import org.apache.lucene.search.*;
import org.apache.lucene.store.FSDirectory;
import org.apache.lucene.util.BytesRef;

/** Allocation and latency breakdown. Run as separate JVMs with the same index. */
public class StageBench {
    static final int N=256, SHARDS=4;
    static final int[] ids=java.util.stream.IntStream.range(0,N).toArray();
    static final int[] docs=new int[N*SHARDS];
    static final long[] vals=new long[N*SHARDS];
    static final SortField[] fields={new SortedNumericSortField("n",SortField.Type.LONG)};
    static final com.sun.management.ThreadMXBean bean=ManagementFactory.getPlatformMXBean(com.sun.management.ThreadMXBean.class);
    static volatile Object sink;
    static final boolean probe=Boolean.getBoolean("bench.alloc");
    interface Job {long run() throws Exception;}
    static long nativeBytes() {
        if(!probe) return 0;
        long[] m=new long[13];
        if(NativeLimits.memoryStats(m)!=0 || m[12]<=0) throw new AssertionError("missing probe");
        return m[12];
    }
    static void bench(String name,int iters,Job f) throws Exception {
        long answer=f.run();
        long[] ns=new long[7],heap=new long[7],nativeMem=new long[7];
        for(int r=-4;r<7;r++){
            long nb=nativeBytes(), bytes=bean.getCurrentThreadAllocatedBytes(), t=System.nanoTime();
            for(int j=0;j<iters;j++) if(f.run()!=answer) throw new AssertionError(name);
            t=System.nanoTime()-t;
            bytes=bean.getCurrentThreadAllocatedBytes()-bytes;
            nb=nativeBytes()-nb;
            if(r>=0){ns[r]=t/iters;heap[r]=bytes/iters;nativeMem[r]=nb/iters;}
        }
        Arrays.sort(ns);Arrays.sort(heap);Arrays.sort(nativeMem);
        System.out.printf("%s,%d,%d,%d,%d,%d,%d%n",name,ns[3],ns[0],ns[6],heap[3],nativeMem[3],answer);
    }

    // Input sorted per shard. Ties prefer earlier shard, then earlier document.
    static long merge(boolean flat, boolean reuse, boolean materialize) {
        int[] d=reuse?docs:new int[SHARDS*N];
        long[] v=reuse?vals:new long[SHARDS*N];
        for(int i=0;i<d.length;i++){d[i]=i%N;v[i]=1000L+((i%N)*3+i/N)/2;}
        FieldDoc[] rows=flat?null:SortEncoder.hits(fields,d.length,d,v,null);
        int[] pos=new int[SHARDS];
        int[] winners=new int[N];long[] keys=new long[N];
        long hash=1;
        for(int i=0;i<N;i++){
            long best=Long.MAX_VALUE; int shard=-1;
            for(int k=0;k<SHARDS;k++){
                int at=k*N+pos[k];
                long key=flat?v[at]:(long)rows[at].fields[0];
                if(key<best){best=key;shard=k;}
            }
            int at=N*shard+pos[shard]++;
            winners[i]=N*shard+(flat?d[at]:rows[at].doc);
            keys[i]=best;
            hash=31*hash+winners[i]+best;
        }
        if(materialize) sink=SortEncoder.hits(fields,N,winners,keys,null);
        else sink=winners;
        return hash;
    }

    static long fetch(DirectoryReader dir,boolean plan) throws Exception {
        NativeStoredFieldsReader.fetchStarted(false);
        try {
            if(plan) NativeStoredFieldsReader.prefetch(dir,ids,0,ids.length,()->false);
            StoredFields fields=dir.storedFields();
            long sum=0;
            for(int i:ids){
                BytesRef b=fields.document(i).getBinaryValue("_source");
                if(b.length!=1024 || b.bytes[b.offset]!=(byte)i) throw new AssertionError(i);
                sum+=b.length+(b.bytes[b.offset+777]&255);
            }
            return sum;
        } finally {NativeStoredFieldsReader.fetchEnded();}
    }

    static final byte[] BODY=("{\"size\":0,\"track_total_hits\":true,\"query\":{\"bool\":{\"filter\":[{\"term\":{\"tag\":\"a\"}},{\"range\":{\"price\":{\"lt\":32768}}}]}}}").getBytes(java.nio.charset.StandardCharsets.UTF_8);
    static long parse() throws Exception {
        try(var p=org.opensearch.common.xcontent.XContentType.JSON.xContent().createParser(
            org.opensearch.core.xcontent.NamedXContentRegistry.EMPTY,
            org.opensearch.core.xcontent.DeprecationHandler.THROW_UNSUPPORTED_OPERATION,BODY)){
            int n=0;
            while(p.nextToken()!=null){if(p.currentToken().isValue())n+=p.text().length();}
            return n;
        }
    }

    static class Counter extends OutputStream {
        int length;
        @Override public void write(int b){length++;}
        @Override public void write(byte[] bytes,int off,int len){length+=len;}
    }
    static final String payload="x".repeat(1024);
    static long render(boolean stream) throws Exception {
        Counter c=new Counter();
        ByteArrayOutputStream buf=stream?null:new ByteArrayOutputStream();
        try(var b=new org.opensearch.core.xcontent.XContentBuilder(
            org.opensearch.common.xcontent.XContentType.JSON.xContent(),stream?c:buf)){
            b.startArray();
            for(int i:ids)b.startObject().field("n",i).field("payload",payload).endObject();
            b.endArray();
        }
        if(!stream){byte[] a=buf.toByteArray();sink=a;c.write(a);}
        return c.length;
    }

    public static void main(String[] args)throws Exception {
        NativeLibrary.load(Path.of("."));
        System.out.println("stage,median_ns,min_ns,max_ns,jvm_bytes,native_bytes,check");
        if(!probe&&!Boolean.getBoolean("bench.focus")){
            bench("parse_body",1500,StageBench::parse);
            if(render(false)!=render(true))throw new AssertionError();
            bench("render_materialized",50,()->render(false));
            bench("render_stream",50,()->render(true));
            long hash=merge(false,false,true);
            if(hash!=merge(true,true,true)||hash!=merge(true,false,false)) throw new AssertionError();
            bench("rows",700,()->merge(false,false,true));
            bench("rows_scratch",700,()->merge(false,true,true));
            bench("flat",700,()->merge(true,false,true));
            bench("flat_scratch",700,()->merge(true,true,true));
            bench("flat_no_objects",700,()->merge(true,true,false));
        }
        try(var dir=FSDirectory.open(Path.of(args[0]))){
            if(!DirectoryReader.indexExists(dir)){
                try(var w=new IndexWriter(dir,new IndexWriterConfig(new StandardAnalyzer()))){
                    Random random=new Random(57);
                    for(int i=0;i<16384;i++){
                        byte[] data=new byte[1024];random.nextBytes(data);data[0]=(byte)i;
                        var doc=new Document();doc.add(new StoredField("_source",data));
                        doc.add(new StringField("tag",i%2==0?"a":"b",Field.Store.NO));
                        w.addDocument(doc);
                    }
                    w.forceMerge(1);
                }
            }
            var readers=new NativeReaders();
            DirectoryReader raw=DirectoryReader.open(dir);
            SearchStats stats=new SearchStats();
            try(var wrapped=NativeStoredFieldsReader.wrap(raw,readers,stats,()->true)){
                var acquired=readers.acquire(raw);
                if(acquired.handle()==0) throw new AssertionError(acquired);
                var query=new TermQuery(new Term("tag","a"));
                var index=new IndexSearcher(raw);index.setQueryCache(null);
                byte[] q=QueryEncoder.encode(query,f->true).blob();
                if (Boolean.getBoolean("bench.focus")) {
                    bench("fetch_profile",3000,()->fetch(wrapped,true));
                    return;
                }
                bench("encode_term",3000,()->{byte[] b=QueryEncoder.encode(query,f->true).blob();sink=b;return b.length;});
                bench("java_count",2000,()->index.count(query));
                int[] empty=new int[0]; float[] scores=new float[0];long[] counts=new long[3];
                bench("native_count",2000,()->{
                    if(NativeSearch.search(acquired.handle(),q,0,10000,empty,scores,counts)!=0||counts[1]!=8192)throw new AssertionError();
                    return counts[1];
                });
                long check=fetch(raw,false);
                if(fetch(wrapped,true)!=check || fetch(wrapped,false)!=check)throw new AssertionError();
                NativeStoredFieldsReader.fetchStarted(false);
                try {
                    NativeStoredFieldsReader.prefetch(wrapped,ids,0,ids.length,()->false);
                    var scalar=raw.storedFields();
                    var batched=wrapped.storedFields();
                    for(int i:ids){
                        if(!scalar.document(i).getBinaryValue("_source").equals(
                            batched.document(i).getBinaryValue("_source")))throw new AssertionError("hit "+i);
                    }
                } finally {NativeStoredFieldsReader.fetchEnded();}
                bench("java_fetch",100,()->fetch(raw,false));
                bench("scalar_fetch",100,()->fetch(wrapped,false));
                long before=stats.fetchCount();
                bench("planned_fetch",100,()->fetch(wrapped,true));
                if(stats.fetchCount()-before!=1101L*N || stats.errorCount()!=0)throw new AssertionError("fallback");
            }
        }
    }
}
