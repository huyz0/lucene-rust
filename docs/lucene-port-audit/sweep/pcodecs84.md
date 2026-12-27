# Doc-values dictionary seeks, format registration and UniformSplit block reading

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs84-pc84_56858"></a>
## Pc84 56858

Borrow checked region and alternate first and prefix-coded terms at 64-entry boundaries.

Scratch grows on demand. Internal ordinal marks next item.

**Compared paths** · terms_dict.rs:198–250 vs Lucene90DocValuesProducer.java:1771–1817

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L198 (`crates/lucene-codecs/src/terms_dict.rs#L198`) · M56858, M56859

<a id="pcodecs84-pc84_56860"></a>
## Pc84 56860

Seed LZ4 dictionary with first term, decompress remaining terms and drain seed. Skip final singleton body.

Java retains offset and compressed extent. Rust repeats decompression on rewind.

**Compared paths** · terms_dict.rs:256–317 vs Lucene90DocValuesProducer.java:1945–1969

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L256 (`crates/lucene-codecs/src/terms_dict.rs#L256`) · M56860

<a id="pcodecs84-pc84_56861"></a>
## Pc84 56861

Decode nibble extensions, retain matching bytes, append suffix. Block seek resets internal ordinal.

Linear in suffix plus vector growth.

**Compared paths** · terms_dict.rs:322–393 vs Lucene90DocValuesProducer.java:1795–1835

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L322 (`crates/lucene-codecs/src/terms_dict.rs#L322`) · M56861, M56862

<a id="pcodecs84-pc84_56863"></a>
## Pc84 56863

Validate and borrow index regions. External ordinal starts at minus one. Expose raw bytes and size.

Optional mask separate from sorting.

**Compared paths** · terms_dict.rs:406–478 vs Lucene90DocValuesProducer.java:1755–1792

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L406 (`crates/lucene-codecs/src/terms_dict.rs#L406`) · M56863, M56864, M56865, M56866, M56867, M56868

<a id="pcodecs84-pc84_56869"></a>
## Pc84 56869

Rewind on smaller ordinal or block change then step forward. Apply optional mask on output only.

Same ordinal avoids stepping. Raw seek preserves dictionary order.

**Compared paths** · terms_dict.rs:487–527 vs Lucene90DocValuesProducer.java:1820–1836

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L487 (`crates/lucene-codecs/src/terms_dict.rs#L487`) · M56869, M56870

<a id="pcodecs84-pc84_56871"></a>
## Pc84 56871

Borrow samples and block first terms. Binary search greatest sample at or below key.

Avoids copying probe bytes. Logarithmic address reads.

**Compared paths** · terms_dict.rs:533–580 vs Lucene90DocValuesProducer.java:1838–1878

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L533 (`crates/lucene-codecs/src/terms_dict.rs#L533`) · M56871, M56872, M56873

<a id="pcodecs84-pc84_56874"></a>
## Pc84 56874

Search block starts within sample, scan from floor and translate status into ordinal or negative insertion point.

Repeated searches restart block.

**Compared paths** · terms_dict.rs:588–647 vs Lucene90DocValuesProducer.java:1879–1944

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L588 (`crates/lucene-codecs/src/terms_dict.rs#L588`) · M56874, M56875

<a id="pcodecs84-pc84_56876"></a>
## Pc84 56876

Materialize owned copies via forward cursor, cap initial capacity by term region bytes.

Total retained memory scales with expanded dictionary.

**Compared paths** · terms_dict.rs:655–667 vs Lucene90DocValuesProducer.java:1795–1817

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L655 (`crates/lucene-codecs/src/terms_dict.rs#L655`) · M56876

<a id="pcodecs84-pc84_56877"></a>
## Pc84 56877

Check byte extraction, bounded length additions and decode up to five groups.

Valid VInt forms match. Limits depend on preceding term or remaining body.

**Compared paths** · terms_dict.rs:675–728 vs DataInput.java:127–145

**Commits** · `091d6f9f8`, `536939dfa`, `7867edc49`, `b658a5c64`, `ac15621cb`, `60169da32`

