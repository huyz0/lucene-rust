#!/usr/bin/env python3
"""Check that the plugin's wire constants equal the Rust ones they mirror.

The OpenSearch plugin and `lucene-ffi` speak a byte protocol: query node
kinds, aggregation kinds, sort flags, stored-field types, status codes, the
ABI version. Each number is written twice, once as a Java `static final`
in `opensearch-plugin/src/main/java` and once as a Rust `const` in
`crates/lucene-ffi/src`, and nothing but a comment ties the two together. A
kind renumbered on one side only decodes as some other node, which the
native self-test catches late (it needs the JDK 25 image) or not at all
when the two shapes happen to share a layout.

This check pairs every integer `static final` in the plugin's main sources
with its Rust counterpart and fails when the values differ:

  * The Rust candidates are the `const`s of the `lucene-ffi` files the Java
    file names (`agg_tree.rs`, ...) plus those `EXTRA_FILES` adds. A Rust
    constant pairs when its name is the Java name, or the Java name behind
    the Java file's `PREFIXES` entry (`AGG_TERMS` for `NativeAggregationTree`'s
    `TERMS`); `RENAMES` covers the rest. The exact name wins over a prefixed
    one, and candidates that disagree among themselves need a `RENAMES` entry.
  * `NativeBridge`'s status codes pair with the `Status` variants
    (`INVALID_ARGUMENT` for `InvalidArgument`), and `EXPECTED_ABI_VERSION`
    with `JVM_ABI_VERSION`.
  * A constant with no Rust counterpart (a Java-side batch size, say) must be
    listed in `JAVA_ONLY`, so a new wire constant cannot go unpaired by
    accident.

The encrypted store's (`lucene-store-crypto`) and the Adaptive90 doc-values
format's (`lucene-codecs`) constants pair the same way.

Run from anywhere: `python3 scripts/check-wire-constants.py`. `--list` prints
every pairing.
"""

import argparse
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAVA_DIR = os.path.join(ROOT, "opensearch-plugin", "src", "main", "java")
RUST_DIR = os.path.join(ROOT, "crates", "lucene-ffi", "src")
# The query-blob decoders and the status codes, which the plugin encodes for
# (which live in `lucene-engine`, not `lucene-ffi`).
ENGINE_DIR = os.path.join(ROOT, "crates", "lucene-engine", "src")
# The encrypted store's file format, which the plugin's store/Lrse.java reads
# and writes too.
CRYPTO_DIR = os.path.join(ROOT, "crates", "lucene-store-crypto", "src")
# The Adaptive90 doc-values format, which the plugin's docvalues/ package
# reads (lucene-codecs' doc_values.rs and adaptive_values.rs), and the
# ZstdTerms104 terms dictionary its terms/ package reads (blocktree.rs).
CODECS_DIR = os.path.join(ROOT, "crates", "lucene-codecs", "src")
# The multi-vector encodings, which the plugin's tensor/ package writes
# (lucene-tensor's encoding.rs, lucene-util's max_sim.rs block width).
TENSOR_DIR = os.path.join(ROOT, "crates", "lucene-tensor", "src")
MAX_SIM_RS = os.path.join(ROOT, "crates", "lucene-util", "src", "max_sim.rs")

# Rust files a Java file encodes for without naming them.
EXTRA_FILES = {
    "NativeCollapse.java": ["reader_search.rs"],
    "NativeStoredFieldsReader.java": ["fetch.rs"],
    "NativeTopHits.java": ["agg_tree.rs"],
    "NativeSignificantTerms.java": ["agg_tree.rs"],
    "QueryEncoder.java": ["nodes.rs", "query_blob.rs"],
    "MultiVectorEncoding.java": ["max_sim.rs"],
}

# The prefix the Rust side puts in front of a Java file's names.
PREFIXES = {
    "NativeAggregationTree.java": "AGG_",
    "NativePercentiles.java": "AGG_",
    "NativeTopHits.java": "AGG_",
    "NativeSignificantTerms.java": "AGG_",
    "NativeAggregations.java": "METRIC_",
    "SortEncoder.java": "SORT_",
    "NativeCollapse.java": "COLLAPSE_",
    "AcceleratedAdaptiveDocValuesProducer.java": "DOC_VALUES_TYPE_",
    "AcceleratedSubstringDocValuesFormat.java": "DOC_VALUES_TYPE_",
}

