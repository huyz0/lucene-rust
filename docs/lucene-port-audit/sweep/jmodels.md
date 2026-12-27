# Java similarities and scoring models

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="jmodels-after-effects"></a>
## After effects

Java’s abstract score-times-one-plus-frequency and explanation operations become enum methods. B computes (total frequency + 2)/(document frequency + 1), L returns one. Explanation divides by 1+tfn and B retains both normalized-frequency children and original count values.

Constant arithmetic for ordinary valid counts. Java short display codes identify the model. Rust’s explanation labels use expanded names.

**Compared paths** · AfterEffect.java:39–48, AfterEffectB.java:29–51, AfterEffectL.java:29–44 and similarities.rs:1019–1067

**Commits** · `e732cd178`, `bd10e7071`

- AfterEffect.java L39 (`java/core/src/java/org/apache/lucene/search/similarities/AfterEffect.java#L39`) · M22080, M22081, M22082
- AfterEffectB.java L29 (`java/core/src/java/org/apache/lucene/search/similarities/AfterEffectB.java#L29`) · M22083, M22084, M22085, M22086
- AfterEffectL.java L29 (`java/core/src/java/org/apache/lucene/search/similarities/AfterEffectL.java#L29`) · M22087, M22088, M22089, M22090

<a id="jmodels-axiomatic-parameters"></a>
## Axiomatic parameters

Both enforce finite s and k in [0,1] and reject negative query lengths, admitting zero. Java overloads provide defaults s=0.25, k=0.35, length 1. Rust takes explicit parameters with a variant and overlap setting. Enum dispatch implements the abstract factors and their explanations.

The Rust constructor admits combinations beyond individual Java overloads. Compare with matched parameters.

**Compared paths** · Axiomatic.java:53–102,171–228 and similarities.rs:1830–1901

**Commits** · `e732cd178`, `bd10e7071`

- Axiomatic.java L53 (`java/core/src/java/org/apache/lucene/search/similarities/Axiomatic.java#L53`) · M22091, M22092, M22093, M22094, M22095, M22099, M22100, M22101, M22102, M22103, M22104, M22105, M22106, M22107, M22108

<a id="jmodels-axiomatic-score"></a>
## Axiomatic score

Both multiply tf, length, mixed and idf components then subtract gamma, apply boost and floor at zero. Explanations list the parameters and components, preserve the unclamped value and wrap a boost or negative result separately.

Bounded work per statistic. Explanation constructs and reevaluates components. Agreement of formulas does not establish identical transcendental rounding.

**Compared paths** · Axiomatic.java:106–169 and similarities.rs:1949–1964,2043–2113

**Commits** · `e732cd178`, `bd10e7071`

- Axiomatic.java L106 (`java/core/src/java/org/apache/lucene/search/similarities/Axiomatic.java#L106`) · M22096, M22097, M22098

<a id="jmodels-axiomatic-f1"></a>
## Axiomatic f1

F1 increments frequency before nested logarithms and uses (avgdl+s)/(avgdl+dl×s), unit mixed factor and zero gamma. Both ports use either power k or natural log of (N+1)/df according to variant.

The frequency shift matters for low counts. Division assumes valid collection statistics. Parameters are per scorer.

**Compared paths** · AxiomaticF1EXP.java:34–86, AxiomaticF1LOG.java:34–77 and similarities.rs:1893–1949

**Commits** · `e732cd178`

- AxiomaticF1EXP.java L34 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF1EXP.java#L34`) · M22109, M22110, M22111, M22112, M22113, M22114, M22115, M22116, M22117
- AxiomaticF1LOG.java L34 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF1LOG.java#L34`) · M22122, M22123, M22124, M22125, M22126, M22127, M22128, M22129

<a id="jmodels-axiomatic-f2"></a>
## Axiomatic f2

Both set standalone tf and length to one, combine frequency and length as freq/(freq+s+s×dl/avgdl), and choose the same power or log idf. Gamma vanishes.

Length normalization is inside the denominator. Do not apply a second length multiplier. Zero frequency with s zero is outside ordinary matching input.

**Compared paths** · AxiomaticF2EXP.java:34–85, AxiomaticF2LOG.java:33–75 and similarities.rs:1901–1957

**Commits** · `e732cd178`

- AxiomaticF2EXP.java L34 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF2EXP.java#L34`) · M22134, M22135, M22136, M22137, M22138, M22139, M22140, M22141, M22142
- AxiomaticF2LOG.java L33 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF2LOG.java#L33`) · M22147, M22148, M22149, M22150, M22151, M22152, M22153, M22154

