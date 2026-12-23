//! The key of each document of a segment and the timestamp it begins at, and
//! which documents have a key: a file of its own beside the segment, so that
//! commits read nothing else of it.
//!
//! After a codec header, all numbers little endian:
//!
//! | what | bytes |
//! |---|---|
//! | documents, `n` | 4 |
//! | bytes of a key's end, `e`; of a begin, `b` | 1, 1 |
//! | the least begin | 8 |
//! | where each key ends among the keys | `n * e` |
//! | each begin, less the least | `n * b` |
//! | for each bucket, how many documents are in it and those before | `buckets * 4` |
//! | the documents by bucket, ascending in each | `n * 4` |
//! | the keys | the rest |
//!
//! and a codec footer. A key's bucket is that of its hash, among a quarter as
//! many as documents: finding a key takes one look at the buckets and one at
//! each of about four keys, none of which waits for another.

use lucene_store::codec_util::{self, FOOTER_LENGTH};
use lucene_store::data_output::DataOutput;
use lucene_store::directory::Directory;
use lucene_store::{IndexOutput, Input};
use lucene_util::string_helper::murmurhash3_x64_128;

use super::corrupt;
use super::keys::Keys;
use crate::{Error, Result, Ts};

const FILE: &str = "mvcc.keys";
const CODEC: &str = "LuceneMvccKeys";
const VERSION: i32 = 0;
/// The fixed numbers after the header.
const FIXED: usize = 14;
const DOCS_PER_BUCKET: usize = 4;

/// Calls what it is given with the key and the begin of each document, in
/// their order. It is asked several times and says the same each time.
pub(crate) type Each<'a> = &'a dyn Fn(&mut dyn FnMut(&[u8], Ts) -> Result<()>) -> Result<()>;

fn buckets(docs: usize) -> usize {
    docs.div_ceil(DOCS_PER_BUCKET)
}

/// Where among `buckets` a key is.
fn bucket(key: &[u8], buckets: usize) -> usize {
    let [hash, _] = murmurhash3_x64_128(key, 0).map(i64::cast_unsigned);
    // The high half of the product: even over them without a division.
    let buckets = u128::try_from(buckets).unwrap_or(0);
    let at = u128::from(hash).saturating_mul(buckets) >> 64;
    usize::try_from(at).unwrap_or(usize::MAX)
}

/// How many bytes hold `n`.
fn width(n: u64) -> usize {
    let bits = u64::BITS.saturating_sub(n.leading_zeros());
    usize::try_from(bits.div_ceil(8)).unwrap_or(size_of::<u64>())
}

fn put(out: &mut dyn DataOutput, n: u64, width: usize) {
    out.write_bytes(n.to_le_bytes().get(..width).unwrap_or_default());
}