# (Java file, Java name) -> (Rust file, Rust name), where the names differ by
# more than a prefix or the prefix rule is ambiguous.
RENAMES = {
    ("QueryEncoder.java", "NODE_MORE_LIKE_THIS_KIND"): ("queries.rs", "NODE_MORE_LIKE_THIS"),
    ("NativeFvhHighlighter.java", "THAI"): ("jvm_highlight.rs", "BREAKS_THAI"),
    ("NativeUnifiedHighlighter.java", "THAI"): ("jvm_highlight.rs", "BREAKS_THAI"),
    ("ExtendedEncoder.java", "NODE_MATCH_NONE"): ("query_blob.rs", "NODE_MATCH_NONE"),
    ("NativeHybrid.java", "RETURN_DOCS"): ("reader_search.rs", "HYBRID_RETURN_DOCS"),
    ("NativeHybrid.java", "POST_FILTER"): ("reader_search.rs", "HYBRID_POST_FILTER"),
    ("NativeHybrid.java", "SORT"): ("reader_search.rs", "HYBRID_SORT"),
    ("NativeHybrid.java", "TERMINATE"): ("reader_search.rs", "HYBRID_TERMINATE"),
    ("NativeHybrid.java", "COLLAPSE"): ("reader_search.rs", "HYBRID_COLLAPSE"),
    ("ExtendedEncoder.java", "MAX_PATTERN_TERMS"): ("pattern_phrase.rs", "MAX_TERMS"),
    ("QueryEncoder.java", "MAX_DEPTH"): ("clauses.rs", "MAX_CLAUSE_DEPTH"),
    ("QueryEncoder.java", "MAX_NODES"): ("clauses.rs", "MAX_CLAUSE_COUNT"),
    ("GeoEncoder.java", "MAX_ORIGINS"): ("reader_search.rs", "MAX_GEO_ORIGINS"),
    ("SortEncoder.java", "NESTED_KEY"): ("reader_search.rs", "SORT_NESTED"),
    ("SortEncoder.java", "UNINVERTED_KEY"): ("reader_search.rs", "SORT_UNINVERTED"),
    ("SortEncoder.java", "NO_PRUNING_KEY"): ("reader_search.rs", "SORT_NO_PRUNING"),
    ("NativeDocValues.java", "NONE"): ("fetch.rs", "DV_NONE"),
    ("NativeDocValues.java", "SORTED_NUMERIC"): ("fetch.rs", "DV_SORTED_NUMERIC"),
    ("NativeDocValues.java", "SORTED_SET"): ("fetch.rs", "DV_SORTED_SET"),
    ("NativeDfs.java", "QUERY_DFS"): ("similarity.rs", "QUERY_DFS"),
    ("SortEncoder.java", "MAX_KEYS"): ("reader_search.rs", "MAX_SORT_KEYS"),
    ("NativeHybrid.java", "MAX_SUB_QUERIES"): ("reader_search.rs", "MAX_HYBRID_QUERIES"),
    ("SortEncoder.java", "GEO"): ("reader_search.rs", "SORT_GEO_DISTANCE"),
    ("AnalyzerSpec.java", "VERSION"): ("analysis.rs", "SPEC_VERSION"),
    ("NativeBridge.java", "EXPECTED_ABI_VERSION"): ("abi.rs", "JVM_ABI_VERSION"),
    ("SqlTables.java", "VERSION"): ("sql_table.rs", "TABLE_VERSION"),
    # format.rs re-exports these from backend.rs.
    ("Lrse.java", "NONCE_LEN"): ("backend.rs", "NONCE_LEN"),
    ("Lrse.java", "TAG_LEN"): ("backend.rs", "TAG_LEN"),
    ("ZstdTermBlocks.java", "CODE"): ("blocktree_writer.rs", "COMPRESSION_ZSTD"),
    ("ExtendedEncoder.java", "NODE_MATCH_NONE"): ("query_blob.rs", "NODE_MATCH_NONE"),
    ("ExtendedEncoder.java", "NODE_TO_CHILD"): ("queries.rs", "NODE_TO_CHILD"),
    ("ExtendedEncoder.java", "NODE_KNN_SCORE"): ("knn_score.rs", "NODE_KNN_SCORE"),
    ("ExtendedEncoder.java", "NODE_PAINLESS_SCORE"): ("painless_score.rs", "NODE_PAINLESS_SCORE"),
    ("ExtendedEncoder.java", "NODE_MAX_SIM"): ("max_sim_query.rs", "NODE_MAX_SIM"),
    ("ExtendedEncoder.java", "NODE_PAINLESS_FILTER"): ("painless_score.rs", "NODE_PAINLESS_FILTER"),
    ("ExtendedEncoder.java", "NODE_PATTERN_PHRASE"): ("pattern_phrase.rs", "NODE_PATTERN_PHRASE"),
    ("ExtendedEncoder.java", "NODE_JOIN"): ("queries.rs", "NODE_JOIN"),
    ("KNN1040HnswHalfFloatVectorsFormat.java", "VERSION"): ("vectors.rs", "HALF_FLOAT_VERSION"),
    ("IndexFormatSettings.java", "FORMAT_105"): ("writer_ops.rs", "INDEX_FORMAT_105"),
    ("IndexFormatSettings.java", "FORMAT_106"): ("writer_ops.rs", "INDEX_FORMAT_106"),
    ("ZstdTermBlocks.java", "SECTION_BYTES_PER_ENTRY"): ("blocktree.rs", "ZSTD_SECTION_BYTES_PER_ENTRY"),
}

