#!/usr/bin/env bash
# Regenerate the Java-produced differential-testing fixtures under fixtures/data.
#
# Modes:
#   --only NAME   regenerate exactly one generator's fixtures (repeatable)
#   --all         regenerate EVERY fixture in place -- destructive, see below
#   --check       regenerate into temp dirs and verify the committed fixtures are
#                 still what Lucene 10.5.0 actually produces (writes nothing)
#
# Usage:
#   scripts/gen-fixtures.sh --only GenFst [--only GenNorms]
#   scripts/gen-fixtures.sh --check
#   scripts/gen-fixtures.sh --all           # requires the explicit flag
#   scripts/gen-fixtures.sh --out DIR       # scratch dir: no flag needed
#
#   --only NAME  run just this generator (with or without the `Gen` prefix),
#                then the manifest appenders. Repeatable. --list names them.
#   --append-only  run ONLY the Append*Manifest programs, regenerating no
#                index at all. This is how cross-engine ground truth is added
#                to a committed fixture: the appenders open it read-only and
#                rewrite just their own key prefix, so no segment id moves.
#   --all        regenerate everything into fixtures/data. Required to be
#                explicit: see "Why a full run needs a flag".
#   --list       print the generator names --only accepts, and exit
#   --out DIR    write fixtures here (default: fixtures/data). A non-default
#                --out cannot clobber the evidence base, so it needs no --all.
#   --check      verify the fixtures at --out (default fixtures/data) against
#                two fresh generations into temp dirs; never writes to --out
#   --jars DIR   look for the Lucene jars here before the Gradle cache;
#                also where they are downloaded to (default: fixtures/.jars)
#
# ---------------------------------------------------------------------------
# Why a full run needs a flag
#
# Every correctness claim in this port rests on fixtures produced by real
# Lucene 10.5.0. A full regeneration does not "refresh" them -- it REPLACES
# them with different-but-equally-plausible bytes: Lucene stamps a fresh
# random segment id (StringHelper.randomId()) into every index it writes, so
# 629 of the 675 generated files change on every run by design. The suite then
# still goes green, over evidence that is no longer the evidence the findings
# were written against, and the diff is hundreds of opaque binary files that no
# reviewer can read.
#
# So: an in-place full run requires --all, and a single fixture is regenerated
# with --only, which touches nothing else.
# ---------------------------------------------------------------------------
# What --check can and cannot prove
#
# Fixtures written through a real Lucene IndexWriter are NOT byte-reproducible
# (see above), so --check does not diff everything against the committed tree.
# It:
#   1. generates twice, and calls a file deterministic iff the two runs agree;
#   2. asserts every deterministic file matches the committed copy byte for
#      byte -- this is what catches a hand-edit;
#   3. asserts the generated file tree matches the committed tree, so a
#      generator that silently stops emitting a file is caught even where the
#      bytes cannot be compared;
#   4. asserts every committed manifest carries exactly the keys a full
#      generate-then-append run produces -- this is what catches the
#      Append*Manifest keys being dropped, which byte-comparison cannot,
#      because the manifests of IndexWriter-written fixtures are in the
#      non-deterministic set;
#   5. asserts every committed index still carries the segment id recorded in
#      fixtures/segment-ids.txt -- this is what catches an index having been
#      regenerated, which nothing else here can see, since fresh bytes are
#      indistinguishable from correct bytes.
#
# Deriving the deterministic set by generating twice, rather than maintaining a
# hand-written list, means the check stays correct as fixtures are added.
#
# Not checkable here: running the Rust suite against freshly generated
# fixtures. Tests hardcode committed fixtures' segment IDs, so fresh bytes
# fail them -- the coupling fixtures/segment-ids.txt makes explicit.
# ---------------------------------------------------------------------------
set -euo pipefail

