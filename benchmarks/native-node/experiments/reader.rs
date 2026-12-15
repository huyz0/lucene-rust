#![allow(dead_code)]
mod error;
mod borrowing;
mod vector;
use std::{hint::black_box, time::Instant};

macro_rules! parser {
    ($module:ident) => {
        fn $module(data: &[u8]) -> Result<i64, error::FormatError> {
            use $module::{Reader, Token};
            let mut reader = Reader::new(data, "query");
            let mut total = 0;
            while let Some(token) = reader.next()? {
                total += match token {
                    Token::Int(n) => n,
                    Token::Str(text) => text.len() as i64,
                    _ => 0,
                } + 1;
            }
            Ok(total)
        }
    };
}
parser!(borrowing);
parser!(vector);

fn main() {
    println!("case,parser,ns");
    for name in std::env::args().skip(1) {
        let data = std::fs::read(&name).unwrap();
        assert_eq!(borrowing(&data).unwrap(), vector(&data).unwrap());
        for i in 0..data.len() {
            let mut bad = data.clone();
            bad[i] = 0xff;
            assert_eq!(borrowing(&bad).ok(), vector(&bad).ok());
        }
        for rep in 0..6 {
            let mut methods = [("scalar", borrowing as fn(&[u8]) -> _), ("simd", vector)];
            if rep % 2 == 1 { methods.reverse(); }
            for (label, parse) in methods {
                let start = Instant::now();
                for _ in 0..20000 { black_box(parse(black_box(&data)).unwrap()); }
                println!("{name},{label},{}", start.elapsed().as_nanos()/20000);
            }
        }
    }
}