# Constants with no Rust counterpart, and why.
JAVA_ONLY = {
    ("Base64Helper.java", "MAX_BYTES"): "bound on Java object streams in the Security 3.9 user codec",
    ("SemanticHighlightingConstants.java", "DEFAULT_MAX_INFERENCE_BATCH_SIZE"): "HighlightContextBuilder slices inference requests in Java before dispatch",
    ("SemanticHighlightingConstants.java", "DEFAULT_NO_MATCH_SIZE"): "SemanticHighlighter chooses unmatched text fragments in Java after inference",
    ("GenerativeQAParameters.java", "SIZE_NULL_VALUE"): "unset context size in the Java generative QA request",
    ("AgenticQueryTranslatorProcessor.java", "MAX_ML_RESOURCE_ID_LENGTH"): "stock processor validation limit for an agent ID",
    ("AgenticSearchQueryBuilder.java", "MAX_QUERY_LENGTH"): "stock query builder validation limit for agentic text",
    ("MlStockNodeActions.java", "DEPLOY_MODEL_DONE"): "the ordinal of MLForwardRequestType.DEPLOY_MODEL_DONE in stock ml-commons' forward request, used only by the Java wire codec",
    ("AcceleratedArrow.java", "MAX_SQL"): "Java transport admission limit on UTF-8 statement bytes, independent of the native SQL format",
    ("AcceleratedSql.java", "MAX_REMEMBERED_STATEMENT"): "the longest statement the plugin remembers a table name for, so its map stays small; Java only",
    ("NativeIngest.java", "MAX_CHILDREN"): "how many nested children's object indices the per-thread prepare buffer has room for; a source with more is left to the document mapper",
    ("NativeMatches.java", "FIRST_ROOM"): "the hits the first native search of a fetch-phase weight has room for, sized in Java before the call",
    ("DirectSearch.java", "MAX_SIZE"): "the most hits (from + size) the REST-layer direct search collects, checked in Java before the search is built",
    ("MlStockWire.java", "MODEL_TENSOR"): "the ordinal of MLOutputType.MODEL_TENSOR in stock ml-commons' predict answer, used only by the Java wire codec",
    ("MlLimits.java", "HEAP_PER_FLOAT"): "the heap estimate of one float of an ML answer, used by the Java memory check before an answer is built",
    ("KNN1040HnswHalfFloatVectorsFormat.java", "ALIGNMENT"): "the padding of the Java-side half-float flat writer; the native writer starts vector data on a page (VECTOR_DATA_ALIGNMENT) and readers follow the recorded offset",
    ("MoreLikeThisEncoder.java", "DEFAULT_MAX_NUM_TOKENS_PARSED"): "stock's default max_num_tokens_parsed of more_like_this, applied in Java when the query is encoded",
    ("KnnQueryBuilder.java", "MAX_GROUP_SIZE"): "knn group_size's upper bound, checked when the query is parsed; Rust takes any positive size",
    ("DocumentEncoder.java", "MAX_KNOWN_FIELDS"): "how many field names an encoding thread remembers state for, in Java only",
    ("NativeStoredFieldsReader.java", "TIME_EVERY"): "how often the Java fetch counters time a document (one in N); only the Java stats use it",
    ("NativeStoredFieldsReader.java", "PREFETCH_BATCH"): "how many hit ids Java plans for native fetch at once; the native call takes any count up to its own frame bounds",
    ("JsScripts.java", "CACHE_LIMIT"): "the plugin's cache of js check results, in Java only",
    ("MlAgents.java", "MAX_NAME"): "the longest agent name ml-commons accepts, checked in Java when an agent is registered or updated",
    ("MlInsightData.java", "TERM_SIZE"): "number of leading terms in the Java statistical insight aggregation",
    ("MlInsightData.java", "SAMPLE_NUMBER"): "sampler shard size for the Java statistical insight request",
    ("MlInsightData.java", "FILTER_LLM_NUMBERS"): "field count above which the Java insight task asks the configured agent to choose columns",
    ("MlAgentRunner.java", "MAX_DEPTH"): "how many agents may call one another through AgentTool, checked in Java",
    ("MlExpiry.java", "COUNT_CAP"): "the Java memory retention job's per-run count limit, never sent to the native engine",
    ("MlExpiry.java", "PAGE"): "the number of documents fetched per Java retention scan page, never sent to the native engine",
    ("MlMemory.java", "DEFAULT_MAX"): "stock's default page size of the memory listings, Java only",
    ("MlChatRunner.java", "DEFAULT_MAX_ITERATIONS"): "stock's default max_iteration of a conversational agent, Java only",
    ("MlChatRunner.java", "DEFAULT_HISTORY"): "stock's default message_history_limit of a conversational agent, Java only",
    ("MlPlanRunner.java", "DEFAULT_MAX_STEPS"): "stock's default max_steps of a plan_execute_and_reflect agent, Java only",
    ("MlStats.java", "RING"): "how many recent prediction timings the stats ring keeps for percentiles, in Java only",
    ("NativeMemory.java", "CANCEL_POLL_MILLIS"): "how often the Java watcher polls tasks for a cancel; Rust only sees the cancel call",
    ("TermsDocFreqShortcut.java", "MAX_TERMS"): "most terms per segment the terms-aggregation frequency shortcut keeps, in Java only",
    ("TermsDocFreqShortcut.java", "MAX_ENTRIES"): "how many (segment, field) frequency tables the terms-aggregation shortcut keeps, in Java only",
    ("KnnHitsMemo.java", "PER_CONTEXT"): "how many queries' k-NN hits a reader context keeps in Java between phases",
    ("HexIdCodec.java", "HEX"): "hex_id's term encoding, made and read in Java; the Rust side sees plain terms",
    ("HexIdCodec.java", "TEXT"): "hex_id's term encoding, made and read in Java; the Rust side sees plain terms",
    ("MMROverSampleProcessor.java", "DEFAULT_QUERY_SIZE_INDICATOR"): "k-NN's MMR search-pipeline parameter, applied in Java around the search",
    ("MMROverSampleProcessor.java", "DEFAULT_QUERY_SIZE"): "k-NN's MMR search-pipeline parameter, applied in Java around the search",
    ("MMROverSampleProcessor.java", "DEFAULT_OVERSAMPLE_SCALE"): "k-NN's MMR search-pipeline parameter, applied in Java around the search",
    ("SemanticFieldProcessorFactory.java", "DEFAULT_BATCH_SIZE"): "the semantic ingest processor's inference batch, run in Java before indexing",
    ("NeuralSparseTwoPhaseProcessor.java", "DEFAULT_MAX_WINDOW_SIZE"): "two-phase search request rewrite parameter, applied in Java before the query reaches Rust",
    ("NeuralSparseTwoPhaseProcessor.java", "DEFAULT_BASE_QUERY_SIZE"): "two-phase search request rewrite parameter, applied in Java before the query reaches Rust",
    ("NeuralSparseTwoPhaseProcessor.java", "MAX_WINDOWS_SIZE_LOWER_BOUND"): "two-phase search request rewrite parameter, applied in Java before the query reaches Rust",
    ("KnnFieldConfig.java", "DEFAULT_M"): "k-NN's mapping default, resolved into the field's format attribute",
    ("KnnFieldConfig.java", "DEFAULT_EF_CONSTRUCTION"): "k-NN's mapping default, resolved into the field's format attribute",
    ("KnnFieldConfig.java", "DEFAULT_NLIST"): "k-NN faiss ivf mapping default, resolved into the field's format attribute",
    ("KnnFieldConfig.java", "DEFAULT_CLUSTER_SIZE"): "the ivf mapping's default, resolved into the field's format attribute",
    ("KnnFieldConfig.java", "MIN_CLUSTER_SIZE"): "the ivf mapping's validation, at KnnVectorsFormat::ivf's limit",
    ("KnnFieldConfig.java", "MAX_M"): "the mapping's validation, at Lucene's HnswGraphBuilder limit",
    ("KnnFieldConfig.java", "MAX_EF_CONSTRUCTION"): "the mapping's validation, at Lucene's HnswGraphBuilder limit",
    ("VectorsFormatSpec.java", "UNSIGNED_BYTE"): "ScalarEncoding::wire_number in quantization.rs, an enum's numbers",
    ("VectorsFormatSpec.java", "PACKED_NIBBLE"): "ScalarEncoding::wire_number in quantization.rs, an enum's numbers",
    ("VectorsFormatSpec.java", "SEVEN_BIT"): "ScalarEncoding::wire_number in quantization.rs, an enum's numbers",
    ("VectorsFormatSpec.java", "SINGLE_BIT"): "ScalarEncoding::wire_number in quantization.rs, an enum's numbers",
    ("VectorsFormatSpec.java", "DIBIT"): "ScalarEncoding::wire_number in quantization.rs, an enum's numbers",
    ("VectorsFormatSpec.java", "IVF_QUANTIZERS"): "IVF_QUANTIZERS.len() in per_field_knn_vectors.rs, an array's length",
    ("VectorsFormatSpec.java", "IVF_DISK_AUTO_QUANTIZER"): "IVF_DISK_AUTO_QUANTIZER in per_field_knn_vectors.rs, outside lucene-ffi",
    ("VectorsFormatSpec.java", "IVF_AUTO_QUANTIZER"): "IVF_AUTO_QUANTIZER in per_field_knn_vectors.rs, outside lucene-ffi",
    ("VectorsFormatSpec.java", "IVF_PRODUCT_QUANTIZER"): "IVF_PRODUCT_QUANTIZER in per_field_knn_vectors.rs, outside lucene-ffi",
    ("NativeWriter.java", "WARM_FAILED"): "any answer but WARM_OK fails the merge; Rust names none",
    ("QueryEncoder.java", "REGEXP_CACHE_SIZE"): "the Java side's parsed-regexp cache",
    ("NativeDocValues.java", "POINT_READS"): "when a Java iterator hands over to the segment's own for a scan",
    ("LuceneChangesSnapshot.java", "DEFAULT_BATCH_SIZE"): "derived OpenSearch engine code",
    ("LuceneChangesSnapshot.java", "MIN_SEQUENTIAL_ACCESS_BATCH_SIZE"): "derived OpenSearch engine code",
    ("AcceleratedIndexWriter.java", "BUFFER_BYTES_PER_BLOB_BYTE"): "the Java side's RAM accounting estimate",
    ("PainlessScore.java", "CACHE_LIMIT"): "the Java side's cache of compiled scripts",
    ("NativeAggregations.java", "HALF_FLOAT"): "ValueKind::HalfFloat's number in metric_aggs.rs, an enum's",
    ("NativeAggregations.java", "SCALED"): "ValueKind::Scaled's number in metric_aggs.rs, an enum's",
    ("PatternTextFieldMapper.java", "MAX_TEMPLATE_BYTES"): "MAX_TEMPLATE_BYTES in lucene-pattern-text's fields.rs, outside lucene-ffi (both Lucene's IndexWriter.MAX_TERM_LENGTH)",
    ("JoinQueries.java", "MAX_DEPTH"): "how deep the request filter looks for joins in a query builder tree, Java only",
    ("SparseAnnQueryBuilder.java", "DEFAULT_TOP_K"): "neural-search's query default, resolved before encoding",
    ("SparseAnnQueryBuilder.java", "DEFAULT_QUERY_CUT"): "neural-search's query default, resolved before encoding",
    ("NeuralQueryBuilder.java", "DEFAULT_K"): "neural-search's query default, resolved before encoding",
    ("RetryUtil.java", "DEFAULT_MAX_RETRY"): "neural-search's inference retry policy",
    ("RetryUtil.java", "DEFAULT_BASE_DELAY_MS"): "neural-search's inference retry policy",
    ("SemanticMappingUtils.java", "MAX_DEPTH_OF_INDEX_MAPPING"): "neural-search's mapping walk limit",
    ("FixedCharLengthChunker.java", "DEFAULT_CHAR_LIMIT"): "neural-search's text_chunking default, applied in Java",
    ("FixedTokenLengthChunker.java", "DEFAULT_TOKEN_LIMIT"): "neural-search's text_chunking default, applied in Java",
    ("SparseMethod.java", "DEFAULT_N_POSTINGS"): "neural-search's mapping default, written as a field attribute",
    ("SparseMethod.java", "DEFAULT_APPROXIMATE_THRESHOLD"): "neural-search's mapping default, written as a field attribute",
    ("SparseMethod.java", "DEFAULT_CLUSTERING_BATCH_SIZE"): "neural-search's mapping default, written as a field attribute",
    ("SparseMethod.java", "MIN_CLUSTERING_BATCH_SIZE"): "neural-search's mapping validation",
    ("SparseMethod.java", "MAX_CLUSTERING_BATCH_SIZE"): "neural-search's mapping validation",
    ("TrieReader.java", "NO_OUTPUT"): "Lucene's own trie reader's in-memory sentinel, not on disk",
    ("TrieReader.java", "NO_FLOOR_DATA"): "Lucene's own trie reader's in-memory sentinel, not on disk",
    ("RRFNormalizationTechnique.java", "DEFAULT_RANK_CONSTANT"): "neural-search's pipeline default, coordinator side",
    ("RRFNormalizationTechnique.java", "MIN_RANK_CONSTANT"): "neural-search's pipeline validation, coordinator side",
    ("RRFNormalizationTechnique.java", "MAX_RANK_CONSTANT"): "neural-search's pipeline validation, coordinator side",
    ("HybridQueryScoreDocsMerger.java", "MIN_NUMBER_OF_ELEMENTS_IN_SCORE_DOC"): "the Java hybrid result merge: start, delimiter, stop",
    ("HybridBulkScorer.java", "SHIFT"): "the Java hybrid bulk scorer's window size",
    ("HybridQueryBuilder.java", "MAX_NUMBER_OF_SUB_QUERIES"): "neural-search's query validation",
    ("HybridQueryBuilder.java", "LOWER_BOUND_OF_PAGINATION_DEPTH"): "neural-search's query validation",
    ("HybridQueryDocIdStream.java", "BLOCK_SHIFT"): "the Java hybrid bulk scorer's bitset words",
    ("RestNeuralStatsAction.java", "MAX_PARAM_LENGTH"): "the neural stats API's request checks",
    ("MemoryStat.java", "BYTES_PER_KILOBYTES"): "the neural stats API's memory units",
    ("TimestampedEventStat.java", "TRAILING_NUMBER_OF_INTERVALS"): "the neural stats API's trailing event window",
    ("MultiVectorFieldMapper.java", "MAX_DIMENSION"): "the mapping's validation, at the k-NN plugin's limit",
    ("MultiVectorFieldMapper.java", "MAX_POOLED_DIMENSION"): "the mapping's validation, at Lucene's KnnVectorsFormat limit",
    ("MaxSimQueryBuilder.java", "MIN_SEARCH_WIDTH"): "the query's HNSW width, k-NN's default ef_search",
    ("MaxSimQueryBuilder.java", "MAX_CANDIDATES"): "the query's validation, at k-NN's limit on k",
    ("DirectAggs.java", "MAX_BUCKETS"): "stock's default search.max_buckets, checked in Java while the shard result is reduced",
}

