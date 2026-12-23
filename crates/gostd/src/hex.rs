//! Port of the parts of Go's `encoding/hex` the program uses.
use crate::Result;

/// Lower-case hex of `b`, Go's `hex.EncodeToString`.
pub fn encode_to_string(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for &c in b {
        s.push(char::from(b"0123456789abcdef"[(c >> 4) as usize]));
        s.push(char::from(b"0123456789abcdef"[(c & 15) as usize]));
    }
    s
}

fn digit(c: u8) -> Option<u8> {
    (c as char).to_digit(16).map(|d| d as u8)
}

fn invalid(c: u8) -> crate::Error {
    // Go words this with %#U of the byte as a rune.
    let r = c as char;
    let printable = matches!(c, 0x20..=0x7e | 0xa1..=0xac | 0xae..=0xff);
    if printable {
        crate::errorf!("encoding/hex: invalid byte: U+{:04X} '{}'", c, r)
    } else {
        crate::errorf!("encoding/hex: invalid byte: U+{:04X}", c)
    }
}

/// The bytes `s` spells in hex, either case, Go's `hex.DecodeString`.
pub fn decode_string(s: &str) -> Result<Vec<u8>> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len() / 2);
    let (pairs, rest) = b.as_chunks::<2>();
    for &[p, q] in pairs {
        let hi = digit(p).ok_or_else(|| invalid(p))?;
        let lo = digit(q).ok_or_else(|| invalid(q))?;
        out.push(hi << 4 | lo);
    }
    if let [c] = *rest {
        // An invalid byte is reported before the odd length.
        digit(c).ok_or_else(|| invalid(c))?;
        crate::bail!("encoding/hex: odd length hex string");
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex() {
        assert_eq!(encode_to_string(&[0, 0xab, 0xff]), "00abff");
        assert_eq!(decode_string("00aBff").unwrap(), [0, 0xab, 0xff]);
        assert_eq!(
            decode_string("0g").unwrap_err().to_string(),
            "encoding/hex: invalid byte: U+0067 'g'"
        );
        assert_eq!(
            decode_string("0\n").unwrap_err().to_string(),
            "encoding/hex: invalid byte: U+000A"
        );
        assert_eq!(
            decode_string("abc").unwrap_err().to_string(),
            "encoding/hex: odd length hex string"
        );
    }
}
