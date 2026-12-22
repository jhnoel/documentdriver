//! Concise descriptions of how two byte strings differ, and SHA-256.

use crate::*;

/// The bytes around `at`, escaped, on one line.
fn context(b: &[u8], at: usize) -> String {
    let from = at.saturating_sub(60);
    let to = b.len().min(at + 100);
    let mut s = String::new();
    if from > 0 {
        s.push('…');
    }
    s.push_str(
        &String::from_utf8_lossy(&b[from..at])
            .escape_debug()
            .to_string(),
    );
    s.push('⟦');
    s.push_str(
        &String::from_utf8_lossy(&b[at..to])
            .escape_debug()
            .to_string(),
    );
    if to < b.len() {
        s.push('…');
    }
    s
}

/// Where and how two texts first differ.
pub fn diff_text(got: &[u8], want: &[u8]) -> String {
    let at = got
        .iter()
        .zip(want)
        .position(|(a, b)| a != b)
        .unwrap_or(got.len().min(want.len()));
    format!(
        "differs at byte {at} (got {} bytes, want {})\n      got  {}\n      want {}",
        got.len(),
        want.len(),
        context(got, at),
        context(want, at)
    )
}

/// How two files differ: member by member when both are zips.
pub fn diff_file(got: &[u8], want: &[u8]) -> String {
    let (Some(g), Some(w)) = (zip_members(got), zip_members(want)) else {
        return diff_text(got, want);
    };
    let mut out = Vec::new();
    for m in &w {
        match g.iter().find(|x| x.name == m.name) {
            None => out.push(format!("member {} is missing", m.name)),
            Some(x) => match (x.content(got), m.content(want)) {
                (Some(a), Some(b)) if a != b => {
                    out.push(format!("member {}: {}", m.name, diff_text(&a, &b)))
                }
                (None, Some(_)) => out.push(format!("member {} cannot be decompressed", m.name)),
                _ => {}
            },
        }
    }
    for x in &g {
        if !w.iter().any(|m| m.name == x.name) {
            out.push(format!("member {} is extra", x.name));
        }
    }
    if out.is_empty() {
        let names = |v: &[ZipMember]| v.iter().map(|m| m.name.clone()).collect::<Vec<_>>();
        if names(&g) != names(&w) {
            out.push(format!(
                "member order: got {:?}, want {:?}",
                names(&g),
                names(&w)
            ));
        }
        for (x, m) in g.iter().zip(&w).filter(|(x, m)| x.name == m.name) {
            if let Some(d) = x.header_diff(m) {
                out.push(format!("member {}: {d}", m.name));
            } else if x.raw(got) != m.raw(want) {
                let (a, b) = (x.raw(got).unwrap_or(&[]), m.raw(want).unwrap_or(&[]));
                let at = a
                    .iter()
                    .zip(b)
                    .position(|(a, b)| a != b)
                    .unwrap_or(a.len().min(b.len()));
                out.push(format!("member {}: same content, compressed bytes differ at {at} (got {}, want {} bytes)", m.name, a.len(), b.len()));
            }
        }
        if out.is_empty() {
            let at = got
                .iter()
                .zip(want)
                .position(|(a, b)| a != b)
                .unwrap_or(got.len().min(want.len()));
            out.push(format!(
                "same members, container bytes differ at {at} (got {}, want {} bytes)",
                got.len(),
                want.len()
            ));
        }
    }
    let more = out.len().saturating_sub(4);
    out.truncate(4);
    let mut s = format!("zip differs\n    {}", out.join("\n    "));
    if more > 0 {
        s.push_str(&format!("\n    and {more} more"));
    }
    s
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// The SHA-256 of `data` in hex.
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, c) in block.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*c);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
