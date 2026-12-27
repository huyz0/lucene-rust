# Regular expression syntax, prefixes and compiled cache keys

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs65-pc65_55340"></a>
## Pc65 55340

Whole-term checks reject substrings. Dot consumes one scalar including supplementary characters. Malformed term probes include overlong and surrogate encodings.

Helper calls the tree matcher. It does not exercise compiled byte automata.

**Compared paths** · regexp/tests.rs:65–99 vs RegExp.java:1469–1471

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L65 (`crates/lucene-codecs/src/regexp/tests.rs#L65`) · M55340, M55341, M55342

<a id="pcodecs65-pc65_55343"></a>
## Pc65 55343

Verify zero, positive and optional repetition and stacked quantifiers including optional exact pair.

Java repeat parser loops after parsing the atom. Small examples only.

**Compared paths** · regexp/tests.rs:102–133 vs RegExp.java:1285–1311

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L102 (`crates/lucene-codecs/src/regexp/tests.rs#L102`) · M55343, M55344, M55345, M55346

<a id="pcodecs65-pc65_55347"></a>
## Pc65 55347

Listed, ranged and negated classes cover scalar membership. Escaped dash cannot open range. Closing bracket can become its endpoint. Dangling escapes fail.

Invalid range and missing delimiter are distinguished by the chosen endpoint.

**Compared paths** · regexp/tests.rs:136–196 vs RegExp.java:1320–1382

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L136 (`crates/lucene-codecs/src/regexp/tests.rs#L136`) · M55347, M55348, M55349, M55350, M55351, M55352, M55353

<a id="pcodecs65-pc65_55354"></a>
## Pc65 55354

Check digit, ASCII word and specific whitespace sets and complements inside and outside classes. Unknown letter escapes fail.

Examples include escaped backslash but do not exhaust all character codes.

**Compared paths** · regexp/tests.rs:199–229 vs RegExp.java:1385–1466

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L199 (`crates/lucene-codecs/src/regexp/tests.rs#L199`) · M55354, M55355

<a id="pcodecs65-pc65_55356"></a>
## Pc65 55356

Precedence, both-sided intersection, grouped quantifiers and empty and quoted strings match Java grammar.

Quoted examples include operators and missing terminator.

**Compared paths** · regexp/tests.rs:232–284 vs RegExp.java:1249–1283,1472–1482

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L232 (`crates/lucene-codecs/src/regexp/tests.rs#L232`) · M55356, M55357, M55358, M55359, M55360

<a id="pcodecs65-pc65_55361"></a>
## Pc65 55361

Hash denotes empty language, at sign any string, tilde is ordinary under ALL.

Deprecated complement is outside the tested grammar.

**Compared paths** · regexp/tests.rs:287–314 vs RegExp.java:418,1314–1317,1469–1472

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L287 (`crates/lucene-codecs/src/regexp/tests.rs#L287`) · M55361, M55362, M55363

<a id="pcodecs65-pc65_55364"></a>
## Pc65 55364

Check fixed digits, unequal-width leading zeros, reversed bounds, malformed interval separators and missing automaton provider.

Rust folds provider failure into parsing. Java resolves names during automaton creation.

**Compared paths** · regexp/tests.rs:317–374 vs RegExp.java:736–754,1483–1514

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L317 (`crates/lucene-codecs/src/regexp/tests.rs#L317`) · M55364, M55365, M55366, M55367, M55368

<a id="pcodecs65-pc65_55369"></a>
## Pc65 55369

Nested alternatives, escaped operators, empty input and leading operator literals contrast with missing operands after trailing operators.

First atom consumed before checking infix operator. Only ordinary ASCII offsets here.

**Compared paths** · regexp/tests.rs:377–431 vs RegExp.java:1249–1289,1517–1528

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L377 (`crates/lucene-codecs/src/regexp/tests.rs#L377`) · M55369, M55370, M55371, M55372, M55373, M55374, M55375