# Modules the generators actually need. lucene-queries is required by
# GenBlockTree (org.apache.lucene.queries.spans); lucene-core +
# lucene-analysis-common alone do not compile the generators.
# lucene-facet is required by GenFacets (org.apache.lucene.facet.*).
# lucene-highlighter is required by AppendHighlightManifest, which records what
# `UnifiedHighlighter`'s own PhraseHelper produces rather than re-deriving it.
# lucene-spatial3d is required by GenGeo3d* (org.apache.lucene.spatial3d).
# lucene-spatial-extras (and its Spatial4j and S2 jars, SPATIAL_EXTRAS_DEPS in
# lib-lucene-jars.sh) is required by GenSpatial* (org.apache.lucene.spatial).
# lucene-join is required by GenBlockJoin (org.apache.lucene.search.join).
# lucene-grouping is required by GenGrouping (org.apache.lucene.search.grouping).
# lucene-queryparser is required by GenQueryParser* (org.apache.lucene.queryparser).
# lucene-misc is required by GenMisc (HighFreqTerms).
# lucene-replicator is required by GenReplicator (org.apache.lucene.replicator.nrt).
# lucene-sandbox is required by GenQueryParserXml (CorePlusExtensionsParser's
# FuzzyLikeThisQuery) and the GenSandbox* generators (org.apache.lucene.sandbox).
# lucene-codecs is required by the GenCodecs* generators (the non-default codecs).
# lucene-demo is required by GenToolsDemo (org.apache.lucene.demo), lucene-luke by
# GenToolsLuke (org.apache.lucene.luke.models), lucene-benchmark by GenToolsBenchmark
# (org.apache.lucene.benchmark.quality).
LUCENE_MODULES=(lucene-core lucene-analysis-common lucene-queries lucene-queryparser lucene-facet lucene-highlighter lucene-suggest lucene-memory lucene-monitor lucene-spatial3d lucene-spatial-extras lucene-join lucene-grouping lucene-classification lucene-misc lucene-replicator lucene-sandbox lucene-codecs lucene-demo lucene-luke lucene-benchmark)

# The repository root. `git rev-parse` fails inside the container when this
# is a git worktree: its `.git` file names the gitdir by a host path the
# container never mounts. The script's own location is the root then.
cd "$(git rev-parse --show-toplevel 2>/dev/null || { cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd; })"
FIXTURES="$PWD/fixtures"
OUT="$FIXTURES/data"
JARS="$FIXTURES/.jars"
IDS_BASELINE="$FIXTURES/segment-ids.txt"
IDS_SCRIPT="$PWD/scripts/fixture-segment-ids.py"
CHECK=0
ALL=0
LIST=0
APPEND_ONLY=0
OUT_EXPLICIT=0
ONLY=()

while [ $# -gt 0 ]; do
  case "$1" in
    --out)   OUT="$2"; OUT_EXPLICIT=1; shift 2 ;;
    --jars)  JARS="$2"; shift 2 ;;
    --only)  ONLY+=("$2"); shift 2 ;;
    --all)   ALL=1; shift ;;
    --append-only) APPEND_ONLY=1; shift ;;
    --list)  LIST=1; shift ;;
    --check) CHECK=1; shift ;;
    -h|--help) sed -n '2,30p' "$0"; exit 0 ;;
    *) echo "gen-fixtures: unknown argument: $1" >&2; exit 2 ;;
  esac
done

# Generators, then manifest appenders. Both lists come from the filesystem so a
# newly added program is picked up without editing this script.
#
# Order matters: Append*Manifest programs open an already-generated index
# read-only and append cross-engine ground truth to its manifest.properties
# (they deliberately do not regenerate the index). Running only the Gen*
# programs yields an incomplete manifest -- 239 keys instead of 468 for
# blocktree_index. That is why --only runs the appenders too: they are
# idempotent (each strips its own prefix before re-appending), so re-running
# them over an index this invocation did not touch rewrites the same bytes.
# GenMovingFunctions needs OpenSearch's jars, which this script does not fetch: its
# output (painless-moving/) is kept by hand, as OPENSEARCH_OWNED below says.
mapfile -t GENERATORS < <(cd "$FIXTURES/src" && grep -L '^import org\.opensearch\.' Gen*.java | sed 's/\.java$//' | sort)
mapfile -t APPENDERS  < <(cd "$FIXTURES/src" && ls Append*.java | sed 's/\.java$//' | sort)

