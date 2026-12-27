# Extended queries, fusion, synonyms and sort prefixes

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="extended-extended_statistics"></a>
## Extended statistics

Java weights collect reader statistics. Rust records field and term pairs for synonyms, field products, blends, rewritten n-grams, spans and term automata. A global entry wins over a local seek. A missing term in a present field has zero frequency and a zero field doc count suppresses collection statistics. An explicit similarity or default BM25 creates the scorer.

Storage scales with named term bytes before deduplication. The local fallback describes a single leaf. Nested clauses use separate traversal.

**Compared paths** · TermQuery.java:60–120, SynonymQuery.java:211–230, CombinedFieldQuery.java:276–316, exec/extended.rs:40–86,140–173, multi_segment.rs:1990–2016

**Commits** · `b1446c567`, `42b0f900b`, `d3f326980`

- extended.rs L40 (`crates/lucene-search/src/exec/extended.rs#L40`) · M74633, M74634, M74635, M74640

<a id="extended-extended_cursor"></a>
## Extended cursor

An available per-leaf seek state feeds lazy postings, otherwise the field dictionary is sought. Missing doc input, field or term returns no cursor. Top scores requests frequencies with impacts, other scoring modes frequencies alone. Rust maps postings errors through blocktree and converts failed norm cursor creation to no norms.

The cursor is per term and leaf. Norm fallback is distinct from propagation of malformed postings. Data corruption paths require separate codec evidence.

**Compared paths** · TermQuery.java:120–174, SynonymQuery.java:285–343, exec/extended.rs:90–136

**Commits** · `b1446c567`, `d3714a815`

- extended.rs L90 (`crates/lucene-search/src/exec/extended.rs#L90`) · M74636, M74637, M74638, M74639

<a id="extended-extended_index_supplier"></a>
## Extended index supplier

Java asks both suppliers for availability and the index supplier for cost. Rust prices legacy long points as one eight-byte dimension, delegates extended ranges, and checks point-set disjointness. Numeric DV presence requires a reader and DV metadata. Other shapes defer to the actual builder with unknown index cost.

Metadata checks precede scorer construction. Cost of estimating a point range depends on its tree. The index and DV queries are expected to match the same documents.

**Compared paths** · IndexOrDocValuesQuery.java:175–209, PointRangeQuery.java:250–299, exec/extended.rs:331–411

**Commits** · `1ed26e29b`, `1dde5d0c8`

- extended.rs L331 (`crates/lucene-search/src/exec/extended.rs#L331`) · M74643, M74644

<a id="extended-indri_setup"></a>
## Indri setup

Both skip missing children, unwrap one survivor and form a disjunction for multiple scorers. Rust builds children with unit boost in top scores and stores Indri member indices and boosts in addition to the union with maximum lead cost.

Setup stores O(children) references plus the disjunction. Plain-term bulk specialization is separate.

**Compared paths** · IndriAndWeight.java:37–65, IndriDisjunctionScorer.java:33–42, exec/extended/fusion.rs:26–37,91–108

**Commits** · `671e4f439`, `774c47c43`

- fusion.rs L26 (`crates/lucene-search/src/exec/extended/fusion.rs#L26`) · M74572, M74582

<a id="extended-indri_union"></a>
## Indri union

The approximation supplies the current ID, next and target movement and cost. Both scorers expose zero as the maximum score. Movement follows the disjunction heap and its tied members.

No extra result array. This comparison concerns the composite with multiple surviving children.

**Compared paths** · IndriDisjunctionScorer.java:33–55,72–75, exec/extended/fusion.rs:60–71,77–79

**Commits** · `671e4f439`

- fusion.rs L60 (`crates/lucene-search/src/exec/extended/fusion.rs#L60`) · M74574, M74575, M74576, M74577, M74579

<a id="extended-indri_score"></a>
## Indri score

Both score and smoothing fold only Indri children by boost in double precision and return zero when the summed boost is zero. The Rust composite uses smoothing for both because both paths call score_doc. Preselected member indices avoid per-document checks over plain terms.