<a id="jmodels-axiomatic-f3"></a>
## Axiomatic f3

Both use the shifted nested-log frequency and unit length factors. The length penalty is (dl−queryLen)×s×queryLen/avgdl with power or log idf. Rust widens the query length for the arithmetic.

When the penalty dominates, the shared clamp matters. A shorter document can instead yield a negative penalty.

**Compared paths** · AxiomaticF3EXP.java:38–86, AxiomaticF3LOG.java:37–75 and similarities.rs:1893–1964

**Commits** · `e732cd178`

- AxiomaticF3EXP.java L38 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF3EXP.java#L38`) · M22159, M22160, M22161, M22162, M22163, M22164, M22165, M22166
- AxiomaticF3LOG.java L37 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF3LOG.java#L37`) · M22171, M22172, M22173, M22174, M22175, M22176, M22177

<a id="jmodels-axiomatic-explanations"></a>
## Axiomatic explanations

Rust centralizes six sets of Java explanations. F1 records raw frequency and document and average length. F2 puts these under the mixed factor. F3 reports unit length and mixed factors. All include N and df under the chosen IDF expression.

Descriptions inherit the simplified Java tf wording. Numeric evaluation still increments the frequency before taking logs. This is explanation work only.

**Compared paths** · AxiomaticF1EXP, F1LOG, F2EXP, F2LOG, F3EXP and F3LOG component explanations and similarities.rs:1964–2042

**Commits** · `bd10e7071`, `e732cd178`

- AxiomaticF1EXP.java L88 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF1EXP.java#L88`) · M22118, M22119, M22120, M22121
- AxiomaticF1LOG.java L79 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF1LOG.java#L79`) · M22130, M22131, M22132, M22133
- AxiomaticF2EXP.java L87 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF2EXP.java#L87`) · M22143, M22144, M22145, M22146
- AxiomaticF2LOG.java L77 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF2LOG.java#L77`) · M22155, M22156, M22157, M22158
- AxiomaticF3EXP.java L88 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF3EXP.java#L88`) · M22167, M22168, M22169, M22170
- AxiomaticF3LOG.java L77 (`java/core/src/java/org/apache/lucene/search/similarities/AxiomaticF3LOG.java#L77`) · M22178, M22179, M22180, M22181

<a id="jmodels-bm25-parameters"></a>
## Bm25 parameters

Default k1=1.2 and b=0.75, overlap handling and getters agree. Java and Rust reject non-finite or negative k1 and b outside [0,1] including NaN.

The model permits k1 zero and endpoint b. Descriptive strings are separate from validation and scoring.

**Compared paths** · BM25Similarity.java:46–84,308–327 and similarities.rs:285–331

**Commits** · `e732cd178`

- BM25Similarity.java L46 (`java/core/src/java/org/apache/lucene/search/similarities/BM25Similarity.java#L46`) · M22182, M22183, M22184, M22199, M22200, M22201

<a id="jmodels-bm25-statistics"></a>
## Bm25 statistics

Both compute smoothed log IDF with field document count and average length from total term frequency divided by that count, narrowing after double arithmetic. A scorer builds 256 normalization inverses and multiplies boost by summed IDF. Rust retains term stats for deferred explanation.

Table setup is fixed per scorer, IDF work scales with term count. Correct field and reader scope are caller obligations. Java builds the IDF explanation during setup.

**Compared paths** · BM25Similarity.java:102–150,172–192 and similarities.rs:328–431, explain.rs:1248

**Commits** · `e732cd178`, `bd10e7071`

- BM25Similarity.java L102 (`java/core/src/java/org/apache/lucene/search/similarities/BM25Similarity.java#L102`) · M22186, M22187, M22188, M22190

<a id="jmodels-bm25-scalar-bulk"></a>
## Bm25 scalar bulk

Both index by unsigned norm byte and evaluate weight minus weight divided by one plus frequency times inverse. Java separates inverse lookup and batch arithmetic. Rust exposes the table and weight, with a reusable output helper for integer frequencies.

Batch specialization depends on the caller. Fractional phrase frequencies should be checked through their own scoring path. Source alone gives no vectorization guarantee.

**Compared paths** · BM25Similarity.java:221–262 and similarities.rs:344–356, similarity.rs:254–283

