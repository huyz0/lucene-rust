# Rescoring and sandbox query execution

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="orescore-qr_apply"></a>
## Qr apply

Sort copies by ID, group by leaf, prepare once, combine requested locals and select winners. Explanation combines one lookup.

Repeated routing. Explanation uses full leaf scores in EX113.

**Compared paths** · rescorer.rs:139–228 and QueryRescorer.java:48–164

**Commits** · `b50ad70cb`, `1b22f4b95`, `774c47c43`

- rescorer.rs L139 (`crates/lucene-search/src/rescorer.rs#L139`) · M80790, M80791, M80792, M80793

<a id="orescore-dv_apply"></a>
## Dv apply

Reuse values by increasing run, batch eligible sources in 512s. Explain with missing query score context.

Java opens per hit but rewrites source first.

**Compared paths** · rescorer.rs:243–352 and DoubleValuesSourceRescorer.java:45–130

**Commits** · `b50ad70cb`, `eafb02994`, `c429e72c8`

- rescorer.rs L243 (`crates/lucene-search/src/rescorer.rs#L243`) · M80794, M80795, M80796

<a id="orescore-late_build"></a>
## Late build

Create late interaction values with zero or initial score fallback.

Constructor controls missing behavior.

**Compared paths** · rescorer.rs:358–403 and LateInteractionRescorer.java:32–90

**Commits** · `b50ad70cb`

- rescorer.rs L358 (`crates/lucene-search/src/rescorer.rs#L358`) · M80797, M80798

<a id="orescore-sort_read"></a>
## Sort read

Special-case score, ID and custom values. Read binary, ordinal and numeric columns with selector and missing rules. Convert store errors.

Standard SimpleText setup initializes columns.

**Compared paths** · rescorer.rs:409–538 and SortRescorer.java:41–84 and SortField.java:540–570

**Commits** · `b50ad70cb`, `60169da32`

- rescorer.rs L409 (`crates/lucene-search/src/rescorer.rs#L409`) · M80799, M80800, M80801

<a id="orescore-external_rescore"></a>
## External rescore

Weight window and combine average, max, min, sum or product. Weight remainder and reorder.

OpenSearch extension. Lucene supplies query pass comparison only.

**Compared paths** · rescorer.rs:558–627 and QueryRescorer.java:48–117

**Commits** · `28119ed99`, `39d12f5ed`

- rescorer.rs L558 (`crates/lucene-search/src/rescorer.rs#L558`) · M80802, M80803

<a id="orescore-sort_rescore"></a>
## Sort rescore

Bound heap by requested size. Reverse winners, restore scores by ID order and explain one hit with individual keys.

Truncation can break alignment. Totals and routing in EX127 and EX128.

**Compared paths** · rescorer.rs:637–771 and SortRescorer.java:41–126

**Commits** · `b50ad70cb`, `774c47c43`, `9622ab516`

- rescorer.rs L637 (`crates/lucene-search/src/rescorer.rs#L637`) · M80804, M80805, M80806, M80807

<a id="orescore-rn_identity"></a>
## Rn identity

Description, equality and rewrite key use query, source and limit.

Rust compares source allocation identity. Java invokes source equality.

**Compared paths** · rescorer.rs:792–808,1060–1062 and RescoreTopNQuery.java:96–126

**Commits** · `3953a0eba`, `3f59e1f06`

- rescorer.rs L792 (`crates/lucene-search/src/rescorer.rs#L792`) · M80808, M80809, M80817

<a id="orescore-rn_rewrite"></a>
## Rn rewrite

Walk supported containers and all four occurrences, substitute bound scored hits and propagate changed children.

Explicit handling depends on shape.

**Compared paths** · rescorer.rs:823–967 and RescoreTopNQuery.java:59–86

**Commits** · `3953a0eba`, `d584d7192`, `daf328d9e`

- rescorer.rs L823 (`crates/lucene-search/src/rescorer.rs#L823`) · M80810, M80811, M80812, M80813

<a id="orescore-rn_detect"></a>
## Rn detect

Detect rewrite needs and check bound contexts with one cached owner.

Only declared children are visited.

**Compared paths** · rescorer.rs:972–1048 and RescoreTopNQuery.java:59–86

**Commits** · `3953a0eba`, `d584d7192`

- rescorer.rs L972 (`crates/lucene-search/src/rescorer.rs#L972`) · M80814, M80815, M80816

<a id="orescore-rn_build"></a>
## Rn build

Require positive limit and construct full precision or late interaction sources.

Does not bind to reader.

**Compared paths** · rescorer.rs:1065–1102 and RescoreTopNQuery.java:47–57

**Commits** · `3953a0eba`

- rescorer.rs L1065 (`crates/lucene-search/src/rescorer.rs#L1065`) · M80818, M80819, M80820

<a id="orescore-rn_execute"></a>
## Rn execute

Keep bounded winners with missing zero. Count all matches and emit by ID. Score view walks forward. Direct search filters visibility before score ordering.

Rust retains leaf matches. See EX124 and EX125.

**Compared paths** · rescorer.rs:1108–1206 and RescoreTopNQuery.java:59–98

**Commits** · `3953a0eba`, `774c47c43`

