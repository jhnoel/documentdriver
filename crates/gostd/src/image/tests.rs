//! The expected bytes, pixels and errors are Go 1.27's.
use super::color::{NRGBA, RGBA as C};
use super::*;

const PNG: &str = "\
     89504e470d0a1a0a0000000d49484452000000090000000508060000009753c66b0000006d49444154789c7c8a31aac3400c05e781f1fe\
     c676e3ef26f64d72ff132d0804e285ddf4291e8346b300be815f5b7883bd9669855a31e8bf2fc7edb56634057be223ad2dc591b0a7c6bc\
     e78ca456f2789c215d619f0157a0ffc057ccc86a65b61c02dd1dee2e3fdd7a7578fa67008ad634fe959942560000000049454e44ae4260\
     82";
const JPEG: &str = "\
     ffd8ffdb0084000d090a0b0a080d0b0a0b0e0e0d0f13201513121213271c1e17202e2931302e292d2c333a4a3e333646372c2d40574146\
     4c4e525352323e5a615a50604a51524f010e0e0e131113261515264f352d354f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f\
     4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4f4fffc00011080005000903012200021101031101ffc401a2000001050101\
     0101010100000000000000000102030405060708090a0b100002010303020403050504040000017d010203000411051221314106135161\
     07227114328191a1082342b1c11552d1f02433627282090a161718191a25262728292a3435363738393a434445464748494a5354555657\
     58595a636465666768696a737475767778797a838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2\
     c3c4c5c6c7c8c9cad2d3d4d5d6d7d8d9dae1e2e3e4e5e6e7e8e9eaf1f2f3f4f5f6f7f8f9fa010003010101010101010101000000000000\
     0102030405060708090a0b1100020102040403040705040400010277000102031104052131061241510761711322328108144291a1b1c1\
     09233352f0156272d10a162434e125f11718191a262728292a35363738393a434445464748494a535455565758595a636465666768696a\
     737475767778797a82838485868788898a92939495969798999aa2a3a4a5a6a7a8a9aab2b3b4b5b6b7b8b9bac2c3c4c5c6c7c8c9cad2d3\
     d4d5d6d7d8d9dae2e3e4e5e6e7e8e9eaf2f3f4f5f6f7f8f9faffda000c03010002110311003f00ad6fa05944a085cfe1563fb32d7fe798\
     fcaaf2fdda6d71617dfa7796a6197e32bfb15efb3fffd9";
const GIF: &str = "\
     47494638396104000300810000000000ff000000ff0000000021f90401000000002c00000000040003000002054464a18252003b";

fn unhex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}

fn text<T>(r: Result<T>) -> String {
    r.err().map(|e| e.to_string()).unwrap_or_default()
}

/// The picture PNG and JPEG were made from.
fn sample() -> RGBA {
    let mut m = RGBA::new(rect(0, 0, 9, 5));
    for y in 0..5 {
        for x in 0..9 {
            let c = NRGBA {
                r: (x * 28) as u8,
                g: (y * 60) as u8,
                b: (x * y * 7) as u8,
                a: (255 - x * y * 3) as u8,
            };
            m.set(x, y, c);
        }
    }
    m
}

#[test]
fn png_round_trip() {
    let m = sample();
    let b = png::encode(&m).unwrap();
    assert_eq!(b, unhex(PNG));
    let (d, name) = decode(&b).unwrap();
    assert_eq!((name, d.bounds()), ("png", m.bounds()));
    // Not premultiplied in the file, so this differs from m.at(1, 1).
    assert_eq!(
        d.at(1, 1).to_rgba(),
        C {
            r: 26,
            g: 58,
            b: 5,
            a: 252
        }
    );
    assert_eq!(
        decode_config(&b).unwrap().0,
        Config {
            width: 9,
            height: 5
        }
    );
    assert_eq!(
        text(png::encode(&RGBA::default())),
        "png: invalid format: invalid image size: 0x0"
    );
}

/// A stored block is written past the 32 KiB buffer, into a longer IDAT.
#[test]
fn png_noise() {
    let mut m = RGBA::new(rect(0, 0, 200, 150));
    let mut s = 1u32;
    for (i, p) in m.pix.iter_mut().enumerate() {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        *p = if i % 4 == 3 { 255 } else { (s >> 24) as u8 };
    }
    let b = png::encode(&m).unwrap();
    assert_eq!(
        (b.len(), crate::hash::fnv64a(&b)),
        (90249, 0xb8c9f56cbbc76abe)
    );
    let d = png::decode(&b).unwrap();
    assert_eq!(d.pix, m.pix);
}