/// Writes and syncs the file for the `docs` documents of `each`. Returns its
/// checksum, and the filter over their keys.
pub(crate) fn write(dir: &dyn Directory, docs: usize, each: Each<'_>) -> Result<(u64, Keys)> {
    let count = u32::try_from(docs).map_err(|_| Error::Full)?;
    let mut keys = Keys::new(docs);
    let mut end = 0u64;
    let mut begins: Option<(Ts, Ts)> = None;
    let mut places: Vec<u32> = Vec::with_capacity(docs);
    // First how many documents each bucket has, then where the next one of
    // each goes: at last where each ends, which is what the file says.
    let mut starts = vec![0u32; buckets(docs).saturating_add(1)];
    each(&mut |key, begin| {
        keys.add(key);
        end = end.saturating_add(u64::try_from(key.len()).unwrap_or(u64::MAX));
        let (least, greatest) = begins.unwrap_or((begin, begin));
        begins = Some((least.min(begin), greatest.max(begin)));
        let bucket = bucket(key, buckets(docs));
        places.push(u32::try_from(bucket).map_err(|_| Error::Full)?);
        if let Some(n) = starts.get_mut(bucket.saturating_add(1)) {
            *n = n.saturating_add(1);
        }
        Ok(())
    })?;
    if places.len() != docs {
        return Err(corrupt("not as many keys as documents"));
    }
    let mut before = 0u32;
    for n in &mut starts {
        before = before.saturating_add(*n);
        *n = before;
    }
    let mut by_bucket = vec![0u32; docs];
    for (doc, place) in (0u32..).zip(&places) {
        let place = usize::try_from(*place).unwrap_or(usize::MAX);
        let Some(next) = starts.get_mut(place) else {
            continue;
        };
        let at = usize::try_from(*next).unwrap_or(usize::MAX);
        if let Some(slot) = by_bucket.get_mut(at) {
            *slot = doc;
        }
        *next = next.saturating_add(1);
    }
    drop(places);

    let failed = |e| Error::Writer(lucene_index::index_writer::Error::from(e));
    let (least, greatest) = begins.unwrap_or((0, 0));
    let (ends, begins) = (width(end), width(greatest.saturating_sub(least)));
    let mut file = dir.create_output(FILE).map_err(failed)?;
    let out = &mut file;
    codec_util::write_header(out, CODEC, VERSION);
    out.write_bytes(&count.to_le_bytes());
    for width in [ends, begins] {
        out.write_byte(u8::try_from(width).unwrap_or(u8::MAX));
    }
    out.write_bytes(&least.to_le_bytes());
    let mut end = 0u64;
    each(&mut |key, _| {
        end = end.saturating_add(u64::try_from(key.len()).unwrap_or(u64::MAX));
        put(out, end, ends);
        Ok(())
    })?;
    if begins > 0 {
        each(&mut |_, begin| {
            put(out, begin.saturating_sub(least), begins);
            Ok(())
        })?;
    }
    for n in starts.iter().take(buckets(docs)).chain(&by_bucket) {
        out.write_bytes(&n.to_le_bytes());
    }
    each(&mut |key, _| {
        out.write_bytes(key);
        Ok(())
    })?;
    // As `write_footer_to`, which does not tell the checksum.
    out.write_bytes(&codec_util::FOOTER_MAGIC.to_be_bytes());
    out.write_bytes(&0u32.to_be_bytes());
    let checksum = out.checksum();
    out.write_bytes(&checksum.to_be_bytes());
    file.close().map_err(failed)?;
    dir.sync(&[FILE.into()]).map_err(failed)?;
    Ok((checksum, keys))
}

/// The file, open. See the module documentation.
pub(crate) struct Rows {
    file: Input,
    docs: usize,
    ends: usize,
    begins: usize,
    least: Ts,
    /// Where the ends, the begins, the buckets, the documents by bucket and
    /// the keys start, and where those stop.
    at: [usize; 6],
}

impl Rows {
    /// Opens the file the commit in `dir` named by `checksum`. What is in it
    /// is not read: a damaged one gives errors, or other keys and begins.
    pub(crate) fn open(dir: &dyn Directory, checksum: u64) -> Result<Self> {
        let file = dir.open(FILE).map_err(corrupt)?;
        if codec_util::retrieve_checksum(&file).map_err(corrupt)? != checksum {
            return Err(corrupt("not the keys its commit names"));
        }
        let mut input = lucene_store::data_input::SliceInput::new(&file);
        codec_util::check_header(&mut input, CODEC, VERSION, VERSION).map_err(corrupt)?;
        let fixed = codec_util::header_length(CODEC);
        let docs = usize::try_from(number(&file, fixed, 4)?).map_err(corrupt)?;
        let of = |at: usize| -> Result<usize> {
            let width = number(&file, fixed.saturating_add(at), 1)?;
            let width = usize::try_from(width).map_err(corrupt)?;
            if width > size_of::<u64>() {
                return Err(corrupt("a number too wide"));
            }
            Ok(width)
        };
        let (ends, begins) = (of(4)?, of(5)?);
        let least = number(&file, fixed.saturating_add(6), 8)?;
        let mut at = [fixed.saturating_add(FIXED); 6];
        let lengths = [
            docs.saturating_mul(ends),
            docs.saturating_mul(begins),
            buckets(docs).saturating_mul(4),
            docs.saturating_mul(4),
        ];
        let mut next = fixed.saturating_add(FIXED);
        for (length, at) in lengths.into_iter().zip(at.iter_mut().skip(1)) {
            next = next.saturating_add(length);
            *at = next;
        }
        let stop = file.len().saturating_sub(FOOTER_LENGTH);
        at[5] = stop;
        let rows = Rows {
            file,
            docs,
            ends,
            begins,
            least,
            at,
        };
        // Also that no sum above was cut off: they are at most as long as the file.
        let keys = rows.end_before(docs)?;
        if next.checked_add(keys) != Some(stop) {
            return Err(corrupt("keys of another length"));
        }
        Ok(rows)
    }

