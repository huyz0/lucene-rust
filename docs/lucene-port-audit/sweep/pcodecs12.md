# Wildcard routing and BlockTree frames

[Progress](README.md) · [Finding index](findings.md) · [Method evidence](methods.tsv)

Each group identifies the declarations read and the shared decision they implement. The TSV records the exact source span and digest of each declaration. Abstract declarations received a contract review only.

<a id="pcodecs12-bt-wild-open"></a>
## Bt wild open

No prefix tries required grams with one eighth candidate cap. Bare prefix uses direct matching. Leading or short bounded wildcard can walk cached DFA, others filter a prefix scan.

Ngram build after two walks limited to two million terms.

**Compared paths** · IntersectTermsEnum.java:73–122 and lucene-codecs/src/blocktree/wildcard_walk.rs:8–57

**Commits** · `d58091e01`

- wildcard_walk.rs L8 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L8`) · M51170

<a id="pcodecs12-bt-wild-match"></a>
## Bt wild match

Recheck walked and gram candidates against pattern. Gram matches seek exact state and surface missing entries. Prefix matcher uses byte acceptance.

One dictionary seek per accepted gram candidate.

**Compared paths** · IntersectTermsEnum.java:448–524 and lucene-codecs/src/blocktree/wildcard_walk.rs:78–131

**Commits** · `9d8a0f527`

- wildcard_walk.rs L78 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L78`) · M51171, M51172, M51173

<a id="pcodecs12-bt-wild-record"></a>
## Bt wild record

Track loaded addresses and reject repeated blocks. Test mandatory tail bytes only for leaves with sufficient suffix coverage.

Absence skips block. Cross term byte matches only weaken pruning.

**Compared paths** · IntersectTermsEnum.java:138–150,448–485 and lucene-codecs/src/blocktree/wildcard_walk.rs:136–166

**Commits** · `d58091e01`

- wildcard_walk.rs L136 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L136`) · M51174

<a id="pcodecs12-bt-wild-start"></a>
## Bt wild start

Advance trie and DFA together while literal bytes have block outputs. Truncate to consumed depth before pushing initial frame.

Missing output stops descent even when deeper outputs might exist.

**Compared paths** · IntersectTermsEnum.java:107–122,166–191 and lucene-codecs/src/blocktree/wildcard_walk.rs:171–191

**Commits** · `d58091e01`

- wildcard_walk.rs L171 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L171`) · M51175

<a id="pcodecs12-bt-wild-tail"></a>
## Bt wild tail

Non NEON body uses windows for short inputs or without AVX2. Intersect shifted masks for 32 candidate starts, clamp final overlapping window.

Checks presence anywhere in concatenated suffixes. Java compares suffix per entry.

**Compared paths** · IntersectTermsEnum.java:448–485 and lucene-codecs/src/blocktree/wildcard_walk.rs:200–225

**Commits** · `7434475f4`

- wildcard_walk.rs L200 (`crates/lucene-codecs/src/blocktree/wildcard_walk.rs#L200`) · M51176

<a id="pcodecs12-bt-codec"></a>
## Bt codec

Check metadata header and peek nested codec name, returning None on failed probe.

Rust legacy dispatch before equivalent postings initialization.

**Compared paths** · Lucene103BlockTreeTermsReader.java:153 and lucene-codecs/src/blocktree.rs:150–166

**Commits** · `ee9ad583c`

- blocktree.rs L150 (`crates/lucene-codecs/src/blocktree.rs#L150`) · M51177

<a id="pcodecs12-bt-pulse"></a>
## Bt pulse

Expose pulsed doc only at frequency one with nonnegative decoded identifier.

No postings stream needed for this accessor.

**Compared paths** · Lucene104PostingsReader.java:229–236,643 and lucene-codecs/src/blocktree.rs:278–281

**Commits** · `48736c318`

- blocktree.rs L278 (`crates/lucene-codecs/src/blocktree.rs#L278`) · M51178

<a id="pcodecs12-bt-var"></a>
## Bt var

Bounds checked byte cursor and seven bit little endian groups. Rust stops after five or ten bytes while Java loops until continuation clears.

Valid encodings compared.

**Compared paths** · DataInput.java:127–135,205–213 and lucene-codecs/src/blocktree.rs:315–366

**Commits** · `eb76a889c`

- blocktree.rs L315 (`crates/lucene-codecs/src/blocktree.rs#L315`) · M51179, M51180, M51181, M51182

<a id="pcodecs12-bt-buffers"></a>
## Bt buffers

Borrow term file bytes alongside optional compression context. Grow scratch only on larger sections with fallible reserve and zero fill.

High water size persists across blocks as with Java arrays.

**Compared paths** · SegmentTermsEnumFrame.java:162–219 and lucene-codecs/src/blocktree.rs:380–415

**Commits** · `0423a08bf`

- blocktree.rs L380 (`crates/lucene-codecs/src/blocktree.rs#L380`) · M51183, M51184

<a id="pcodecs12-bt-term"></a>
## Bt term

Readable slice uses logical length. Indexed writes grow storage independently. Clear resets logical length and copying replaces bytes.

Capacity reused.

**Compared paths** · BytesRefBuilder.java:44–54,94–108 and lucene-codecs/src/blocktree.rs:435–472

**Commits** · `eb76a889c`

- blocktree.rs L435 (`crates/lucene-codecs/src/blocktree.rs#L435`) · M51185, M51186, M51187, M51188, M51189

<a id="pcodecs12-bt-floor-setup"></a>
## Bt floor setup