Work follows nested Indri members. Plain term children contribute neither score nor denominator. General user-defined Java Indri subclasses are outside this comparison.

**Compared paths** · IndriAndScorer.java:33–68, exec/extended/fusion.rs:40–56,72–85

**Commits** · `671e4f439`

- fusion.rs L40 (`crates/lucene-search/src/exec/extended/fusion.rs#L40`) · M74573, M74578, M74580, M74581

<a id="extended-fusion_math"></a>
## Fusion math

Clamp probabilities to the finite logit interval, compute sigmoid by sign and apply softplus with a cutoff at 20 or bounds normalization with 0.5 for a collapsed interval. Use the weighted sum or the unweighted mean, scale by clause count raised to alpha and transform.

Constant work per gate and final transform. Source agreement of formulas does not establish cross-platform transcendental rounding.

**Compared paths** · LogOddsFusionScorer.java:110–176, BayesianScoreQuery.java:113–121, exec/extended/fusion.rs:114–170

**Commits** · `671e4f439`

- fusion.rs L118 (`crates/lucene-search/src/exec/extended/fusion.rs#L118`) · M74583, M74584, M74585, M74586, M74587

<a id="extended-fusion_prepare"></a>
## Fusion prepare

Both handle zero and one clause specially. Rust filters explicit match-none entries, copies parallel bounds and renormalizes retained weights for a positive sum. Leaf construction selects available scorers and their parallel parameters while the scale uses the prepared clause count. Java calls each child rewrite before filtering.

O(clauses) indices and parameter storage plus copied query trees. Reader-wide rewriting and leaf-local absence have different roles.

**Compared paths** · LogOddsFusionQuery.java:188–195,210–258,354–416, exec/extended/fusion.rs:253–351

**Commits** · `b1446c567`, `671e4f439`

- fusion.rs L253 (`crates/lucene-search/src/exec/extended/fusion.rs#L253`) · M74596, M74597

<a id="extended-fusion_union"></a>
## Fusion union

Rust delegates movement and cost to the approximation, detects two-phase members once and constructs a verified list for the current document. It adds single-phase ties in reverse list order then confirms two-phase candidates. Java inherits DisjunctionScorer verification.

Per-document inspection scales with tied candidates and their match costs. Rust retains reusable index vectors.

**Compared paths** · LogOddsFusionScorer.java:78–108, DisjunctionScorer.java:38–180, exec/extended/fusion.rs:181–212,292–299

**Commits** · `671e4f439`

- fusion.rs L181 (`crates/lucene-search/src/exec/extended/fusion.rs#L181`) · M74588, M74589, M74590, M74591, M74592, M74593

<a id="extended-fusion_scores"></a>
## Fusion scores

Without two phases the tied list is reused directly for scoring. Weighted signals select their own bounds and unweighted scores use index zero. Maxima visit each subscorer at or before the requested end and gate by subscorer index. Both accumulate in double precision before scaling.

Scoring depends on verified members and each maximum call scans the subscorers. Java also installs block-boundary propagation in top scores. No assertion about tightness of bounds.

**Compared paths** · LogOddsFusionScorer.java:154–218, exec/extended/fusion.rs:213–247

**Commits** · `671e4f439`

- fusion.rs L213 (`crates/lucene-search/src/exec/extended/fusion.rs#L213`) · M74594, M74595

<a id="extended-bayesian_delegate"></a>
## Bayesian delegate

Both return the inner path when scores are unnecessary. The Rust scoring wrapper delegates ID movement, cost, two-phase checks and cost, shallow advance and run end. It attaches alpha, beta and the base-rate logit only when the child exists.

Constant additional state and forwarded movement costs. Segment availability comes from the inner scorer.

**Compared paths** · BayesianScoreQuery.java:123–142,240–278, exec/extended/fusion.rs:371–391,396–398,414–438

**Commits** · `671e4f439`

- fusion.rs L371 (`crates/lucene-search/src/exec/extended/fusion.rs#L371`) · M74599, M74600, M74601, M74602, M74603, M74604, M74605, M74607, M74610, M74611

<a id="extended-bayesian_scores"></a>
## Bayesian scores