    pub(crate) fn len(&self) -> usize {
        self.docs
    }

    /// Where the key of the document before `doc` ends: where its own starts.
    fn end_before(&self, doc: usize) -> Result<usize> {
        let Some(before) = doc.checked_sub(1) else {
            return Ok(0);
        };
        let at = before.saturating_mul(self.ends).saturating_add(self.at[0]);
        usize::try_from(number(&self.file, at, self.ends)?).map_err(corrupt)
    }

    fn check(&self, doc: u32) -> Result<usize> {
        let doc = usize::try_from(doc).ok().filter(|doc| *doc < self.docs);
        doc.ok_or_else(|| corrupt("a document that is not there"))
    }

    pub(crate) fn key(&self, doc: u32) -> Result<&[u8]> {
        let doc = self.check(doc)?;
        let from = self.at[4].saturating_add(self.end_before(doc)?);
        let to = self.end_before(doc.saturating_add(1))?;
        let to = self.at[4].saturating_add(to).min(self.at[5]);
        let key = self.file.get(from..to);
        key.ok_or_else(|| corrupt("a key outside of the keys"))
    }

    pub(crate) fn begin(&self, doc: u32) -> Result<Ts> {
        let doc = self.check(doc)?;
        let at = doc.saturating_mul(self.begins).saturating_add(self.at[1]);
        let more = number(&self.file, at, self.begins)?;
        Ok(self.least.saturating_add(more))
    }

    /// The documents with `key`, ascending.
    pub(crate) fn find(&self, key: &[u8]) -> Result<Vec<u32>> {
        let mut found = Vec::new();
        let bucket = bucket(key, buckets(self.docs));
        let of = |start: usize, i: usize| {
            number(&self.file, i.saturating_mul(4).saturating_add(start), 4)
        };
        let starts = |i: usize| match i.checked_sub(1) {
            Some(before) => of(self.at[2], before),
            None => Ok(0),
        };
        if bucket >= buckets(self.docs) {
            return Ok(found);
        }
        let docs = u64::try_from(self.docs).unwrap_or(u64::MAX);
        let last = starts(bucket.saturating_add(1))?.min(docs);
        for i in starts(bucket)?..last {
            let doc = of(self.at[3], usize::try_from(i).unwrap_or(usize::MAX))?;
            let doc = u32::try_from(doc).map_err(corrupt)?;
            if self.key(doc)? == key {
                found.push(doc);
            }
        }
        Ok(found)
    }
}

/// The number of `width` bytes, at most 8, at `at`.
fn number(file: &[u8], at: usize, width: usize) -> Result<u64> {
    // Whole words are copied faster than some bytes of them.
    if let Some(word) = file.get(at..).and_then(|rest| rest.first_chunk::<8>()) {
        let cut = u64::BITS.saturating_sub(u32::try_from(width).unwrap_or(8).saturating_mul(8));
        let kept = u64::MAX.checked_shr(cut).unwrap_or(0);
        return Ok(u64::from_le_bytes(*word) & kept);
    }
    let mut word = [0; 8];
    let bytes = file.get(at..at.saturating_add(width));
    let into = word.get_mut(..width);
    let (Some(bytes), Some(into)) = (bytes, into) else {
        return Err(corrupt("a number outside of the file"));
    };
    into.copy_from_slice(bytes);
    Ok(u64::from_le_bytes(word))
}

#[cfg(test)]
mod tests {
    use lucene_store::ByteBuffersDirectory;

    use super::*;

    type Row = (Vec<u8>, Ts);