JAVA_CONST = re.compile(
    r"static\s+final\s+(?:byte|short|int|long)\s+([A-Z][A-Z0-9_]*)\s*=\s*(-?(?:0x[0-9a-fA-F]+|\d+))\s*;"
)
RUST_CONST = re.compile(
    r"\bconst\s+([A-Z][A-Z0-9_]*)\s*:\s*(?:u8|i8|u16|i16|u32|i32|u64|i64|usize)\s*=\s*([^;]+);"
)
RUST_FILE_REF = re.compile(r"\b([a-z][a-z0-9_]*\.rs)\b")


def rust_value(expr):
    """The value of a literal const expression (`1024`, `1 << 16`, `64 << 20`), else None."""
    expr = expr.replace("_", "").strip()
    if not re.fullmatch(r"[0-9xa-fA-F<>\s()+*-]+", expr):
        return None
    try:
        return int(eval(expr, {"__builtins__": {}}))  # digits and operators only
    except Exception:
        return None


def snake(camel):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", camel).upper()


def load_rust():
    consts = {}
    files = [(d, n) for d in (RUST_DIR, ENGINE_DIR, CRYPTO_DIR, CODECS_DIR, TENSOR_DIR) for n in sorted(os.listdir(d))]
    files.append(os.path.split(MAX_SIM_RS))
    for d, name in files:
        if not name.endswith(".rs") or name in consts:
            continue
        with open(os.path.join(d, name), encoding="utf-8") as f:
            text = f.read()
        found = {}
        for m in RUST_CONST.finditer(text):
            v = rust_value(m.group(2))
            if v is not None:
                found.setdefault(m.group(1), v)
        consts[name] = found
    with open(os.path.join(ENGINE_DIR, "status.rs"), encoding="utf-8") as f:
        text = f.read()
    body = re.search(r"pub enum Status\s*\{(.*?)\n\}", text, re.S).group(1)
    status = {snake(m.group(1)): int(m.group(2)) for m in re.finditer(r"^\s*([A-Z]\w*)\s*=\s*(\d+)\s*,", body, re.M)}
    return consts, status