Apply the same increasing calibrated sigmoid to score and upper bound. For a minimum strictly between zero and one, both clamp, invert through the logit, remove the base shift, divide by alpha, restore beta and send a nonnegative threshold inward.

Constant work per transformation with accepted parameters. No bitwise rounding claim at a pruning boundary.

**Compared paths** · BayesianScoreQuery.java:263–291, exec/extended/fusion.rs:365–367,392–413

**Commits** · `671e4f439`

- fusion.rs L365 (`crates/lucene-search/src/exec/extended/fusion.rs#L365`) · M74598, M74606, M74608, M74609

<a id="extended-synonym_setup"></a>
## Synonym setup

A posting member delegates movement and cost to a lazy cursor with frequency default one. Empty synonyms yield no Rust scorer, unscored or one unboosted term becomes a Boolean term disjunction. Scored synonyms form a pseudo-term with maximum document frequency and summed total frequency, then build matching members with their boosts.

Per-leaf storage depends on present terms. Java has separate empty, single-iterator and multi-iterator implementations. Only top-level eligible Rust scorers enable windows.

**Compared paths** · SynonymQuery.java:161–231,285–389, exec/extended.rs:1113–1206

**Commits** · `b1446c567`, `b3ebccf27`

- extended.rs L1113 (`crates/lucene-search/src/exec/extended.rs#L1113`) · M74662, M74663, M74664, M74665, M74666, M74667

<a id="extended-synonym_impacts"></a>
## Synonym impacts

Select the first covering level for participating members, round weighted frequencies up, and merge by unsigned norm. Both account for implicit intermediate bounds by carrying prior frequency and retain only increases. Java advances a heap. Rust scans the heads and consumes ties per norm, saturating the emitted frequency.

For K lists and U distinct norms Rust scans O(KU) heads with O(K) cursors plus input and output. Java heap work follows input impacts and log K. Byte norms limit U in typical fields.

**Compared paths** · SynonymQuery.java:480–577, exec/extended.rs:1213–1252,1658–1693

**Commits** · `f272cb854`, `ed0f96664`

- extended.rs L1213 (`crates/lucene-search/src/exec/extended.rs#L1213`) · M74668, M74686

<a id="extended-synonym_bounds"></a>
## Synonym bounds

Top-score impact pruning uses the minimum member boundary. Rust remembers one window, its per-member block keys and bound. It reuses lists, scores a single list directly, and falls back when coverage is missing or scoring gives NaN. A competitive target passes only blocks whose bound is strictly below the threshold.

Each shallow advance scans members. A cache hit can still compare K keys. Savings require a positive threshold and usable impacts.

**Compared paths** · SynonymQuery.java:410–501,643–654, exec/extended.rs:1548–1551,1586–1653,1697–1713

**Commits** · `f272cb854`, `ed0f96664`

- extended.rs L1548 (`crates/lucene-search/src/exec/extended.rs#L1548`) · M74680, M74683, M74684, M74685, M74687

<a id="extended-freq_scorer"></a>
## Freq scorer

The shared Rust scorer uses the disjunction top list, unrolls the two-member case, accumulates weighted frequencies as floats and consults a norm. Combined fields retain the negative overflow guard. A dense BM25 field can read the byte and inverse cache directly. Combined and synonym global ceilings are initialized separately.

O(members) retained disjunction state plus reusable scratch. Frequency cost follows matching members. The float fold can depend on tie ordering.

**Compared paths** · SynonymQuery.java:594–640, CombinedFieldQuery.java:412–444, exec/extended.rs:1502–1544,1715–1759,1790–1800

**Commits** · `b1446c567`, `0bd17818a`, `422457351`

- extended.rs L1502 (`crates/lucene-search/src/exec/extended.rs#L1502`) · M74679, M74688, M74695

<a id="extended-freq_movement"></a>
## Freq movement

Current ID and cost come from the approximation. Next and targeted movements use competitive targets when enabled. Without impacts shallow advance returns the terminal bound. A finite local bound is capped by the global ceiling and otherwise the global value is returned.