    fn file(rows: &[Row]) -> (ByteBuffersDirectory, u64) {
        let dir = ByteBuffersDirectory::new();
        let each = |f: &mut dyn FnMut(&[u8], Ts) -> Result<()>| {
            rows.iter().try_for_each(|(key, begin)| f(key, *begin))
        };
        let (checksum, keys) = write(&dir, rows.len(), &each).unwrap();
        assert!(rows.iter().all(|(key, _)| keys.may_hold(key)));
        (dir, checksum)
    }

    fn check(rows: &[Row]) {
        let (dir, checksum) = file(rows);
        let read = Rows::open(&dir, checksum).unwrap();
        assert_eq!(read.len(), rows.len());
        for (doc, (key, begin)) in (0..).zip(rows) {
            assert_eq!(read.key(doc).unwrap(), key);
            assert_eq!(read.begin(doc).unwrap(), *begin);
            let same = (0..).zip(rows).filter(|(_, (k, _))| k == key);
            let same: Vec<u32> = same.map(|(doc, _)| doc).collect();
            assert_eq!(read.find(key).unwrap(), same);
        }
        let past = u32::try_from(rows.len()).unwrap();
        assert!(read.key(past).is_err() && read.begin(past).is_err());
        assert!(read.find(b"none of them").unwrap().is_empty());
        let bytes = dir.open(FILE).unwrap();
        assert!(codec_util::check_whole_file_footer(
            &bytes,
            bytes.len().saturating_sub(FOOTER_LENGTH)
        )
        .is_ok());
    }

    #[test]
    fn it_has_every_key_and_begin() {
        check(&[]);
        check(&[(Vec::new(), 0)]);
        check(&[(Vec::new(), Ts::MAX), (b"a".to_vec(), 0), (Vec::new(), 1)]);
        for (docs, step) in [(1u32, 0u64), (5, 1), (300, 1), (300, 1 << 33), (2_000, 40)] {
            let row = |i: u32| {
                let key = format!("row{}", i % (docs / 2 + 1)).repeat((i % 7) as usize);
                (key.into_bytes(), 1_000 + u64::from(i) * step)
            };
            check(&(0..docs).map(row).collect::<Vec<_>>());
        }
    }

    #[test]
    fn buckets_are_even() {
        let mut counts = [0u32; 250];
        for i in 0..1_000 {
            counts[bucket(format!("row{i}").as_bytes(), 250)] += 1;
        }
        assert!(counts.iter().all(|n| *n <= 14), "{counts:?}");
    }

    /// Whatever byte is damaged, and wherever it is cut: an error or other
    /// rows, never a panic.
    #[test]
    fn a_damaged_file_is_no_panic() {
        let rows: Vec<Row> = (0..40u64)
            .map(|i| (format!("key {i}").into_bytes(), i * 300))
            .collect();
        let (dir, checksum) = file(&rows);
        assert!(Rows::open(&dir, checksum ^ 1).is_err());
        let whole = dir.open(FILE).unwrap().to_vec();
        let put = |bytes: &[u8]| {
            let dir = ByteBuffersDirectory::new();
            let mut out = dir.create_output(FILE).unwrap();
            out.write_bytes(bytes);
            out.close().unwrap();
            dir
        };
        for at in 0..whole.len() {
            for flip in [1, 0x80, 0xff] {
                let mut bytes = whole.clone();
                bytes[at] ^= flip;
                let Ok(read) = Rows::open(&put(&bytes), checksum) else {
                    continue;
                };
                for doc in 0..u32::try_from(read.len()).unwrap().min(1_000) {
                    let _ = (read.key(doc), read.begin(doc));
                }
                for (key, _) in &rows {
                    let _ = read.find(key);
                }
            }
            assert!(Rows::open(&put(&whole[..at]), checksum).is_err());
        }
    }

    #[test]
    fn the_rows_have_to_be_as_many_as_said() {
        let dir = ByteBuffersDirectory::new();
        let each = |f: &mut dyn FnMut(&[u8], Ts) -> Result<()>| f(b"one", 1);
        assert!(write(&dir, 2, &each).is_err());
    }
}
