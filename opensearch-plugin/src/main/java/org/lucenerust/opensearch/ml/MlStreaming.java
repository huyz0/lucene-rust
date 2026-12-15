/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.common.bytes.BytesArray;
import org.opensearch.core.common.bytes.BytesReference;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.http.HttpChunk;
import org.opensearch.rest.BaseRestHandler;
import org.opensearch.rest.BytesRestResponse;
import org.opensearch.rest.RestRequest;
import org.opensearch.rest.StreamingRestChannel;
import org.opensearch.transport.client.node.NodeClient;
import org.reactivestreams.Subscriber;
import org.reactivestreams.Subscription;

/** OpenAI-compatible server-sent events. Only the coordinator owns the HTTP channel. */
public final class MlStreaming extends BaseRestHandler {
    private static final String NAME = "ml_prediction_stream_action";
    private static final int MAX_EVENT = 1024 * 1024;

    @Override
    public String getName() {
        return NAME;
    }

    @Override
    public List<Route> routes() {
        return List.of(new Route(RestRequest.Method.POST, MlRestHandlers.BASE + "/models/{model_id}/_predict/stream"));
    }

    @Override
    public boolean supportsStreaming() {
        return true;
    }

    @Override
    public boolean supportsContentStream() {
        return true;
    }

    @Override
    protected RestChannelConsumer prepareRequest(RestRequest request, NodeClient client) throws IOException {
        MlTenant.accept(request, client, MlActions.PREDICT);
        var params = Map.of("model_id", request.param("model_id"));
        byte[] initial = request.hasContent() ? BytesReference.toBytes(request.content()) : new byte[0];
        var context = client.threadPool().getThreadContext().newRestorableContext(true);
        return channel -> {
            if (!(channel instanceof StreamingRestChannel stream)) {
                client.execute(MlBatch.STREAM, new MlActions.Request(params, initial), ActionListener.wrap(
                    result -> channel.sendResponse(new BytesRestResponse(RestStatus.OK, "application/json", result.json)),
                    e -> {
                        try {
                            channel.sendResponse(new BytesRestResponse(channel, e));
                        } catch (IOException failed) {
                            channel.sendResponse(new BytesRestResponse(RestStatus.INTERNAL_SERVER_ERROR, "Streaming failed"));
                        }
                    }));
                return;
            }
            stream.prepareResponse(RestStatus.OK, Map.of("Content-Type", List.of("text/event-stream"),
                "Cache-Control", List.of("no-cache"), "Connection", List.of("keep-alive")));
            stream.subscribe(new Subscriber<HttpChunk>() {
                private final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                private Subscription subscription;
                private boolean finished;

                @Override
                public void onSubscribe(Subscription s) {
                    subscription = s;
                    s.request(1);
                }

                @Override
                public void onNext(HttpChunk chunk) {
                    try (chunk) {
                        if (finished) return;
                        if (chunk.content().length() > 16 * MAX_EVENT - bytes.size()) {
                            subscription.cancel();
                            onError(new IllegalArgumentException("Streaming request too large"));
                            return;
                        }
                        chunk.content().writeTo(bytes);
                        if (chunk.isLast()) onComplete();
                        else subscription.request(1);
                    } catch (Exception e) {
                        subscription.cancel();
                        onError(e);
                    }
                }

                @Override
                public void onError(Throwable error) {
                    if (!finished) send(stream, Map.of("error", "Unable to read streaming request"), true);
                    finished = true;
                }

                @Override
                @SuppressWarnings("try")
                public void onComplete() {
                    if (finished) return;
                    finished = true;
                    var action = new MlActions.Request(params, bytes.size() == 0 ? initial : bytes.toByteArray());
                    action.streamingChannel = stream;
                    try (var stored = context.get()) {
                        client.execute(MlBatch.STREAM, action, ActionListener.wrap(
                            result -> content(stream, "", true), e -> send(stream, Map.of("error", "Streaming prediction failed"), true)));
                    }
                }
            });
        };
    }

    static void run(MlCommons ml, MlActions.Request request, ActionListener<MlActions.Response> listener) {
        String id = request.param("model_id");
        if (request.streamingChannel == null) {
            ml.getModel(id, ActionListener.wrap(model -> MlAgents.refuseStreaming(), listener::onFailure));
            return;
        }
        if (!ml.remote().enabled()) throw new IllegalArgumentException(RemoteModels.DISABLED);
        Map<String, Object> params = new LinkedHashMap<>();
        if (request.json().get("parameters") instanceof Map<?, ?> input) {
            input.forEach((k, v) -> params.put(k.toString(), v));
        }
        params.put("stream", "true");
        ml.controllers.predictionModel(id, true, ActionListener.wrap(model -> {
            if (!"REMOTE".equals(model.get("algorithm")) || Boolean.FALSE.equals(model.get("is_enabled"))) {
                throw new IllegalArgumentException("Streaming requires an enabled remote model");
            }
            ml.local().admit(id);
            ml.remote().open(model, ActionListener.wrap(handle -> {
                try {
                    ml.remoteWork(() -> {
                        try {
                            ml.remote().stream(handle, params, text -> content(request.streamingChannel, text, false));
                            listener.onResponse(MlActions.Response.of(Map.of()));
                        } catch (Exception e) {
                            listener.onFailure(e);
                        } finally {
                            ml.closeConnector(handle);
                        }
                    });
                } catch (RuntimeException e) {
                    ml.closeConnector(handle);
                    throw e;
                }
            }, listener::onFailure));
        }, listener::onFailure));
    }

    private static void content(StreamingRestChannel channel, String text, boolean last) {
        var tensor = Map.of("name", "response", "dataAsMap", Map.of("content", text, "is_last", last));
        send(channel, Map.of("inference_results", List.of(Map.of("output", List.of(tensor)))), last);
    }

    private static void send(StreamingRestChannel channel, Map<String, ?> data, boolean last) {
        BytesArray bytes = new BytesArray("data: " + MlCommons.json(data) + "\n\n");
        channel.sendChunk(new HttpChunk() {
            @Override public BytesReference content() { return bytes; }
            @Override public boolean isLast() { return last; }
            @Override public void close() {}
        });
    }

    static void consume(InputStream input, Consumer<String> emit) throws IOException {
        var reader = new java.io.BufferedInputStream(input);
        var line = new ByteArrayOutputStream();
        var event = new StringBuilder();
        for (int c; (c = reader.read()) != -1;) {
            if (c != '\n') {
                if (line.size() + event.length() >= MAX_EVENT) throw new IOException("Streaming event too large");
                if (c != '\r') line.write(c);
                continue;
            }
            String field = line.toString(StandardCharsets.UTF_8);
            line.reset();
            if (field.startsWith("data:")) {
                event.append(field.substring(5).stripLeading()).append('\n');
            } else if (field.isEmpty() && !event.isEmpty()) {
                String data = event.toString().strip();
                if ("[DONE]".equals(data)) return;
                var object = MlCommons.parse(data.getBytes(StandardCharsets.UTF_8));
                if (object.containsKey("error")) throw new IOException("Streaming provider reported an error");
                if (object.get("choices") instanceof List<?> choices && !choices.isEmpty()
                    && choices.getFirst() instanceof Map<?, ?> choice && choice.get("delta") instanceof Map<?, ?> delta) {
                    if (delta.get("content") instanceof String text && !text.isEmpty()) emit.accept(text);
                    if (delta.get("tool_calls") instanceof List<?> calls && !calls.isEmpty()) emit.accept(MlCommons.json(calls));
                }
                event.setLength(0);
            }
        }
        throw new IOException("Streaming provider closed before [DONE]");
    }
}