**Commits** · `e732cd178`, `7867edc49`

- BM25Similarity.java L221 (`java/core/src/java/org/apache/lucene/search/similarities/BM25Similarity.java#L221`) · M22192, M22193, M22194, M22195

<a id="jmodels-bm25-explain"></a>
## Bm25 explain

Java and Rust conditionally include boost, IDF and tf. Both label decoded length approximate for bytes above 39, show k1, b and average length and reconstruct tf using the inverse. Rust obtains the root score from its scalar scorer.

Explanation may rebuild the term details. The threshold refers to encoded length, not document id.

**Compared paths** · BM25Similarity.java:263–306 and similarities.rs:356–375, explain.rs:1100–1159

**Commits** · `bd10e7071`, `e732cd178`

- BM25Similarity.java L263 (`java/core/src/java/org/apache/lucene/search/similarities/BM25Similarity.java#L263`) · M22196, M22197, M22198

<a id="jmodels-basic-model-interface"></a>
## Basic model interface

The abstract score, explanation and model identity become enum dispatch. Normalized frequency and the precombined after-effect factor enter the same scoring operation.

Short Java model names and full explanation labels have different roles. These methods do not traverse postings.

**Compared paths** · BasicModel.java:32–48 and similarities.rs:889–947

**Commits** · `e732cd178`, `bd10e7071`

- BasicModel.java L32 (`java/core/src/java/org/apache/lucene/search/similarities/BasicModel.java#L32`) · M22202, M22203, M22204, M22205

<a id="jmodels-basic-model-g"></a>
## Basic model g

Both smooth total frequency by one and form lambda=F/(N+F). Two base-two logs enter the same rearranged expression B−(B−A)/(1+tfn), scaled by the after-effect factor. Explanations reconstruct lambda and show the underlying model value.

Constant per score with logarithm costs. Preserving operation order matters at extreme frequencies.

**Compared paths** · BasicModelG.java:33–75 and similarities.rs:900–913,946–972

**Commits** · `e732cd178`, `bd10e7071`

- BasicModelG.java L33 (`java/core/src/java/org/apache/lucene/search/similarities/BasicModelG.java#L33`) · M22206, M22207, M22208, M22209

<a id="jmodels-basic-model-information"></a>
## Basic model information

IF uses total term frequency and an outer one-plus ratio. In uses document frequency. Ine estimates occupied documents by a power of (N−1)/N. All apply the same saturation factor and explanations undo the combined after effect.

Ine adds a power and subtraction sensitive to rounding at large N. The mathematical form agrees. No numerical error bound is inferred.

**Compared paths** · BasicModelIF.java:31–59, BasicModelIn.java:31–57, BasicModelIne.java:31–67 and similarities.rs:914–1015

**Commits** · `e732cd178`, `bd10e7071`

- BasicModelIF.java L31 (`java/core/src/java/org/apache/lucene/search/similarities/BasicModelIF.java#L31`) · M22210, M22211, M22212, M22213
- BasicModelIn.java L31 (`java/core/src/java/org/apache/lucene/search/similarities/BasicModelIn.java#L31`) · M22214, M22215, M22216, M22217
- BasicModelIne.java L31 (`java/core/src/java/org/apache/lucene/search/similarities/BasicModelIne.java#L31`) · M22218, M22219, M22220, M22221

<a id="jmodels-basic-statistics"></a>
## Basic statistics

Java stores field and boost and populates counts and average through setters. Rust constructs fields directly from collection and term statistics and optionally stores collection probability. Field selection occurs before constructing this numeric record.

The record has fixed size. Multi-term models create one per statistic. Java’s separate field name need not be duplicated in each Rust record.

**Compared paths** · BasicStats.java:50–116 and similarities.rs:725–735,850–882

**Commits** · `e732cd178`

- BasicStats.java L50 (`java/core/src/java/org/apache/lucene/search/similarities/BasicStats.java#L50`) · M22222, M22223, M22224, M22225, M22226, M22227, M22228, M22229, M22230, M22231, M22232, M22233

<a id="jmodels-boolean-model"></a>
## Boolean model

Both create a constant scorer returning the query boost regardless of frequency or norm. Its explanation contains one boost child.

The chosen model must reach scorer construction. EX81 identifies a collapse route that can bypass it.

**Compared paths** · BooleanSimilarity.java:34–59 and similarities.rs:627–658

**Commits** · `e732cd178`, `bd10e7071`