- terms_dict.rs L675 (`crates/lucene-codecs/src/terms_dict.rs#L675`) · M56877, M56878, M56879

<a id="pcodecs84-pc84_56880"></a>
## Pc84 56880

Shared format exposes names, extensions, reads and writes. Defaults to separate checksummed postings without inline fallback.

Rust adapter returns owned tables. Format controls materialization.

**Compared paths** · terms_dictionary.rs:41–101 vs PostingsFormat.java:93–102

**Commits** · `359f5273c`, `0ea7a1ac9`

- terms_dictionary.rs L41 (`crates/lucene-codecs/src/terms_dictionary.rs#L41`) · M56880, M56881, M56882, M56883, M56884, M56885, M56886

<a id="pcodecs84-pc84_56887"></a>
## Pc84 56887

Forward identity and proximity flags to native postings writer with per-field callback.

Avoids staging all field states at callback boundary. Output files still returned.

**Compared paths** · terms_dictionary.rs:122–141 vs PostingsFormat.java:93–102

**Commits** · `359f5273c`, `0ea7a1ac9`

- terms_dictionary.rs L122 (`crates/lucene-codecs/src/terms_dictionary.rs#L122`) · M56887

<a id="pcodecs84-pc84_56888"></a>
## Pc84 56888

Four built-ins plus lock-protected overrides. Last registration wins, lookup scans overrides and enumeration removes shadowed names.

Java keeps first name via map. Repeated filtering is quadratic in registrations.

**Compared paths** · terms_dictionary.rs:147–183 vs NamedSPILoader.java:65–120

**Commits** · `359f5273c`, `0ea7a1ac9`

- terms_dictionary.rs L147 (`crates/lucene-codecs/src/terms_dictionary.rs#L147`) · M56888, M56889, M56890, M56891

<a id="pcodecs84-pc84_56892"></a>
## Pc84 56892

Derive middle index by halving count, emit six variable-length parameters and validate line count and offsets on read.

Constant work. Rust returns owned compact header instead of Java reuse parameter.

**Compared paths** · uniformsplit/block_header.rs:30–94 vs BlockHeader.java:160–202

**Commits** · `154b220e1`

- block_header.rs L30 (`crates/lucene-codecs/src/uniformsplit/block_header.rs#L30`) · M56892, M56893, M56894

<a id="pcodecs84-pc84_56895"></a>
## Pc84 56895

Clamp distinguishing prefix to current length and begin suffix at final distinguishing byte.

Empty seed saturates to offset zero.

**Compared paths** · uniformsplit/block_line.rs:18–33 vs TermBytes.java:90–118

**Commits** · `154b220e1`

- block_line.rs L18 (`crates/lucene-codecs/src/uniformsplit/block_line.rs#L18`) · M56895, M56896

<a id="pcodecs84-pc84_56897"></a>
## Pc84 56897

Use previous term length bit width to pack suffix length and distinguishing prefix minus one. Full seeds and empty terms special.

Work scales with emitted suffix. Prior term required for nonseed.

**Compared paths** · uniformsplit/block_line.rs:38–81 vs BlockLine.java:170–223

**Commits** · `154b220e1`

- block_line.rs L38 (`crates/lucene-codecs/src/uniformsplit/block_line.rs#L38`) · M56897, M56898

<a id="pcodecs84-pc84_56899"></a>
## Pc84 56899

Validate relative offset and reconstruct term by truncating retained prefix and appending suffix. Seed resets contents.

Reuses longest byte capacity. Explicit prefix length check.

**Compared paths** · uniformsplit/block_line.rs:99–160 vs BlockLine.java:124–276

**Commits** · `154b220e1`

- block_line.rs L99 (`crates/lucene-codecs/src/uniformsplit/block_line.rs#L99`) · M56899, M56900

<a id="pcodecs84-pc84_56935"></a>
## Pc84 56935

Compile ordered byte keys and positive integer block pointers, reject missing compiled result.

One entry per block. Memory depends on shared key prefixes.

**Compared paths** · uniformsplit/dictionary.rs:25–52 vs FSTDictionary.java:180–199

**Commits** · `154b220e1`

