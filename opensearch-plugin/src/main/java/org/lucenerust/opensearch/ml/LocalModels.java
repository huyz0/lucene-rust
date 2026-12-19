/*
 * Licensed under the Apache License, Version 2.0 -- see the repository's LICENSE.
 */
package org.lucenerust.opensearch.ml;

import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;
import org.lucenerust.opensearch.NativeBridge;
import org.lucenerust.opensearch.NativeMl;
import org.opensearch.action.get.GetRequest;
import org.opensearch.action.get.GetResponse;
import org.opensearch.OpenSearchStatusException;
import org.opensearch.common.util.io.IOUtils;
import org.opensearch.core.action.ActionListener;
import org.opensearch.core.rest.RestStatus;
import org.opensearch.transport.client.Client;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.TimeUnit;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * The models deployed on this node: each one's files under {@code <data>/ml_cache/models_cache},
 * and its native handle. Deploying reads the model's chunks back from the model index, checks the
 * zip's SHA-256 against {@code model_content_hash_value}, unpacks it, and opens the model in Rust,
 * as {@code MLModelManager.deployModel} does with DJL.
 */
public final class LocalModels {
    private static final Logger LOGGER = LogManager.getLogger(LocalModels.class);
    /** The local model functions deployed here. */
    static final Set<String> FUNCTIONS = Set.of("TEXT_EMBEDDING", "SPARSE_ENCODING", "SPARSE_TOKENIZE", "TEXT_SIMILARITY", "QUESTION_ANSWERING");

    /**
     * A deployed model: its handle, the model document it was deployed from, and whether it is a
     * TorchScript model.
     */
    record Deployed(long handle, String functionName, Map<String, Object> model, boolean torch) {
        Deployed(long handle, String functionName, Map<String, Object> model) {
            this(handle, functionName, model, false);
        }
    }

    private final Client client;
    private final RemoteModels remote;
    private final Path cacheDir;
    private final Path runtimeLibrary;
    private final MlLimits memory;
    private final Map<String, Deployed> models = new ConcurrentHashMap<>();
    private final Map<String, RateLimit> limits = new ConcurrentHashMap<>();
    /** The listeners of each deploy in flight here, by model id; guarded by itself. */
    private record Waiter(boolean explicit, java.util.function.BooleanSupplier present, ActionListener<Void> listener) {}
    private final Loads deploying = new Loads();
    private volatile boolean runtimeLoaded;
    private volatile boolean torchLoaded;
    /** Guards loading libtorch, apart from this object so its download holds up no ONNX deploy. */
    private final Object torchLock = new Object();

    LocalModels(Client client, RemoteModels remote, Path cacheDir, Path runtimeLibrary, MlLimits memory) {
        this.memory = memory;
        this.client = client;
        this.remote = remote;
        this.cacheDir = cacheDir;
        this.runtimeLibrary = runtimeLibrary;
    }

    /** The ids of the models deployed here. */
    public Set<String> deployedIds() {
        return Set.copyOf(models.keySet());
    }

    /** Snapshot pending loads before reading completed handles. */
    String[] deployingIds() {
        synchronized (deploying) {
            return deploying.pending.keySet().toArray(String[]::new);
        }
    }

    /** A worker must not have an active handle or an outstanding load for the previous connector. */
    void checkUndeployed(String modelId) {
        synchronized (deploying) {
            if (models.containsKey(modelId) || deploying.pending.containsKey(modelId)) {
                throw new OpenSearchStatusException("Undeploy the model before replacing its inline connector", RestStatus.CONFLICT);
            }
        }
    }

    /** Whether {@code modelId} is deployed on this node. */
    public boolean isDeployed(String modelId) {
        return models.containsKey(modelId);
    }

    /** The model document {@code modelId} was deployed from, or {@code null}. */
    public Map<String, Object> model(String modelId) {
        Deployed d = models.get(modelId);
        return d == null ? null : d.model();
    }

    private void loadRuntime() {
        if (runtimeLoaded) {
            return;
        }
        synchronized (this) {
            if (runtimeLoaded == false) {
                initRuntime();
            }
        }
    }

    private void initRuntime() {
        if (NativeMl.mlRuntimeInit(runtimeLibrary.toString(), Integer.getInteger("accelerated.ml.threads", Runtime.getRuntime().availableProcessors())) != NativeBridge.OK) {
            throw new IllegalStateException("cannot load the ONNX Runtime library: " + NativeBridge.lastError());
        }
        runtimeLoaded = true;
    }