- BooleanSimilarity.java L34 (`java/core/src/java/org/apache/lucene/search/similarities/BooleanSimilarity.java#L34`) · M22234, M22235, M22236, M22237, M22238

<a id="jmodels-classic-components"></a>
## Classic components

Both support overlap configuration and narrow square-root tf and reciprocal-square-root length after double arithmetic.

Raw length zero requires separate table handling. Per-document scoring uses the normalized table.

**Compared paths** · ClassicSimilarity.java:30–53 and similarities.rs:483–514

**Commits** · `e732cd178`

- ClassicSimilarity.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/ClassicSimilarity.java#L30`) · M22239, M22240, M22241, M22242

<a id="jmodels-classic-idf"></a>
## Classic idf

Java and Rust add one to both counts before division and one to the logarithm before narrowing. Rust retains term statistics to construct idf details on demand and identifies the model by simple_name.

Constant arithmetic per term. Deferred explanation shifts cost to callers inspecting scores.

**Compared paths** · ClassicSimilarity.java:55–75 and similarities.rs:495–514,542–561

**Commits** · `e732cd178`, `bd10e7071`

- ClassicSimilarity.java L55 (`java/core/src/java/org/apache/lucene/search/similarities/ClassicSimilarity.java#L55`) · M22243, M22244, M22245

<a id="jmodels-dfi-guard"></a>
## Dfi guard

The same smoothed collection expectation gates the measure in both score and explanation. At or below expectation both return zero. Above it both use boost times log base two of one plus the selected measure.

No document-frequency loop. Rust uses an enum for the three built-in measures. Custom Java implementations need separate porting.

**Compared paths** · DFISimilarity.java:54–128 and similarities.rs:1469–1551

**Commits** · `e732cd178`, `bd10e7071`

- DFISimilarity.java L54 (`java/core/src/java/org/apache/lucene/search/similarities/DFISimilarity.java#L54`) · M22246, M22247, M22248, M22249, M22250, M22251

<a id="jmodels-dfr-components"></a>
## Dfr components

The Rust constructor takes non-null typed components and checks the normalization parameters. Both paths normalize frequency first, compute the after-effect numerator once and pass it to the basic model. Both expose the component choices and split them in the explanation.

Constant operations per match. Explain recalculates some components. This comparison concerns built-in configurations.

**Compared paths** · DFRSimilarity.java:95–181 and similarities.rs:1200–1261

**Commits** · `e732cd178`, `bd10e7071`

- DFRSimilarity.java L95 (`java/core/src/java/org/apache/lucene/search/similarities/DFRSimilarity.java#L95`) · M22252, M22253, M22254, M22255, M22256, M22257, M22258, M22259, M22260

<a id="jmodels-ib-distributions"></a>
## Ib distributions

LL uses negative log of the ratio. SPL handles exponent rounding to one and exact equality of the power and lambda using adjacent floats. The Rust 10.6 branch clamps negative scores to zero while preserving NaN.

Version selection matters. The older Rust host path intentionally omits the clamp. Constant-cost work including a power for SPL.

**Compared paths** · Distribution.java:30–44, DistributionLL.java:30–39, DistributionSPL.java:34–67 and similarities.rs:1264–1318

**Commits** · `e732cd178`, `8f84e60f4`, `765f4159c`

- Distribution.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/Distribution.java#L30`) · M22261, M22262, M22263, M22264
- DistributionLL.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/DistributionLL.java#L30`) · M22265, M22266, M22267
- DistributionSPL.java L34 (`java/core/src/java/org/apache/lucene/search/similarities/DistributionSPL.java#L34`) · M22268, M22269, M22270

<a id="jmodels-ib-composition"></a>
## Ib composition

Distribution, lambda and normalization fields replace Java getters. Both use normalized frequency and widened lambda for scoring. The distribution explanation child intentionally uses the rounded normalization explanation value.

Explanation children may round differently from intermediate scoring values on both sides. Each score evaluates one distribution.

**Compared paths** · IBSimilarity.java:88–174 and similarities.rs:1377–1444

**Commits** · `e732cd178`, `bd10e7071`

- IBSimilarity.java L88 (`java/core/src/java/org/apache/lucene/search/similarities/IBSimilarity.java#L88`) · M22271, M22272, M22273, M22274, M22275, M22276, M22277, M22278, M22279

<a id="jmodels-dfi-measures"></a>
## Dfi measures

