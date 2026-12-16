package bench;

import java.util.List;
import java.util.function.Supplier;
import java.util.concurrent.atomic.AtomicBoolean;
import org.opensearch.action.search.SearchRequest;
import org.opensearch.action.search.SearchResponse;
import org.opensearch.cluster.metadata.IndexNameExpressionResolver;
import org.opensearch.cluster.node.DiscoveryNodes;
import org.opensearch.common.settings.*;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.index.query.QueryBuilders;
import org.opensearch.plugins.*;
import org.opensearch.rest.*;
import org.opensearch.search.builder.SearchSourceBuilder;
import org.opensearch.transport.client.node.NodeClient;

/** Only installed on an isolated disposable node. No input DSL, fixed fixture and bounded fanout. */
public final class BenchPlugin extends Plugin implements ActionPlugin {
    public List<RestHandler> getRestHandlers(Settings settings,RestController controller,ClusterSettings cluster,
            IndexScopedSettings scoped,SettingsFilter filter,IndexNameExpressionResolver resolver,Supplier<DiscoveryNodes> nodes) {
        return List.of(new Bench());
    }

    private static final class Bench extends BaseRestHandler {
        final AtomicBoolean busy = new AtomicBoolean();
        public String getName() { return "layer_bench"; }
        public List<Route> routes() { return List.of(new Route(RestRequest.Method.POST,"/_plugins/layer_bench")); }
        protected RestChannelConsumer prepareRequest(RestRequest req,NodeClient client) {
            int n=req.paramAsInt("clients",1);
            int ms=req.paramAsInt("ms",1000);
            boolean page=req.paramAsBoolean("page",false);
            boolean ids=req.paramAsBoolean("ids",false);
            boolean total=req.paramAsBoolean("total",false);
            if (!List.of(1,8,32,64).contains(n) || ms<100 || ms>15000) throw new IllegalArgumentException();
            return channel -> {
                if (!busy.compareAndSet(false,true)) throw new IllegalStateException("busy");
                var ctx=client.threadPool().getThreadContext();
                Thread.ofPlatform().start(ctx.preserveContext(() -> {
                    try {
                        var row=Meter.measure(n,ms,slot -> new Meter.Op() {
                            SearchResponse result;
                            public void request() {
                                var source=new SearchSourceBuilder().size(page?100:0).trackTotalHits(true);
                                if (ids) source.fetchSource(false);
                                if (!page && !total) source.query(QueryBuilders.boolQuery().filter(QueryBuilders.termQuery("tag","a"))
                                    .filter(QueryBuilders.rangeQuery("price").lt(32768)));
                                result=client.search(new SearchRequest("counts-pressure").requestCache(false).source(source)).actionGet();
                            }
                            public void check() {
                                var h=result.getHits();
                                if (result.isTimedOut() || result.getFailedShards()!=0 || result.getSuccessfulShards()!=1 ||
                                    h.getTotalHits().value()!=(page||total?65536:4680) || h.getHits().length!=(page?100:0))
                                    throw new IllegalStateException("search mismatch");
                                if (page) for (int i=0;i<100;i++) {
                                    var hit=h.getAt(i);
                                    if (!Integer.toString(i).equals(hit.getId()) || (ids ? hit.getSourceRef()!=null : hit.getSourceRef().length()<1024))
                                        throw new IllegalStateException("fetch mismatch");
                                }
                            }
                        },ctx::preserveContext);
                        channel.sendResponse(new BytesRestResponse(RestStatus.OK,"application/json","{\"row\":\""+row+"\"}"));
                    } catch (Exception e) {
                        try { channel.sendResponse(new BytesRestResponse(channel,e)); }
                        catch (java.io.IOException ignored) {}
                    } finally { busy.set(false); }
                }));
            };
        }
    }
}
