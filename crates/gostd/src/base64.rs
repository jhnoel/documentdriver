//! Port of the parts of Go's `encoding/base64` the program uses.
use crate::errors::ErrorValue;
use crate::{Error, Result};

/// Go's `base64.CorruptInputError`: the offset of the bad byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorruptInputError(pub i64);

impl ErrorValue for CorruptInputError {
    fn message(&self) -> String {
        format!("illegal base64 data at input byte {}", self.0)
    }
}

/// An alphabet with or without padding, Go's `*base64.Encoding`.
pub struct Encoding {
    enc: &'static [u8; 64],
    dec: [u8; 256],
    pad: bool,
}

const fn encoding(enc: &'static [u8; 64], pad: bool) -> Encoding {
    let mut dec = [0xff; 256];
    let mut i = 0;
    while i < 64 {
        dec[enc[i] as usize] = i as u8;
        i += 1;
    }
    Encoding { enc, dec, pad }
}

const STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The standard alphabet, padded.
pub static STD_ENCODING: Encoding = encoding(STD, true);
/// The standard alphabet, unpadded.
pub static RAW_STD_ENCODING: Encoding = encoding(STD, false);
/// The URL-safe alphabet, padded.
pub static URL_ENCODING: Encoding = encoding(URL, true);
/// The URL-safe alphabet, unpadded.
pub static RAW_URL_ENCODING: Encoding = encoding(URL, false);

impl Encoding {
    /// The base64 text of `b`.
    pub fn encode_to_string(&self, b: &[u8]) -> String {
        let mut out = Vec::with_capacity(b.len().div_ceil(3) * 4);
        let e = |v: u32| self.enc[(v & 63) as usize];
        let (whole, rest) = b.as_chunks::<3>();
        for &[x, y, z] in whole {
            let v = (x as u32) << 16 | (y as u32) << 8 | z as u32;
            out.extend_from_slice(&[e(v >> 18), e(v >> 12), e(v >> 6), e(v)]);
        }
        if !rest.is_empty() {
            let v = (rest[0] as u32) << 16 | (*rest.get(1).unwrap_or(&0) as u32) << 8;
            out.extend_from_slice(&[e(v >> 18), e(v >> 12)]);
            if rest.len() == 2 {
                out.push(e(v >> 6));
            } else if self.pad {
                out.push(b'=');
            }
            if self.pad {
                out.push(b'=');
            }
        }
        out.into_iter().map(char::from).collect()
    }

    /// The bytes `s` encodes. `\r` and `\n` are ignored; anything else
    /// wrong is a [`CorruptInputError`] at the offset Go reports.
    pub fn decode_string(&self, s: &str) -> Result<Vec<u8>> {
        let src = s.as_bytes();
        let mut out = Vec::with_capacity(src.len() / 4 * 3 + 3);
        let bad = |i: usize| Err(Error::of(CorruptInputError(i as i64)));
        let newline = |i: usize| matches!(src.get(i), Some(b'\n' | b'\r'));
        let mut si = 0;
        while si < src.len() {
            // Whole quanta of alphabet bytes.
            if let Some(&[a, b, c, d]) = src[si..].first_chunk::<4>() {
                let [a, b, c, d] = [a, b, c, d].map(|c| self.dec[c as usize]);
                if a | b | c | d != 0xff {
                    let v = (a as u32) << 18 | (b as u32) << 12 | (c as u32) << 6 | d as u32;
                    out.extend_from_slice(&v.to_be_bytes()[1..]);
                    si += 4;
                    continue;
                }
            }
            let mut q = [0u8; 4];
            let mut j = 0;
            while j < 4 {
                let Some(&c) = src.get(si) else {
                    if j == 0 {
                        return Ok(out);
                    }
                    if j == 1 || self.pad {
                        return bad(si - j);
                    }
                    break;
                };
                si += 1;
                let v = self.dec[c as usize];
                if v != 0xff {
                    q[j] = v;
                    j += 1;
                    continue;
                }
                if c == b'\n' || c == b'\r' {
                    continue;
                }
                if c != b'=' || !self.pad || j < 2 {
                    return bad(si - 1);
                }
                if j == 2 {
                    while newline(si) {
                        si += 1;
                    }
                    match src.get(si) {
                        None => return bad(src.len()),
                        Some(b'=') => si += 1,
                        Some(_) => return bad(si - 1),
                    }
                }
                while newline(si) {
                    si += 1;
                }
                if si < src.len() {
                    return bad(si);
                }
                break;
            }
            let v = (q[0] as u32) << 18 | (q[1] as u32) << 12 | (q[2] as u32) << 6 | q[3] as u32;
            out.extend_from_slice(&v.to_be_bytes()[1..j]);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vectors() {
        for (d, e) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
        ] {
            assert_eq!(STD_ENCODING.encode_to_string(d.as_bytes()), e);
            assert_eq!(
                RAW_STD_ENCODING.encode_to_string(d.as_bytes()),
                e.trim_end_matches('=')
            );
            assert_eq!(STD_ENCODING.decode_string(e).unwrap(), d.as_bytes());
            assert_eq!(
                RAW_STD_ENCODING
                    .decode_string(e.trim_end_matches('='))
                    .unwrap(),
                d.as_bytes()
            );
        }
        assert_eq!(URL_ENCODING.encode_to_string(&[0xfb, 0xff]), "-_8=");
    }

    #[test]
    fn corrupt() {
        // From Go's TestDecodeCorrupt.
        for (s, at) in [
            ("", -1),
            ("\n", -1),
            ("AAA=\n", -1),
            ("AAAA\n", -1),
            ("!!!!", 0),
            ("====", 0),
            ("x===", 1),
            ("=AAA", 0),
            ("A=AA", 1),
            ("AA=A", 2),
            ("AA==A", 4),
            ("AAA=AAAA", 4),
            ("AAAAA", 4),
            ("AAAAAA", 4),
            ("A=", 1),
            ("A==", 1),
            ("AA=", 3),
            ("AA==", -1),
            ("AAA=", -1),
            ("AAAA", -1),
            ("AAAAAA=", 7),
            ("YWJjZA=====", 8),
            ("A!\n", 1),
            ("A=\n", 1),
        ] {
            match STD_ENCODING.decode_string(s) {
                Ok(_) => assert_eq!(at, -1, "{s:?}"),
                Err(e) => assert_eq!(
                    e.downcast_ref::<CorruptInputError>().unwrap().0,
                    at,
                    "{s:?}"
                ),
            }
        }
    }
}