Three enum branches preserve squared residual over expectation, residual over expectation and residual over square root of expectation. Java abstract methods and short names become component variants.

The caller applies the expectation threshold. This does not prove identical floating-point library results.

**Compared paths** · Independence.java:30–41, IndependenceChiSquared.java:30–39, IndependenceSaturated.java:29–38, IndependenceStandardized.java:30–39 and similarities.rs:1447–1466

**Commits** · `e732cd178`

- Independence.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/Independence.java#L30`) · M22280, M22281, M22282
- IndependenceChiSquared.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/IndependenceChiSquared.java#L30`) · M22283, M22284, M22285
- IndependenceSaturated.java L29 (`java/core/src/java/org/apache/lucene/search/similarities/IndependenceSaturated.java#L29`) · M22286, M22287, M22288
- IndependenceStandardized.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/IndependenceStandardized.java#L30`) · M22289, M22290, M22291

<a id="jmodels-indri-language-model"></a>
## Indri language model

Both no-argument defaults select unsmoothed collection probability and mu 2000. The logarithm of the smoothed ratio omits boost even though an explanation can show it. Java’s mu-only overload inherits the base model, so matching it requires passing Default explicitly in Rust.

Selecting Indri versus Default affects rare terms. The formula comparison assumes the same collection model. Negative log scores are inherent here.

**Compared paths** · IndriDirichletSimilarity.java:41–117 and similarities.rs:1553–1571,1755–1826

**Commits** · `e732cd178`, `bd10e7071`

- IndriDirichletSimilarity.java L41 (`java/core/src/java/org/apache/lucene/search/similarities/IndriDirichletSimilarity.java#L41`) · M22292, M22293, M22294, M22295, M22296, M22297, M22298, M22299, M22300, M22301, M22302, M22303

<a id="jmodels-dirichlet-language-model"></a>
## Dirichlet language model

Both validate finite nonnegative mu and default to 2000. They sum term and length logarithms, multiply by boost and return only strictly positive results. Explanation details reconstruct both components.

Both permit zero mu. An indeterminate sum falls through to zero. No per-document scan of the collection.

**Compared paths** · LMDirichletSimilarity.java:41–135 and similarities.rs:1576–1687

**Commits** · `e732cd178`, `bd10e7071`

- LMDirichletSimilarity.java L41 (`java/core/src/java/org/apache/lucene/search/similarities/LMDirichletSimilarity.java#L41`) · M22304, M22305, M22306, M22307, M22308, M22309, M22310, M22311, M22312, M22313

<a id="jmodels-jelinek-mercer"></a>
## Jelinek mercer

Both restrict lambda to (0,1] and compute one minus lambda at single precision before promoting it into the logged ratio. The explanation shows the probability and document terms.

The same fixed-cost scorer applies across field sizes. This comparison is for validated constructors.

**Compared paths** · LMJelinekMercerSimilarity.java:45–117 and similarities.rs:1690–1752

**Commits** · `e732cd178`, `bd10e7071`

- LMJelinekMercerSimilarity.java L45 (`java/core/src/java/org/apache/lucene/search/similarities/LMJelinekMercerSimilarity.java#L45`) · M22314, M22315, M22316, M22317, M22318, M22319, M22320, M22321

<a id="jmodels-language-statistics"></a>
## Language statistics

Java extends BasicStats with a cached probability. Rust stores it in BasicStats for all models, filling it for the chosen language model. The default adds one in double precision to both counts. Explanations recalculate probability and names are model-specific.

One scalar per term statistic in Rust, including for base models that do not need it. Built-in enum choices cover default and Indri.

**Compared paths** · LMSimilarity.java:45–157 and similarities.rs:725–762,850–884,1553–1572,1665–1672

**Commits** · `e732cd178`, `bd10e7071`

- LMSimilarity.java L45 (`java/core/src/java/org/apache/lucene/search/similarities/LMSimilarity.java#L45`) · M22322, M22323, M22324, M22325, M22326, M22327, M22328, M22329, M22330, M22331, M22332, M22333, M22334, M22335, M22336, M22337

<a id="jmodels-ib-lambda"></a>
## Ib lambda

Both build a smoothed DF or total term frequency ratio over number of documents, narrow to float and move exact unity down for DF and up for TTF. Count explanations keep the integer inputs.

The guard handles rounding at large document counts and prevents a singular SPL denominator.

**Compared paths** · Lambda.java:30–43, LambdaDF.java:29–52, LambdaTTF.java:29–55 and similarities.rs:1320–1375