if [ "$LIST" -eq 1 ]; then
  printf '%s\n' "${GENERATORS[@]}"
  exit 0
fi

# --- resolve --only ----------------------------------------------------------
SELECTED=()
if [ "${#ONLY[@]}" -gt 0 ]; then
  for want in "${ONLY[@]}"; do
    # Accept "GenFst" and "Fst" alike; the Gen prefix is noise at the CLI.
    case "$want" in Gen*) cls="$want" ;; *) cls="Gen$want" ;; esac
    found=0
    for g in "${GENERATORS[@]}"; do
      if [ "$g" = "$cls" ]; then found=1; SELECTED+=("$cls"); break; fi
    done
    if [ "$found" -eq 0 ]; then
      echo "gen-fixtures: no such generator: $want" >&2
      echo "gen-fixtures: run 'scripts/gen-fixtures.sh --list' for the names" >&2
      exit 2
    fi
  done
fi

# --- reject combinations that would quietly do the wrong thing ----------------
# --check always generates the full set (that is what makes the deterministic
# subset derivable), so honouring --only there would verify less than the flag
# implies. Say so rather than silently widening it.
if [ "$CHECK" -eq 1 ] && [ "${#SELECTED[@]}" -gt 0 ]; then
  echo "gen-fixtures: --check verifies the whole tree; it cannot be scoped with --only" >&2
  exit 2
fi
if [ "$ALL" -eq 1 ] && [ "${#SELECTED[@]}" -gt 0 ]; then
  echo "gen-fixtures: --all and --only contradict each other; pick one" >&2
  exit 2
fi
if [ "$APPEND_ONLY" -eq 1 ] && { [ "$ALL" -eq 1 ] || [ "$CHECK" -eq 1 ] || [ "${#SELECTED[@]}" -gt 0 ]; }; then
  echo "gen-fixtures: --append-only runs no generator; it cannot be combined with --only/--all/--check" >&2
  exit 2
fi

# --- refuse a full in-place run without --all --------------------------------
if [ "$CHECK" -eq 0 ] && [ "$APPEND_ONLY" -eq 0 ] && [ "${#SELECTED[@]}" -eq 0 ] && [ "$ALL" -eq 0 ] && [ "$OUT_EXPLICIT" -eq 0 ]; then
  cat >&2 <<'REFUSAL'
gen-fixtures: refusing to regenerate every fixture in place.

A full run REPLACES every committed index with different bytes -- Lucene stamps
a fresh random segment id into each one -- so the suite stays green over
evidence that is no longer the evidence the sweep's findings were written
against, and the diff is hundreds of unreadable binary files.

What you probably want:
  scripts/gen-fixtures.sh --only <Generator>   regenerate one fixture
  scripts/gen-fixtures.sh --list               the generator names
  scripts/gen-fixtures.sh --check              verify the committed tree
  scripts/gen-fixtures.sh --out /tmp/scratch   generate somewhere harmless

If you really do mean all of them (a Lucene version bump is the usual reason),
pass --all. Expect fixtures/segment-ids.txt to change; that diff is the
human-readable record that every index was replaced, and it belongs in the
commit message.
REFUSAL
  exit 2
fi