    /**
     * Loads libtorch ({@link LibTorch}, downloading it as stock does when no copy is found) and the
     * plugin's TorchScript shim, built per libtorch C++ string ABI, beside the ONNX Runtime library.
     */
    private void loadTorch() throws IOException {
        if (torchLoaded) {
            return;
        }
        synchronized (torchLock) {
            if (torchLoaded == false) {
                initTorch();
            }
        }
    }

    private void initTorch() throws IOException {
        Path dir = LibTorch.resolve(cacheDir.getParent());
        byte[] shims = encodeTexts(
            List.of(
                runtimeLibrary.resolveSibling("liblucene_torch_cxx11.so").toString(),
                runtimeLibrary.resolveSibling("liblucene_torch_precxx11.so").toString()
            )
        );
        if (NativeMl.mlTorchInit(dir.toString(), shims, 0) != NativeBridge.OK) {
            throw new IllegalStateException("cannot load libtorch from " + dir + ": " + NativeBridge.lastError());
        }
        torchLoaded = true;
    }

    /**
     * Deploys {@code modelId} on this node: reads its document and chunks, then opens it. The chunk
     * writes, unzip and model load run on the deploy pool, whatever thread answers the reads. Automatic
     * loads can share work. Concurrent explicit deployment tasks compete for the model.
     */
    public void deploy(String modelId, ActionListener<Void> listener) {
        deploy(modelId, false, () -> true, listener);
    }

    void deploy(String modelId, boolean explicit, java.util.function.BooleanSupplier present, ActionListener<Void> listener) {
        if (models.containsKey(modelId)) {
            listener.onResponse(null);
            return;
        }
        var all = deploying.begin(modelId, explicit, present, listener);
        if (all == null) return;
        MlIndices.system(client, l -> client.get(new GetRequest(MlIndices.MODEL, modelId), l), onDeployPool(ActionListener.<GetResponse>wrap(r -> {
            if (r.isExists() == false) {
                throw new IllegalArgumentException("Failed to find model");
            }
            Map<String, Object> model = r.getSourceAsMap();
            String function = String.valueOf(model.get("algorithm"));
            String format = String.valueOf(model.get("model_format"));
            boolean isRemote = "REMOTE".equals(function);
            if (isRemote == false) {
                memory.checkBreakers();
            }
            memory.checkModelCount(isRemote, models.values().stream().filter(d -> "REMOTE".equals(d.functionName()) == isRemote).count());
            if (isRemote) {
                // Internal deployment and restart recovery may have no REST context.
                if (model.get("tenant_id") instanceof String tenant) MlTenant.receive(MlCommons.get(), tenant);
                remote.open(model, ActionListener.wrap(handle -> {
                    put(modelId, new Deployed(handle, function, model));
                    all.onResponse(null);
                }, all::onFailure));
                return;
            }
            if (FUNCTIONS.contains(function) == false) {
                throw new IllegalArgumentException("accelerated-search does not deploy " + function + " models yet");
            }
            // A sparse tokenize model has no network, only its tokenizer and idf.json, whatever its format says.
            if ("SPARSE_TOKENIZE".equals(function) == false && "ONNX".equals(format) == false && "TORCH_SCRIPT".equals(format) == false) {
                throw new IllegalArgumentException("accelerated-search runs ONNX and TorchScript models; this model's format is " + format);
            }
            int chunks = ((Number) model.getOrDefault("total_chunks", 0)).intValue();
            Path dir = deploymentDirectory(modelId);
            fetchChunks(modelId, chunks, dir, model, ActionListener.wrap(zip -> {
                open(modelId, function, model, zip, dir);
                all.onResponse(null);
            }, all::onFailure));
        }, all::onFailure)));
    }

    static final class Loads {
        private final Map<String, List<Waiter>> pending = new java.util.HashMap<>();

        synchronized ActionListener<Void> begin(String id, boolean explicit, java.util.function.BooleanSupplier present, ActionListener<Void> listener) {
            var waiting = pending.computeIfAbsent(id, key -> new ArrayList<>());
            // MLModelCacheHelper rejects a second explicit deploy while the first still owns the load.
            if (explicit && waiting.stream().anyMatch(Waiter::explicit)) {
                throw new MlTaskActivity.MLLimitExceededException("Duplicate deploy model task");
            }
            waiting.add(new Waiter(explicit, present, listener));
            if (waiting.size() > 1) return null;
            return ActionListener.wrap(v -> finish(id, waiting, null), e -> finish(id, waiting, e));
        }

