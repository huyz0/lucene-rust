# Fetch with the visitor moved down: OpenSearch core patch (keep-only)

Do not merge this branch. It records an OpenSearch core patch, the plugin code that only does
something on a patched core, and how both were measured. On a stock core, the plugin code here
does the same as `main` with PR #829. `available()` is false there, so the old path runs.

## What is here

| Piece | Where | What it does |
|---|---|---|
| Core patch | `opensearch-3.9.0-fetch-visitor.patch` (on tag 3.9.0, `4ee42a94`) | `FieldsVisitor` gets `binaryField(FieldInfo, BytesReference)`, which keeps `_source` as it is instead of copying it to a `byte[]`. Its `HashSet` of required fields becomes a 3-bit mask, so `reset()` no longer allocates per hit. |
| Native-backed `_source` | `opensearch-plugin/.../NativeSource.java` | When the core has the new method and `-Daccelerated.fetch.native_source=true` is set, the native reader writes a batch's frames into a pooled native block. Each hit's `_source` is then a `BytesReference` slice of that block (`NativeSource.Bytes`), and no heap copy is made. |
| Batch and replay hooks | `NativeDocumentBatch.fill`, `NativeStoredFieldsReader.replay` | These use the block in place of the heap batch buffer, and pass the slice through the new core method. |
| Harness | `bench/FetchBench.java`, `bench/run.sh` | One JVM runs the real `FieldsVisitor` (`reset`, `document`, `postProcess`), 100 hits per request, with variants interleaved. |

## How it is tested

1. Build the core patch:
   ```
   git clone --depth 1 --branch 3.9.0 https://github.com/opensearch-project/OpenSearch.git os-src
   cd os-src && git apply ../core-patch/opensearch-3.9.0-fetch-visitor.patch
   JAVA_HOME=<jdk 25> ./gradlew :server:jar -x test -Dbuild.snapshot=false
   cp -r $OS_HOME/lib patched-lib
   cp server/build/distributions/opensearch-3.9.0.jar patched-lib/
   ```
   The jar in step 1 replaces the one in the 3.9.0 tarball's `lib/`. A real node runs on the patched
   core by pointing `OS_HOME/lib` at `patched-lib`, and nothing else changes.
2. Build the native library with `cargo build --release -p lucene-ffi --features mimalloc`. Compile
   the plugin classes with `cd opensearch-plugin && gradle compileJava -PnativeLib=/tmp/none.so`.
3. Build the indexes: `bench/run.sh build /tmp/idx1k 65536 1024` and `bench/run.sh build /tmp/idx20k 16384 20480`.
4. Run stock core against patched core, with the variants interleaved:
   ```
   bench/run.sh run patched /tmp/idx1k plugin,nativesrc hot 32 5
   bench/run.sh run patched /tmp/idx1k plugin,nativesrc hot 32 5 response
   bench/run.sh run stock   /tmp/idx1k stock,plugin,core,corenative hot 32 5
   ```
   - `plugin` is `main` with #829.
   - `nativesrc` is this branch's native-backed `_source`.
   - `core` and `corenative` emulate the visitor-down cases in the harness itself. They use a heap
     copy, or native frames freed by hand after the response.
   - `hot` reads the same docs on every request, so decode is cached and the after-decode cost
     stands alone.
   - `response` adds the JSON response build.

The cloud VM has no PMU, so these are wall-time numbers only. Noise between runs in one JVM is
5-10%.

## Results (ns per hit after decode, 1 KB `_source`, hot, patched core)

| Variant | ns per hit | vs `plugin` |
|---|---|---|
| `plugin` (#829, heap lend) | 470-500 | |
| `nativesrc`, fresh `malloc` + automatic arena per batch | 680-780 | +40% |
| `nativesrc`, pooled block, back to pool at GC (this branch) | 474-489 | ~0 |
| `nativesrc`, explicit release when the response is written (emulated) | 284-304 | -37% |
| `nativesrc`, explicit release through `Arena.ofShared().close()` | 589 | +25% |

At 20 KB the pooled block lands within noise of `plugin` (15-17 µs per hit). Explicit release
measures -28%.

The copy the patch removes is real. Releasing the memory, though, costs about as much as the copy
it saves, unless OpenSearch says when a hit is done:

- **GC-tied release (this branch):** blocks return to the pool from a `Cleaner` once no hit
  reaches them. The automatic arena and the `Cleaner` registration cost about what the copy did.
  Native memory also stays held until a GC finds it unreachable. `max_blocks` (default 1024 × 64
  KiB = 64 MiB) bounds it, and past that bound fetch falls back to heap frames.
- **Safe explicit release:** closing a shared arena makes a late reader fail with an exception
  instead of crashing the JVM. But each close is a thread handshake of about 10 µs, which makes
  it slower than today.
- **Fast explicit release:** returning the block to the pool by hand, at no cost, gives -37%.
  This needs ref-counted hits in core: `SearchHit`, `SearchHits`, `FetchSearchResult` and
  `SearchResponse` released after the REST response or transport message is written. Every
  path that keeps a hit (scroll, msearch, PIT, collapse/expand, inner hits, plugins that
  consume `SearchResponse`) must release exactly once. A missed or early release reads freed
  memory and crashes the JVM. This patch was not built.

## Recommendation

Keep #829 on `main`. Do not take this core patch upstream for the native-backed `_source` alone:
without a release hook it is a wash. A ref-counting patch could gain 28-37% of the after-decode
work, but it is a broad core change where any mistake is a JVM crash. After-decode work is only
10-35% of fetch (decode is 65-90%), so the whole fetch would gain about 5-10%.

The bitmask `reset()` in `FieldsVisitor` saves an allocation per hit and changes no behaviour. It
could go upstream alone as a small OpenSearch PR.