**Commits** · `e732cd178`, `bd10e7071`

- Lambda.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/Lambda.java#L30`) · M22338, M22339, M22340, M22341
- LambdaDF.java L29 (`java/core/src/java/org/apache/lucene/search/similarities/LambdaDF.java#L29`) · M22342, M22343, M22344, M22345
- LambdaTTF.java L29 (`java/core/src/java/org/apache/lucene/search/similarities/LambdaTTF.java#L29`) · M22346, M22347, M22348, M22349

<a id="jmodels-multi-similarity"></a>
## Multi similarity

Rust rejects an empty model list at construction. Both use the first model for indexing norms, construct a scorer per model and accumulate float scores in double. Both produce one explanation per child and compute the score again for the parent.

Cost scales with the sum of child work. All children must interpret the same encoded norm.

**Compared paths** · MultiSimilarity.java:37–81 and similarities.rs:828–847,2191–2236

**Commits** · `e732cd178`, `bd10e7071`

- MultiSimilarity.java L37 (`java/core/src/java/org/apache/lucene/search/similarities/MultiSimilarity.java#L37`) · M22350, M22351, M22352, M22353, M22354, M22355

<a id="jmodels-normalization-contract"></a>
## Normalization contract

Concrete Rust variants implement the abstract normalization contract. None returns raw frequency and shows the same constant one as Java in its explanation.

An IB child diagnostic may consequently receive one where scoring sees a different frequency. This is shared behavior.

**Compared paths** · Normalization.java:31–84 and similarities.rs:1070–1079,1104–1143

**Commits** · `e732cd178`, `bd10e7071`

- Normalization.java L31 (`java/core/src/java/org/apache/lucene/search/similarities/Normalization.java#L31`) · M22356, M22357, M22358, M22359, M22360, M22361, M22362, M22363

<a id="jmodels-normalization-h1-h2"></a>
## Normalization h1 h2

Both default c to one and check finite nonnegative values. H1 scales by the length ratio, H2 applies a base-two logarithm after adding one. Explanation inputs include c in both implementations.

Fixed arithmetic per score with a logarithm for H2. Rust validation is performed by checked when constructing the composite model.

**Compared paths** · NormalizationH1.java:41–85, NormalizationH2.java:42–86 and similarities.rs:1083–1159

**Commits** · `e732cd178`, `bd10e7071`

- NormalizationH1.java L41 (`java/core/src/java/org/apache/lucene/search/similarities/NormalizationH1.java#L41`) · M22364, M22365, M22366, M22367, M22368, M22369
- NormalizationH2.java L42 (`java/core/src/java/org/apache/lucene/search/similarities/NormalizationH2.java#L42`) · M22370, M22371, M22372, M22373, M22374, M22375

<a id="jmodels-normalization-h3"></a>
## Normalization h3

Default mu 800, restrictions and frequency smoothing agree. Both use float for the collection ratio and multiplication by mu and then double for the adjusted frequency and length. Explanations narrow the counts.

Large token totals lose integer precision in the same subexpression. Double precision throughout would change the reference calculation.

**Compared paths** · NormalizationH3.java:30–83 and similarities.rs:1083–1119,1160–1178

**Commits** · `e732cd178`, `bd10e7071`

- NormalizationH3.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/NormalizationH3.java#L30`) · M22376, M22377, M22378, M22379, M22380, M22381

<a id="jmodels-normalization-z"></a>
## Normalization z

Both default to 0.30 and require an exponent strictly between zero and one half. The score multiplies frequency by the length ratio raised to z. Explanation inputs include lengths and exponent.

No extra collection work. The power implementation can depend on platform.

**Compared paths** · NormalizationZ.java:30–78 and similarities.rs:1083–1120,1179–1196

**Commits** · `e732cd178`, `bd10e7071`

- NormalizationZ.java L30 (`java/core/src/java/org/apache/lucene/search/similarities/NormalizationZ.java#L30`) · M22382, M22383, M22384, M22385, M22386, M22387

<a id="jmodels-per-field-model"></a>
## Per field model

Java delegates using the field on invert state or collection statistics. Rust has a separate field argument and resolves a hash map with a fallback. It also delegates score specializations by field.

Correct routing requires a consistent field argument. Expected lookup cost includes hashing the field name. Configured overrides require one entry each.

**Compared paths** · PerFieldSimilarityWrapper.java:34–48 and similarities.rs:2240–2332

