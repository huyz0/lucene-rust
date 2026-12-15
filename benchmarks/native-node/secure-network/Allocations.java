import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import jdk.jfr.consumer.RecordingFile;

/** Emit aggregate weights only. No event payloads or application data leave sbx. */
public class Allocations {
    public static void main(String[] args) throws Exception {
        Map<String,Long> weights = new HashMap<>();
        for (var path : args) {
            try (var recording = new RecordingFile(Path.of(path))) {
                // The first event on a thread can include allocations made before recording.
                var seen = new java.util.HashSet<Long>();
                while (recording.hasMoreEvents()) {
                    var event = recording.readEvent();
                    if (!event.getEventType().getName().equals("jdk.ObjectAllocationSample")) continue;
                    if (event.getThread() == null || seen.add(event.getThread().getJavaThreadId())) continue;
                    var stack = event.getStackTrace();
                    if (stack == null) continue;
                    String category = "other", first = "";
                    boolean security = false;
                    for (var frame : stack.getFrames()) {
                        var method = frame.getMethod();
                        var name = method.getType().getName();
                        if (first.isEmpty()) first = name + "." + method.getName();
                        if (name.startsWith("org.opensearch.security.") &&
                            (name.contains("Fls") || name.contains("Dls") || name.contains("Mask") ||
                             name.contains("StoredField"))) security = true;
                        if (!category.equals("other")) continue;
                        if (name.startsWith("org.lucenerust.")) category = "bridge";
                        else if (name.contains("jackson.") || name.contains(".xcontent.")) category = "content";
                        else if (name.contains(".search.fetch.") || name.contains("SearchHit")) category = "fetch";
                        else if (name.contains(".transport.") || name.contains(".stream.") ||
                                 name.contains("netty.")) category = "wire";
                    }
                    if (security) category = "security";
                    long weight = event.getLong("weight");
                    weights.merge(category, weight, Long::sum);
                    if (security) weights.merge("  security/"+first,weight,Long::sum);
                }
            }
        }
        if (weights.isEmpty()) throw new AssertionError("no allocation samples");
        weights.entrySet().stream().sorted(Map.Entry.<String,Long>comparingByValue().reversed())
            .forEach(e -> System.out.println(e.getValue()+" "+e.getKey()));
    }
}