Leaf ordinal uses entry number, mixed blocks count terms only. Save rewind offset and read positive floor count and next label from owned legacy bytes or borrowed index.

Owned buffer restored even on parse error.

**Compared paths** · SegmentTermsEnumFrame.java:111–125 and lucene-codecs/src/blocktree.rs:568–607

**Commits** · `31cb1cb9a`

- blocktree.rs L568 (`crates/lucene-codecs/src/blocktree.rs#L568`) · M51190, M51191, M51192

<a id="pcodecs12-bt-rewind"></a>
## Bt rewind

Already loaded original block resets cursors, singleton run, metadata and sub pointer in place. Other positions invalidate and restore original pointer. Both restore floor header.

Confirmed by tree. Alternate ceil b then a in same root leaf. Java invalidates unconditionally. Rust avoids decoding block again but still scans.

**Compared paths** · SegmentTermsEnumFrame.java:162–175,271–282 SegmentTermsEnum.java:607–618 and lucene-codecs/src/blocktree.rs:629–657,2069,2451

**Commits** · `eb76a889c`

- blocktree.rs L629 (`crates/lucene-codecs/src/blocktree.rs#L629`) · M51193, M51194

<a id="pcodecs12-bt-load"></a>
## Bt load

Loaded marker gates seek. Split header flags, dispatch raw, lowercase or LZ4 suffix decode. Expand equal lengths from one byte, copy stats and metadata and reset positions.

Rust checks entry count against length region.

**Compared paths** · SegmentTermsEnumFrame.java:162–263 and lucene-codecs/src/blocktree.rs:664–732,795–858

**Commits** · `eb76a889c`

- blocktree.rs L664 (`crates/lucene-codecs/src/blocktree.rs#L664`) · M51195, M51197

<a id="pcodecs12-bt-zstd"></a>
## Bt zstd

Optional Rust extension decompresses frame with optional dictionary, copies suffixes, parses standard sections and rejects residual bytes.

Retains reusable plain scratch alongside section storage. Java standard format lacks this path.

**Compared paths** · SegmentTermsEnumFrame.java:183–219 and lucene-codecs/src/blocktree.rs:741–791

**Commits** · `0423a08bf`

- blocktree.rs L741 (`crates/lucene-codecs/src/blocktree.rs#L741`) · M51196

<a id="pcodecs12-bt-floor"></a>
## Bt floor

Sequential advance uses end offset. Floor search consumes ordered labels and computes checked offsets from original pointer. Last label sentinel 256. Invalidate only on movement.

Skipped records bounded by byte alphabet.

**Compared paths** · SegmentTermsEnumFrame.java:128–135,391–457 and lucene-codecs/src/blocktree.rs:861–954

**Commits** · `31cb1cb9a`

- blocktree.rs L861 (`crates/lucene-codecs/src/blocktree.rs#L861`) · M51198, M51199, M51200, M51201

<a id="pcodecs12-bt-suffix"></a>
## Bt suffix

Check suffix end against active region, advance cursor and copy suffix after preserved prefix.

Borrowed slice until term fill.

**Compared paths** · SegmentTermsEnumFrame.java:330–344 and lucene-codecs/src/blocktree.rs:967–1000

**Commits** · `eb76a889c`

- blocktree.rs L967 (`crates/lucene-codecs/src/blocktree.rs#L967`) · M51202, M51203, M51204

<a id="pcodecs12-bt-next"></a>
## Bt next

Leaf consumes direct length. Mixed entries shift off sub flag then count term or subtract child delta. Exhausted mixed blocks follow floors and redispatch leaf.

Child must precede parent.

**Compared paths** · SegmentTermsEnumFrame.java:321–389 and lucene-codecs/src/blocktree.rs:1008–1085,1136–1143

**Commits** · `eb76a889c`

- blocktree.rs L1008 (`crates/lucene-codecs/src/blocktree.rs#L1008`) · M51205, M51206, M51207, M51209

<a id="pcodecs12-bt-next-entry"></a>
## Bt next entry

Fast single byte length with vint fallback advances suffix and ordinal or child offset without filling term.

Caller handles floors and materialization.

**Compared paths** · SegmentTermsEnumFrame.java:330–389 and lucene-codecs/src/blocktree.rs:1099–1133

**Commits** · `6ab95984d`

- blocktree.rs L1099 (`crates/lucene-codecs/src/blocktree.rs#L1099`) · M51208

<a id="pcodecs12-bt-subscan"></a>
## Bt subscan

Return for remembered child else scan lengths and compare backward delta, counting intervening terms.

Bounded by remaining entries. Missing target returns error.

**Compared paths** · SegmentTermsEnumFrame.java:528–557 and lucene-codecs/src/blocktree.rs:1154–1191

**Commits** · `eb76a889c`

- blocktree.rs L1154 (`crates/lucene-codecs/src/blocktree.rs#L1154`) · M51210

<a id="pcodecs12-bt-leafscan"></a>
## Bt leafscan

Binary search for equal leaf lengths and separate mixed scan. Variable leaf compares unsigned suffix slices until equal or greater. End restores final term for exact only.

Linear within variable block. Prefix established by caller.

**Compared paths** · SegmentTermsEnumFrame.java:559–650 and lucene-codecs/src/blocktree.rs:1196–1277

**Commits** · `eb76a889c`

- blocktree.rs L1196 (`crates/lucene-codecs/src/blocktree.rs#L1196`) · M51211, M51212, M51213