Combined fields use the global bound. Benefit from skipping depends on threshold and impact coverage.

**Compared paths** · SynonymQuery.java:613–654, CombinedFieldQuery.java:423–453, exec/extended.rs:1763–1789,1801–1808

**Commits** · `f272cb854`, `b1446c567`

- extended.rs L1763 (`crates/lucene-search/src/exec/extended.rs#L1763`) · M74689, M74690, M74691, M74692, M74693, M74694, M74696

<a id="extended-freq_batch"></a>
## Freq batch

Rust selects the window implementation when present and restores its scratch afterward. Otherwise it gathers live IDs and frequencies to the batch limit. Norms are read together, with the combined-field batch rule, and scores use direct BM25 arithmetic or per-pair similarity calls. Java combined scoring fills frequency buffers before bulk scoring.

Only the window variant advertises a batch preference here. Temporary arrays scale with the active batch, separate from member cursors.

**Compared paths** · Scorer.java:118–132, CombinedFieldQuery.java:455–471, MultiNormsLeafSimScorer.java:130–138, exec/extended.rs:1564–1582,1811–1838

**Commits** · `bea7bd0ba`, `0bd17818a`

- extended.rs L1564 (`crates/lucene-search/src/exec/extended.rs#L1564`) · M74682, M74697, M74698

<a id="extended-synonym_window"></a>
## Synonym window

Rust enables the top-level synonym window for at most two boosts or all unit boosts. A 4096-ID interval is clipped by the caller and competitive block. Each member steps up to 16 hits then copies blocks. Words identify first and repeated contributions. Enumeration clears the mask, drops deletions, resynchronizes the heap and scores surviving IDs.

4096 floats and 64 mask words plus decoded blocks and output. Each occupied window visits all members and rebuilds ordering. Java scores linked ties through the disjunction. Density and boost shape determine the eligible workload.

**Compared paths** · SynonymQuery.java:357–387,616–640, exec/extended.rs:1556–1561, exec/extended/window.rs:20–164, exec/disi_approx.rs:190–207

**Commits** · `bea7bd0ba`, `cea55bc79`, `b3ebccf27`

- window.rs L33 (`crates/lucene-search/src/exec/extended/window.rs#L33`) · M74629, M74630, M74631, M74632
- extended.rs L1556 (`crates/lucene-search/src/exec/extended.rs#L1556`) · M74681

<a id="extended-combined_prepare"></a>
## Combined prepare

Rust iterates field-major pairs. Maximum document frequency, weighted truncated total frequencies, maximum collection counts and weighted summed collection length feed pseudo statistics. Present postings become weighted members and available field norms form a combined reader. Unscored mode builds SHOULD terms. The scored bulk route accepts at most two active members.

O(fields × terms) visits plus available cursors. Three or more members use the scorer tree. Java checks field norm consistency at weight creation. Sandbox supports multiple terms.

**Compared paths** · CombinedFieldQuery.java:201–237,270–317,349–403, exec/extended.rs:1845–1985

**Commits** · `b1446c567`, `42b0f900b`, `e9bee5e6a`

- extended.rs L1845 (`crates/lucene-search/src/exec/extended.rs#L1845`) · M74699, M74700, M74701

<a id="extended-combined_norm"></a>
## Combined norm

A one-time 256-entry decoded length table supports weighted sums over present fields. Round and encode to a sign-extended norm byte. The combined batch rule returns one for a zero sum. Missing norm readers default to one. A single reader can provide a dedicated batch read.

General path O(fields × docs), bounded lookup table. Batch and scalar zero rules are distinct in Java too.

**Compared paths** · MultiNormsLeafSimScorer.java:104–137,168–179,203–227, exec/extended.rs:1386–1459

**Commits** · `b1446c567`, `0bd17818a`, `cea55bc79`

- extended.rs L1386 (`crates/lucene-search/src/exec/extended.rs#L1386`) · M74675, M74676, M74677, M74678

<a id="extended-combined_memo"></a>
## Combined memo

Rust specializes one or two dense one-byte norm fields. It indexes initialized or unset u16 slots by the byte pair, computing the weighted encoded result once. It rechecks exact zero for the batch exception and falls back when a document exceeds the dense arrays.