#[test]
fn jpeg_pixels() {
    let (d, name) = decode(&unhex(JPEG)).unwrap();
    assert_eq!((name, d.bounds()), ("jpeg", rect(0, 0, 9, 5)));
    let c = |r, g, b| C { r, g, b, a: 255 };
    assert_eq!(d.at(0, 0).to_rgba(), c(7, 11, 0));
    assert_eq!(d.at(8, 4).to_rgba(), c(131, 159, 137));
    assert_eq!(d.at(5, 2).to_rgba(), c(106, 115, 60));
}

#[test]
fn gif_pixels() {
    let (d, name) = decode(&unhex(GIF)).unwrap();
    assert_eq!((name, d.bounds()), ("gif", rect(0, 0, 4, 3)));
    assert_eq!(d.pix, [0, 1, 2, 0, 1, 1, 1, 1, 2, 2, 0, 2]);
    assert_eq!(d.at(0, 0).to_rgba(), C::default());
    assert_eq!(
        d.at(2, 0).to_rgba(),
        C {
            g: 255,
            a: 255,
            ..C::default()
        }
    );
}

#[test]
fn errors() {
    let (p, j, g) = (unhex(PNG), unhex(JPEG), unhex(GIF));
    assert!(decode(b"nothing").err().unwrap().is(&err_format()));
    assert_eq!(
        text(decode(&p[..60])),
        "png: invalid format: not enough pixel data"
    );
    assert_eq!(text(decode(&p[..20])), "unexpected EOF");
    let mut bad = p.clone();
    bad[29] ^= 1;
    assert_eq!(
        text(decode_config(&bad)),
        "png: invalid format: invalid checksum"
    );
    assert_eq!(
        text(png::decode_config(&j)),
        "png: invalid format: not a PNG file"
    );
    assert_eq!(text(decode(&j[..j.len() - 2])), "unexpected EOF");
    assert_eq!(
        text(decode(&j[..j.len() - 12])),
        "invalid JPEG format: short Huffman data"
    );
    assert_eq!(
        text(jpeg::decode_config(&p)),
        "invalid JPEG format: missing SOI marker"
    );
    assert_eq!(
        text(decode(&g[..g.len() - 4])),
        "gif: not enough image data"
    );
    assert_eq!(
        text(gif::decode_config(&j)),
        r#"gif: can't recognize format "\xff\xd8\xff\xdb\x00\x84""#
    );
    assert_eq!(
        text(gif::decode(&g[..13])),
        "gif: reading color table: unexpected EOF"
    );
}

/// Every truncation and many single-byte changes end without a panic.
#[test]
fn hostile() {
    for h in [PNG, JPEG, GIF] {
        let b = unhex(h);
        for i in 0..b.len() {
            let _ = decode(&b[..i]);
            let _ = decode_config(&b[..i]);
            for v in [0, 1, 0x7f, 0xff] {
                let mut m = b.clone();
                // A JPEG's size alone may ask for gigabytes, as in Go.
                if h == JPEG && (141..145).contains(&i) {
                    continue;
                }
                m[i] = v;
                let _ = decode(&m);
            }
        }
    }
}

/// A progressive JPEG of 39 bytes that declares 50 million pixels: the
/// coefficients its header asks for take no memory before they are read.
#[cfg(target_os = "linux")]
#[test]
fn progressive_header_commits_no_memory() {
    let peak = || -> usize {
        let s = std::fs::read_to_string("/proc/self/status").unwrap();
        let l = s.lines().find(|l| l.starts_with("VmHWM")).unwrap();
        l.split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<usize>()
            .unwrap()
            << 10
    };
    let data = b"\xff\xd8\
        \xff\xc2\x00\x11\x08\x17\xe8\x1f\xe0\x03\x01\x11\x00\x02\x11\x00\x03\x11\x00\
        \xff\xda\x00\x0c\x03\x01\x00\x02\x00\x03\x00\x00\x00\x00\x00\x00";
    let before = peak();
    let err = decode(data).unwrap_err().to_string();
    assert_eq!(err, "invalid JPEG format: uninitialized Huffman table");
    assert!(peak() < before + (200 << 20), "{} MB", peak() >> 20);
}