# --- resolve the Lucene jars -------------------------------------------------
# Prefer --jars, then the Gradle cache (fast, local), then Maven Central (CI).
# shellcheck source=scripts/lib-lucene-jars.sh
source "$(dirname "$0")/lib-lucene-jars.sh"
CP=$(lucene_classpath "${LUCENE_MODULES[@]}"):$(thirdparty_classpath "${SPATIAL_EXTRAS_DEPS[@]}")
# The language modules and the third-party jars they run on. They join
# only their own generators' classpaths (generator_classpath below): on the
# shared one their SPI registrations would change what every other analysis
# generator's `TokenFilterFactory.availableTokenFilters()` reports.
# lib-lucene-jars.sh's PHONETIC_DEPS names the third-party jars and their licences.
PHONETIC_CP=$(lucene_classpath lucene-analysis-phonetic):$(thirdparty_classpath "${PHONETIC_DEPS[@]}")
STEMPEL_CP=$(lucene_classpath lucene-analysis-stempel)
MORFOLOGIK_CP=$(lucene_classpath lucene-analysis-morfologik):$(thirdparty_classpath "${MORFOLOGIK_DEPS[@]}")
KUROMOJI_CP=$(lucene_classpath lucene-analysis-kuromoji)
NORI_CP=$(lucene_classpath lucene-analysis-nori)
SMARTCN_CP=$(lucene_classpath lucene-analysis-smartcn)
ICU_CP=$(lucene_classpath lucene-analysis-icu):$(thirdparty_classpath "${ICU_DEPS[@]}")
OPENNLP_CP=$(lucene_classpath lucene-analysis-opennlp):$(thirdparty_classpath "${OPENNLP_DEPS[@]}")
# The lucene-expressions and the ANTLR/ASM jars it runs on (EXPRESSIONS_DEPS).
EXPRESSIONS_CP=$(lucene_classpath lucene-expressions):$(thirdparty_classpath "${EXPRESSIONS_DEPS[@]}")
LANGUAGE_MODULES_COMPILE_CP="$PHONETIC_CP:$STEMPEL_CP:$MORFOLOGIK_CP:$KUROMOJI_CP:$NORI_CP:$SMARTCN_CP:$ICU_CP:$OPENNLP_CP:$EXPRESSIONS_CP"
# Read as data, never put on the classpath (its SPI registrations name codecs
# from modules the generators do not load): GenStandardTokenizerCorpus takes
# its text from this jar's europarl.lines.txt.gz.
LUCENE_TEST_FRAMEWORK_JAR=$(lucene_resolve_jar lucene-test-framework)
export LUCENE_TEST_FRAMEWORK_JAR
# A generator input that is neither generated nor a fixture, and not tracked:
# GenGeoTessellatorReal's real-world polygon corpus, built (and pinned by
# SHA-256) by scripts/gen-tessellator-corpus.py when it is missing.
python3 scripts/fetch-data.py --pack tessellator
export FIXTURES_CORPUS="$FIXTURES/corpus"