<a id="pcodecs65-pc65_55376"></a>
## Pc65 55376

Unbalanced group and class checks include empty class cases. Display fixture checks nine variants and exact inverted-repeat wording.

InvalidRange display is covered separately at 628–637.

**Compared paths** · regexp/tests.rs:434–502 vs RegExp.java:567–569,1320–1335,1480–1482

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L434 (`crates/lucene-codecs/src/regexp/tests.rs#L434`) · M55376, M55377, M55378, M55379, M55380

<a id="pcodecs65-pc65_55381"></a>
## Pc65 55381

Exercise exact, zero, open and bounded repeats alone and with groups or following stars.

Endpoint probes check inclusive bounds at small sizes.

**Compared paths** · regexp/tests.rs:507–559 vs RegExp.java:1285–1311

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L507 (`crates/lucene-codecs/src/regexp/tests.rs#L507`) · M55381, M55382, M55383, M55384, M55385, M55386, M55387

<a id="pcodecs65-pc65_55388"></a>
## Pc65 55388

Nested bounded failure and nullable inner repetition exercise termination of the tree matcher.

Negative assertion cannot distinguish work budget exhaustion from proof of rejection. Java constructs an automaton.

**Compared paths** · regexp/tests.rs:568–579 vs RegExp.java:1285–1311

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L568 (`crates/lucene-codecs/src/regexp/tests.rs#L568`) · M55388, M55389

<a id="pcodecs65-pc65_55390"></a>
## Pc65 55390

Missing brace, absent integers, descending repeat bounds, overlarge counts and inverted class ranges must fail. Equal endpoints remain legal.

Java parseInt overflow and Rust integer error agree on rejection. Message equality only explicitly tested for selected errors.

**Compared paths** · regexp/tests.rs:582–637 vs RegExp.java:1291–1308,1172–1192,1498–1513

**Commits** · `b9010ed12`, `eb76a889c`, `03b6c7c59`

- tests.rs L582 (`crates/lucene-codecs/src/regexp/tests.rs#L582`) · M55390, M55391, M55392, M55393, M55394, M55395

<a id="pcodecs65-pc65_55396"></a>
## Pc65 55396

Prefix helper probes literals, optional stops, mandatory group repetition, alternatives, arbitrary leading classes and intersection choosing the stronger prefix.

Rust uses syntax. Java common-prefix extraction follows automaton transitions. Conservative short prefixes can still be correct.

**Compared paths** · regexp/tests.rs:641–691 vs Operations.java:1149–1213

**Commits** · `eb76a889c`, `03b6c7c59`, `61e3308b4`

- tests.rs L641 (`crates/lucene-codecs/src/regexp/tests.rs#L641`) · M55396, M55397, M55398, M55399, M55400, M55401, M55402, M55403

<a id="pcodecs65-pc65_55404"></a>
## Pc65 55404

For six patterns verify selected witnesses match and begin with the literal prefix.

Only listed positive witnesses covered.

**Compared paths** · regexp/tests.rs:694–717 vs Operations.java:1149–1213

**Commits** · `eb76a889c`, `03b6c7c59`, `61e3308b4`

- tests.rs L694 (`crates/lucene-codecs/src/regexp/tests.rs#L694`) · M55404

<a id="pcodecs65-pc65_55405"></a>
## Pc65 55405

Generate 341 candidate words over four symbols through length four. For each rejected prefix check no listed extension is accepted by the tree matcher.

Finite corpus and shared matcher. Includes patterns without positive witnesses.

**Compared paths** · regexp/tests.rs:726–765 vs AutomatonTermsEnum.java:206–232

**Commits** · `eb76a889c`, `03b6c7c59`, `61e3308b4`

- tests.rs L726 (`crates/lucene-codecs/src/regexp/tests.rs#L726`) · M55405

<a id="pcodecs65-pc65_55406"></a>
## Pc65 55406

