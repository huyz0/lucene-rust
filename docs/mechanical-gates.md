# Mechanical gates: what they catch, and what they do not

When a check fails, identify the rule it enforces and what still needs human review. The [arithmetic gate](arithmetic-gate.md) checks arithmetic on values read from disk. Other checks cover indexing, slicing, allocation and the records that track the port.

Both [the full local gate](../scripts/gate.sh) and [CI](ci.md) run [the invariant checker](../scripts/check-port-invariants.py), [the parity checker](../scripts/check-parity.py) and rustdoc.

## Change selection

[Gate selection](development-speed.md#gate-selection) narrows local and PR
runs. `scripts/test-change-gate.py` exercises the selector in temporary Git
repositories. A malformed skill trigger must fail. A rename out of a crate
must keep that crate in scope. The selector cannot infer downstream consumers,
resolve generated routes, validate heading fragments or prove a skill gives good advice. Full coverage and
release tests remain on relevant pushes to main.

## Why the blind spots are written down first

c19's arithmetic gate was accepted **because** its blind spot -- indexing,
slicing, allocation -- was documented. c25, c27 and c31 then found nine defects
in exactly that blind spot, *because* somebody had written down where to look.
A gate whose limits are undocumented is read as coverage, and coverage is what
stops anyone looking.

So each rule below states what it cannot catch, in the same words it would take
to describe a defect that got past it.

`CheckIndex`'s `fnm.postings_vs_files` requires postings files for indexed
fields with per-field routing attributes. Indexed fields without routing may
have seen only zero-token streams: Java's `FreqProxTermsWriter.flush` never
routes them, and they legitimately retain norms without any postings group.
Legacy direct writers without routing attributes still have their postings
files opened and checked when present, but losing every postings file from
such a segment is indistinguishable from the valid zero-token case using
`FieldInfos` alone. The check cannot detect that loss. Each routed field must
name an existing dictionary group, so omitting one group's files and its `.si`
entries while retaining another group is rejected by CheckIndex, SegmentReader
and merge acquisition. Partial routing pairs are invalid. The regression removes
all seven group files and rewrites a valid `.si`, then requires rejection before
any output consumer opens. On unguarded code it failed at the named-check
assertion, confirming the aggregate check missed this defect. Its unit boundary cases
cover zero-token fields with norms, routed missing files and direct files;
the installed Java writer fixture also exercises real zero-token segments.

| rule | script | catches | blind to |
|---|---|---|---|
| [`fixed-bitset-bound`](#fixed-bitset-bound) | `check-port-invariants.py` | a `FixedBitSet` index whose enclosing fn never takes that bitset's `len()` | an index bounded by the right `len()` but *derived* wrongly; a bitset reached through a name this file neither types nor rebinds from one it does |
| [`sentinel-callers`](#sentinel-callers) | `check-port-invariants.py` | a `-1`-returning fn with no declaration; a declared sentinel untested at a **free-function** call site | whether the test is *correct*; a sentinel that is not `-1`; **every method-syntax call site** — 6 checked, ~21 not |
| [`codec-suffix-literal`](#codec-suffix-literal) | `check-port-invariants.py` | a `LuceneNN_N` suffix spelled outside `per_field_codec_suffix` | a suffix assembled from pieces (`format!("{fmt}_{n}")`) |
| [`blocktree-infallible`](#blocktree-infallible) | `check-port-invariants.py` | `seek_exact`/`seek_ceil`/`current` in a module that consumes `blocktree` | the same call on a receiver in a module that never names `blocktree` |
| [`doc-values-per-doc`](#doc-values-per-doc) | `check-port-invariants.py` | a *new* per-document `doc_values::numeric_value`/`binary_value` call | a per-document call hidden behind a helper fn; the ten already on the burn-down list |
| [`parity ::item`](#parity-item) | `check-parity.py` | a ledger row (`docs/parity/*.md`) naming a Rust item its own file does not define, or a backticked `scripts/..`/`tools/..` path in its Status column that does not exist | other prose outside a row's Rust column; an item that exists but no longer does what the row says; a tool path written without backticks or outside `scripts/`/`tools/` |
| [`parity-layout`](#parity-layout) | `check-parity.py` | an area file the index does not link; a relative link to a missing file; a stated row count that is wrong; a row over 2,000 characters, a file over 80 KB, a ledger over 550 KB; a `## ` heading in two files | history written *within* budget; a row filed in the wrong area; a stale fact; a link to a file that exists but no longer says what the link claims |
| [`parity bench-clause`](#parity-bench-clause) | `check-parity.py` | a **ported** row of a `lucene-analysis-<module>` crate naming an item `benchmarks/rust-runner/src` imports (`use lucene_analysis_<module>::..`) with no `Bench` clause | a clause whose ratio is stale or wrong; a bench case that reaches the port through an item no row names; every crate outside the M12 language modules |
| [`block-guard`](#block-guard) | `check-port-invariants.py` | a `lucene-index` fn setting `pending_has_blocks`/`dwpt.has_blocks = true` with no earlier `check_block(` call in the same fn | a guard that is called but whose result is ignored, or that sits on a branch the flag's line does not follow; a block flag spelled any other way |
| [`alloc-from-doc`](#alloc-from-doc) | `check-port-invariants.py` | an allocation size (`vec![_; n]`, `with_capacity(n)`, `.resize(n, ..)`, `FixedBitSet::new(n)`) mentioning a name its fn bound from a doc list's `.last()`/`.first()`/`.max()`, with no `max_doc` in the size and no `// ALLOC:` proof | a doc id reaching the size through a struct field, a parameter or another fn; a source not spelled on a `*doc*` name (`ids.last()`); a `max_doc` in the size that does not actually bound it |
| [`occur-guard`](#occur-guard) | `check-port-invariants.py` | one condition testing `R.must.is_empty()` and `R.must_not.is_empty()` on a receiver `R` without naming `R.filter` | a guard split across statements or helper fns; a test on `should`/`filter` alone that forgets an occur; a `filter` named but treated wrongly |
| [`table-fixed-len`](#table-fixed-len) | `check-port-invariants.py` | a non-test `static`/`const` in `lucene-analysis` typed as a slice literal (`&[T] = &[`) | a fixed-length type whose `N` was itself copied from the short transcription; a table built at runtime (`vec!`, `LazyLock`); a dropped or reordered entry in a table nothing indexes by position; every other crate |
| [`alloc-from-parse`](#alloc-from-parse) | `check-port-invariants.py` | an allocation size (`vec![_; n]`, `with_capacity(n)`, `.resize(n, ..)`) mentioning a name its fn bound from a text parse (`parse_int(`, `parse_num(`, `.parse()`) or containing one, with no `min(` in the size and no `// ALLOC:` proof | a count reaching the size through a struct field, a parameter or another fn; a count decoded from bytes (`read_vint`) rather than parsed from text; a `min(` that does not actually cap it; a loop that pushes once per announced entry without reading one |
| [`literal-space-run`](#literal-space-run) | `check-port-invariants.py` | a line in `crates/*/src` holding a string literal with a run of 8+ spaces between non-spaces, or a `\n` then 8+ spaces, with no `// SPACES-OK:` waiver | a run under eight spaces; a run only on a later line of a multi-line literal; `crates/*/tests` |
| [`crate-layers`](#crate-layers) | `check-port-invariants.py` | upward and peer production dependencies between workspace crates | external packages, dev dependencies and crates outside the workspace |
| [`test-framework-dev-only`](#test-framework-dev-only) | `check-port-invariants.py` | a `lucene-test-framework` key (inline or `[*.lucene-test-framework]` table) in the root or a `crates/*/Cargo.toml` under any section but a `dev-dependencies` one | an edge written through `package = "lucene-test-framework"` under another key; a manifest outside `crates/`; feature unification in a whole-workspace build (see the section) |
| [`bench-not-asserting`](#bench-not-asserting) | `check-port-invariants.py` | an `asserting` entry in any `features = [...]` list of `benchmarks/rust-runner/Cargo.toml` | a feature enabling `asserting` transitively; a `--workspace` benchmark build |
| [`rules-enforced`](#rules-enforced) | `check-rules.py` | a `scripts/rules.tsv` row whose enforcer script is missing, run by nothing, or lacks its `--only=` rule; an unconfigured lint; an empty field; a `scripts/` path in a skill's Enforced-by section that nothing runs and whose bullet does not say it is manual | a rule nobody wrote a row for; a `judgment` row that a script could decide; an enforcer that runs but no longer checks what its row says |
| [`user-names`](#user-names) | `check-user-names.py` | a string literal in the plugin's main Java or a resource line holding `rust` as a word or name part | a name built from pieces at runtime; user-facing text outside the plugin (the docs site) |
| [`commit-check`](#commit-check) | `commit-check.py` (Claude Code PreToolUse hook) | an agent `git commit` while one of nine fast checks fails, or a dev note in a staged file | a commit made outside Claude Code or with `--no-verify`/`-n`; staged content (it reads the working tree, before the command runs); the slow checks (port invariants 27 s, binary size 12 s), which stay in the gate |
| [`unsafe-scoped`](#unsafe-scoped) | `check-port-invariants.py` | a crate other than `lucene-util`, `lucene-store`, `lucene-ffi` that uses `unsafe` with no `// UNSAFE-REASON:` line holding a number in its `src/lib.rs`, or holds no `unsafe` and lacks `#![forbid(unsafe_code)]` | whether the stated number is true or still current; `unsafe` in a crate that forbids it is a compile error already; blind to an `unsafe` hidden behind a macro, and to `#![forbid]` placed outside `lib.rs` |
| [fixture source selection](#fixture-source-selection) | `test-test-framework-fixture-selection.py` | `--only` compiling unrelated broken sources, missing source dependencies, incomplete full checks, fixture drift or changed early argument handling | runtime dependencies loaded by reflection, actual Lucene behavior or fixture determinism; the full Java fixture check covers the real generators |
| [`preflight`](#preflight) | `preflight.sh` | a docker engine that does not answer in 30 s; under 25 GB free where Docker keeps its disk; a Docker virtual disk over 300 GB on a drive with under 150 GB free (over 300 GB with more room only warns); under 5 GB free on the repo's drive; (in the container) under 15 GB free under the target dir | a drive that fills *during* a run (it checks the start, not the trend); a second project's disk use between checks; free space that is real but fragmented |
| [random comparison](#random-comparison-with-lucene) | `query-fuzz.py`, `analysis-fuzz.py` | a search over a random index, or an analyzer over random text, that answers differently from Lucene, by any path that serves it | a path the example does not drive (the phrase helpers, facets, grouping, joins, geo); differences on the known list; graph search beyond its recall |
| [rustdoc links](#rustdoc) | `cargo doc` | a `[`link`]` that resolves to nothing | a symbol named in *plain backticks*, which is most of them |
| [coverage objects](#coverage-objects) | `scripts/coverage.sh` | lucene-ffi's never-loaded cdylib standing in for the executed copy of a `#[no_mangle]` function in the line report | the same first-copy-wins rule between two *executed* copies; a file whose lines split between a crate's unit-test and integration-test builds, which the summary under-reports |

Between them these six rules cover **the indexing row** of the
arithmetic gate's table (`FixedBitSet` only) and **the two hand-checked rules**
at the end of that document. Apart from `alloc-from-doc`'s and
`alloc-from-parse`'s shapes (a size taken from a decoded document id, or from
a count parsed out of a text header) they do not cover slicing or allocation
sizing: that is still a hand audit, still step 2 of the three-part module audit, and
still where c27 found four aborts and a release-mode infinite loop.

---

## Fixture source selection

`gen-test-framework-fixtures.sh --only` passes the requested generator sources
to `javac`, with the generator directory as its source path. The compiler also
builds referenced source helpers. Each invocation uses a fresh classes directory,
so there is no persistent Java compilation cache to invalidate. `--check` still
compiles every Java source and executes every discovered generator before
comparing the complete output directory with the committed fixtures.

The local gate and CI's fixtures job run
`test-test-framework-fixture-selection.py` against the production shell
script in a temporary fixture tree using real `javac` and `java`. A selected
generator calls a second source class while an unrelated source is deliberately
invalid. Selection must resolve the dependency and ignore the invalid source;
full checking must reject it. Other cases verify repeated selections, full
execution, deterministic repeated output, drift rejection without rewriting the
committed files, and early argument handling.

Negative controls replace selected compiler inputs with all sources, then remove
the source path. The dependency/selection regression must fail for each defect;
the original script is restored after each probe. This check cannot discover a
future runtime dependency loaded by reflection, nor prove actual Lucene oracle
determinism. The real generators' full `--check` remains required for that.

## fixed-bitset-bound

**Rule.** Never index a `FixedBitSet` with an index bounded against anything
other than that bitset's own `len()`.

**Why it is mechanical rather than "bound your indices".** The defect always
looks correct locally. It has been found by hand three times:

- c28, `term_delete::resolve_term_doc_ids`: `live_docs.get(doc_id as usize)`
  with no bound at all, and `as usize` sign-extends, so a negative doc id from
  a corrupt `.doc` became `usize::MAX`.
- c28, `deletes::mark_deleted`: the doc id *was* bounded -- against `max_doc`,
  a **separate caller-supplied parameter** from the `&FixedBitSet` it then
  indexed.
- c30, `merge_segments`: the `.liv` indexed by a bound taken off the `.fdm`.

**What the check does.** For every `<recv>.get(..)`/`.set(..)`/`.clear(..)`
where `<recv>` is bound to a `FixedBitSet` anywhere in the file, the enclosing
`fn` must mention `<recv>.len()` or `<recv>.is_empty()`. Otherwise the call
needs an `// FBS:` comment within the 14 lines above it, naming the invariant
that makes the bound sound -- the same contract `// ARITH:` proofs carry, and
the same review obligation: **review the proof, not its presence.**

Test code (`#[cfg(test)]`) is out of scope, for the reason
`docs/arithmetic-gate.md` gives for its own carve-out.

**Name detection, and why it is the whole rule.** A site is only checked if
the checker knows the receiver is a bitset. Names come from type annotations,
`FixedBitSet::` constructors, `let` statements mentioning either, receivers
calling `cardinality()`/`words()`/`clear_all()`, **and rebindings of a known
bitset** -- closure parameters (`live_docs.is_none_or(|bits| ..)`), `if let
Some(bits) = ..`, `match .. { Some(bits) => .. }`, `for bits in ..`.

That last group is not an afterthought. The first version of this rule omitted
it, reported 36 sites, and c41's own Tier-2 review found **31 more it could not
see** -- roughly half the real index sites in `lucene-search`, all of them the
single idiom `live_docs.is_none_or(|bits| bits.get(doc as usize))`. A gate that
misses the dominant shape is worse than no gate. If you extend this rule,
extend `bitset_names`, and check the count moved.

**Blind spots.**

- *A bound taken from the right `len()` but computed wrongly.* The rule proves
  the bound came from the bitset, not that the arithmetic on it is right.
- *A bitset the file never types and never rebinds from one it does.* A bitset
  arriving as an untyped tuple element from another crate is invisible.
- *`len()` mentioned for an unrelated reason.* A function that happens to call
  `bits.len()` somewhere else satisfies the rule without the indexing site
  being bounded. This is the weakest part; it is why the historical instances
  matter -- all three of them had no `.len()` anywhere in the function. The
  `.len()` test runs against comment-stripped source, so prose cannot waive it.
- *`get_doc` is not checked at all*, deliberately: it carries the bound itself.
  The rule's counterpart to a fix is therefore usually "call `get_doc`", not
  "write a proof" -- 30 of the 31 sites the review surfaced were resolved that
  way, in one place instead of thirty.

**A second line of defence, added with the rule.** `FixedBitSet::get`/`set`/
`clear` now check the bound in **release** as well as debug (they were
`debug_assert!` before, which is Java's `assert` and is off in production).
That converts the *ghost bit* -- an index past `num_bits` but inside the final
word, a silently wrong live/dead answer -- into a panic, which `lucene_ffi`'s
`guard` catches and reports. It costs one never-taken, out-of-line branch. It
does **not** make this rule redundant: a wrong-but-in-range index is still a
wrong answer, and no bound check can see it.

## sentinel-callers

**Rule.** A function returning a sentinel *outside* the domain of its result
declares it with `// SENTINEL:`, and every call site tests it.

**Why per call site.** c31 shipped a fix claiming to close one of these. Its
review then found the sentinel still reaching a decode path one function over:
`bit_table_next_bit_set` returns `-1` for "no next present arc", the batch
bounded the *upper* end, and `-1` flowed on as an `arcIdx` so `read_arc`
derived `firstLabel - 1` -- an arc one label below the range the node declared,
and for `firstLabel == 0` exactly `END_LABEL`. The sibling call site had the
check; **the batch's own report claimed both did.** An audit that records "this
function's sentinel is handled" instead of "this call site handles it" will
miss one.

**A byte-flip sweep structurally cannot find this class.** The sweep asserts
"a typed error or a clean decode", and a plausible wrong label *is* a clean
decode. c31's sweep ran 40 136 flips over this exact code and passed.

**What the check does.** Two halves, and the second is what makes the first
non-vacuous:

1. Any `fn` under `crates/*/src/` returning `i8..i64` (bare, or in `Result`/
   `Option`) whose body hands back a literal `-1` **must** carry a
   `// SENTINEL:` line in its doc/comment block. Registration is mandatory, so
   a new sentinel cannot arrive unannounced. There are nine today.
2. Every call of a declared sentinel function must test it within the 22 lines
   that follow -- `== -1`, `!= -1`, `< 0`, `>= 0`, `u32::try_from`,
   `usize::try_from`, `NO_MORE_DOCS`, ... -- or carry a `// SENTINEL-OK:`
   justification.

**Blind spots.**

- *Whether the test is correct.* `if x > 0` and `if x >= 0` both satisfy the
  rule and mean different things. (One of them is right in `fst.rs`'s
  `find_next_floor_arc_direct_addressing` and is Java's own choice; it carries
  a `// SENTINEL-OK:` saying so.)
- *Sentinels that are not `-1`.* `0` for "no such block", `i64::MIN`,
  `u32::MAX` -- none are detected. Declare them by hand.
- **Method-syntax call sites are not checked at all** -- not merely
  cross-crate ones. Calls are matched as bare `name(` or
  `<declaring module>::name(`, so anything reached through a receiver
  (`cursor.doc_id()`, `counts.specific_value(..)`) is invisible, *including in
  the declaring file*. Measured at c41: **6 call sites checked, ~21 unchecked**
  — every checked one is a free function in `fst.rs`/`blocktree.rs`, and
  `find_best_entry_point` has a `// SENTINEL:` declaration with zero enforced
  call sites. Matching bare method names crate-wide produces more noise than
  signal (`doc_id` alone collides with `doc_score_encoder::doc_id`), so this
  half of the rule is a **declaration** gate, and the per-call-site audit for a
  method-syntax sentinel is still by hand.
- *A sentinel laundered through a wrapper.* If `a()` returns `-1` and `b()`
  returns `a()`'s value unchanged, only `b`'s own body is inspected.

## codec-suffix-literal

**Rule.** The per-field codec suffix is derived by
`index_writer::per_field_codec_suffix`, never spelled out. c14 shipped a
hardcoded `"Lucene90_0"` (its F-12).

**What the check does.** A string literal matching `LuceneNN_N` in non-test
code outside `index_writer.rs` fails.

**Blind spot.** A suffix assembled at runtime (`format!("{format}_{n}")`) is
indistinguishable from the sanctioned derivation and is not flagged.

## blocktree-infallible

**Rule.** Modules that consume `blocktree` use `try_seek_exact`/`try_next`/
`try_seek_ceil`/`try_current`, which surface a corrupt `.tim` block as an error
instead of degrading it to "no such term"/end-of-terms.

c39 completed this migration by hand -- marking the four infallible spellings
`#[deprecated]` and rebuilding -- and `blocktree.rs`'s method docs describe the
rule, but nothing ran it. Zero production call sites remain; the rule is a
regression guard, which is the only kind of gate that can be green on the day
it lands and still be worth having.

**Blind spot.** Scoped to files that name `blocktree`, because `fst.rs` has
same-named methods of its own. A wrapper type re-exporting the infallible
lookups from a module that never names `blocktree` is invisible. And the rule
checks `seek_exact`/`seek_ceil`/`current` but **not `next`**: `next` is
`Iterator`'s method name and matching it would fire on every iterator in the
workspace. `try_next`'s migration is therefore unguarded.

## doc-values-per-doc

**Rule.** `doc_values::numeric_value`/`binary_value` re-derive a column's
addressing from its entry on every call. `NumericReader`/`BinaryReader` derive
it once and are the sanctioned multi-lookup API. Calling the free function once
per document has already shipped twice (b13's
`soft_deletes::effective_live_docs`, c14's column merge).

**What the check does.** A call whose *ancestor chain* inside its enclosing
`fn` contains a `for`/`while` header or an iterator adaptor is a per-document
call. The ten that exist today are a **burn-down list** keyed by
`(file, enclosing fn)` in `DV_LOOP_BURNDOWN` -- the same shape as
`docs/arithmetic-gate.md`'s `TODO(arith-audit)` markers, for the same reason:
the debt has to be visible and it has to be able only to shrink. A new site
fails the gate; a migrated one fails it too, asking for the count to come down
in the same change.

Current burn-down (2 sites, 2 functions):

| file | fn | sites |
|---|---|---|
| `lucene-search/src/doc_value_query.rs` | `search_numeric_range_with_skip_index` | 1 |
| `lucene-search/src/doc_value_query.rs` | `sort_by_numeric_doc_value` | 1 |

**Blind spots.** A per-document call hidden behind a helper the loop calls is
not seen -- the ancestor walk stops at the `fn` boundary. Indentation is the
nesting signal, so a `rustfmt`-illegal layout would confuse it (`cargo fmt
--check` runs first in the gate, which is what makes this safe).

**Why not `clippy::disallowed_methods`.** It fires on every call, including the
single-document lookups that are the API's whole point, and on all 66 sites in
test code. That is 60-plus `#[allow]`s whose proofs say nothing -- the failure
mode `docs/arithmetic-gate.md` names for a lint adopted too widely.

## parity ::item

Ledger rows (`docs/parity/*.md`) carry a Rust column like
``lucene-codecs/src/norms.rs::write_fields``. `check-parity.py` validated the
file path and **deliberately not** the `::item` suffix -- which is how c37's
Tier-2 review found `parity.md` describing two *deleted* functions in the
present tense. Since c41 the suffix is validated: every identifier a row names
must be defined (or re-exported) in the file the row points at. Two rows were
wrong when the check first ran.

**Blind spots.** Textual, not resolved: a name that exists somewhere in the
file satisfies it, and the check says nothing about whether the row's *prose*
is still true. Identifiers named in the status column are not checked at all.

The Status column's backticked `scripts/..` and `tools/..` paths (generators
and verifiers cited as evidence) are checked too, since the M11 part 2 review
found the Snowball rows citing `tools/snowball_utf16_tables.py`, which never
existed: `scripts/` resolves against the repository, `tools/` against the
repository or a crate the row's Rust column names (`crates/<crate>/tools/`).
**Seen to fail** on that row: `docs/parity/analysis-common.md:18: tool or
script does not exist: tools/snowball_utf16_tables.py`. Blind to a path
outside those two directories, one not in backticks, or one that exists but
no longer does what the row says.

## parity bench-clause

**Rule.** In a `docs/parity/*.md` row whose status starts `**ported**`, if the
Rust column names an item of a `lucene-analysis-<module>` crate (M12's
language modules, one crate per Lucene module) that a source under
`benchmarks/rust-runner/src` imports with `use lucene_analysis_<module>::..`,
the status carries a `Bench` clause -- the ratio against Lucene, or `Bench:
see` the row that holds it. The M12 part 2 review found the Nori rows silent
about an `analysis_language_modules` bench that existed and had been run; the ratios were
only in a commit message.

**Seen to fail** on that tree, before the rows were written: `docs/parity/analysis-lang-modules.md:21:
a bench case drives DecompoundMode, KoreanTokenizer, but this **ported** row
has no Bench clause`, the same for `KoreanAnalyzer` (:23) and
`JapaneseAnalyzer` (:20), and for the Commons Codec rows whose `Encoder`,
`NameType`, `RuleType` and `PhoneticEngine` the phonetic cases drive (:9,
:10). Its first version read the status up to the first `|`, which a
backticked regex in the phonetic filters' row contains, and so also flagged
that row although it had its clause: the status is now the rest of the row.

**Blind spots.** It checks that a clause exists, not that its numbers are
current or were measured as stated. It keys on what the runner imports, so a
case that reaches a port through an item no row names (a constructor
re-exported elsewhere, a type built by a helper) leaves the rows silent.
Ledger-wide, the same rule flags 95 rows of other crates whose items a
bench imports only to set up its input (`Directory`, `IndexWriter`,
`BooleanQuery`, ...), so it is scoped to the language modules; the other
areas' bench ratios are still a review item.

## parity-layout

**Rule.** The parity ledger is `docs/parity.md` (an index) plus one table per
area in `docs/parity/`. `check-parity.py` fails when the index does not link
an area file or states its row count wrongly; when any relative Markdown link
in the ledger points at a file that does not exist; when a table row is over
2,000 characters, a file over 80 KB or the whole ledger over 550 KB; and when
one `## ` heading appears in two files.

The ledger was one 1.25 MB file whose largest row was 39,508 characters: every
batch appended its own history (dates, "previously", test counts, superseded
gaps) to the row it touched, so the row's current state had to be dug out of
the last of several contradicting paragraphs. Splitting it removed the
history; the budgets keep it from growing back, and the index checks keep the
split navigable (an orphaned file is a file nobody finds).

Seen to fail, then reverted: an unlinked `docs/parity/orphan.md` ("the index
does not link"); `[Index](../parity-old.md)` in `store.md` ("link target does
not exist"); a 2,275-character grouping row ("over the 2000 budget"); 85 KB of
padding in `store.md` (file and ledger budgets); `## Supported` in two files
("appears in several files"); an extra grouping row ("the area table says ...
has 11 rows, it has 12").

**Blind spots.** Size is a proxy: a row can carry history in 1,900 characters,
and only review catches a "previously" or a superseded gap that the next
sentence contradicts. Nothing checks that a row sits in the right area file,
that its prose is still true, or that a link's target still says what the
link claims. Links with an absolute URL or only an anchor are not checked.

## port-inventory

`scripts/check-port-inventory.py`, over `docs/inventory/lucene-core.tsv`:
every top-level class of Lucene 10.5.0's `lucene-core` jar (1,196, the
Java 21 multi-release variants included), one status each -- `ported` with a
Rust file and symbol, `partial` with the milestone that closes its gap,
`not-needed` with a reason, `todo:M<n>`/`deferred:M<n>`. `parity.md` records
what someone chose to write down; this records what nobody did, which is what
"fully ported" has to be measured against. `--milestone M7` lists what M7
still owes; `--summary` counts by status and package.

**Seen to fail**: a deleted row (`index/IndexWriter: in the jar, not in
lucene-core.tsv`), a `ported` row naming a symbol its file lacks, and a
`partial` row without its milestone tag.

**`not-supported`** (M12 T12.6): a class refused by design (Thai, collation)
names its refusal's location, checked as for `ported`, or `--` when no Rust
type exists, then ` -- ` and why. Seen to fail: a row naming a symbol its
file lacks, and a row without ` -- <why>`. It cannot judge the reason.

**`--module spatial-extras`** (M9 T9.5, `docs/inventory/lucene-spatial-extras.tsv`,
the 65 top-level classes of `lucene-spatial-extras`) was seen to fail the
same three ways before it joined `gate.sh` and CI: a deleted row
(`spatial/vector/PointVectorStrategy: in the jar, not in
lucene-spatial-extras.tsv`), a renamed symbol (`... spatial4j.rs has no
`Geo3dBinaryCodecX``), and an extra row (`spatial/Bogus: in
lucene-spatial-extras.tsv, not in the jar`); `--milestone M9` lists what T9.5
still owes. It cannot see the third-party code the module is built on
(Spatial4j, S2): those subsets are not Lucene classes, so `docs/parity.md`
records them, and their correctness rests on `spatial4j_fixtures.rs` alone.

**`--module join`, `--module grouping`, `--module queries`** (M10 T10.0,
`docs/inventory/lucene-{join,grouping,queries}.tsv`: the 29, 30 and 157
top-level classes of those jars) were each seen to fail before they joined
`gate.sh` and CI: a deleted row (`search/join/BitSetProducer: in the jar, not
in lucene-join.tsv`, `search/grouping/AllGroupHeadsCollectorManager: ...`,
`queries/CommonTermsQuery: ...`), an extra row (`search/Bogus: in
lucene-<module>.tsv, not in the jar`, all three), a renamed symbol
(`queries/spans/SpanScorer: crates/lucene-search/src/exec/span.rs has no
`span_doc_scoresX``) and, with `$JARS`, `$HOME` and the proxy pointing
nowhere, `no lucene-join jar (...); --require-jar makes that a failure`.
Every class M10 has not ported yet is `todo:M10`, so `--milestone M10` lists
what the milestone still owes. The `queries` rows marked `ported` are the span
queries M2/M7 ported as algorithms rather than classes (`SpanTermQuery`,
`SpanNearQuery`, `SpanOrQuery` and the iterators under them); the gate checks
that the cited function exists, not that it covers the whole Java class.

**`--module analysis-common`** (M11 T11.0,
`docs/inventory/lucene-analysis-common.tsv`: the 498 top-level classes of
`lucene-analysis-common`, the 33 `org/tartarus/snowball/` classes of the
Snowball runtime and its generated stemmers included -- the jar ships them, so
the checker now reads classes outside `org/apache/lucene/` too and keeps their
full path) was seen to fail before it joined `gate.sh` and CI: a deleted row
(`analysis/core/WhitespaceTokenizer: in the jar, not in
lucene-analysis-common.tsv`), a deleted Snowball row
(`org/tartarus/snowball/Among: ...`), an extra row (`analysis/Bogus: in
lucene-analysis-common.tsv, not in the jar`), a renamed symbol
(`keyword_tokenizer.rs has no `KeywordTokenizerX``) and a missing jar. Every
class M11 has not ported is `todo:M11` tagged with its task (T11.2 JFlex,
T11.3 Snowball, T11.4 Hunspell, T11.5 synonyms, T11.6 per package, T11.7
factories), so `--milestone M11` lists what the milestone still owes.

**`--module analysis-<m>`** (M12: `icu`, `kuromoji`, `nori`, `smartcn`,
`stempel`, `morfologik`, `phonetic`, `opennlp`; 178 classes in
`docs/inventory/lucene-analysis-<m>.tsv`). Stempel's jar ships the Egothor
stemmer under `org/egothor/stemmer/`, which the checker now reads beside
`org/tartarus/` (keeping the full path). Seen to fail before joining `gate.sh`
and CI: a deleted Egothor row (`org/egothor/stemmer/Trie: in the jar, not in
lucene-analysis-stempel.tsv` -- invisible before the prefix was added), an
extra row (`org/egothor/Bogus: in lucene-analysis-phonetic.tsv, not in the
jar`) and a missing jar (`no lucene-analysis-nori jar ...`). It does not see
the third-party libraries the modules are built on (Commons Codec,
Morfologik's FSA, ICU4J, OpenNLP): their ported subsets are recorded in
`docs/parity/analysis-lang-modules.md` only.

**Blind spots.** It checks that a cited symbol *exists*, not that it does
what the Java class does -- the classification is a judgement, made per class
against the Java source and recorded in the row, and a wrong `ported` passes.
It covers `lucene-core` only; other modules get their own file as their
milestones start. Without a jar (offline, no Gradle cache) the membership
check is skipped and says so; the per-row checks still run.

**`--require-jar`** (T9.4 review): `gate.sh` and CI pass it, so a jar that
cannot be found fails the check instead of reporting "ok" over a membership
check that never ran. Before it, the script also ignored `$JARS` (it
hard-coded `fixtures/.jars`), so inside the container -- jars baked into
`/opt/lucene-jars`, no network -- every module's membership check was
silently skipped. **Seen to fail**: with `$JARS` pointing nowhere, no Gradle
cache and the proxy unreachable, `no lucene-spatial3d jar (looked in $JARS
or fixtures/.jars, the Gradle cache and Maven Central); --require-jar makes
that a failure`; with `$JARS` holding only the spatial3d jar (no cache, no
network) and a row deleted, `spatial3d/geom/GeoWorld: in the jar, not in
lucene-spatial3d.tsv` -- the old script would have skipped that. It cannot
tell a *wrong* jar from the right one: whatever `lucene_resolve_jar` returns
for `<module>-10.5.0.jar` is trusted, so a corrupt or substituted jar file
under that name passes as long as it opens as a zip.

## block integrity (M10 T10.1)

**`VerifyJoin`** (`scripts/verify-write-path.sh`, `write_block_join_fixture`):
real Lucene runs `CheckIndex` and `CheckJoinIndex` over two Rust-written block
indexes (one index-sorted), finds every live block through the join queries,
appends with its own `IndexWriter` and force-merges. **Seen to fail** with the
flush's parent-key wrap (`key_of_parent` in `sort_buffer`) removed: `CheckJoinIndex:
Parent doc 31 of segment _cz ... is live but has a deleted child document 30`.
Lucene's own `CheckIndex` passed that index: `testSort` walks only the
parents, so a shredded block is invisible to it -- which is why the verifier
does not stop at `CheckIndex`.

**`block_join_merge_stress.rs`** (24 seeded streams under a merge-happy
policy, then `check_join_index` and every block read back): **seen to fail**
with the merge's parent-key wrap removed (`seed 100 sorted=true: Parent doc
111 of segment _4v is live but has a deleted child document 96`). Blind spot,
shared with `op-stream-fuzz.sh`'s block lines: a block kept contiguous but
reordered *within* itself would pass the join checks; the stress test's
in-order child ids are what catch that.

## block-guard

`check-port-invariants.py --only=block-guard`. Java's
`DocumentsWriterPerThread.updateDocuments` refuses a block (two or more
documents) in a sorted index without a parent field before it buffers
anything. The T10.1 review found two writer paths (the native
`add_documents_with_delete` and the concurrent writer's `add_entries`) that
buffered such a block, after which every flush failed in `sort_buffer` and the
good documents could only be dropped by a rollback. The rule: in
`crates/lucene-index/src`, outside tests, every fn that sets
`pending_has_blocks = true` or `dwpt.has_blocks = true` must call
`check_block(` on an earlier line of the same fn (brace-counted spans, as the
other rules). **Seen to fail** with the guard removed from `add_entries`:
`concurrent_writer.rs:843: `add_entries` marks its buffer as holding document
blocks without calling `check_block(..)` first`. Blind to: a call whose
`Result` is discarded (`let _ =`), a guard on a sibling branch, and a flag set
through any other name (a helper taking `&mut bool`).

## alloc-from-doc

`check-port-invariants.py --only=alloc-from-doc`. The M10 T10.3-T10.4 review
found `reader::segment::SparseDocs::new` sizing its bit words and rank table
from the **last decoded document** of a sparse field's `IndexedDISI` instead
of the segment's `maxDoc`: eight corrupt bytes (a SPARSE block numbered
`0x7FFF`) named document `0x7FFF_FFFE` in a ten-document segment, and the
reader cached a ~400 MB allocation for its life -- or, when the allocation
failed, aborted the process and the JVM with it. The fix sizes from `max_doc`
and refuses a document at or past it, or out of order, as it decodes
(`indexed_disi::decode_doc_ids_below`). The rule: outside tests, in any fn, an
allocation size must not mention a name bound (directly or through other
`let`s of the same fn) from a `*doc*` list's `.last()`/`.first()`/`.max()`,
unless the size expression names `max_doc` or an `// ALLOC:` comment within
the six lines above states the bound that makes it sound
(`lucene_util::doc_id_sort`'s radix histogram carries the one such proof).
**Seen to fail** on the unfixed `SparseDocs::new`:
`crates/lucene-search/src/reader/segment.rs:64: `new` sizes an allocation from
a decoded document id (`end.div_ceil(64)`)` and, through `words`, line 70's
`Vec::with_capacity(words.len())`. Blind to: a document id that reaches the
size through a struct field, a parameter or a helper fn; a list not named
`*doc*`; and a `max_doc` in the size that does not bound it (`max_doc.max(n)`).

## toplevel-whole-reader

`check-port-invariants.py --only=toplevel-whole-reader`. The M10 T10.5 review
found `exec/function.rs`'s `context()` and `rewritten()` falling back to
`TopLevel::single(*ctx)` -- the segment being scored as the whole index --
whenever the leaf had no statistics pass, and the sorted, counted, aggregated
and `terminate_after` entry points ran that pass only when they scored. A
`scale`, `docfreq`, `idf`, `maxdoc`, `numdocs`, `joindf` or
`IndexReaderFunctions` source then read one segment's statistics: wrong hits
on any multi-segment index, with nothing to say so. Every entry point now
prepares the query's function queries over all its segments
(`multi_segment::unscored_preparation`, or the full statistics when it
scores), and a leaf reached unprepared is an `IllegalState` error. The rule:
outside tests, no `TopLevel::single(` anywhere, and no `TopLevel { .. }`
literal outside `function/mod.rs` (where `prepare_functions` and
`TopLevel::of_searcher` build it from every segment). **Seen to fail** on the
unfixed `exec/function.rs`: `crates/lucene-search/src/exec/function.rs:47:
`TopLevel::single(` builds a function query's top-level reader from one
segment.` (and line 64), and on a probe `TopLevel { leaves: vec![c] }` in
`exec/function.rs`: `a `TopLevel` built outside `function/mod.rs``. Blind
to: a `TopLevel` built inside `function/mod.rs` from fewer segments than the
search covers (a slice of the segments passed to `prepare_functions`); an
entry point that hands its leaves a `GlobalStats` prepared for a different
query (the leaf then errors, it does not read wrong statistics); and a
function query reached through a path that builds leaf contexts without a
statistics pass -- that is a runtime error, not a gate failure.

## occur-guard

`check-port-invariants.py --only=occur-guard`. The M10 T10.6 review found
`BooleanQuery::rewrite`'s rule 6 flattening a nested disjunction out of
`should` on `inner.must.is_empty() && inner.must_not.is_empty()`. Java's
`isPureDisjunction()` is "every clause is `SHOULD`": the guard named three of
the four occurs, so `[(body:a #body:b), body:c]` flattened to `[body:a,
body:c]` and dropped `#body:b`. `FILTER` arrived in this port after the other
three, and a guard written before it compiles unchanged after it. The fix is
`BooleanQuery::is_pure_disjunction`, Java's predicate by name. The rule:
outside tests, a condition -- the code between two of `{`, `}`, `;`, `=>` --
that tests `R.must.is_empty()` and `R.must_not.is_empty()` on one receiver
`R` (`inner.`, `self.`, or none for locals) also names `R.filter`. Five such
conditions exist today, all naming it. **Seen to fail** on the unfixed guard:
`crates/lucene-search/src/query.rs:1275: a guard tests `inner.must` and
`inner.must_not` but not `inner.filter``, and on `is_pure_disjunction` with
its `filter` line deleted. Blind to: a guard whose tests are split across
statements, `let`s or helper fns; one testing `should` or `filter` without
`must` and `must_not` (a three-occur test of another shape); `len()` or
iterator tests instead of `is_empty()`; and a `filter` that is named but
handled wrongly -- the rule proves the fourth occur was *thought about*, not
that the answer is right.

## table-fixed-len

`check-port-invariants.py --only=table-fixed-len`. The M11 part 1 review
found `cjk::KANA_COMBINE_HALF_VOICED` typed `&[u8]` with 86 entries where
Java's `byte[]` has 88: `combine` indexes it by `prev - 0x30A6` for `prev`
up to U+30FD, so `ーﾟ` panicked in `CJKWidthFilter`, `CJKWidthCharFilter`
and `CJKAnalyzer` (Java: `30fc 309a`). A slice type accepts any length; an
array type makes the compiler count. The rule: outside tests, no `static` or
`const` in `crates/lucene-analysis/src` is a slice literal (`: &[..] = &[`,
`: &'static [..] = &[`). Indexed tables spell `N` from the range Java
indexes them by (`[u8; 0x30FD - 0x30A6 + 1]`), so the count is checked
against Java's arithmetic, not against the transcription. A reference to an
array (`&'static [T; N] = &[`, the Snowball compiler's tables) is an array
type: the rule looks for a `;` at the outer bracket's depth, so `[[u8; 4]]`
stays a slice. **Seen to fail** on
the original `&[u8]` declaration (`crates/lucene-analysis/src/cjk/mod.rs:284:
table `KANA_COMBINE_HALF_VOICED` is a slice literal`) and on
`PROPER_NOUNS: &'static [&str]`, and on the generated Snowball `STEMMERS:
&[(&str, fn(..) -> bool)]` while passing its `&'static [Among<Context>; N]`
tables; with the array type, the 86-entry
transcription is `error[E0308]: mismatched types`. Blind to: an `N` copied
from the short transcription rather than derived (only list tables do this,
and every one was counted against the Java source or resource when the rule
landed); a table built at runtime; a dropped or reordered entry in a list
nothing indexes by position (a stop list); other crates.

## alloc-from-parse

`check-port-invariants.py --only=alloc-from-parse`. The M11 part 2 review
found Hunspell's `AF` and `AM` parsers (`hunspell/dictionary.rs`) pre-sizing
their alias tables as `vec![Vec::new(); count.max(0) as usize]` with `count`
read off the `.aff` header: `AF 2000000000` asked for 48 GB and aborted the
process (Java's `new String[count]` throws `OutOfMemoryError`, which no caller
catches either). A count a text format announces is a promise about lines
still to come: the port reserves at most 1,024 slots (`Aliases::new`) and
grows as the lines arrive, refusing a line past the count as Java does. The
rule: outside tests, in any fn, an allocation size must not mention a name
bound (directly or through other `let`s of the same fn) from `parse_int(`,
`parse_num(`, `.parse::<..>()` or `.parse()`, nor contain such a call, unless
the size names `min(` or an `// ALLOC:` comment within the six lines above
states the bound. **Seen to fail** on the unfixed parsers:
`crates/lucene-analysis/src/hunspell/dictionary.rs:1400: `parse_alias` sizes
an allocation from a count parsed out of its input (`count.max(0) as
usize`)` and the same at line 1435 for `parse_morph_alias`. Blind to: a count
that reaches the size through a struct field, a parameter or another fn
(`Aliases::new(count)` is checked only because it caps with `min(`); counts
decoded from binary (`read_vint`, which the arithmetic gate and
`alloc-from-doc` cover in part); a `min(` against a bound that is itself too
large; a loop that pushes once per announced entry without consuming input.

The M11 part 4 review found the abort one step removed: analysis factories
parse `bucketCount`/`maxGramSize` with `getInt` and pass the int to a
constructor that sized `vec![..; bucket_count as usize]` (MinHash: 24 GB
for `hashCount=1000000000`; n-grams: `2 * maxGram + 1024`). In
`crates/lucene-analysis*` a fn's Java-int parameter (`i32`, `i64`, `u32`)
is therefore a source too, and those sizes now go through
`util::configured_vec` (a 1 GiB cap and `try_reserve`: Java's
`OutOfMemoryError` as an error). **Seen to fail** on the unfixed code:
`crates/lucene-analysis/src/minhash/mod.rs:190: `new` sizes an allocation
from a count parsed out of its input or configuration (`bucket_count as
usize`)` and `ngram/mod.rs:101` (`size`). Blind to: a configured int that
arrives as `usize` (or `i16`, `u64`), or through a struct field; sizes
inside `configured_vec` itself, which the cap bounds.

## literal-space-run

`check-port-invariants.py --only=literal-space-run`. A `\`-continued string
literal edited by a script that drops the `\` keeps the next line's
indentation inside the string, and one that writes an escaped newline for it leaves a
literal `\n` before that indentation: an error message no longer Java's.
Review found it in `PhraseWildcardQuery`'s "must be rewritten" message, and
the rule's first run found three more (two `Unsupported` messages in
`lucene-codecs/src/postings.rs`, and `DrillSideways`' "numHits must be > 0"
message together with the test asserting it). The rule: in `crates/*/src`,
a line holding a string literal with a non-space, eight or more spaces and a
non-space, or `\n` and eight or more spaces, fails unless a
`// SPACES-OK: <why>` comment sits on it or within the two lines above (Java's
column layouts in `replicator/nrt/node.rs`; an indented source text in a
`lucene-ffi` test). **Seen to fail** on both shapes, reintroduced in
`exec/extended.rs:255`: `a string literal holding a run of 8+ spaces (or
`\n` then spaces): a lost `\` line continuation?`. Blind to: a run under
eight spaces (a continuation from a shallow indent); a literal spanning
lines (it reads one line at a time, so the run must sit on the line with
the opening quote's part of the literal); `crates/*/tests`, where column
layouts are common; raw strings with `#` delimiters holding a `"`.

## random comparison with Lucene

The fixture tests hold this port to Lucene's answers for queries somebody thought of. These two
scripts reuse their query grammar, analyzer chains and generators with inputs made up from a seed.

- `scripts/query-fuzz.py` makes an index (stacked tokens and holes, keywords, numbers, points,
  vectors, geo points and shapes, blocks of children, facets, deletions, one to five segments, perhaps
  an index sort), lets Lucene write it, and asks
  both engines the same searches: counts, top hits at several thresholds, pages, sorts, groups, facets,
  drill-sideways, joins (block, query-time and by global ordinals), and nearest points and vectors,
  exact and by the graph. This port answers by every path that serves a search, since the
  mistakes found so far were in some of them and not in others. Neither side has a query cache. Graph
  search is judged by its recall, which may fall 0.01 short of Lucene's over the same graph.
- `scripts/analysis-fuzz.py` runs the analysis fixture generators and tests over random lines.

**Seen to fail** within two minutes on each of four mistakes put in together: a join's average 0.1% too
high, a distance sort's metres 0.01 off, a range facet that counts its excluded upper end, and a group
total one too high from the eighth hit.

A failing search is cut down to a few documents and clauses and kept as a folder that `--replay`
takes. A longer hunt is a run with other seeds, bounded by time:
`scripts/query-fuzz.py --seeds 1000..100000 --minutes 8`, or the "Random comparison with Lucene"
workflow. CI runs fixed seeds.

`scripts/query-fuzz-known.tsv` lists the differences found and not fixed yet, and Lucene's own
mistakes (`lucene-`), as patterns over cut-down cases. They do not fail a run unless it is
`--strict`. The patterns are wide, so a listed family is blind to a second mistake in it: a fix
takes its line out in the same change, and runs with `--strict`.

## write-path verifiers of the geo modules (M9)

`scripts/verify-write-path.sh` runs a Java verifier over an index this
port's `IndexWriter` wrote; for the geo modules each verifier answers every
recorded question over the Rust index and over Lucene's own (the committed
fixture), in one JVM, and requires the answers equal.

**`VerifySpatialExtras`** (T9.5, `write_spatial_strategies_fixture`): seen to
fail with the prefix-tree strategies' token streams dropping every legacy
leaf cell (`term.last() == Some(&b'+')`, skipped in `field_of`):
`differs: q rgh Contains g:ENVELOPE(175.31..., -152.41..., ...)  lucene's
index: C 9 ...  rust's index: C 0`. **`VerifyGeo3D`** (T9.4) was seen to
fail the same way in T9.5: with `Geo3DPoint.encode_dimension` halving every
encoded value divisible by three, `differs: dist p 9.27 179.90 5240816.28 --
lucene's index: C 878 ...  rust's index: C 568 ...`.

**Blind spots, observed.** A field written wrongly in a way no recorded
answer reflects passes. Measured: `encode_dimension` adding one unit to every
encoded value divisible by 97 left all 260 of `VerifyGeo3D`'s answers equal --
while `every_geo3d_point_is_indexed_as_lucene_indexes_it` failed on it. The
byte-level Rust tests (`every_geo3d_point_is_indexed_as_lucene_indexes_it`,
`every_spatial_strategy_makes_the_fields_lucene_makes`) are what pin the
encoding; the verifiers pin that Lucene reads the result and answers alike.

## preflight

`scripts/preflight.sh` is not a correctness gate; it keeps the other gates from
starting on a machine that cannot finish them. Two failures motivated it: Docker
Desktop's engine stopped answering (every `docker run` then hung, and the agents
waiting on it waited for ever), and the drive filled -- Docker's virtual disk
(`docker_data.vhdx`) only grows and had reached 696 GB of a 931 GB drive, so
`C:` had 1.5 GB free, rustc died with SIGBUS mid-build and the engine went down
with it.

`docker-test.sh` runs `preflight.sh host` before every container, and
`preflight.sh container` first inside every container (`gate.sh` runs it
itself). The container check once ran only in the gate, and coverage, fixture
and bench runs between gates grew the volume to 146 GB. It deletes only build output that
regenerates: Docker's *build cache* above `BUILD_CACHE_MAX_GB` (pruned down to
`BUILD_CACHE_KEEP_GB`; `DOCKER_AUTO_PRUNE=0` only warns) and cargo `incremental`
directories above `INCREMENTAL_MAX_MB`, and, once the target volume passes
`TARGET_MAX_GB` (160: one debug build of the workspace is about 75 GB and one coverage build about 60 GB, so a lower cap deleted `llvm-cov-target` on every run once the trim ran before each container), every superseded build of an artifact in a `deps` directory (what `cargo sweep`
does), then `llvm-cov-target` if that was not enough. That last rule exists
because the volume was found at 151 GB, 123 GB of it instrumented test binaries
rebuilt under new hashes and never deleted; the trim took it to 14 GB. It never
touches images, volumes or containers. `PREFLIGHT=0` skips it (CI runners are
disposable VMs).

The target trim was run for real on the 151 GB volume, not on a stub.

Each checkout uses its own `lucene-rust-target-<path-hash>` volume. All
checkouts appear at `/work` inside the container, so sharing one target volume
can make Cargo reuse another worktree's artifact when an older source mtime
appears unchanged. A linked-worktree build encountered exactly this: its
source exported `IntsRefFstEnum`, but Cargo reused a codec artifact lacking
that export. The registry remains shared; the target cache name is printed
at startup and supplied to the container's disk-space diagnostic. The 160 GB
target trim applies per checkout; host free-space checks cover the shared
Docker disk.

Isolation was exercised through the official runner in two real checkouts:
the root used `lucene-rust-target-39807d234921` and the linked worker used
`lucene-rust-target-ba9fa96c55e7`. A marker written under the root's
`CARGO_TARGET_DIR` was absent in the worker, then remained intact when the
root reopened its cache; the marker was removed. This tests distinct storage,
not Cargo's incremental invalidation within one checkout. It cannot detect a
path-hash collision, aliases of the same checkout receiving separate caches,
or stale artifacts caused by source timestamps inside one cache.

Seen to fail, each by forcing its input: an unreachable `DOCKER_HOST` (fails in
the timeout, not a hang), `MIN_FREE_GB`/`MIN_REPO_FREE_GB` above the real free
space, `DOCKER_VHDX_MAX_GB=0` (refuses only with `VHDX_HARD_FREE_GB` above the real free space, else warns: a 306 GB disk on a drive with 398 GB free once blocked every run for a compaction only the user can schedule), and a stub `docker` reporting a 57 GB build cache
(pruned to the keep size; with `DOCKER_AUTO_PRUNE=0`, not pruned) and an
over-cap `incremental` directory (cleared; one under the cap is kept).

Blind to: a drive that fills *during* a run, since it checks the start and not
the trend; another project using the same engine's disk between two checks; and
the virtual disk's high-water mark when the engine is stopped (the file is
measured, not the data inside it). Thresholds are ceilings chosen for a 931 GB
drive; lower the ceilings, do not set `PREFLIGHT=0`, on a smaller one.

### One job at a time

`docker-test.sh` also serialises its containers across every checkout and
session on the machine. Two concurrent runs for one checkout share its target
volume, where cargo can corrupt its own state, and each may take 16 GiB, which can
exhaust the WSL2 VM -- and parallel agent sessions made "check `docker ps`
first" a rule nobody could follow reliably. The lock is a directory under
`$HOME` (`mkdir` is atomic; Git Bash has no `flock`) holding an `owner` line,
removed by an EXIT trap. A holder killed without its trap leaves it behind: it
is reclaimed once older than `DOCKER_LOCK_STALE_S` (300), no
`lucene-rust-test` container runs, *and* its holder is gone: the owner line's
pid fails `kill -0` (MSYS pids are machine-wide, so one Git Bash sees another
session's shell), or, for an owner line without a pid, the engine answers. The
holder check exists because "no container runs" is trivially true with the
engine stopped: during a vhdx compaction that held the lock, a queued gate
reclaimed it and started. After taking the lock, the script also waits
for any running `lucene-rust-test` container, which covers a checkout whose
script predates the lock. Waiters that judge one dead lock stale at the same
moment each `rm -rf` it and `mkdir` their own, a later one deleting an earlier
one's fresh lock, and all then see no container: after a session restart four
runs started in the same second. So a reclaim removes the lock only if its
owner line is still the one judged stale, and a new holder writes a nonce into
the owner line, waits 3 s, and keeps the lock only if the nonce is still there.

Seen to work (and so to fail the second job's start): a run on a hand-made
fresh lock printed "waiting", reclaimed it past `DOCKER_LOCK_STALE_S=20`, ran,
and left no lock; a second run on the same lock as a `sleep 30` run waited 33 s;
a run on a *different* lock waited 34 s for the other's container; a run on a
lock 649 s old, past `DOCKER_LOCK_STALE_S=5`, whose owner pid was a live
`sleep 45` waited until the sleep exited and only then reclaimed it (the
previous rule reclaimed it at once). Six runs started together on a
planted stale lock, through a fake `docker` that logs each run's start and
end: the previous script ran five, two at once; this one runs all six, one at
a time.

Blind to: a container started by a bare `docker run` with a different image
(the container check matches the `lucene-rust-test` image name); a stale lock
whose holder's container is still running under another name; jobs of
other projects on the same engine; and a holder whose pid was reused by an
unrelated process (the lock then waits until that process exits). It serialises, it does not schedule -- a
waiting gate waits the whole of the running one.

## rustdoc

`rustdoc::broken_intra_doc_links` and its neighbours are warn-by-default and
reported by none of `cargo fmt`, `clippy`, `test` or `llvm-cov`. c4 shipped a
broken link through a fully green gate; c22 recorded the pass as "blocked on
pre-existing broken links" and it stayed recorded for four batches.

The gate runs:

```
RUSTDOCFLAGS="-D warnings -A rustdoc::private_intra_doc_links" \
  cargo doc --workspace --no-deps --document-private-items
```

`--document-private-items` is deliberate: this port's wire-format knowledge
lives in the doc comments of private decoders, and a link that only breaks
there is still a broken link.

`private_intra_doc_links` is **allowed**, with a count: 166 sites, essentially
all of them a public module doc pointing at the private helper that implements
what it is describing. That is the documentation working. Denying it would mean
deleting 166 useful links to satisfy a lint about rendered HTML.

**A rustdoc trap worth knowing.** An outer `///` doc on a `mod` declaration
makes rustdoc resolve *the whole merged doc* -- including the module file's own
`//!` lines -- in the **crate-root** scope, so every link the module writes to
its own items silently breaks and the diagnostic carries no file or line.
`lucene-codecs`'s `direct_reader`, `for_util` and `lz4` had this; the fix is to
keep the rationale in the module's own `//!` header, and `lib.rs` now says so.

**Reaching for a link rather than backticks.** An intra-doc link to a *private*
item in another module of the same crate does not resolve, even under
`--document-private-items` -- rustdoc reports "no item named X in module Y".
The temptation is to demote the link to plain backticks, which makes the gate
green by removing the thing it checks. Prefer widening the item to
`pub(crate)`: the link then resolves, a later rename breaks the build, and the
only cost is a `private_intra_doc_links` warning this gate already allows. c41
did that for `postings::LEVEL1_FACTOR`, `collector::rank_order`,
`multi_segment::global_term_stats` and `merge::merge_points`.

**Blind spots.** This is the big one: **rustdoc only checks symbols inside
`[...]`.** A symbol named in plain backticks -- which is most of them in this
tree, and all of them in `.md` files -- is invisible to it. That gap is what
the `parity ::item` rule covers for `docs/parity.md`, and what nothing covers
for prose in Rust comments. When a diff removes a `fn` or a
`struct`, grep `crates/` and `docs/parity.md` for its name by hand.

## release-profile

`cargo test --release -p lucene-search`, in `scripts/gate.sh` and CI's gate
job (x64 and arm64). Every other test step runs a debug build, which is not
what the plugin ships. The optimiser may reorder a floating-point addition,
and nothing preserves a `NaN`'s sign or payload across that: x86 makes
`inf + -inf` the negative default `NaN`, aarch64 the positive one, and with
two `NaN` operands keeps whichever comes first. The metric aggregations' sum
came out `0xfff8...` under `--release` where Java's fixture records
`Double.NaN`, and `metric_aggs_fixtures` failed in release only.

**Seen to fail** on the commit before `f571c71`: `metric_aggs_fixtures`, three
slices of field `d` (`got 38429:fff8000000000000:...`,
`Lucene 38429:7ff8000000000000:...`).

**Blind spots.** Only `lucene-search`: `lucene-codecs`' and `lucene-ffi`'s
tests, which also compare floats bit for bit, still run in debug only, as
does every Java-side check. A difference that needs a CPU other than x64 or
arm64, or a toolchain other than the pinned one, is not reached. The step
adds `lucene-search`'s release build to the gate's time (about 1m40 on a
warm dependency cache).

## coverage-objects

Run `scripts/coverage-repository.sh` for the strict per-file check. It clears
previous raw profiles from the coverage target directory and saves
`workspace.lcov` and a per-file `workspace.csv` under the Cargo target directory.
The CSV lists missed lines and the additional hits each file needs. The gate
counts distinct source line numbers from LCOV DA records. The last three
columns preserve the first trace's LH and LF totals and percentage when
available for a single record. LLVM can count the same line in multiple
functions, so its per-file percentages can differ. The script asks LLVM for build
scripts and test sources too. Each tracked or non-ignored new Rust file must have line counts
and more than 95% of those lines must run. The check uses integer counts
before rounding. Files with no executable lines or no instrumented target
are reported as unmeasured and keep the check red.

For additional targets, pass their LCOV files to the script, or rerun
`python3 scripts/check-rust-coverage.py target/workspace.lcov other.lcov`
without rebuilding. Collect all traces from the same checkout with unchanged
sources. A hit in any trace covers that source line once. LLVM may already
have discarded duplicate function records when exporting an individual trace.
The workspace total and advisory summary in CI remain separate checks.

`scripts/coverage.sh`, which `scripts/gate.sh` and CI's coverage step call in
place of `cargo llvm-cov`: it runs the tests (`cargo llvm-cov --no-report`),
deletes `liblucene_ffi*.so` from `llvm-cov-target/`, then reports (`cargo
llvm-cov report`). cargo-llvm-cov passes every executable file under its
target directory to `llvm-cov` as an `-object`, the cdylib included, though no
test loads it. Each `#[no_mangle]` entry point is in it under the same
unmangled name as the executed copy, and `llvm-cov` keeps the first record it
loads for a name. When that was the cdylib's, the report showed a function
nobody ran: lucene-ffi's `directory.rs` 91.9%, `results.rs` 91.8%,
`results_sorted.rs` 90.7%, `results_scored.rs` 94.8%, `ffm_bridge.rs` 94.2%,
`explain.rs` 94.7%, crate 96.0% -- and 100, 100, 100, 100, 99.9, 96.3 and
98.2% without it.

**Seen to fail**: with `results_sorted.rs`'s two buffer tests un-`#[test]`ed,
`scripts/coverage.sh -p lucene-ffi -- --summary-only` reports it at 88.0%
(from 100%) and CI's per-file filter lists it; reverted. Without the deletion
the same file reads 90.7% with every test in place -- the phantom this removes.

**Blind spots.** First-record-wins also applies between two *executed* copies:
lucene-ffi's unit-test binary and `tests/resource_bounds.rs` (which links the
rlib) carry the functions it calls under different function hashes, and the
report shows whichever `llvm-cov` loads first -- the order is the target
directory's, not sorted. And `llvm-cov`'s per-file *summary* takes, for each
function, its best single copy rather than the union of copies, so a file
whose lines are split between a crate's unit-test build and its
integration-test build is under-reported: `lucene-codecs`'
`backward_codecs/postings.rs` reads 94.5% (20 lines missed) while
`--show-missing-lines`, which is the union, names 5 (98.6%). The gate's
`--fail-under-lines` uses the summary, so it errs low, never high.

---

## vendored-licences

`scripts/check-vendored-licences.py`. **Catches** a directory a
`include_bytes!`/`include_str!` under `crates/*/src` reads from that is not
recorded with its licences; a recorded licence whose text the shipped
`LICENSE` (or `NOTICE`, for the two stop lists Lucene attributes there) does
not hold; a recorded directory nothing embeds any more. **Seen to fail**: on
its first run, over the M12 part 1 tree whose `LICENSE` lacked both texts --
`crates/lucene-analysis-morfologik/src/resources: LICENSE lacks the licence of
morfologik-polish 2.1.9's dictionary (BSD-2-Clause)` and the same for the
Egothor licence; with lucene-ffi's seed directory dropped from `VENDORED`
(`... embedded by crates/lucene-ffi/src/jvm_reader.rs but not in VENDORED`)
and an entry nothing embeds (`... in VENDORED but nothing embeds it any
more`). **Blind to** a directory recorded under the wrong licence, a marker
line another licence also contains, a resource read at run time rather than
embedded, and an include whose path is not a string literal.

## wire-constants

`python3 scripts/check-wire-constants.py`. The plugin and `lucene-ffi` share a
byte protocol whose numbers (query node kinds, aggregation kinds, sort flags,
stored-field types, `FfiStatus` codes, the ABI version) are written once in
Java and once in Rust, tied together only by comments. The check pairs every
integer `static final` under `opensearch-plugin/src/main/java` with the Rust
`const` of the same name (or with the file's prefix: `AGG_`, `SORT_`,
`METRIC_`, `COLLAPSE_`) in the `lucene-ffi` files the Java file names, and
fails on a different value, an ambiguous pairing, or a constant with no
counterpart that `JAVA_ONLY` does not excuse. **Seen to fail** with
`NODE_SYNONYM = 37` planted in `QueryEncoder.java` (`Rust has queries.rs
NODE_SYNONYM = 36`). **Blind to** a wire number written as a bare literal
(`out.write(3)`) rather than a constant, a layout change that keeps every
number (a field added inside a node), and Rust constants Java never mirrors.

## data-packs

The language modules (`kuromoji`, `nori`, `smartcn`, `morfologik`,
`stempel`) read their dictionaries through `lucene_analysis::data_pack`: a
pack directory's copy first, then the one compiled in with the module's
`embedded-data` feature (on by default, so every `--workspace` build has
it). The shipped `-p lucene-ffi` build turns it off. The gate and CI's arm64
job write the packs (`scripts/make-data-packs.sh`) and run the modules' own
tests with `--no-default-features` and `ACCELERATED_PACKS`, so the files a
pack holds are proven to be every file the module reads. **Seen to fail**
with no `ACCELERATED_PACKS` (`data pack kuromoji: kuromoji/character_definition.dat.z
is not in any pack directory`). **Blind to** a resource read by
`include_bytes!` outside `pack.rs` (it stays compiled in, which works, just
larger).

## file-size

`python3 scripts/check-file-size.py` (`--list` prints every file over the limit
and exits 0). Counts the production lines of each `crates/*/src/**.rs` file:
`#[cfg(test)]` items, files opening with `#![cfg(test)]`, any `tests.rs` and the
test framework crate do not count. A file over 3,000 production lines is listed
in the script's `OVER` table with its size and may not grow; a new file over
the limit fails. When a listed file shrinks the check asks for a lower entry,
and for the entry's removal once the file is under the limit. Move a module's
tests to a sibling `tests.rs` (first line `#![cfg(test)]`) rather than keeping
them inline.

## test-targets

`python3 scripts/check-test-targets.py`. A crate's `tests/*.rs` files are
modules of one test binary, `tests/integration.rs` (`autotests = false` in its
`Cargo.toml`), so a workspace test build links about 120 executables instead
of about 600: about 14 GB of debug executables instead of 74 GB. Cargo no
longer finds a new `tests/*.rs` on its own, so the check fails on a file that
is neither listed in `tests/integration.rs` nor its own `[[test]]`, on a
listed file that is missing, and on a file that is both. A file stays its own
`[[test]]` only when it needs its own process: a `#[global_allocator]`, a
reading of the process's RSS or peak, signal handlers, or a process-wide
setting (Painless arena limits, the host Lucene version, ICU break engines).
Helper modules that several files use are declared once in
`tests/integration.rs` and reached with `use crate::<module>;`.

Run one file's tests with `cargo test -p <crate> --test integration -- <file>::`.
Under `cargo test` the files of a crate now share a process, so a test that
sets process-wide state races the other files; under nextest (CI) each test
is still its own process. **Seen to fail** with an unlisted
`crates/lucene-aggs/tests/zz_new.rs`, and with `arena.rs` both a `[[test]]` and
a module. **Blind to** a test that changes process-wide state without saying
so: those show up as a failure under `cargo test` only.

## java-size

`python3 scripts/check-java-size.py` (`--list` prints every entry over a limit and exits 0,
`--write` rewrites the baseline). The Java twin of file-size for
`opensearch-plugin/src/main/java`: a file over 1,000 code lines (blank and comment-only
lines do not count) or a method over 100 lines is listed in
`opensearch-plugin/java-size-baseline.json` with its size and may not grow; a new one over
the limit fails. A listed entry that shrinks must be lowered, and removed once under the
limit. Methods are found by brace matching on the source, so an overloaded name is keyed
`name@2`, `name@3` in file order. **Blind to** a method header the parser reads as a
statement (a lambda-heavy initializer).

## dev-notes

`python3 scripts/check-dev-notes.py` (`--list` prints hits and exits 0).
Code comments say what the code does; milestone and task ids (`M12`,
`T12.4`), sweep batch names, links into process documents,
PR or task numbers and ledger references belong in git history and `docs/`.
The check reads comment lines only, in tracked `.rs`, `.java`, `.py`, `.sh`,
`.gradle`, `.toml` and `.yml` files outside `docs/`. **Seen to fail** with
`// Added in M12 for T12.4.` appended to `numeric_utils.rs`. **Blind to**
history written in prose ("this used to ...", "the review found ..."), notes
inside string literals, and file names.

## Running them

All of them are in `scripts/gate.sh` and therefore in
`scripts/docker-test.sh gate`, `.githooks/pre-commit` and CI. Individually:

```
python3 scripts/check-port-invariants.py --verbose      # counts per rule
python3 scripts/check-port-invariants.py --only=sentinel-callers
python3 scripts/check-parity.py
RUSTDOCFLAGS="-D warnings -A rustdoc::private_intra_doc_links" \
  cargo doc --workspace --no-deps --document-private-items
```

## crate-layers

`python3 scripts/check-port-invariants.py --only=crate-layers` reads Cargo metadata offline.
The check uses package names after resolving aliases and includes optional, build and
target-specific dependencies. Each new workspace crate needs a layer in
`scripts/crate_layers.py`. The four existing feature compositions are explicit directional
exceptions. The test framework can only be a development dependency.

The engine owns SQL table and analyzer decoding under its optional `sql` feature.
The FFI crate enables it and handles raw buffers, reader lifetime, caching and exported calls.
`ModelFeatures` groups the Java settings, actions, REST handlers and system indices whose
ownership depends on the installed k-NN and ML plugins.

## test-framework-dev-only

`check-port-invariants.py --only=test-framework-dev-only`. `lucene-test-framework`
(M14.h) is test infrastructure: a normal or build edge to it would link it, and
the `test-support` items of `lucene-util` it enables, into the library
`lucene-ffi` ships. The rule reads every dependency key in the root manifest
and each `crates/*/Cargo.toml` under the section it sits in, and fails unless
that section is a `dev-dependencies` one (`[target.'..'.dev-dependencies]`
included). **Seen to fail** on all three shapes, planted in
`crates/lucene-util/Cargo.toml`: a `[build-dependencies]` key, a
`[dependencies.lucene-test-framework]` table (`lucene-test-framework under
[dependencies]: it is a dev-dependency only`), and passed a
`[target.x.dev-dependencies]` one. Blind to: a renamed edge (`tf = { package =
"lucene-test-framework" }`); manifests outside `crates/` (the out-of-workspace
benchmark runner). And not a property of the graph: `cargo build --workspace`
compiles the test framework as a member, so its `test-support` feature on
`lucene-util` is unified into that build of `lucene-util` too; the shipped
`-p lucene-ffi` build does not include it (`cargo tree -p lucene-ffi -e
normal,build`).

## bench-not-asserting

`check-port-invariants.py --only=bench-not-asserting`. `lucene-search`'s
`asserting` feature (M14.h h7) compiles the test framework's asserting hooks
into `exec/build.rs::build` and `exec/bulk.rs::score_segment` -- a
thread-local read per scorer built and per segment scored -- so only
`lucene-test-framework` enables it; the out-of-workspace benchmark runner
takes `test-support` for its counters and must measure the code that ships.
The rule reads every `features = [...]` list in
`benchmarks/rust-runner/Cargo.toml` (one line or several, inline or a
`[dependencies.x]` table) and fails on an `asserting` entry. **Seen to fail**
on both shapes: `"asserting"` added to `lucene-search`'s inline list, and a
`[dependencies.lucene-search]` table with a multi-line list holding
`'asserting'` (`enables the asserting feature, which compiles the test
framework's scorer checks into the benchmarked hot path`). Blind to: a
feature that turns `asserting` on transitively (none does); a benchmark
built with `--workspace`, which unifies the feature in from
`lucene-test-framework`.

## rules-enforced

`check-rules.py` reads `scripts/rules.tsv`: one row per standing rule, naming a
`script:` or `lint:` enforcer or marked `judgment` with the reason no check can
decide it. A script counts as run when the code (not a comment or docstring) of `scripts/gate.sh`, `commit-check.py`,
`.claude/settings.json`, a workflow or a git hook names it. **Seen to fail** on
the tree it was added to: four skill bullets named `scripts/verify-arrow-flight.sh`,
`verify-arrow-flight-clients.sh`, `setup-hooks.sh` and `check-algorithms.py`,
which nothing runs (all four are manual; their bullets now say so), and the
ffi-safety skill claimed Miri enforced `unsafe` soundness while nothing ran it.
`scripts/test-check-rules.py` covers each failure shape.

## user-names

`check-user-names.py`. **Seen to fail** on a planted
`"lucene_rust.store.mmap.read_advice"` literal, the setting's name before the
rename, and on the one real hit, the AES-GCM additional data of wrapped local
keys, which is stored bytes and is exempt.

## commit-check

`scripts/commit-check.py --hook` runs from `.claude/settings.json` before every
Bash call and acts only on `git commit`. The nine checks run in parallel in about
2 s. Exit 2 blocks the call and shows the first 20 lines of each failure.
It reads the working tree before the command runs, so in `git add f && git
commit` it has not seen `f` staged; the gate and CI check the commit itself.
`scripts/test-commit-check.py` covers which commands it intercepts.

## unsafe-scoped

`check-port-invariants.py --only=unsafe-scoped`. AGENTS.md invariant 4 allows
`unsafe` in any crate for a measured reason. `lucene-util` (SIMD),
`lucene-store` (mmap) and `lucene-ffi` (C ABI) hold it by design. Any other
crate that uses `unsafe` needs an `// UNSAFE-REASON:` line in its `src/lib.rs`
that contains a number, and a crate without `unsafe` declares
`#![forbid(unsafe_code)]`, so a crate's first block is always a visible lib.rs
edit. **Seen to fail** on three shapes in `lucene-misc`: the attribute deleted
(`has no unsafe; declare #![forbid(unsafe_code)]`), an `unsafe` block added with
no reason line, and a reason line with no number. Blind to: whether the number
is true; `unsafe` produced by a macro body; an `#![forbid]` that sits in a
module rather than `lib.rs`.

## unsafe sites

A kernel that wins a benchmark may add `unsafe` with no number to edit: the
count over `crates/`, `benchmarks/` and `opensearch-plugin/` is only reported
(`unsafe_sites` in the script's `--verbose` output). Soundness is argued at
each site and enforced by the lints below. Miri is not in the gate; the
ffi-safety skill gives the manual command.

What each site must say is the clippy denies in `[workspace.lints]` (and the
same three in `lucene-util`'s own manifest, which does not use the workspace
table): `undocumented_unsafe_blocks` (a `// SAFETY:` comment directly above
every block), `missing_safety_doc` (a `# Safety` section on every public
`unsafe fn`) and `unsafe_op_in_unsafe_fn` (an `unsafe fn` body is not one big
block). Unit-test modules of the three crates are exempt from the first: they
call the `unsafe extern "C"` entry points with pointers they own.

Blind to: `unsafe` produced by a macro body; whether any one site is sound.

## store-feature-off-lint

`gate.sh`'s `cargo clippy -p lucene-store --lib -- -D warnings`. Since M14.h
h2, `lucene-test-framework` turns on `lucene-store`'s `test-util` feature (the
`MockDirectoryWrapper` fault seams), so every `--workspace` build compiles
the seams in, and only a per-package build sees the library `lucene-ffi`
ships. **Seen to fail**: an unused `let` planted under
`#[cfg(not(feature = "test-util"))]` in `crates/lucene-store/src/lib.rs`
fails this step (`error: unused variable`) while the workspace clippy over
the same tree passes. Blind to: a defect that only the feature-on build
sees (the workspace clippy covers that); the feature-off build of any other
crate (`lucene-util`'s `test-support` is unified the same way, and is
covered only by `cargo tree -p lucene-ffi -e normal,build` showing it off);
and tests, which run feature-on only.

## points structural checks

`CheckIndex` opens the complete `.kdm`/`.kdi`/`.kdd` triple before walking
point fields. A field can retain its declared dimensions after a merge deletes
all its points; Lucene's `testPoints` accepts its null `PointValues`, and the
port records `points.field_empty:<field>` without leaf checks. The focused
empty-triple regression also checks that an absent `.kdd` and a damaged `.kdm`
checksum still fail. A missing BKD entry alone cannot distinguish that valid
empty field from a removed entry whose metadata and checksums were repaired;
the previous field-number mutation expectation claimed a catch it could not
validly require.

## test-framework-faults

`scripts/test-framework-faults.sh` (CI job `write-path`, step "Test-framework fault run"): 300 seeds of
`examples/io_faults.rs`, an `IndexWriter` over a `MockDirectoryWrapper`
failing 10% of writes and opens, crashed on close, then this port's
`CheckIndex` (and Lucene's on the last 50). **Seen to fail**: with the flush's
`dir.sync(&pending_sync)` in `crates/lucene-index/src/segment_writer.rs`
removed, seed 1 fails (`CheckIndex failed: _0: si.open ... corrupted index`),
because the crash damages a committed segment's unsynced `.si`. Blind to:
disk full, `Failure`s, crashes with an output still open and the mock
filesystem's behaviours (the run uses a bare `FsDirectory` delegate and only
the random-rate knobs); a commit whose failure leaves its `segments_N`
behind (no seed has hit it); and any defect the writer's own error paths
hide behind an injected error.

## test-framework-index

`scripts/test-framework-index.sh` (CI job `write-path`, step "Test-framework index run"):
300 seeds of `examples/random_index.rs`, a `RandomIndexWriter` (random
config, merge policy and `MockAnalyzer`) over an `FsDirectory` running a
random stream of adds, updates, deletes, numeric doc-values updates, commits,
flushes and forced merges. Every few ops an NRT reader is checked against a
model (live ids and their `n` values) and walked through
`AssertingLeafReader`. At the end the closed index is reopened cold, checked
against the model, and run through this port's `CheckIndex` (and Lucene's on
the last 50, whose report must say "No problems were detected" over as many
segments as the port wrote). A run of 20 or more seeds whose totals never
opened a reader, deleted, updated a doc value, committed or walked a posting
fails, so it cannot pass vacuously; a shorter run is not checked for that.
**Seen to fail**: with `update_existing_doc_values` in
`crates/lucene-index/src/index_writer.rs` returning before it buffers the
update, seed 0 fails (`the reader disagrees with the model`). Before the
SORTED_NUMERIC rewind fix, seed 79 panicked in a `MockRandomMergePolicy`
reordering merge. Blind to: binary and sorted doc-values updates, soft deletes
and update-by-query (none in the stream), concurrency (one thread), I/O
faults (see `test-framework-faults`), and any field the model does not read
(only `id` and `n` are compared; the rest is left to `CheckIndex`).

## Benchmark result reports

`scripts/test-bench-micro-report.py` runs in the gate. It plants malformed
paired output in temporary files and invokes `bench-micro-report.py` itself:
duplicate timing/check rows, missing timings/checks in later repetitions,
changed digests or operation counts, malformed/empty checks, and nonnumeric,
zero, negative or nonfinite timing values must fail. Valid paired reports,
including zero-byte memory rows, must pass; memory rows must not enter timing
statistics. Each timing ratio is compared against its own variation across
runs. A single repetition cannot establish a speed difference.

`scripts/bench-micro.sh` supplies `--bench` to enforce the complete case list
in `benchmarks/micro/cases.tsv`. Declare each new case as `digest` when both
engines check a fixed workload outside the timed loop, or `timing` when the
case only measures performance. For example, sorted searches check document
order, sort values and total hits up to the collector threshold. Above that
threshold, engines can stop at different lower bounds. Standalone harnesses
can require named checks with `--require-check`.

The regression suite itself was seen to fail against three temporary report
copies: accepting duplicate timing rows produced one failed test; ignoring
required checks produced three; letting memory rows enter timing ratios
produced two. The production report stayed unchanged and the temporary
copies were removed. These mutations exercise the suite's ability to reject
the targeted implementation defects, in addition to its malformed-input
cases.

Blind to: algorithm correctness, digest collisions, misleading operation
counts that both twins print identically, and checks omitted by both engines
throughout a legacy benchmark that does not pass `--require-check`. Timings
can still be noisy; the report describes that uncertainty rather than proving
a speed difference. Fixture tests separately establish Java parity.

## raw-term-choke-point

A masked field (security plugin field masking) keeps its raw ordinals and
bytes in the index; only a value that leaves the engine is masked. The mask
rides on the doc-values entry, so `TermsDict::lookup_ord` and
`BinaryReader::value_ref` return masked bytes and every other path reads raw
bytes. `check-port-invariants.py` rule `raw-term-choke-point` fails when
`raw_term_at(`, `.raw_term()`, `TermsCursor::open(`, `decode_all_terms(` or
`SubstringIndex::new(` appears in production code of a file that is not in
`RAW_TERM_ALLOWED`, where each entry carries the reason it cannot emit the
bytes (raw comparison, ordinal map construction, or an explicit mask refusal).

Seen to fail by: appending a function calling `raw_term_at(0)` to
`lucene-search/src/rescorer.rs` (the gate named the file and line).

Blind to: a new raw read added inside a file that is already allow-listed, and
a raw read through a path that does not use these five names. Both are covered
only by the masked-view tests in `lucene-aggs/tests/masked_view.rs` and the
plugin's `SELFTEST_ONLY=security` run.

## Each of these has been seen to fail

A gate nobody has watched fail is a gate nobody should trust -- this sweep
found three checks that could not fail and one that reported "pass" over a
segment it had never opened. Every rule above was verified by introducing the
defect it targets, watching it fire, and reverting; `c41-gates-and-record.md`
records the exact edit and the exact message for each.

## The analysis gates over third-party data (M11)

Not in `scripts/gate.sh`: they download pinned inputs or need a C compiler or
a JDK. The Snowball ones are CI job `snowball vocabularies`, the charset and
UnicodeScript tables steps of `fixtures are Java-produced`; Lucene's dictionaries are opt-in.

| gate | where | catches | seen to fail by | blind to |
|---|---|---|---|---|
| generated stemmers | `scripts/check-snowball-generated.sh` | a file under `lucene-analysis/src/snowball/algorithms` that is not byte for byte `tools/gen_snowball.sh`'s output over the Snowball sources at `34f3612e` (a hand edit, a generator change nobody re-ran); Snowball sources or Lucene's sources jar other than the pinned ones (SHA-256 over the source tree file by file, and of the jar); the compiler's Java backend no longer reproducing Lucene's stemmers | one space inserted into `english.rs`'s first `slice_from` (`189c189 < env.slice_from(&[89]); > env.slice_from(&[ 89]);`) | whether the generator's four rewrites are *right* (the fixtures and the vocabularies are); the runtime, `program.rs`, which is written by hand |
| snowball vocabularies | `scripts/check-snowball-vocabulary.sh` -> `tests/snowball_vocabulary.rs` (skipped without `SNOWBALL_DATA`) | a stem of any of the 11.3 million snowball-data `f08c4d63` words that differs from its `output.txt` (where Lucene 10.5.0's own stemmers agree word for word); a moved data file (SHA-256 per file) | one Danish `output.txt` line changed (`Danish: 1 of 23830 differ, first ["adami -> adami (snowball-data: adamix)"]`) | words outside the vocabularies (the committed fixtures cover the synthetic ones); the filter around the stemmer (`SnowballFilter`, which the committed fixtures run) |
| Lucene's Hunspell dictionaries | `scripts/check-hunspell-lucene-dictionaries.sh` -> `GenHunspell` + `tests/hunspell_fixtures.rs` (`HUNSPELL_CORPUS`/`HUNSPELL_DATA`, every file checked, every difference listed) | any column of `GenHunspell`'s output that differs on Lucene 10.5.0's own 97 test dictionaries (their `.good` and `.wrong` words); moved dictionaries (SHA-256 over the files) | `empty.tsv: fragment(everything) (Lucene: !ArithmeticException)` -- Java's n-gram checker over a dictionary with no roots divides by zero, the port's does not; now a listed difference | `.sug` expectations (Lucene's own tests compare suggestions to them; this compares the port to Lucene instead); dictionaries Lucene's tests load in other ways (several files, `ignoreCase` only) |
| Hunspell charset tables | CI `fixtures are Java-produced`: `java crates/lucene-analysis/tools/GenHunspellCharsets.java \| diff - crates/lucene-analysis/src/hunspell/charsets.rs` | a hand edit of `charsets.rs`; a JDK (21 on CI) decoding one of the seven charsets, or naming charsets, otherwise than the one the file was generated on (21 and 25 agree) | ISO-8859-2's 0xA1 changed from U+0104 to U+0105 (`12c12 < ... 0x0104 ... > ... 0x0105 ...`) | whether the JDK's decoding is Lucene's (it is: Lucene decodes through it); charsets the port does not table |
| UnicodeScript table | CI `fixtures are Java-produced`, on JDK 25 (its last step): `java crates/lucene-analysis/tools/DumpUnicodeScripts.java \| diff - crates/lucene-analysis/src/java_unicode_script.rs` | a hand edit of `java_unicode_script.rs` (the generator emits the whole file, arrays laid out as rustfmt fills them); a JDK whose `Character.UnicodeScript.of` differs over the BMP -- the generator refuses any feature release but 25 | `0x0041` changed to `0x0042` in `RUN_STARTS` (`91c91 < 0x0000, 0x0041, ... > 0x0000, 0x0042, ...`); run on JDK 21 (`needs JDK 25 (Unicode 16.0), running on 21.0.10...`, and an empty output that diffs) | whether Nori asks the JDK the same question (it does: `KoreanTokenizer` calls `UnicodeScript.of` per unit); code points outside the BMP, which the table does not hold |

## The OpenSearch plugin's gates (M2)

These are not in `scripts/gate.sh` — they need a JVM, Docker, or a nightly
toolchain — but they are CI jobs (`opensearch`, `fuzz`) and each has been seen
to fail by planting the defect it targets.

| gate | where | catches | seen to fail by | blind to |
|---|---|---|---|---|
| differential self test | `gradle -p opensearch-plugin check` (`NativeSelfTest`) | a native hit, score (1e-5), count or threshold-count that differs from Lucene's `IndexSearcher` on the same NRT reader; a JNI error path that throws or crashes instead of returning a status; a native reader outliving its Java reader | never sending live docs (1,218 failures); dropping `minimumNumberShouldMatch` from the blob (44); never closing native readers (31); reporting "≥" *at* the count threshold instead of past it | shapes its random generator does not produce (phrases, multi-term queries — which the encoder refuses anyway); a divergence smaller than 1e-5 |
| node matrix | `scripts/verify-opensearch.sh` (`verify_opensearch.py`) | a REST response (hits, scores, totals, max score, highlights, aggs) that differs with the plugin on; a query that runs native when it should fall back, or the reverse, or for the wrong reason | routing drift in both directions during development: `boosted match` running native while the matrix still expected `query_BoostQuery`, and `size 0` answered by the request cache (neither route counted) until the matrix set `request_cache=false` | request shapes not in its matrix; multi-node clusters |
| reader release | the same script, `lifecycle` | a native reader still open after its Java reader closed, and a merged-away file still mapped | never closing native readers: the open-reader count at round 1, the deleted-file mapping at round 2 | a leak of **compound** segments by mapping, because the native reader copies `.cfs` segments rather than mapping them — only the reader count sees those, which is why both checks exist |
| YAML suites vs stock | `verify-opensearch.sh --yaml` | any test of OpenSearch's own REST suites that fails differently with the plugin; any native error; a run where nothing ran native | a `postings_format` gap (completion fields) surfaced as a native error — the check that fired was the native-error count, not a test failure, because fallback kept the answer right | suites not in `YAML_SUITES`; failures that also happen on the stock node (4 `_source`-filtering warning-header tests), which it deliberately does not judge |
| settings documented | `scripts/check-settings-docs.py`, CI | a setting the plugin registers of its own (outside the stock forks `knn/`, `ml/`, `neural/`, `sparse/`) whose key no page under `docs/` or README names | a new `index.merge.reorder.*` knob added without a ledger row | whether the description is right; stock-named settings (checked against upstream by `scripts/upstream-diff.py`) |
| reflective reads | `scripts/verify-opensearch.sh` (`e2e/check_reflect_fallbacks.py`, before restarts and after the e2e and YAML stages) | any `*_reflect` / `*_reflection` counter above 0 in `_plugins/accelerated/stats`: an encoder's reflective read of OpenSearch or Lucene private state found nothing, so the query ran at stock speed with right results | a field renamed by an OpenSearch bump under `ExtendedEncoder` (the shape fell back with `extended_reflect`) | sites no e2e row exercises: a counter only moves for a shape the matrix sends |
| derived engine | `scripts/check-derived-engine.sh`, CI `opensearch engine` (before the tests run) | `AcceleratedEngine.java` or one of the helpers copied beside it (`engine/`) that is not byte for byte what `derive_engine.py` writes from OpenSearch 3.9.0's `InternalEngine` sources: a hand edit, or a script change nobody re-ran; a republished sources jar (pinned SHA-256) | a hand-added line in `acquireSearcherSupplier` (the diff names it); a patch changed in the script without re-deriving | whether a patch is *right*: the engine tests and the node run judge that |
| derived engine tests | `scripts/check-derived-engine-tests.sh`, CI `opensearch engine` (before the tests run) | a derived file under `opensearch-plugin/src/engineTest` (`AcceleratedEngineTests`, `AcceleratedEngineTestCase`, `AcceleratedTestEngine` and the three server helpers) that is not byte for byte what `derive_engine_tests.py` writes from OpenSearch 3.8.0's sources: a hand edit (an `@Ignore` added, a test body changed), or a change to the script nobody re-ran; a moved `3.8.0` tag or a republished sources jar (each input has a pinned SHA-256) | a hand-added `@Ignore("hand edit")` on `AcceleratedEngineTests.testSegmentsWithUseCompoundFileFlag_true` (the diff named the line); a reason string changed in `SKIPPED` without re-deriving; one byte appended to `InternalEngineTests.java` (the checksum) | the hand-written files beside them (`AcceleratedIndexerFactoryTests`, `EngineTestAccess`); whether `SKIPPED` is *right* -- a test skipped with a true-sounding reason it does not deserve passes; OpenSearch tests outside `InternalEngineTests` (the script derives no others) |
| FFI fuzzing | `crates/lucene-ffi/fuzz/`, CI `fuzz` | a panic (even a caught one), ASan-visible memory error, or implausible result on arbitrary query blobs, `SegmentInfos` bytes, and live-docs words | no finding in 28M+ runs across the four targets; the asserts themselves were checked by planting, in a scratch copy, a `panic!` on query tag 7 (`jvm_search` stopped on "a query blob panicked") and a doc ID offset by 100 (stopped on "a doc id outside the index"), each within seconds | the JNI shim (fuzzed through the C ABI it calls, not through a JVM); inputs past the seeds' reach in a 60-second CI run |

For a new format, [follow the porting workflow](porting-workflow.md) to check behaviour against Lucene as well as the source rules.