- dictionary.rs L25 (`crates/lucene-codecs/src/uniformsplit/dictionary.rs#L25`) · M56935, M56936, M56937

<a id="pcodecs84-pc84_56901"></a>
## Pc84 56901

Initialize sentinel pointers and lazy browser, select borrowed or decoded bytes and expose minimal debug context.

Unencoded input references backing storage for reader lifetime.

**Compared paths** · uniformsplit/block_reader.rs:54–97 vs BlockReader.java:136–151

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L54 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L54`) · M56901, M56902, M56903

<a id="pcodecs84-pc84_56904"></a>
## Pc84 56904

Fast current term hit, dictionary floor and first/last bounds. Ceiling can continue into next block. Shared reader enforces field endpoint.

Matches stock floor search. Absent current state after misses outside contract.

**Compared paths** · uniformsplit/block_reader.rs:103–162 vs BlockReader.java:153–203

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L103 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L103`) · M56904, M56905, M56906, M56907, M56908

<a id="pcodecs84-pc84_56909"></a>
## Pc84 56909

Jump to middle seed on fresh block then scan half, comparing from minimum of previously matched prefix and new suffix offset.

Linear within half block. Incremental reuse reduces repeated long-prefix comparisons.

**Compared paths** · uniformsplit/block_reader.rs:165–261 vs BlockReader.java:208–316

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L165 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L165`) · M56909, M56910, M56911, M56912

<a id="pcodecs84-pc84_56913"></a>
## Pc84 56913

Copy forced state and term without reading block. Reject ordinal positioning and access.

Copies term bytes but delays block work.

**Compared paths** · uniformsplit/block_reader.rs:265–286 vs BlockReader.java:317–333

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L265 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L265`) · M56913, M56914, M56915

<a id="pcodecs84-pc84_56916"></a>
## Pc84 56916

After forced seek replay to recorded line then advance. Initialize first or next block on demand and honor shared field end.

Replay cost bounded by block line count.

**Compared paths** · uniformsplit/block_reader.rs:293–343 vs BlockReader.java:334–381

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L293 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L293`) · M56916, M56917

<a id="pcodecs84-pc84_56918"></a>
## Pc84 56918

Reuse header and line for increasing targets. Rewind within block otherwise. Borrow input range or run decoder when switching blocks.

Java copies even raw blocks to scratch. Rust skips that copy.

**Compared paths** · uniformsplit/block_reader.rs:348–408 vs BlockReader.java:384–464

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L348 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L348`) · M56918, M56919

<a id="pcodecs84-pc84_56920"></a>
## Pc84 56920

Read delta-based state only when requested and cache ordinal and pointer. Delegate shared lookup by field.

Missing shared entry returns None. Only successful results cached.

**Compared paths** · uniformsplit/block_reader.rs:415–457 vs BlockReader.java:465–500

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L415 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L415`) · M56920, M56921, M56922

<a id="pcodecs84-pc84_56923"></a>
## Pc84 56923

Compute checked state position relative to first line. Shared decoder populates caller vector after clearing.

Shared path work scales with fields per term. Ordinary path needs one state.

**Compared paths** · uniformsplit/block_reader.rs:462–490 vs BlockReader.java:484–500

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L462 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L462`) · M56923, M56924

<a id="pcodecs84-pc84_56925"></a>
## Pc84 56925

Return forced or current bytes. Resolve frequency, copied state and postings lazily from cached state.

No direct impacts method in this wrapper. Downstream dispatch requires separate review.

**Compared paths** · uniformsplit/block_reader.rs:493–532 vs BlockReader.java:501–543

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L493 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L493`) · M56925, M56926, M56927, M56928, M56929

<a id="pcodecs84-pc84_56930"></a>
## Pc84 56930

Create dictionary browser once, clear cached and forced status on movement and report field and pointer context.

Browser retained across seeks. Diagnostic formatting on errors only.

**Compared paths** · uniformsplit/block_reader.rs:535–567 vs BlockReader.java:557–580

**Commits** · `154b220e1`, `bff714c77`

- block_reader.rs L535 (`crates/lucene-codecs/src/uniformsplit/block_reader.rs#L535`) · M56930, M56931, M56932, M56933, M56934