def load_java():
    out = []
    for dirpath, _, files in os.walk(JAVA_DIR):
        for name in sorted(files):
            if not name.endswith(".java"):
                continue
            with open(os.path.join(dirpath, name), encoding="utf-8") as f:
                text = f.read()
            refs = sorted(set(RUST_FILE_REF.findall(text)))
            for m in JAVA_CONST.finditer(text):
                line = text.count("\n", 0, m.start()) + 1
                out.append((name, line, m.group(1), int(m.group(2), 0), refs))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--list", action="store_true", help="print every pairing")
    args = ap.parse_args()

    rust, status = load_rust()
    errors = []
    paired = 0
    seen_java_only = set()
    for jfile, line, name, value, refs in load_java():
        where = f"opensearch-plugin/.../{jfile}:{line} {name} = {value}"
        key = (jfile, name)
        if key in JAVA_ONLY:
            seen_java_only.add(key)
            continue
        if key in RENAMES:
            rfile, rname = RENAMES[key]
            if rname not in rust.get(rfile, {}):
                errors.append(f"{where}: RENAMES names {rfile} {rname}, which does not exist")
                continue
            matches = [(rfile, rname, rust[rfile][rname])]
        elif jfile == "NativeBridge.java" and name in status:
            matches = [("status.rs", f"Status::{name}", status[name])]
        else:
            files = [f for f in refs + EXTRA_FILES.get(jfile, []) if f in rust]
            names = {name, PREFIXES.get(jfile, "") + name}
            matches = sorted({(f, r, v) for f in files for r, v in rust[f].items() if r in names})
            exact = [x for x in matches if x[1] == name]
            if exact:
                matches = exact
        if not matches:
            errors.append(
                f"{where}: no Rust counterpart in {', '.join(refs + EXTRA_FILES.get(jfile, [])) or 'the files it names (none)'};"
                " name the Rust file in a comment, or add a RENAMES or JAVA_ONLY entry"
            )
            continue
        values = {v for _, _, v in matches}
        if len(values) > 1:
            listed = ", ".join(f"{f} {r} = {v}" for f, r, v in matches)
            errors.append(f"{where}: ambiguous ({listed}); add a RENAMES entry")
            continue
        (rvalue,) = values
        if rvalue != value:
            f, r, _ = matches[0]
            errors.append(f"{where}: Rust has {f} {r} = {rvalue}")
            continue
        paired += 1
        if args.list:
            print(f"{jfile} {name} = {value}  <->  {matches[0][0]} {matches[0][1]}")

    for key in sorted(set(JAVA_ONLY) - seen_java_only):
        errors.append(f"JAVA_ONLY lists {key[0]} {key[1]}, which is no longer a constant there")

    if errors:
        for e in errors:
            print(e, file=sys.stderr)
        print(f"check-wire-constants: {len(errors)} problem(s)", file=sys.stderr)
        return 1
    print(f"check-wire-constants: {paired} plugin constants equal their Rust counterparts")
    return 0


if __name__ == "__main__":
    sys.exit(main())
