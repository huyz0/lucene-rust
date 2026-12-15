//! Benchmark-only blocking HTTP/1.1 writers. Each connection reuses one buffer.
use std::io::{self, IoSlice, Write};

const HEAD: &[u8] =
    b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ntransfer-encoding: chunked\r\n\r\n";
const PREFIX: usize = HEAD.len() + 7;
const END: &[u8] = b"0\r\n\r\n";
const LAST: &[u8] = b"\r\n0\r\n\r\n";
const SMALL: usize = 8192;
const NORMAL: usize = 32768;
const LARGE: usize = 131072;

pub fn capacity(mode: &str) -> usize {
    match mode {
        "direct" | "adaptive32" => NORMAL + PREFIX + LAST.len(),
        "vectored" => NORMAL + PREFIX,
        "adaptive" | "large" => LARGE + PREFIX + LAST.len(),
        "buffered" | "chunked" | "batched" => SMALL,
        _ => panic!("unknown mode"),
    }
}

fn gather(out: &mut dyn Write, mut parts: &mut [IoSlice<'_>]) -> io::Result<()> {
    while !parts.is_empty() {
        match out.write_vectored(parts) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => IoSlice::advance_slices(&mut parts, n),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub struct Frame<'a> {
    out: &'a mut dyn Write,
    buf: &'a mut [u8],
    used: usize,
    limit: usize,
    first: bool,
    adaptive: bool,
    vectored: bool,
}

impl<'a> Frame<'a> {
    pub fn new(out: &'a mut dyn Write, buf: &'a mut [u8], mode: &str) -> Self {
        buf[..HEAD.len()].copy_from_slice(HEAD);
        buf[PREFIX - 2..PREFIX].copy_from_slice(b"\r\n");
        let limit = match mode {
            "adaptive" | "adaptive32" => SMALL,
            "large" => LARGE,
            _ => NORMAL,
        };
        Self {
            out,
            buf,
            used: 0,
            limit,
            first: true,
            adaptive: matches!(mode, "adaptive" | "adaptive32"),
            vectored: mode == "vectored",
        }
    }

    fn emit(&mut self, last: bool) -> io::Result<()> {
        let start = if self.first { 0 } else { HEAD.len() };
        let mut n = self.used;
        for digit in self.buf[HEAD.len()..PREFIX - 2].iter_mut().rev() {
            *digit = b"0123456789abcdef"[n & 15];
            n >>= 4;
        }
        let end = PREFIX + self.used;
        let tail = if last { LAST } else { b"\r\n" };
        if self.vectored {
            gather(
                self.out,
                &mut [
                    IoSlice::new(&self.buf[start..PREFIX]),
                    IoSlice::new(&self.buf[PREFIX..end]),
                    IoSlice::new(tail),
                ],
            )?;
        } else {
            self.buf[end..end + tail.len()].copy_from_slice(tail);
            self.out.write_all(&self.buf[start..end + tail.len()])?;
        }
        self.first = false;
        self.used = 0;
        if self.adaptive {
            self.limit = (self.limit * 2).min(self.buf.len() - PREFIX - LAST.len());
        }
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<()> {
        if self.used == 0 {
            if self.first {
                self.out.write_all(HEAD)?;
            }
            self.out.write_all(END)?;
        } else {
            self.emit(true)?;
        }
        self.out.flush()
    }
}

impl Write for Frame<'_> {
    fn write(&mut self, src: &[u8]) -> io::Result<usize> {
        if src.is_empty() {
            return Ok(0);
        }
        if self.used == self.limit {
            self.emit(false)?;
        }
        let n = src.len().min(self.limit - self.used);
        let at = PREFIX + self.used;
        self.buf[at..at + n].copy_from_slice(&src[..n]);
        self.used += n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.used != 0 {
            self.emit(false)?;
        }
        self.out.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Short(Vec<u8>, bool);
    impl Write for Short {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            if !self.1 {
                self.1 = true;
                return Err(io::ErrorKind::Interrupted.into());
            }
            let n = b.len().min(13);
            self.0.extend_from_slice(&b[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn frames_survive_short_writes_and_boundaries() {
        for mode in ["direct", "large", "adaptive", "adaptive32", "vectored"] {
            let mut buf = vec![0; capacity(mode)];
            for len in [0, 1, 8192, 32768, 32769, 131072, 300000] {
                let mut out = Short::default();
                let mut w = Frame::new(&mut out, &mut buf, mode);
                let src: Vec<_> = (0..len).map(|x| x as u8).collect();
                w.write_all(&src).unwrap();
                w.finish().unwrap();
                let mut rest = out.0.strip_prefix(HEAD).unwrap();
                let mut actual = Vec::new();
                while rest != END {
                    let n = usize::from_str_radix(std::str::from_utf8(&rest[..5]).unwrap(), 16)
                        .unwrap();
                    assert!(n > 0);
                    assert_eq!(&rest[5..7], b"\r\n");
                    actual.extend_from_slice(&rest[7..7 + n]);
                    rest = rest[7 + n..].strip_prefix(b"\r\n").unwrap();
                }
                assert_eq!(actual, src);
            }
        }
    }
    #[test]
    fn zero_progress_is_an_error() {
        let mut out = &mut [][..];
        assert_eq!(
            gather(&mut out, &mut [IoSlice::new(b"x")])
                .unwrap_err()
                .kind(),
            io::ErrorKind::WriteZero
        );
    }
}