        void checkCoordinator(String id, Runnable close) {
            synchronized (this) {
                var waiting = pending.get(id);
                if (waiting == null || waiting.stream().anyMatch(w -> w.present().getAsBoolean())) return;
                // Detach before native cleanup. A retry starts a distinct load with its own listeners.
                pending.remove(id);
            }
            close.run();
            throw new IllegalStateException("deployment coordinator left the cluster");
        }

        private void finish(String id, List<Waiter> waiting, Exception failure) {
            synchronized (this) {
                if (pending.get(id) == waiting) pending.remove(id);
            }
            for (Waiter waiter : waiting) {
                if (failure == null) waiter.listener().onResponse(null);
                else waiter.listener().onFailure(failure);
            }
        }
    }

    /** {@code listener}, answered on the deploy pool: its work is file I/O and model loading. */
    private <T> ActionListener<T> onDeployPool(ActionListener<T> listener) {
        return ActionListener.wrap(r -> {
            try {
                client.threadPool().executor(MlCommons.DEPLOY_THREAD_POOL).execute(() -> {
                    try {
                        listener.onResponse(r);
                    } catch (Exception e) {
                        listener.onFailure(e);
                    }
                });
            } catch (Exception rejected) {
                listener.onFailure(rejected);
            }
        }, listener::onFailure);
    }