**Commits** · `e732cd178`, `ad8a0d572`

- PerFieldSimilarityWrapper.java L34 (`java/core/src/java/org/apache/lucene/search/similarities/PerFieldSimilarityWrapper.java#L34`) · M22388, M22389, M22390, M22391

<a id="jmodels-raw-frequency"></a>
## Raw frequency

Overlap configuration affects indexing. The scorer uses only boost times term frequency, ignoring the stored norm in both languages.

Fixed cost independent of statistics counts.

**Compared paths** · RawTFSimilarity.java:26–44 and similarities.rs:667–716

**Commits** · `e732cd178`

- RawTFSimilarity.java L26 (`java/core/src/java/org/apache/lucene/search/similarities/RawTFSimilarity.java#L26`) · M22392, M22393, M22394, M22395

<a id="jmodels-similarity-norm"></a>
## Similarity norm

Both default to discounting overlaps. DOCS uses unique terms, otherwise length minus overlaps or full length. Rust widens a signed encoded byte just as Java does. Rust also clamps negative counts before encoding.

The clamp affects invalid inversion states. Overlap is bounded by length in normal indexing. Per-field computation is constant time.

**Compared paths** · Similarity.java:105–163 and lucene-index/src/similarity.rs:75–102

**Commits** · `65887edd6`

- Similarity.java L105 (`java/core/src/java/org/apache/lucene/search/similarities/Similarity.java#L105`) · M22396, M22397, M22398, M22399

<a id="jmodels-similarity-score-contract"></a>
## Similarity score contract

Rust trait objects replace the Java nested scalar and bulk scorer classes. Both default to the scalar formula with a frequency explanation child. Java accepts an explicit size, Rust clears the destination and zips the input slices.

Equal logical lengths are needed for corresponding results. Rust stops at the shorter slice and can reuse the output capacity. Check specializations separately.

**Compared paths** · Similarity.java:176–269 and similarities.rs:133–187

**Commits** · `e732cd178`, `e9bee5e6a`, `bd10e7071`

- Similarity.java L176 (`java/core/src/java/org/apache/lucene/search/similarities/Similarity.java#L176`) · M22400, M22401, M22402, M22403, M22404, M22405, M22406, M22407

<a id="jmodels-base-similarity-factory"></a>
## Base similarity factory

Both build one statistics record per term and compute average length as total tokens divided by document count in double. Both unwrap a single scorer and otherwise return a sum. Java has development assertions for term versus collection bounds.

Time and live state grow with the number of supplied statistics, including many-term phrases.

**Compared paths** · SimilarityBase.java:45–94 and similarities.rs:725–737,850–885,2119–2157

**Commits** · `e732cd178`

- SimilarityBase.java L45 (`java/core/src/java/org/apache/lucene/search/similarities/SimilarityBase.java#L45`) · M22408, M22409, M22410, M22411, M22412

<a id="jmodels-base-similarity-scoring"></a>
## Base similarity scoring

The Java abstract score and optional detail hook correspond to BaseModel. Both decode the low norm byte, promote frequency and length, narrow the score and use natural log divided by log of two for log2. Rust uses simple names and formatted descriptions.

The score uses one indexed length lookup per child. Table ownership is a separate construction cost.

**Compared paths** · SimilarityBase.java:104–194 and similarities.rs:254–261,737–826

**Commits** · `e732cd178`, `bd10e7071`

- SimilarityBase.java L104 (`java/core/src/java/org/apache/lucene/search/similarities/SimilarityBase.java#L104`) · M22413, M22414, M22415, M22416, M22417, M22418, M22419, M22420, M22421

<a id="jmodels-stable-tfl-parameters"></a>
## Stable tfl parameters

Defaults, finite nonnegative checks, accessors, probability and rarity agree. Rust mirrors the Java leading-byte stepping and overrun check, including the five-code-point fallback. It also applies the fallback if no term bytes were supplied.

Linear traversal of the term bytes without full UTF-8 validation. Normal term-bearing statistics and synthetic statistics must be distinguished.

**Compared paths** · StableTflSimilarity.java:59–143,303–320, UnicodeUtil.java:430–465 and similarities/stable_tfl.rs:36–141

**Commits** · `847767c22`

- StableTflSimilarity.java L96 (`java/core/src/java/org/apache/lucene/search/similarities/StableTflSimilarity.java#L96`) · M22422, M22423, M22424, M22425, M22436, M22437, M22438