256 or 65536 entries, 512 bytes or 128 KiB payload per memo. Reuse depends on repeated byte patterns. General norm reads cover other layouts.

**Compared paths** · MultiNormsLeafSimScorer.java:168–179,203–227, exec/extended.rs:1286–1382

**Commits** · `e9bee5e6a`, `449ac7ead`, `0bd17818a`

- extended.rs L1286 (`crates/lucene-search/src/exec/extended.rs#L1286`) · M74669, M74670, M74671, M74672, M74673, M74674

<a id="extended-combined_bulk"></a>
## Combined bulk

The Rust specialized bulk sums member costs, allocates reusable 4096-slot scratch, advances to the minimum, chooses the next occupied base, and gathers and scores a bounded window. It refreshes the competitive minimum after each collected hit. Java uses a 64-entry combined score batch.

One or two active members only. Storage for window arrays is independent of maxDoc. Threshold changes affect collection within an already scored window.

**Compared paths** · CombinedFieldQuery.java:395–402,455–471, BatchScoreBulkScorer.java:37–66, exec/extended.rs:2030–2090

**Commits** · `e9bee5e6a`, `0bd17818a`

- extended.rs L2030 (`crates/lucene-search/src/exec/extended.rs#L2030`) · M74702, M74703, M74704

<a id="extended-combined_gather"></a>
## Combined gather

Block postings add weighted frequencies into marked slots. Ascending bit iteration clears each used accumulator including deleted documents. Norm reads pass the scalar rule. BM25 gathers inverses then evaluates the batch, while other similarities receive score_bulk.

Scales with postings read and fixed mask words per occupied window. Java scoreRange reads the longValues batch rule. The zero-sum norm distinction requires a reachable field configuration to affect a hit.

**Compared paths** · CombinedFieldQuery.java:428–443,455–471, MultiNormsLeafSimScorer.java:130–138, exec/extended.rs:2094–2165

**Commits** · `e9bee5e6a`, `0bd17818a`

- extended.rs L2094 (`crates/lucene-search/src/exec/extended.rs#L2094`) · M74705, M74706, M74707

<a id="extended-blended"></a>
## Blended

Compute the global maximum document frequency and total frequency sum, reuse each term's field statistics, apply term and query boosts and create scoring or filter legs for present cursors. Boolean composition and dismax follow the requested rewrite. A single dismax survivor unwraps.

O(term count) temporary entries and resulting legs. A zero tie permits top-level term propagation. Missing per-leaf terms do not remove their available reader statistics.

**Compared paths** · BlendedTermQuery.java:141–174,271–335, exec/extended.rs:2175–2288

**Commits** · `b1446c567`, `d3f326980`

- extended.rs L2175 (`crates/lucene-search/src/exec/extended.rs#L2175`) · M74708, M74709

<a id="extended-fuzzy_rewrite"></a>
## Fuzzy rewrite

Rust takes a prepared fuzzy expansion or expands the current field, clips boosts at zero and builds a Boolean blend. A bulk rewrite exposes scoring rewrites or term legs and optional flattening can use the same blended children. A missing field without preparation yields no expansion.

Work in these adapters scales with selected terms and their bytes. Enumeration and competitive editing distance are external to this group.

**Compared paths** · FuzzyQuery.java:59–62,204–208, MultiTermQuery.java:198–240, BlendedTermQuery.java:271–301, exec/extended.rs:2294–2391

**Commits** · `d3f326980`, `f272cb854`, `f670b99cf`

- extended.rs L2294 (`crates/lucene-search/src/exec/extended.rs#L2294`) · M74710, M74711, M74712, M74713

<a id="extended-term_visit"></a>
## Term visit

Prefix, wildcard, regexp and compiled automata use dictionary intersection. Ranges seek the lower bound then stop past the upper bound. Term sets alternate seeking and sequential movement by filter status. A sink can stop enumeration. The collecting adapter stores owned term bytes and seek states.