    private Path deploymentDirectory(String modelId) {
        try {
            byte[] digest = MessageDigest.getInstance("SHA-256").digest(modelId.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            return cacheDir.resolve("deploy").resolve(java.util.HexFormat.of().formatHex(digest));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Writes chunks {@code 0..n} of {@code modelId} to one zip in {@code dir}, in order. */
    private void fetchChunks(String modelId, int n, Path dir, Map<String, Object> model, ActionListener<Path> listener) {
        try {
            IOUtils.rm(dir);
            Files.createDirectories(dir);
            Path zip = dir.resolve("archive.zip");
            OutputStream out = Files.newOutputStream(zip);
            MessageDigest sha = MessageDigest.getInstance("SHA-256");
            fetchChunk(modelId, 0, n, out, sha, ActionListener.wrap(v -> {
                out.close();
                String want = (String) model.get("model_content_hash_value");
                String got = HexFormat.of().formatHex(sha.digest());
                if (want != null && want.equals(got) == false) {
                    throw new IllegalArgumentException("model content changed");
                }
                listener.onResponse(zip);
            }, e -> {
                IOUtils.closeWhileHandlingException(out);
                listener.onFailure(e);
            }));
        } catch (IOException | NoSuchAlgorithmException e) {
            listener.onFailure(e);
        }
    }

    private void fetchChunk(String modelId, int i, int n, OutputStream out, MessageDigest sha, ActionListener<Void> listener) {
        if (i == n) {
            listener.onResponse(null);
            return;
        }
        String id = modelId + "_" + i;
        MlIndices.system(client, l -> client.get(new GetRequest(MlIndices.MODEL, id), l), onDeployPool(ActionListener.<GetResponse>wrap(r -> {
            Object content = r.isExists() ? r.getSourceAsMap().get("model_content") : null;
            if (content == null) {
                throw new IllegalArgumentException("Failed to find model chunk " + id);
            }
            byte[] bytes = Base64.getDecoder().decode((String) content);
            sha.update(bytes);
            out.write(bytes);
            fetchChunk(modelId, i + 1, n, out, sha, listener);
        }, listener::onFailure)));
    }

    @SuppressWarnings("unchecked")
    private void open(String modelId, String function, Map<String, Object> model, Path zip, Path dir) throws IOException {
        Path onnx = null;
        Path torchScript = null;
        Path tokenizer = null;
        Path idf = null;
        try (ZipInputStream in = new ZipInputStream(Files.newInputStream(zip))) {
            for (ZipEntry e = in.getNextEntry(); e != null; e = in.getNextEntry()) {
                if (e.isDirectory()) {
                    continue;
                }
                String name = Path.of(e.getName()).getFileName().toString();
                Path target = dir.resolve(name);
                copy(in, target);
                if (name.endsWith(".onnx") || name.endsWith(".pt")) {
                    // DLModel.loadModel: one model file per zip.
                    if (onnx != null || torchScript != null) {
                        throw new IllegalArgumentException("found multiple models");
                    }
                    if (name.endsWith(".pt")) {
                        torchScript = target;
                    } else {
                        onnx = target;
                    }
                } else if (name.equals("tokenizer.json")) {
                    tokenizer = target;
                } else if (name.equals("idf.json")) {
                    idf = target;
                }
            }
        }
        Files.deleteIfExists(zip);
        if ("SPARSE_TOKENIZE".equals(function)) {
            if (tokenizer == null) {
                throw new IllegalArgumentException("found no tokenizer.json in the model zip");
            }
            long[] handle = new long[1];
            int rc = NativeMl.mlSparseTokenizeOpen(Files.readAllBytes(tokenizer), idf == null ? null : Files.readAllBytes(idf), handle);
            if (rc != NativeBridge.OK) {
                throw new IllegalArgumentException(NativeBridge.lastError());
            }
            put(modelId, new Deployed(handle[0], function, model));
            return;
        }
        boolean torch = "TORCH_SCRIPT".equals(model.get("model_format"));
        if (torch ? torchScript == null : onnx == null) {
            throw new IllegalArgumentException("found no " + (torch ? ".pt" : ".onnx") + " file in the model zip");
        }
        if (tokenizer == null) {
            throw new IllegalArgumentException("found no tokenizer.json in the model zip");
        }
        if (torch) {
            openTorch(modelId, function, model, torchScript, tokenizer);
            return;
        }
        if ("QUESTION_ANSWERING".equals(function)) {
            if (isHighlighter(model)) throw new IllegalArgumentException("sentence highlighting requires a TorchScript model");
            loadRuntime();
            long[] handle = new long[1];
            if (NativeMl.mlExtractiveOpen(onnx.toString(), Files.readAllBytes(tokenizer), handle) != NativeBridge.OK) {
                throw new IllegalArgumentException(NativeBridge.lastError());
            }
            put(modelId, new Deployed(handle[0], function, model));
            return;
        }
        if ("SPARSE_ENCODING".equals(function) || "TEXT_SIMILARITY".equals(function)) {
            loadRuntime();
            long[] handle = new long[1];
            int rc = NativeMl.mlOnnxModelOpen("SPARSE_ENCODING".equals(function), onnx.toString(), Files.readAllBytes(tokenizer), handle);
            if (rc != NativeBridge.OK) {
                throw new IllegalArgumentException(NativeBridge.lastError());
            }
            put(modelId, new Deployed(handle[0], function, model));
            return;
        }
        Map<String, Object> config = (Map<String, Object>) model.getOrDefault("model_config", Map.of());
        String modelType = String.valueOf(config.getOrDefault("model_type", ""));
        String pooling = String.valueOf(config.getOrDefault("pooling_mode", "MEAN"));
        boolean normalize = Boolean.TRUE.equals(config.get("normalize_result"));
        loadRuntime();
        long[] handle = new long[1];
        int rc = NativeMl.mlTextEmbeddingOpen(onnx.toString(), Files.readAllBytes(tokenizer), modelType, pooling, normalize, handle);
        if (rc != NativeBridge.OK) {
            throw new IllegalArgumentException(NativeBridge.lastError());
        }
        put(modelId, new Deployed(handle[0], function, model));
    }

    /**
     * Opens a TorchScript model with the translator stock picks for it: a text embedding model by its
     * {@code framework_type} ({@code sentence_transformers}, else Hugging Face with its pooling mode
     * and normalization), a sparse encoding model, or a cross-encoder.
     */
    @SuppressWarnings("unchecked")
    private void openTorch(String modelId, String function, Map<String, Object> model, Path file, Path tokenizer) throws IOException {
        Map<String, Object> config = (Map<String, Object>) model.getOrDefault("model_config", Map.of());
        String pooling = String.valueOf(config.getOrDefault("pooling_mode", "MEAN"));
        boolean normalize = Boolean.TRUE.equals(config.get("normalize_result"));
        if ("QUESTION_ANSWERING".equals(function) && isHighlighter(model)) {
            openHighlighter(modelId, model, config, file, tokenizer);
            return;
        }
        int kind = switch (function) {
            case "SPARSE_ENCODING" -> NativeMl.TORCH_SPARSE_ENCODING;
            case "TEXT_SIMILARITY" -> NativeMl.TORCH_TEXT_SIMILARITY;
            case "QUESTION_ANSWERING" -> NativeMl.TORCH_EXTRACTIVE;
            default -> "sentence_transformers".equalsIgnoreCase(String.valueOf(config.get("framework_type")))
                ? NativeMl.TORCH_SENTENCE_TRANSFORMERS
                : NativeMl.TORCH_HUGGING_FACE;
        };
        loadTorch();
        long[] handle = new long[1];
        int rc = NativeMl.mlTorchOpen(kind, file.toString(), Files.readAllBytes(tokenizer), pooling, normalize, handle);
        if (rc != NativeBridge.OK) {
            throw new IllegalArgumentException(NativeBridge.lastError());
        }
        put(modelId, new Deployed(handle[0], function, model, true));
    }

    /**
     * Opens the sentence highlighting model, the one question answering model stock ships a translator
     * for here: {@code model_type} {@code sentence_highlighting}, cut into chunks as {@code
     * token_max_length}, {@code token_overlap_stride}, {@code with_overflowing_tokens} and {@code
     * padding} of its configuration say.
     */
    @SuppressWarnings("unchecked")
    private void openHighlighter(String modelId, Map<String, Object> model, Map<String, Object> config, Path file, Path tokenizer)
        throws IOException {
        Map<String, Object> extra = config.get("additional_config") instanceof Map<?, ?> m ? (Map<String, Object>) m : Map.of();
        int maxLength = configInt(config, extra, "token_max_length", 512);
        int stride = configInt(config, extra, "token_overlap_stride", 128);
        if (maxLength < 1 || stride < 0) {
            throw new IllegalArgumentException("token_max_length must be positive and token_overlap_stride not negative");
        }
        int flags = (configFlag(config, extra, "with_overflowing_tokens", true) ? NativeMl.HIGHLIGHT_OVERFLOWING : 0)
            | (configFlag(config, extra, "padding", false) ? NativeMl.HIGHLIGHT_PADDING : 0);
        loadTorch();
        long[] handle = new long[1];
        int rc = NativeMl.mlHighlighterOpen(file.toString(), Files.readAllBytes(tokenizer), maxLength, stride, flags, handle);
        if (rc != NativeBridge.OK) {
            throw new IllegalArgumentException(NativeBridge.lastError());
        }
        put(modelId, new Deployed(handle[0], "QUESTION_ANSWERING", model, true));
    }

    private static Object configValue(Map<String, Object> config, Map<String, Object> extra, String key) {
        Object v = extra.get(key);
        return v != null ? v : config.get(key);
    }

    private static int configInt(Map<String, Object> config, Map<String, Object> extra, String key, int fallback) {
        return configValue(config, extra, key) instanceof Number n ? (int) Math.max(Integer.MIN_VALUE, Math.min(Integer.MAX_VALUE, n.longValue())) : fallback;
    }

    private static boolean configFlag(Map<String, Object> config, Map<String, Object> extra, String key, boolean fallback) {
        return configValue(config, extra, key) instanceof Boolean b ? b : fallback;
    }

    private static boolean isHighlighter(Map<String, Object> model) {
        return model.get("model_config") instanceof Map<?, ?> config
            && "sentence_highlighting".equalsIgnoreCase(String.valueOf(config.get("model_type")));
    }

    Map<String, Object> answer(String modelId, String question, String context) {
        Deployed d = deployed(modelId);
        Map<String, Object> tensor;
        if (isHighlighter(d.model())) {
            List<Map<String, Object>> highlights = new ArrayList<>();
            for (Highlight h : highlight(modelId, question, context)) {
                highlights.add(Map.of("text", h.text(), "position", h.position(), "start", h.start(), "end", h.end()));
            }
            tensor = Map.of("name", "highlights", "dataAsMap", Map.of("highlights", highlights));
        } else {
            ByteBuffer bytes = result(NativeMl.mlAnswer(d.handle(), question, context));
            tensor = Map.of("result", StandardCharsets.UTF_8.decode(bytes).toString());
        }
        return Map.of("inference_results", List.of(Map.of("output", List.of(tensor))));
    }

    /** A sentence of a context that answers a question: its index, offsets in the context and text. */
    public record Highlight(String text, int position, int start, int end) {}

    /** The sentences of {@code context} that answer {@code question}, by highlighting model {@code modelId}. */
    public List<Highlight> highlight(String modelId, String question, String context) {
        Deployed d = deployed(modelId);
        ByteBuffer r = result(NativeMl.mlHighlight(d.handle(), question, context));
        int n = r.getInt();
        List<Highlight> hits = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            int position = r.getInt();
            int start = r.getInt();
            int end = r.getInt();
            byte[] text = new byte[r.getInt()];
            r.get(text);
            hits.add(new Highlight(new String(text, StandardCharsets.UTF_8), position, start, end));
        }
        return hits;
    }

    /** Whether {@code modelId}, deployed here, is a TorchScript model. */
    public boolean isTorchScript(String modelId) {
        Deployed d = models.get(modelId);
        return d != null && d.torch();
    }

    private void put(String modelId, Deployed deployed) {
        deploying.checkCoordinator(modelId, () -> close(deployed));
        Deployed previous = models.put(modelId, deployed);
        if (previous != null) {
            close(previous);
        }
        LOGGER.info("accelerated-search: deployed model [{}]", modelId);
    }

    /** Takes the model document's new {@code is_enabled} and {@code rate_limiter} into the model deployed here, if any. */
    void refresh(String modelId, Map<String, Object> doc) {
        limits.remove(modelId);
        models.computeIfPresent(modelId, (id, d) -> new Deployed(d.handle(), d.functionName(), doc, d.torch()));
    }

    /** Lets a prediction through, or refuses it as stock does when the model is disabled or over its rate limit. */
    void admit(String modelId) {
        Deployed d = models.get(modelId);
        if (d == null) {
            return;
        }
        Map<String, Object> doc = d.model();
        if (Boolean.FALSE.equals(doc.get("is_enabled"))) {
            throw new OpenSearchStatusException("Model is disabled.", RestStatus.FORBIDDEN);
        }
        if (doc.get("rate_limiter") instanceof Map<?, ?> r && r.get("limit") != null && r.get("unit") != null) {
            String key = r.get("limit") + " " + r.get("unit");
            RateLimit limit = limits.get(modelId);
            if (limit == null || limit.key.equals(key) == false) {
                try {
                    limit = new RateLimit(key, Double.parseDouble(String.valueOf(r.get("limit"))), TimeUnit.valueOf(String.valueOf(r.get("unit"))).toNanos(1));
                } catch (IllegalArgumentException e) {
                    return;
                }
                limits.put(modelId, limit);
            }
            if (limit.take() == false) {
                throw new OpenSearchStatusException("Request is throttled at model level.", RestStatus.TOO_MANY_REQUESTS);
            }
        }
    }

    /** A token bucket of {@code limit} predictions per {@code unitNanos}, full at the start. */
    static final class RateLimit {
        private final String key;
        private final double capacity;
        private final double perNano;
        private double tokens;
        private long last = System.nanoTime();

        RateLimit(String key, double limit, long unitNanos) {
            this(key, limit, limit, unitNanos);
        }

        RateLimit(String key, double burst, double limit, long unitNanos) {
            this.key = key;
            this.capacity = burst;
            this.perNano = limit / unitNanos;
            this.tokens = burst;
        }

        synchronized boolean take() {
            long now = System.nanoTime();
            tokens = Math.min(capacity, tokens + (now - last) * perNano);
            last = now;
            if (tokens < 1) {
                return false;
            }
            tokens -= 1;
            return true;
        }
    }

    /** The function name ({@code algorithm}) of {@code modelId} as deployed here, or {@code null}. */
    public String function(String modelId) {
        Deployed d = models.get(modelId);
        return d == null ? null : d.functionName();
    }

    private static void copy(InputStream in, Path target) throws IOException {
        Path tmp = target.resolveSibling(target.getFileName() + ".tmp");
        Files.copy(in, tmp, StandardCopyOption.REPLACE_EXISTING);
        Files.move(tmp, target, StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
    }

    /** Undeploys {@code modelId} from this node; {@code false} if it was not deployed here. */
    public boolean undeploy(String modelId) {
        Deployed d = models.remove(modelId);
        if (d == null) {
            return false;
        }
        close(d);
        try {
            IOUtils.rm(deploymentDirectory(modelId));
        } catch (IOException e) {
            LOGGER.warn("accelerated-search: cannot remove the files of model [{}]", modelId, e);
        }
        return true;
    }

    private void close(Deployed d) {
        NativeMl.mlModelClose(d.handle());
        if ("REMOTE".equals(d.functionName())) {
            remote.closed(d.handle());
        }
    }

    /** The native handle of {@code modelId}, deployed here. */
    long handle(String modelId) {
        return deployed(modelId).handle();
    }

    /** Undeploys every model, for node shutdown. */
    public void closeAll() {
        for (String id : List.copyOf(models.keySet())) {
            undeploy(id);
        }
    }

    /** One token of a sparse vector: its id, its decoded token and its weight. */
    public record TokenWeight(int id, String token, float weight) {}

    /** The sparse vectors of {@code texts} from sparse tokenize model {@code modelId}, deployed on this node. */
    public List<List<TokenWeight>> sparseTokenize(String modelId, List<String> texts) {
        Deployed d = deployed(modelId);
        ByteBuffer r = result(NativeMl.mlSparseTokenize(d.handle(), encodeTexts(texts)));
        List<List<TokenWeight>> result = new ArrayList<>(texts.size());
        while (r.hasRemaining()) {
            result.add(readWeights(r));
        }
        return result;
    }

    /** One model output's sparse vector: the output's name in the graph and its non-zero weights. */
    public record SparseOutput(String name, List<TokenWeight> weights) {}

    /**
     * Per text, each output's sparse vector from sparse encoding model {@code modelId}, deployed on
     * this node; keyed by token id ({@code byId}, the tokens are then empty) or by token.
     */
    public List<List<SparseOutput>> sparseEncode(String modelId, List<String> texts, boolean byId) {
        Deployed d = deployed(modelId);
        ByteBuffer r = result(NativeMl.mlSparseEncode(d.handle(), encodeTexts(texts), byId));
        List<List<SparseOutput>> result = new ArrayList<>(texts.size());
        while (r.hasRemaining()) {
            int n = r.getInt();
            List<SparseOutput> outputs = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                byte[] name = new byte[r.getInt()];
                r.get(name);
                outputs.add(new SparseOutput(new String(name, StandardCharsets.UTF_8), readWeights(r)));
            }
            result.add(outputs);
        }
        return result;
    }

    /** Per document of {@code texts}, the output tensors of cross-encoder {@code modelId} for it against {@code query}. */
    public List<List<Tensor>> similarity(String modelId, String query, List<String> texts) {
        Deployed d = deployed(modelId);
        ByteBuffer r = result(NativeMl.mlTextSimilarity(d.handle(), query, encodeTexts(texts)));
        List<List<Tensor>> result = new ArrayList<>(texts.size());
        while (r.hasRemaining()) {
            int n = r.getInt();
            List<Tensor> outputs = new ArrayList<>(n);
            for (int i = 0; i < n; i++) {
                outputs.add(readTensor(r));
            }
            result.add(outputs);
        }
        return result;
    }

    private Deployed deployed(String modelId) {
        Deployed d = models.get(modelId);
        if (d == null) {
            throw new IllegalArgumentException("Model not ready yet. Please deploy the model first.");
        }
        return d;
    }

    /** A model's own prediction failed; the cause says why. */
    static final class InferenceException extends RuntimeException {
        InferenceException(Throwable cause) {
            super(cause.getMessage(), cause);
        }
    }

    /** {@code out} to read; {@code null} is the native call's failure. */
    private static ByteBuffer result(byte[] out) {
        if (out == null) {
            throw new InferenceException(new IllegalStateException(NativeBridge.lastError()));
        }
        return ByteBuffer.wrap(out).order(ByteOrder.LITTLE_ENDIAN);
    }

    private static List<TokenWeight> readWeights(ByteBuffer r) {
        int n = r.getInt();
        List<TokenWeight> weights = new ArrayList<>(n);
        for (int i = 0; i < n; i++) {
            int id = r.getInt();
            byte[] token = new byte[r.getInt()];
            r.get(token);
            weights.add(new TokenWeight(id, new String(token, StandardCharsets.UTF_8), r.getFloat()));
        }
        return weights;
    }

    private static Tensor readTensor(ByteBuffer r) {
        int rank = r.getInt();
        long[] shape = new long[rank];
        long n = 1;
        for (int i = 0; i < rank; i++) {
            shape[i] = Integer.toUnsignedLong(r.getInt());
            n *= shape[i];
        }
        float[] data = new float[Math.toIntExact(n)];
        r.asFloatBuffer().get(data);
        r.position(r.position() + data.length * Float.BYTES);
        return new Tensor(shape, data);
    }

    private static byte[] encodeTexts(List<String> texts) {
        int size = 0;
        List<byte[]> utf8 = new ArrayList<>(texts.size());
        for (String t : texts) {
            byte[] b = t.getBytes(StandardCharsets.UTF_8);
            utf8.add(b);
            size += 4 + b.length;
        }
        ByteBuffer in = ByteBuffer.allocate(size).order(ByteOrder.LITTLE_ENDIAN);
        for (byte[] b : utf8) {
            in.putInt(b.length).put(b);
        }
        return in.array();
    }

    /** A text embedding: {@code shape} and {@code data}, as ml-commons' {@code ModelTensor} carries it. */
    public record Tensor(long[] shape, float[] data) {}

    /**
     * One output of a TorchScript text embedding model, as its translator gives it: its name ({@code
     * null} for an unnamed one), ml-commons data type, shape, values, and whether it carries its bytes
     * ({@code byte_buffer}).
     */
    public record TypedOutput(String name, String dataType, long[] shape, List<Number> data, byte[] bytes) {}

    /**
     * Per text, the outputs of TorchScript text embedding model {@code modelId}, deployed here. A dict
     * the model returns comes back in the iteration order of the {@code ConcurrentHashMap} DJL reads
     * it into, as stock lists it. A sentence-transformers model's outputs carry their little-endian
     * bytes; the one pooled output of a Hugging Face model does not.
     */
    @SuppressWarnings("unchecked")
    public List<List<TypedOutput>> embedTorch(String modelId, List<String> texts) {
        Deployed d = deployed(modelId);
        Map<String, Object> config = (Map<String, Object>) d.model().getOrDefault("model_config", Map.of());
        boolean bytes = "sentence_transformers".equalsIgnoreCase(String.valueOf(config.get("framework_type")));
        ByteBuffer r = result(NativeMl.mlTorchEmbed(d.handle(), encodeTexts(texts)));
        List<List<TypedOutput>> result = new ArrayList<>(texts.size());
        while (r.hasRemaining()) {
            int n = r.getInt();
            List<TypedOutput> outputs = new ArrayList<>(n);
            Map<String, TypedOutput> dict = null;
            int group = 0;
            for (int i = 0; i < n; i++) {
                byte[] name = new byte[r.getInt()];
                r.get(name);
                int g = r.getInt();
                // A tensor outside a dict has no name; a dict key is one, even when empty.
                String key = g == 0 && name.length == 0 ? null : new String(name, StandardCharsets.UTF_8);
                TypedOutput o = readTyped(r, key, bytes);
                if (g != group && dict != null) {
                    outputs.addAll(dict.values());
                    dict = null;
                }
                group = g;
                if (g == 0) {
                    outputs.add(o);
                } else {
                    if (dict == null) {
                        dict = new ConcurrentHashMap<>();
                    }
                    dict.put(o.name(), o);
                }
            }
            if (dict != null) {
                outputs.addAll(dict.values());
            }
            result.add(outputs);
        }
        return result;
    }

    private static TypedOutput readTyped(ByteBuffer r, String name, boolean withBytes) {
        boolean float32 = r.get() == 0;
        int rank = r.getInt();
        long[] shape = new long[rank];
        long n = 1;
        for (int i = 0; i < rank; i++) {
            shape[i] = Integer.toUnsignedLong(r.getInt());
            n *= shape[i];
        }
        int count = Math.toIntExact(n);
        int width = float32 ? Float.BYTES : Long.BYTES;
        byte[] raw = new byte[Math.multiplyExact(count, width)];
        r.get(raw);
        ByteBuffer values = ByteBuffer.wrap(raw).order(ByteOrder.LITTLE_ENDIAN);
        List<Number> data = new ArrayList<>(count);
        for (int i = 0; i < count; i++) {
            data.add(float32 ? (Number) values.getFloat() : (Number) values.getLong());
        }
        return new TypedOutput(name, float32 ? "FLOAT32" : "INT64", shape, data, withBytes ? raw : null);
    }

    /** The embeddings of {@code texts} from model {@code modelId}, deployed on this node. */
    public List<Tensor> embed(String modelId, List<String> texts) {
        Deployed d = deployed(modelId);
        ByteBuffer r = result(NativeMl.mlTextEmbeddingEmbed(d.handle(), encodeTexts(texts)));
        List<Tensor> tensors = new ArrayList<>(texts.size());
        while (r.hasRemaining()) {
            tensors.add(readTensor(r));
        }
        return tensors;
    }
}
