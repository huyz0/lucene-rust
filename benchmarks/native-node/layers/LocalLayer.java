package org.lucenerust.opensearch;

import bench.Meter;
import java.io.*;
import java.nio.file.*;
import org.apache.lucene.document.LongPoint;
import org.apache.lucene.index.*;
import org.apache.lucene.search.*;
import org.apache.lucene.store.FSDirectory;

public class LocalLayer {
    public static void main(String[] args) throws Exception {
        boolean nativeRun=args[0].equals("ffm");
        if (nativeRun) NativeLibrary.load(Path.of("repo-sec/plugins/accelerated-search").toAbsolutePath());
        if(nativeRun && NativeLimits.queryCacheSetBudget(0)!=NativeBridge.OK) throw new AssertionError();
        var directory=FSDirectory.open(Path.of(args[1]));
        var raw=DirectoryReader.open(directory);
        if (raw.maxDoc()!=65536 || raw.numDocs()!=65536 || raw.leaves().size()!=1) throw new AssertionError();
        var searcher=new IndexSearcher(raw);
        searcher.setQueryCache(null);
        var readers = new NativeReaders();
        var stats = new SearchStats();
        var wrapped = nativeRun ? NativeStoredFieldsReader.wrap(raw,readers,stats,()->true) : raw;
        long handle = nativeRun ? readers.acquire(raw).handle() : 0;
        if (nativeRun && handle<=0) throw new AssertionError();
        Query count = new BooleanQuery.Builder().add(new TermQuery(new Term("tag","a")),BooleanClause.Occur.FILTER)
            .add(LongPoint.newRangeQuery("price",Long.MIN_VALUE,32767),BooleanClause.Occur.FILTER).build();
        Query all = new MatchAllDocsQuery();
        byte[] cq=QueryEncoder.encode(count,s->true).blob(), aq=QueryEncoder.encode(all,s->true).blob();
        if (args[0].equals("prepare")) {
            Files.write(Path.of("count.blob"),cq);
            Files.write(Path.of("page.blob"),aq);
            var stored=raw.storedFields();
            for(int i=0;i<100;i++){
                var bytes=stored.document(i).getBinaryValue("_source");
                Files.write(Path.of("doc-"+i),java.util.Arrays.copyOfRange(bytes.bytes,bytes.offset,bytes.offset+bytes.length));
            }
            return;
        }
        var input=new BufferedReader(new InputStreamReader(System.in));
        String line;
        while ((line=input.readLine())!=null) {
            var args2=line.split(" ");
            boolean page=args2[0].equals("page");
            int size=page?100:0;
            long before=stats.fetchCount();
            var calls=new java.util.concurrent.atomic.LongAdder();
            String row=Meter.measure(Integer.parseInt(args2[1]),Integer.parseInt(args2[2]),slot -> new Meter.Op(){
                final int[] docs=new int[size];
                final float[] scores=new float[size];
                final long[] counts=new long[3];
                final StoredFields stored=wrapped.storedFields();
                boolean checked;
                public void request() throws Exception {
                    if(nativeRun){
                        var scope=NativeMemory.open(null,()->false,"accelerated_search");
                        try {
                            int rc=NativeSearch.search(handle,page?aq:cq,size,Long.MAX_VALUE,docs,scores,counts);
                            if(rc!=NativeBridge.OK || counts[0]!=size || counts[1]!=(page?65536:4680) || counts[2]!=0)
                                throw new AssertionError(rc+" "+java.util.Arrays.toString(counts));
                        } finally {scope.close();}
                    } else if(page){
                        var hits=searcher.search(all,new TopScoreDocCollectorManager(100,Integer.MAX_VALUE));
                        if(hits.totalHits.value()!=65536 || hits.scoreDocs.length!=100) throw new AssertionError();
                        for(int i=0;i<100;i++) docs[i]=hits.scoreDocs[i].doc;
                    } else if(searcher.count(count)!=4680) throw new AssertionError();
                    if(page) {
                        if(nativeRun) {
                            NativeStoredFieldsReader.fetchStarted(false);
                            NativeDocumentBatch.plan(wrapped.leaves().get(0).reader(),docs,0,size);
                        }
                        try {
                            for(int i=0;i<100;i++){
                                if(docs[i]!=i) throw new AssertionError();
                                var bytes=stored.document(i).getBinaryValue("_source");
                                if(bytes.length<1024 || (!checked && !bytes.equals(new org.apache.lucene.util.BytesRef(
                                    Files.readAllBytes(Path.of("doc-"+i)))))) throw new AssertionError();
                            }
                            checked=true;
                        } finally {
                            if(nativeRun) { NativeDocumentBatch.clear(); NativeStoredFieldsReader.fetchEnded(); }
                        }
                    }
                }
                public void check(){ calls.increment(); }
            },r->r);
            if(nativeRun && (stats.fetchCount()-before)!=calls.sum()*size) throw new AssertionError("fetch fallback");
            System.out.println("ROW "+row);
        }
        wrapped.close();
        directory.close();
    }
}
