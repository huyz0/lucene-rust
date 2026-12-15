import jdk.jfr.consumer.*;
import java.nio.file.*;
import java.util.*;

public class ReadProfile {
    static final Map<String,Long> stacks=new HashMap<>();
    static final Map<String,Long> groups=new TreeMap<>();

    static String category(String name) {
        if(name.contains("org.opensearch.security."))return "security";
        if(name.contains("lucenerust.opensearch.NativeDocumentBatch")||name.contains("lucenerust.opensearch.NativeStoredFieldsReader"))return "batch/replay";
        if(name.contains("lucenerust.opensearch.QueryEncoder"))return "query encoding";
        if(name.contains("lucenerust.opensearch.SortEncoder"))return "sort";
        if(name.contains("lucenerust.opensearch."))return "other plugin";
        if(name.contains("JsonParser")||name.contains("XContentParser"))return "JSON parse";
        if(name.contains("JsonGenerator")||name.contains("XContentBuilder")||name.contains("toXContent"))return "JSON write";
        if(name.contains("SSL")||name.contains("sun.security.ssl"))return "TLS";
        if(name.contains("opensearch.transport.")||name.contains("StreamOutput")||name.contains("StreamInput"))return "transport/stream";
        if(name.contains("io.netty."))return "netty";
        if(name.contains("opensearch.search.fetch."))return "fetch";
        if(name.contains("opensearch.action.search."))return "coordinator";
        if(name.contains("lucene."))return "lucene";
        return null;
    }

    public static void main(String[] args)throws Exception{
        for(int i=0;i<args.length;i++)try(var input=new RecordingFile(Path.of(args[i]))){
            while(input.hasMoreEvents()){
                var e=input.readEvent();
                String type=e.getEventType().getName();
                if(type.equals("jdk.GarbageCollection")){
                    groups.merge(i+",gc_ms,total",e.getDuration().toMillis(),Long::sum);
                    continue;
                }
                if(type.equals("jdk.JavaMonitorEnter")){
                    groups.merge(i+",contended_ms,monitor",e.getDuration().toMillis(),Long::sum);
                    continue;
                }
                boolean alloc=type.equals("jdk.ObjectAllocationSample");
                if(!alloc&&!type.equals("jdk.ExecutionSample")&&!type.equals("jdk.NativeMethodSample"))continue;
                String kind=alloc?"bytes":type.substring(4);
                long amount=alloc?e.getLong("weight"):1;
                String group=null;
                List<String> stack=new ArrayList<>();
                if(e.getStackTrace()!=null)for(var f:e.getStackTrace().getFrames()){
                    var m=f.getMethod();
                    if(m==null)continue;
                    String name=m.getType().getName()+"."+m.getName();
                    if(group==null)group=category(name);
                    stack.add(name);
                }
                if(group==null)group="other";
                groups.merge(i+","+kind+","+group,amount,Long::sum);
                Collections.reverse(stack);
                stacks.merge(i+","+kind+","+String.join(";",stack),amount,Long::sum);
            }
        }
        groups.forEach((k,v)->System.out.println(k+","+v));
        for(String kind:List.of("bytes","ExecutionSample","NativeMethodSample")){
            stacks.entrySet().stream().filter(x->x.getKey().contains(","+kind+","))
                .sorted(Map.Entry.<String,Long>comparingByValue().reversed())
                .forEach(x->System.err.println(x.getKey()+" "+x.getValue()));
        }
    }
}