Streaming scratch depends on the matcher and current term. The collecting adapter scales with materialized matches subject to the supplied limit.

**Compared paths** · TermCollectingRewrite.java:47–71, AbstractMultiTermQueryConstantScoreWrapper.java:170–206, exec/extended.rs:2405–2562

**Commits** · `b1446c567`, `956084f52`, `d3714a815`, `5c90b6bee`

- extended.rs L2405 (`crates/lucene-search/src/exec/extended.rs#L2405`) · M74714, M74715

<a id="extended-term_rewrite"></a>
## Term rewrite

Rust aggregates per-leaf expansions in a byte-ordered map, summing duplicate statistics. For equal boosts the bounded forms retain the lexically smallest terms. Output is a scoring Boolean, constant-scored Boolean, boost-only terms or a Boolean blend. A debug-format key selects a prepared reader rewrite when available.

Top terms caps the map and each leaf input. Plain Boolean variants consult the clause limit during map insertion after materializing a leaf. Java checks each new distinct term during collection.

**Compared paths** · ScoringRewrite.java:51–95,141–165, TopTermsRewrite.java:62–164, MultiTermQuery.java:153–284, exec/extended.rs:2569–2666

**Commits** · `b1446c567`, `f272cb854`

- extended.rs L2569 (`crates/lucene-search/src/exec/extended.rs#L2569`) · M74716, M74717

<a id="extended-term_dispatch"></a>
## Term dispatch

Blended prefix, wildcard and regexp use classic builders. Other constant-score terms flow through a stream until settled. A scored DV rewrite adds a constant wrapper and the inner unscored call uses the range implementation. Other methods build the prepared rewrite.

Space depends on the selected union or DV strategy. A full-field term can end a constant-score expansion early.

**Compared paths** · MultiTermQuery.java:79–144, MultiTermQueryConstantScoreBlendedWrapper.java:71–120, exec/extended.rs:2668–2717

**Commits** · `b1446c567`, `956084f52`, `d3714a815`

- extended.rs L2668 (`crates/lucene-search/src/exec/extended.rs#L2668`) · M74718

<a id="extended-fixed_hits"></a>
## Fixed hits

Both require reader identity for bound hits and select the leaf slice. Rust locates it by doc base, returns no scorer when empty, checks the last local ID, and creates a boosted score array only when requested. Java indexes the score array from the scorer.

Per-leaf Rust score storage follows selected hits. Detached host inputs additionally rely on local bounds validation.

**Compared paths** · DocAndScoreQuery.java:90–126,160–173, exec/extended.rs:2732–2762

**Commits** · `b1446c567`, `d584d7192`

- extended.rs L2732 (`crates/lucene-search/src/exec/extended.rs#L2732`) · M74719

<a id="extended-extended_resolve"></a>
## Extended resolve

For eager callers Rust reconstructs a leaf context, taking reader, maximum and similarity from explanation state when present. Complete or no-score mode drives exact iteration, applies live docs and appends ID and score or zero.

Output scales with surviving hits. Reader-dependent query forms require the corresponding context. This adapter is separate from streaming collection.

**Compared paths** · Weight.java:127–135,252–284, exec/extended.rs:2772–2823

**Commits** · `b1446c567`, `fc18e364b`

- extended.rs L2772 (`crates/lucene-search/src/exec/extended.rs#L2772`) · M74720

<a id="extended-extended_bits"></a>
## Extended bits

Rust unwraps only nested sole FILTER booleans with zero optional minimum. A dense numeric range may supply bits directly. Otherwise a no-score bulk marks words with no live mask and high padding bits are cleared.

One bit per segment document plus bulk scratch. Deletions remain for the caller. This helper serves consumers requiring materialized membership.

**Compared paths** · Weight.java:169–179,252–284, BooleanWeight.java:289–342, exec/extended.rs:2830–2887

**Commits** · `6ff29676c`, `e795e7001`

- extended.rs L2830 (`crates/lucene-search/src/exec/extended.rs#L2830`) · M74721, M74722

<a id="extended-extended_test_impacts"></a>
## Extended test impacts