Check earliest dead offsets for literals, dot and digit classes. Require a valid UTF-8 boundary on accented input. Test universal and empty languages.

Dead-prefix search is a Rust helper. Java walks byte transitions directly.

**Compared paths** · regexp/tests.rs:768–820 vs AutomatonTermsEnum.java:206–232

**Commits** · `eb76a889c`, `03b6c7c59`, `61e3308b4`

- tests.rs L768 (`crates/lucene-codecs/src/regexp/tests.rs#L768`) · M55406, M55407, M55408, M55409

<a id="pcodecs65-pc65_55410"></a>
## Pc65 55410

Lossy byte input parses. Toggle individual syntax bits and check angle errors. Compare compiled behavior for the same ampersand text under ALL and zero.

Ordinary flag separation does not cover literal source strings containing embedded key delimiters.

**Compared paths** · regexp/tests.rs:823–863 vs RegExp.java:555–569,1253–1262,1469–1495

**Commits** · `eb76a889c`, `03b6c7c59`, `61e3308b4`

- tests.rs L823 (`crates/lucene-codecs/src/regexp/tests.rs#L823`) · M55410, M55411

<a id="pcodecs65-pc65_55412"></a>
## Pc65 55412

Format ten typed errors with positions, bounds, escaped letters or missing names.

Rendering uses supplied parser positions. Input indexing depends on implementation.

**Compared paths** · regexp.rs:185–214 vs RegExp.java:567–569,1293–1306,1450–1454

**Commits** · `b9010ed12`, `6ab95984d`, `886b61bd4`, `61e3308b4`

- regexp.rs L185 (`crates/lucene-codecs/src/regexp.rs#L185`) · M55412

<a id="pcodecs65-pc65_55413"></a>
## Pc65 55413

Ignore source and compiled state in cache equality. Enclosing pattern compares parsed trees.

Memoization state should not determine equality. Global lookup uses a separate source key.

**Compared paths** · regexp.rs:285–287 vs RegexpQuery.java:175–193

**Commits** · `b9010ed12`, `6ab95984d`, `886b61bd4`, `61e3308b4`

- regexp.rs L285 (`crates/lucene-codecs/src/regexp.rs#L285`) · M55413

<a id="pcodecs65-pc65_55414"></a>
## Pc65 55414

Use process-wide mutex and vector initialized once. Charge source length plus reported automaton memory with saturating addition.

64 entries, 16 MiB production budget and quarter-budget admission. Excludes allocator metadata and external live references. Java constructs per query.

**Compared paths** · regexp.rs:305–321 vs RegexpQuery.java:175–193

**Commits** · `b9010ed12`, `6ab95984d`, `886b61bd4`, `61e3308b4`

- regexp.rs L305 (`crates/lucene-codecs/src/regexp.rs#L305`) · M55414, M55415

<a id="pcodecs65-pc65_55416"></a>
## Pc65 55416

Byte constructors decode lossily then delegate to string parser with ALL or supplied syntax flags.

Pattern decoding is independent of malformed candidate term handling.

**Compared paths** · regexp.rs:333–353 vs RegexpQuery.java:175–193

**Commits** · `b9010ed12`, `6ab95984d`, `886b61bd4`, `61e3308b4`

- regexp.rs L333 (`crates/lucene-codecs/src/regexp.rs#L333`) · M55416, M55417, M55418

<a id="pcodecs65-pc65_55419"></a>
## Pc65 55419

Short-circuit empty input, collect scalar characters, parse union and reject trailing input. Cache source is raw for ALL and text-prefixed otherwise.

Source key construction, syntax validation and UTF-16 offsets differ from Java.

**Compared paths** · regexp.rs:355–386 vs RegExp.java:555–574

**Commits** · `b9010ed12`, `6ab95984d`, `886b61bd4`, `61e3308b4`

- regexp.rs L355 (`crates/lucene-codecs/src/regexp.rs#L355`) · M55419