# --- compile -----------------------------------------------------------------
CLASSES=$(mktemp -d)
trap 'rm -rf "$CLASSES" ${TMP_A:-} ${TMP_B:-}' EXIT
# Verifiers built on lucene-test-framework classes (VerifyRandomCodec,
# VerifyCompressingCodecs) compile and run in verify-write-path.sh, whose
# classpath has that jar; no generator needs them.
mapfile -t SOURCES < <(grep -L -e '^import org\.apache\.lucene\.tests\.' -e '^import org\.opensearch\.' "$FIXTURES"/src/*.java)
javac -nowarn -cp "$CP:$LANGUAGE_MODULES_COMPILE_CP" -d "$CLASSES" "${SOURCES[@]}"

# JVM flags one generator needs on top of LUCENE_FIXTURE_JVM_OPTS. The geo3d
# generators run with HotSpot's Math.sin/cos/tan intrinsics disabled: on x86-64
# those stubs differ from StrictMath's fdlibm in the last bit for ~3.4% of
# arguments, so spatial3d's output would depend on the CPU the fixture was made
# on (arm64 and the interpreter-free paths disagree with x86-64). Disabled,
# Math.sin *is* StrictMath.sin everywhere -- which is what the Rust port
# computes. See crates/lucene-spatial3d/src/lib.rs ("Trigonometry").
generator_jvm_opts() {
  case "$1" in
    GenGeo3d*|GenSpatial*) echo "-XX:+UnlockDiagnosticVMOptions -XX:DisableIntrinsic=_dsin,_dcos,_dtan" ;;
    # `Math.sin`..`Math.pow` are what an expression's functions call: with the
    # intrinsics off they are StrictMath's fdlibm on every CPU, as the port is.
    GenExpressions) echo "-XX:+UnlockDiagnosticVMOptions -XX:DisableIntrinsic=_dsin,_dcos,_dtan,_dexp,_dlog,_dlog10,_dpow" ;;
    # The naive Bayes classifiers score with Math.log/exp. `tests.seed` seeds
    # BytesRef.hashCode (StringHelper.GOOD_FAST_HASH_SEED, else the clock), so
    # the HashMap order of equal-scored classes and of NearestFuzzyQuery's
    # clauses is the same on every run.
    # SweetSpotSimilarity's hyperbolic tf is Math.pow, ClassicSimilarity's idf Math.log.
    GenMiscSweetSpot) echo "-XX:+UnlockDiagnosticVMOptions -XX:DisableIntrinsic=_dexp,_dlog,_dlog10,_dpow" ;;
    GenClassification) echo "-Dtests.seed=C1A55 -XX:+UnlockDiagnosticVMOptions -XX:DisableIntrinsic=_dexp,_dlog,_dlog10,_dpow" ;;
    # FuzzyLikeThisQuery groups its clauses in a HashMap<Term, _> (seeded
    # BytesRef.hashCode) and weighs them with ClassicSimilarity's Math.log idf.
    GenQueryParserXml) echo "-Dtests.seed=F1A7 -XX:+UnlockDiagnosticVMOptions -XX:DisableIntrinsic=_dlog" ;;
    # BloomFilteringPostingsFormat sizes its filter with Math.log/Math.pow
    # (FuzzySet.createOptimalSet): StrictMath's fdlibm, as the port computes.
    GenCodecs*) echo "-XX:+UnlockDiagnosticVMOptions -XX:DisableIntrinsic=_dlog,_dpow" ;;
  esac
}

# Jars one generator needs on top of $CP (see PHONETIC_CP above).
generator_classpath() {
  case "$1" in
    GenAnalysisPhonetic) echo ":$PHONETIC_CP" ;;
    GenAnalysisStempel) echo ":$STEMPEL_CP" ;;
    GenAnalysisMorfologik) echo ":$MORFOLOGIK_CP" ;;
    GenAnalysisKuromoji) echo ":$KUROMOJI_CP" ;;
    GenAnalysisNori) echo ":$NORI_CP" ;;
    GenAnalysisSmartcn) echo ":$SMARTCN_CP" ;;
    GenAnalysisIcu|GenAnalysisIcuCollation|GenAnalysisIcuTransform|GenAnalysisIcuTries|GenAnalysisIcuBreaks|GenAnalysisIcuRules) echo ":$ICU_CP" ;;
    GenAnalysisOpenNLP|GenAnalysisOpenNLPNer) echo ":$OPENNLP_CP" ;;
    GenExpressions*) echo ":$EXPRESSIONS_CP" ;;
  esac
}

generate_into() {
  local dest="$1"; shift
  local -a classes=("$@")
  mkdir -p "$dest"
  for cls in "${classes[@]}"; do
    local -a extra=()
    read -r -a extra <<< "$(generator_jvm_opts "$cls")"
    java --enable-native-access=ALL-UNNAMED "${LUCENE_FIXTURE_JVM_OPTS[@]}" "${extra[@]}" -cp "$CLASSES:$CP$(generator_classpath "$cls")" "$cls" "$dest" >/dev/null
  done
  # IndexWriter leaves a zero-byte write.lock behind in every index it creates.
  # It is a lock artifact, not a fixture, and nothing in crates/ reads it --
  # drop it so an in-place regeneration leaves a git-clean tree.
  find "$dest" -name 'write.lock' -type f -delete
}

if [ "$CHECK" -eq 0 ]; then
  if [ "$APPEND_ONLY" -eq 1 ]; then
    echo "gen-fixtures: running ${#APPENDERS[@]} appenders over $OUT (no index regenerated)"
    generate_into "$OUT" "${APPENDERS[@]}"
    echo "gen-fixtures: ok"
    exit 0
  fi
  if [ "${#SELECTED[@]}" -gt 0 ]; then
    echo "gen-fixtures: generating ${SELECTED[*]} + ${#APPENDERS[@]} appenders into $OUT"
    generate_into "$OUT" "${SELECTED[@]}" "${APPENDERS[@]}"
  else
    echo "gen-fixtures: generating ${#GENERATORS[@]} generators + ${#APPENDERS[@]} appenders into $OUT"
    generate_into "$OUT" "${GENERATORS[@]}" "${APPENDERS[@]}"
  fi
  # Keep the segment-id baseline in step with the tree it describes, but only
  # for the real fixture directory -- a scratch --out has no baseline.
  if [ "$OUT" = "$FIXTURES/data" ]; then
    python3 "$IDS_SCRIPT" "$OUT" > "$IDS_BASELINE"
    echo "gen-fixtures: refreshed $(basename "$IDS_BASELINE") ($(wc -l < "$IDS_BASELINE") indexes)"
  fi
  echo "gen-fixtures: ok"
  exit 0
fi

# --- check mode --------------------------------------------------------------
TMP_A=$(mktemp -d); TMP_B=$(mktemp -d)
echo "gen-fixtures: generating twice to derive the deterministic subset"
# The two generations write disjoint directories and only read the tree, so
# they run at once: each is a sequence of single-threaded JVMs, and on a
# 4-core runner doing them one after the other left half of it idle (~15 min
# of a 17-minute job). Run them serially with GEN_FIXTURES_SERIAL=1.
if [ "${GEN_FIXTURES_SERIAL:-0}" = 1 ]; then
  generate_into "$TMP_A" "${GENERATORS[@]}" "${APPENDERS[@]}"
  generate_into "$TMP_B" "${GENERATORS[@]}" "${APPENDERS[@]}"
else
  generate_into "$TMP_A" "${GENERATORS[@]}" "${APPENDERS[@]}" &
  pid_a=$!
  generate_into "$TMP_B" "${GENERATORS[@]}" "${APPENDERS[@]}" &
  pid_b=$!
  gen_rc=0
  wait "$pid_a" || gen_rc=1
  wait "$pid_b" || gen_rc=1
  if [ "$gen_rc" -ne 0 ]; then
    echo "gen-fixtures: a generator failed" >&2
    exit 1
  fi
fi

status=0
deterministic=0; nondeterministic=0; machine_dependent=0; missing=0; mismatched=0; extra=0
manifest_bad=0; id_bad=0

# write.lock is an IndexWriter lock artifact, not a fixture: generators leave it
# behind and it is deliberately not committed.
GENERATED_NOISE='(^|/)write\.lock$'

# Deterministic on one machine, but not across machines: segment sizes include
# the .si diagnostics (Runtime.version(), os.version, java.vendor, which no
# system property pins); monitor's debug(), presearch and tree rows list tied terms in the JDK's
# hash order; a walked demo index numbers documents in file-system order, and so
# does Luke's `create` (the order documents reach the writer fixes the field
# numbers, hence Luke's field order in create-overview/create-stored). Two
# runs here agree, so they would be held to the committed bytes, which another
# JDK build or kernel cannot reproduce. Their Rust tests read them beside the
# index they were generated with (sizes, ids) or compare order-insensitively.
MACHINE_DEPENDENT='^(misc/index_splitter\.tsv|monitor/(debug|presearch|tree)\.tsv|tools/demo/out/walk-(create-again(-search)?|knn)\.out|tools/luke/out/(commits|create-overview|create-stored)\.out|tools/misc/out/[^/]*list[^/]*\.out)$'

while IFS= read -r rel; do
  if [[ "$rel" =~ $GENERATED_NOISE ]]; then continue; fi
  a="$TMP_A/$rel"; b="$TMP_B/$rel"; c="$OUT/$rel"
  if [ ! -e "$c" ]; then
    echo "  MISSING from committed fixtures: $rel"; missing=$((missing+1)); status=1; continue
  fi
  if [[ "$rel" =~ $MACHINE_DEPENDENT ]]; then
    machine_dependent=$((machine_dependent+1))
  elif cmp -s "$a" "$b"; then
    deterministic=$((deterministic+1))
    if ! cmp -s "$a" "$c"; then
      echo "  MISMATCH (deterministic file differs from committed): $rel"
      if grep -qI . "$c"; then  # a text file: show what changed
        diff -u "$c" "$a" | head -40 | sed 's/^/    /' || true
      fi
      mismatched=$((mismatched+1)); status=1
    fi
  else
    nondeterministic=$((nondeterministic+1))
  fi
done < <(cd "$TMP_A" && find . -type f | sed 's|^\./||' | sort)

# Files committed under fixtures/data that no Java generator produces. These are
# written by Rust examples (see scripts/verify-write-path.sh) and are expected.
RUST_WRITTEN='^sparse_numeric_doc_values/'
# bwc/, bwc-big/, bwc-quantized/ and bwc-completion/ are written by old Lucene
# jars through scripts/gen-bwc-fixtures.sh (bwc/, bwc-quantized/ and
# bwc-completion/ are verified by its own --check; bwc-big/ has no dump, its
# tests read the index directly); the segment ids of both are in the baseline
# below.
BWC_OWNED='^bwc(-big|-quantized|-completion)?/'
# Written under JDK 25 only (GenAnalysisDateLocales --jdk25), and verified by
# scripts/check-date-locales-jdk25.sh in CI's JDK 25 step.
JDK25_OWNED='^analysis_date_locales/(dates_jdk25\.txt|numbers_jdk25\.tsv)$'
# Written by a real OpenSearch node with the neural-search plugin, through
# scripts/gen-seismic-fixture.py and scripts/gen-nsparse-fixture.py, and by
# OpenSearch's custom-codecs plugin through scripts/check-zstd-stored-fields.sh
# --fixture; and by OpenSearch's own Painless engine through
# opensearch-plugin/tools/painless-corpus/ScoreCorpus.java (an index and the
# scores OpenSearch gives it, verified by painless_score.rs).
OPENSEARCH_OWNED='^((seismic|opensearch_zstd|painless-score|painless-moving)/|nsparse/(inline|inverted|shared)[.](nsparse|tsv)$)'
# Written by the real Faiss library (python faiss-cpu, not linked into any
# build) through scripts/gen-faiss-fixtures.py, with the results Faiss itself
# returns; crates/lucene-faiss reads them.
FAISS_OWNED='^faiss/'
while IFS= read -r rel; do
  [ -e "$TMP_A/$rel" ] && continue
  if [[ "$rel" =~ $GENERATED_NOISE ]]; then continue; fi
  if [[ "$rel" =~ $RUST_WRITTEN ]]; then continue; fi
  if [[ "$rel" =~ $BWC_OWNED ]]; then continue; fi
  if [[ "$rel" =~ $JDK25_OWNED ]]; then continue; fi
  if [[ "$rel" =~ $OPENSEARCH_OWNED ]]; then continue; fi
  if [[ "$rel" =~ $FAISS_OWNED ]]; then continue; fi
  echo "  EXTRA in committed fixtures, produced by no generator: $rel"
  extra=$((extra+1)); status=1
done < <(cd "$OUT" && find . -type f | sed 's|^\./||' | sort)

# --- manifest keys -----------------------------------------------------------
# The manifests of IndexWriter-written fixtures land in the non-deterministic
# set (they carry segment-dependent values), so the byte comparison above says
# nothing about them. Compare their KEY SETS instead: that is stable across
# runs, and it is precisely what an Append*Manifest program contributes. A tree
# regenerated with the Gen* programs alone loses 229 keys from
# blocktree_index/manifest.properties and every byte check still passes.
manifest_keys() { sed -n 's/^\([A-Za-z0-9_.-]*\)=.*/\1/p' "$1" | sort -u; }

while IFS= read -r rel; do
  c="$OUT/$rel"
  [ -e "$c" ] || continue   # already reported as MISSING above
  fresh=$(manifest_keys "$TMP_A/$rel")
  live=$(manifest_keys "$c")
  [ "$fresh" = "$live" ] && continue
  dropped=$(comm -23 <(printf '%s\n' "$fresh") <(printf '%s\n' "$live"))
  added=$(comm -13 <(printf '%s\n' "$fresh") <(printf '%s\n' "$live"))
  if [ -n "$dropped" ]; then
    echo "  MANIFEST KEYS DROPPED: $rel -- $(printf '%s\n' "$dropped" | wc -l) key(s) the generators produce are not in the committed file"
    printf '%s\n' "$dropped" | head -5 | sed 's/^/      missing: /'
    printf '%s\n' "$dropped" | sed -n '6p' | grep -q . && echo "      ... (run gen-fixtures.sh --check for the rest)"
  fi
  if [ -n "$added" ]; then
    echo "  MANIFEST KEYS UNEXPLAINED: $rel -- $(printf '%s\n' "$added" | wc -l) committed key(s) no generator produces"
    printf '%s\n' "$added" | head -5 | sed 's/^/      extra: /'
  fi
  manifest_bad=$((manifest_bad+1)); status=1
done < <(cd "$TMP_A" && find . -type f \( -name 'manifest.properties' -o -name '*.manifest.properties' \) | sed 's|^\./||' | sort)

# --- segment ids -------------------------------------------------------------
# The one kind of damage nothing above can see: an index regenerated in place.
# Fresh bytes are indistinguishable from correct bytes -- same generator, same
# Lucene, only a new StringHelper.randomId(). fixtures/segment-ids.txt is the
# committed record of which id each index is supposed to carry; a diff against
# it names the regenerated indexes, one readable line each.
if [ ! -e "$IDS_BASELINE" ]; then
  echo "  SEGMENT ID BASELINE MISSING: $IDS_BASELINE (regenerate with scripts/fixture-segment-ids.py fixtures/data > $IDS_BASELINE)"
  id_bad=1; status=1
else
  live_ids=$(python3 "$IDS_SCRIPT" "$OUT")
  # `|| true`: diff exits 1 on a difference, which is the case we handle.
  id_diff=$(diff -u "$IDS_BASELINE" <(printf '%s\n' "$live_ids") | tail -n +3 | grep '^[-+]' || true)
  if [ -n "$id_diff" ]; then
    echo "  SEGMENT IDS CHANGED: the committed fixtures are not the indexes segment-ids.txt records."
    echo "    An index was regenerated (a fresh StringHelper.randomId()), or one was added"
    echo "    or removed without refreshing the baseline. Every hardcoded segment id in the"
    echo "    Rust suite is pinned to these."
    printf '%s\n' "$id_diff" | head -10 | sed 's/^/      /'
    id_bad=$(printf '%s\n' "$id_diff" | wc -l)
    status=1
  fi
fi

echo
echo "gen-fixtures --check summary:"
echo "  deterministic files verified byte-identical : $((deterministic - mismatched))"
echo "  non-deterministic files (random segment id) : $nondeterministic"
echo "  machine-dependent files (not byte-compared)  : $machine_dependent"
echo "  deterministic mismatches                    : $mismatched"
echo "  missing from committed tree                 : $missing"
echo "  unexplained extras in committed tree        : $extra"
echo "  manifests with a wrong key set              : $manifest_bad"
echo "  segment-id baseline lines that disagree     : $id_bad"
[ "$status" -eq 0 ] && echo "gen-fixtures: ok" || echo "gen-fixtures: FAILED"
exit "$status"