The Rust fixture constructs frequency and norm pairs and checks empty, singleton, interleaved, equal and unsigned negative norm cases against literal expected merges.

Source assertions only. Tiny lists cover local ordering and accumulated frequency semantics.

**Compared paths** · SynonymQuery.java:480–577, exec/extended/tests.rs:4–36

**Commits** · `cf85e49ba`

- tests.rs L4 (`crates/lucene-search/src/exec/extended/tests.rs#L4`) · M74612, M74613

<a id="extended-extended_test_setup"></a>
## Extended test setup

A four-document context omits fields, readers and postings. Tests expect named illegal-state errors for three unrevised queries, absence of matching phrase, synonym, combined and blended scorers, and asymmetric index and DV side behavior with missing inputs.

Source assertions only. The checks are Rust builder outcomes. Java may supply an empty iterator where Rust has no scorer.

**Compared paths** · Query.java:67–69, IndexOrDocValuesQuery.java:175–209, SynonymQuery.java:333–339, exec/extended/tests.rs:39–92,261–324

**Commits** · `cf85e49ba`

- tests.rs L39 (`crates/lucene-search/src/exec/extended/tests.rs#L39`) · M74614, M74615, M74619, M74620

<a id="extended-extended_test_positions"></a>
## Extended test positions

Source checks absent and empty positional shapes, then seeks a pulsed singleton in both orders at gaps one and two, expects positive scores and checks the missing-position error. A wide slot's document IDs are compared to the sorted deduplicated union of individual phrases.

No execution. The fixture compares membership for the wide slot, with work proportional to combinations and collected IDs.

**Compared paths** · PhraseQuery.java:493–558, MultiPhraseQuery.java:270–311, exec/extended/tests.rs:98–254

**Commits** · `cf85e49ba`, `b3ebccf27`

- tests.rs L98 (`crates/lucene-search/src/exec/extended/tests.rs#L98`) · M74616, M74617, M74618

<a id="extended-extended_test_offsets"></a>
## Extended test offsets

The source asserts exact and sloppy behavior with a hole, a ten-slot case exceeding inline storage, and saturation of a shifted position at the signed integer boundary.

Artificial position lists isolate rebasing. They do not establish that the integer boundary can arise in a writable segment.

**Compared paths** · PhraseQuery.java:493–558, exec/extended/tests.rs:338–380

**Commits** · `cf85e49ba`

- tests.rs L338 (`crates/lucene-search/src/exec/extended/tests.rs#L338`) · M74622, M74623

<a id="extended-extended_test_fusion"></a>
## Extended test fusion

Literal assertions cover sigmoid tails, softplus cutoff and logit clamping. The rewrite fixture removes an explicit match-none clause, checks paired bounds and renormalized weights and covers one and zero survivors.

Source only. Fixtures use explicit terminal clauses and a small number of probabilities.

**Compared paths** · LogOddsFusionScorer.java:110–152, LogOddsFusionQuery.java:354–415, exec/extended/tests.rs:327–335,383–403

**Commits** · `cf85e49ba`

- tests.rs L327 (`crates/lucene-search/src/exec/extended/tests.rs#L327`) · M74621, M74624

<a id="extended-extended_test_norms"></a>
## Extended test norms

The Rust fixtures check default one and synthesize dense bytes. Every two-byte pair is compared against general arithmetic for four weight pairs under both rules on cold and warm lookups. They also exercise one-field, bounds and unsupported layout cases.

Source only. The oracle is the Rust general path. Exhaustive byte pairs do not exhaust floating weights or heterogeneous segment schemas.

**Compared paths** · MultiNormsLeafSimScorer.java:168–179,203–227, exec/extended/tests.rs:406–489

**Commits** · `cf85e49ba`, `449ac7ead`

- tests.rs L406 (`crates/lucene-search/src/exec/extended/tests.rs#L406`) · M74625, M74626, M74627

<a id="extended-extended_test_window"></a>
## Extended test window

The source constructs 20000 documents with dense and sparse tokens, variable or constant field lengths and a live mask. It compares document and score bits from a no-threshold queue walk with full batches for two unit members or one half-boosted member.