<a id="jmodels-stable-tfl-scorer"></a>
## Stable tfl scorer

Both sum rarity by term for each of 256 document lengths, scale by boost, store term lengths for explanation and subtract the saturation fraction from the cached weight.

Construction performs 256 rarity evaluations per term. Live state is a single cache plus one length per term. Scoring after setup uses a byte lookup.

**Compared paths** · StableTflSimilarity.java:146–201 and similarities/stable_tfl.rs:152–194,244–248

**Commits** · `847767c22`

- StableTflSimilarity.java L146 (`java/core/src/java/org/apache/lucene/search/similarities/StableTflSimilarity.java#L146`) · M22426, M22427, M22428

<a id="jmodels-stable-tfl-bulk"></a>
## Stable tfl bulk

Java gathers weights into reusable scratch before a contiguous arithmetic pass. The Rust TFL scorer inherits the trait’s zipped scalar loop with interleaved lookup and arithmetic.

Rust saves a weight buffer and pass. Java separates irregular loads to aid vectorization. Both are linear and code reading cannot determine the faster loop.

**Compared paths** · StableTflSimilarity.java:206–225 and similarities/stable_tfl.rs:243–274, similarities.rs:140–143, bulk_scorer.rs:1218

**Commits** · `847767c22`, `e9bee5e6a`

- StableTflSimilarity.java L206 (`java/core/src/java/org/apache/lucene/search/similarities/StableTflSimilarity.java#L206`) · M22429, M22430

<a id="jmodels-stable-tfl-explain"></a>
## Stable tfl explain

Both report boost, saturated frequency and rarity. A single rarity is returned directly. Several are accumulated in double for display, while the root uses the cached weight accumulated in float.

Linear explanation tree in term count. Intermediate display sums need not reproduce the root exactly.

**Compared paths** · StableTflSimilarity.java:230–298 and similarities/stable_tfl.rs:199–274

**Commits** · `847767c22`

- StableTflSimilarity.java L230 (`java/core/src/java/org/apache/lucene/search/similarities/StableTflSimilarity.java#L230`) · M22431, M22432, M22433, M22434, M22435

<a id="jmodels-tfidf-interface"></a>
## Tfidf interface

Trait methods provide tf, idf and the norm table. Classic supplies the length formula. Both use the same document counts and sum component floats in double before narrowing, with one child per term when explaining a sum.

Java’s abstract length operation corresponds to Rust supplying a complete table. Similarity selection is outside this group.

**Compared paths** · TFIDFSimilarity.java:328–425, similarities.rs:241–250,379–384,613–624 and explain.rs:1043–1056,1150–1158

**Commits** · `e732cd178`, `bd10e7071`

- TFIDFSimilarity.java L328 (`java/core/src/java/org/apache/lucene/search/similarities/TFIDFSimilarity.java#L328`) · M22439, M22440, M22441, M22442, M22443, M22444, M22445

<a id="jmodels-tfidf-score"></a>
## Tfidf score

Both compute boost times idf once, assign table zero the reciprocal of entry 255 and multiply tf by query weight before applying the low-byte norm. Java builds idf explanations eagerly. Rust stores term statistics and numeric idf.

One 256-entry table per scorer in both. Avoiding eager diagnostic nodes can reduce setup when only scores are requested. Stored statistics still scale with the number of terms.

**Compared paths** · TFIDFSimilarity.java:435–475 and similarities.rs:516–535,569–611

**Commits** · `e732cd178`, `bd10e7071`

- TFIDFSimilarity.java L435 (`java/core/src/java/org/apache/lucene/search/similarities/TFIDFSimilarity.java#L435`) · M22446, M22447, M22448

<a id="jmodels-tfidf-explanation"></a>
## Tfidf explanation

Both omit unit boost and display idf, tf with frequency and field norm. Java reuses the idf and norm table. Rust recreates idf details and requests a norm table from the similarity when explaining.

Repeated explanations on one scorer repeat term processing and a fixed table calculation in the Rust source. A compiler may fold fixed values. No rate estimate.

**Compared paths** · TFIDFSimilarity.java:478–505, similarities.rs:523–560 and explain.rs:1064–1094

**Commits** · `bd10e7071`, `e732cd178`

- TFIDFSimilarity.java L478 (`java/core/src/java/org/apache/lucene/search/similarities/TFIDFSimilarity.java#L478`) · M22449, M22450

