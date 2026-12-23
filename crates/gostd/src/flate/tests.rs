use std::io::Write as _;

use super::exact::Exact;
use super::*;
use crate::hash::crc32;

fn step(x: &mut u32) -> u32 {
    *x = x.wrapping_mul(1664525).wrapping_add(1013904223);
    *x
}

/// `n` bytes of markup, `noise` in 256 of its pieces a random byte.
pub(crate) fn sample(n: usize, noise: u32) -> Vec<u8> {
    const WORDS: [&str; 8] = [
        "<w:p>", "<w:r>", "</w:r>", "</w:p>", "<w:t>", "</w:t>", "hello ", "world ",
    ];
    let mut x = 12345;
    let mut b = Vec::new();
    while b.len() < n {
        let x = step(&mut x);
        if x >> 24 < noise {
            b.push((x >> 16) as u8);
        } else {
            b.extend_from_slice(WORDS[(x >> 16 & 7) as usize].as_bytes());
        }
    }
    b.truncate(n);
    b
}

const LEVELS: [i32; 6] = [-2, 0, 5, 6, 7, 9];

/// What Go 1.27.5 makes of `sample(n, noise)` at each of [`LEVELS`]: the
/// length and CRC-32 of the output.
#[allow(clippy::type_complexity)]
const GO: [(usize, u32, [(usize, u32); 6]); 6] = [
    (
        0,
        0,
        [
            (2, 0x6af4413c),
            (2, 0x6af4413c),
            (2, 0x6af4413c),
            (2, 0x6af4413c),
            (2, 0x6af4413c),
            (2, 0x6af4413c),
        ],
    ),
    (
        1,
        0,
        [
            (8, 0xec087327),
            (8, 0xec087327),
            (8, 0xec087327),
            (8, 0xec087327),
            (4, 0x3b487c36),
            (4, 0x3b487c36),
        ],
    ),
    (
        100,
        20,
        [
            (107, 0xd8248fd0),
            (107, 0xd8248fd0),
            (107, 0xd8248fd0),
            (107, 0xd8248fd0),
            (48, 0x055adde1),
            (48, 0x055adde1),
        ],
    ),
    (
        40000,
        256,
        [
            (40012, 0x7fbde33c),
            (40007, 0xaf2b0370),
            (40007, 0xaf2b0370),
            (40007, 0xaf2b0370),
            (40012, 0x7fbde33c),
            (40012, 0x7fbde33c),
        ],
    ),
    (
        70000,
        0,
        [
            (31366, 0xf9f824db),
            (70012, 0x8f68983d),
            (10765, 0xea8db658),
            (10108, 0x35f30213),
            (9181, 0xb8603194),
            (7931, 0xb0f2ffda),
        ],
    ),
    (
        300000,
        60,
        [
            (152305, 0x14eac892),
            (300027, 0x23e17f71),
            (75337, 0x9bdf5033),
            (72586, 0xdf28829d),
            (68616, 0x43ac6f09),
            (62297, 0x6fda3e41),
        ],
    ),
];

#[test]
fn compresses_as_go() {
    for (n, noise, want) in GO {
        let data = sample(n, noise);
        for (level, want) in LEVELS.into_iter().zip(want) {
            let level = level as _;
            let z = deflate(&data, level).unwrap();
            assert_eq!((z.len(), crc32(&z)), want, "{n} bytes at level {level}");
            assert_eq!(inflate(&z, n).unwrap(), data);
            // The same bytes from a used writer, written in pieces.
            let mut w = Writer::new(Vec::new(), level).unwrap();
            w.write_all(b"something else").unwrap();
            w.reset(Vec::new());
            for piece in data.chunks(777) {
                w.write_all(piece).unwrap();
            }
            w.close().unwrap();
            assert!(w.into_inner() == z, "{n} bytes in pieces at level {level}");
        }
    }
}

#[test]
fn refuses_levels() {
    for level in [-3, 1, 4, 10] {
        assert!(deflate(b"", level).is_err());
    }
}

/// The output, the error and the bytes consumed at the end.
type Outcome = (Vec<u8>, String, usize);

fn decode(z: &[u8]) -> Outcome {
    let mut d = Decoder::new();
    let mut out = Vec::new();
    loop {
        let (p, err) = d.next_portion(z, 1 << 15);
        out.extend_from_slice(p);
        if let Some(e) = err {
            return (out, e.to_string(), d.consumed());
        }
    }
}

fn decode_exact(z: &[u8]) -> Outcome {
    let mut d = Exact::new();
    let mut out = Vec::new();
    loop {
        let (p, err) = d.next_portion(z, 1 << 15);
        out.extend_from_slice(p);
        if let Some(e) = err {
            return (out, e.to_string(), d.consumed());
        }
    }
}

fn compare(z: &[u8]) {
    let (got, want) = (decode(z), decode_exact(z));
    assert_eq!(got.1, want.1, "{z:x?}");
    if want.1 == "EOF" {
        assert!(
            got == want,
            "output or bytes consumed: {} {}, want {}",
            got.0.len(),
            got.2,
            want.2
        );
    }
}

/// miniz_oxide and the port of Go's decoder agree on valid, truncated and
/// mutated streams: whether they end, the error, the output, and how much
/// input a stream takes.
#[test]
fn decoders_agree() {
    let mut x = 99;
    for (n, noise, _) in GO {
        for level in LEVELS {
            let mut z = deflate(&sample(n, noise), level as _).unwrap();
            let len = z.len() as u32;
            z.extend_from_slice(b"what follows the stream");
            compare(&z);
            assert_eq!(decode(&z).2, len as usize);
            z.truncate(len as usize);
            for _ in 0..if n > 1000 { 12 } else { 150 } {
                compare(&z[..(step(&mut x) >> 8) as usize % z.len()]);
                let mut m = z.clone();
                let near = if step(&mut x) >> 31 == 0 {
                    len.min(100)
                } else {
                    len
                };
                m[(step(&mut x) >> 8) as usize % near as usize] ^= 1 << (step(&mut x) >> 29);
                compare(&m);
            }
        }
    }
    // Noise, mostly as dynamic blocks.
    for i in 0..20_000 {
        let mut b: Vec<u8> = (0..1 + i % 70)
            .map(|_| (step(&mut x) >> 20) as u8)
            .collect();
        if i % 3 != 0 {
            b[0] = b[0] & !7 | 4 | (i % 2) as u8;
        }
        compare(&b);
    }
}

#[test]
fn bounds_the_output() {
    let z = deflate(&vec![0; 1 << 20], 9).unwrap();
    assert!(z.len() < 1100);
    assert_eq!(inflate(&z, 1 << 20).unwrap().len(), 1 << 20);
    assert_eq!(
        inflate(&z, (1 << 20) - 1).unwrap_err().to_string(),
        "flate: more than 1048575 bytes of output"
    );
    // A portion is never more than the window.
    assert_eq!(Decoder::new().next_portion(&z, usize::MAX).0.len(), 1 << 15);
}

#[test]
fn words_errors_as_go() {
    assert_eq!(inflate(b"", 9).unwrap_err().to_string(), "unexpected EOF");
    assert_eq!(
        inflate(&[7], 9).unwrap_err().to_string(),
        "flate: corrupt input before offset 1"
    );
}