- rescorer.rs L1108 (`crates/lucene-search/src/rescorer.rs#L1108`) · M80821, M80822, M80823, M80824, M80825

<a id="orescore-cover_build"></a>
## Cover build

Check clause count and score independence. Rewrite constant minimum to Boolean or impossible result. Sort clause descriptions for equality.

Description collisions covered by EX155.

**Compared paths** · sandbox/search/covering.rs:37–93 and CoveringQuery.java:50–155

**Commits** · `42b0f900b`

- covering.rs L37 (`crates/lucene-search/src/sandbox/search/covering.rs#L37`) · M80826, M80827, M80828, M80829

<a id="orescore-cover_score"></a>
## Cover score

Build child scorers, sum costs, require at least one or reject missing thresholds. Accumulate scores in double with unbounded maximum.

Rust scans current IDs. Java keeps heap and two phases.

**Compared paths** · sandbox/search/covering.rs:97–215 and CoveringScorer.java:48–224

**Commits** · `42b0f900b`

- covering.rs L97 (`crates/lucene-search/src/sandbox/search/covering.rs#L97`) · M80830, M80831, M80832, M80833, M80834, M80835, M80836, M80837, M80838

<a id="orescore-pw_build"></a>
## Pw build

Default optimization on. Validate common field, supported multi-term forms and nonnegative slop. Snapshot on build.

Rust expansion cap unsigned.

**Compared paths** · sandbox/search/phrase_wildcard.rs:71–182 and PhraseWildcardQuery.java:576–675

**Commits** · `42b0f900b`

- phrase_wildcard.rs L71 (`crates/lucene-search/src/sandbox/search/phrase_wildcard.rs#L71`) · M80839, M80840, M80841, M80842, M80843, M80844, M80845, M80846, M80847

<a id="orescore-pw_resolve"></a>
## Pw resolve

Handle empty and singleton. Order by dictionary size, resolve exact terms first and prune missing segments. Divide unused budget over remaining positions. Require positions.

Stores selected term bytes against dictionary addresses.

**Compared paths** · sandbox/search/phrase_wildcard.rs:203–375 and PhraseWildcardQuery.java:117–211,366–462

**Commits** · `42b0f900b`, `847767c22`

- phrase_wildcard.rs L203 (`crates/lucene-search/src/sandbox/search/phrase_wildcard.rs#L203`) · M80848, M80849, M80850

<a id="orescore-pw_expand"></a>
## Pw expand

Enumerate to budget, specialize exact fuzzy and bounded fuzzy traversal. Resolve current slots and feed eager phrase with repeat and slop information.

Java stores term states for seeks.

**Compared paths** · sandbox/search/phrase_wildcard.rs:381–443 and PhraseWildcardQuery.java:275–325,495–528

**Commits** · `42b0f900b`, `2c2c56f54`, `774c47c43`

- phrase_wildcard.rs L381 (`crates/lucene-search/src/sandbox/search/phrase_wildcard.rs#L381`) · M80851, M80852

<a id="orescore-ta_identity"></a>
## Ta identity

Use finished automaton identity for description and rewrite key. Clones share allocation.

Unfinished equality returns false where Java requires finish.

**Compared paths** · sandbox/search/term_automaton.rs:55–85 and TermAutomatonQuery.java:260–281

**Commits** · `42b0f900b`, `ed0f96664`, `3f59e1f06`

- term_automaton.rs L55 (`crates/lucene-search/src/sandbox/search/term_automaton.rs#L55`) · M80853, M80854, M80855

<a id="orescore-ta_build"></a>
## Ta build

Number states and intern literal and wildcard labels. Validate accept index. Defer transition bounds to finish.

Labels stored in both directions.

**Compared paths** · sandbox/search/term_automaton.rs:86–147 and TermAutomatonQuery.java:92–129,240–257

**Commits** · `42b0f900b`

- term_automaton.rs L86 (`crates/lucene-search/src/sandbox/search/term_automaton.rs#L86`) · M80856, M80857, M80858, M80859, M80860, M80861, M80862

<a id="orescore-ta_finish"></a>
## Ta finish

Reject wildcard at endpoints, widen internal wildcard over label alphabet, determinize with work limit and remove dead states. Reject empty string acceptance.

Literal iterator excludes wildcard.

**Compared paths** · sandbox/search/term_automaton.rs:156–246 and TermAutomatonQuery.java:128–210

**Commits** · `42b0f900b`

- term_automaton.rs L156 (`crates/lucene-search/src/sandbox/search/term_automaton.rs#L156`) · M80863, M80864, M80865, M80866, M80867

<a id="orescore-ta_rewrite"></a>
## Ta rewrite

Rewrite empty, singleton and single-destination chains. Preserve wildcard holes and position increments. Leave branching acceptance to full scorer.

Simple chains emit phrase or multiphrase.

**Compared paths** · sandbox/search/term_automaton.rs:252–328 and TermAutomatonQuery.java:494–566 and TokenStreamToTermAutomatonQuery.java:37–48

**Commits** · `42b0f900b`

- term_automaton.rs L252 (`crates/lucene-search/src/sandbox/search/term_automaton.rs#L252`) · M80868, M80869