Source only. The test compares two Rust paths. It does not sweep high synonym counts, changing thresholds or all sparse distributions.

**Compared paths** · SynonymQuery.java:357–387,616–640, exec/extended/tests.rs:498–602

**Commits** · `cea55bc79`, `b3ebccf27`

- tests.rs L498 (`crates/lucene-search/src/exec/extended/tests.rs#L498`) · M74628

<a id="extended-sort_key_bound"></a>
## Sort key bound

This Rust extension identifies keyword terms for string or sorted-set keys and one-dimensional eight-byte points or numeric ranges for long keys. Index-or-DV delegates to the DV side. A term or equality range permits continuing with the next key.

Java's explicit primary range shortcut is the closest analogue. The Rust optimization assumes matching indexed values and sort columns as documented at lines 27–34.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:520–544, BooleanWeight.java:289–342, exec/sort_prefix.rs:58–113

**Commits** · `cea896d02`

- sort_prefix.rs L58 (`crates/lucene-search/src/exec/sort_prefix.rs#L58`) · M75388, M75389, M75390, M75391

<a id="extended-sort_key_read"></a>
## Sort key read

Rust opens numeric, sorted-numeric or keyword ordinal columns and declines addressed multi-valued layouts. Parent bits can map a document to its next parent or locate the last parent of a run. Reads return a numeric value or ordinal when present.

Random access depends on the DV encoding and parent-bit distance. Java declines the primary-key shortcut on block segments.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:520–544, exec/sort_prefix.rs:130–182, directory_reader.rs:1886–1926

**Commits** · `cea896d02`, `f3276236e`

- sort_prefix.rs L130 (`crates/lucene-search/src/exec/sort_prefix.rs#L130`) · M75392, M75393, M75394, M75395

<a id="extended-sort_key_interval"></a>
## Sort key interval

The Rust half-open interval uses two lower-bound searches with midpoint low plus half the difference. Descending keys reverse direction and exchange bounds. An inverted range is empty and a missing sentinel inside the requested interval declines folding.

O(log run length) key probes. Java's explicit query also supports a bounded sparse delegate for in-range missing keys.

**Compared paths** · IndexSortSortedNumericDocValuesRangeQuery.java:569–617, exec/sort_prefix.rs:187–224,272–288

**Commits** · `cea896d02`

- sort_prefix.rs L187 (`crates/lucene-search/src/exec/sort_prefix.rs#L187`) · M75396, M75398

<a id="extended-sort_keyword_run"></a>
## Sort keyword run

The Rust secondary keyword path advances to the first posting in the current run, reads its ordinal and binary-searches the ordinal interval. It checks the starting holder, last holder and absence of a following posting inside the original run.

Endpoint checks plus posting skips and logarithmic DV probes. Interior agreement relies on the indexed-key assumption. Java normally retains the term scorer.

**Compared paths** · TermQuery.java:120–174, BooleanWeight.java:289–342, exec/sort_prefix.rs:230–266

**Commits** · `cea896d02`, `f3276236e`

- sort_prefix.rs L230 (`crates/lucene-search/src/exec/sort_prefix.rs#L230`) · M75397

<a id="extended-sort_prefix_plan"></a>
## Sort prefix plan

Rust narrows a run along leading sort keys using each eligible clause once. The first ordinary keyword can use a postings proof. Parent-only keys allow block runs. A missing proof or a non-equality bound ends continuation. The result carries replaced clauses, parent mask and pinned key count. Required-clause traversal descends MUST and FILTER booleans.

Clause search repeats per key with linear used-index checks. Parent discovery precedes the sort check. Only eligible non-scoring clauses are replaced in the Boolean builder. Separate consumers can use the pin count for sorted collection.

**Compared paths** · BooleanWeight.java:289–342, TopFieldCollector.java:151–156, exec/sort_prefix.rs:316–402, exec/build.rs:1093–1110,1182–1201

**Commits** · `cea896d02`, `f3276236e`

- sort_prefix.rs L316 (`crates/lucene-search/src/exec/sort_prefix.rs#L316`) · M75399, M75400

