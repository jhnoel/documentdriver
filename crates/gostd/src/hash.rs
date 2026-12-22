//! Port of the parts of Go's `hash/crc32`, `hash/fnv`, `crypto/sha256` and
//! `crypto/md5` the program uses. Every hash has `new`, `write` and `sum`
//! (which, as in Go, does not end the stream), and is a `std::io::Write`.
use std::io;

const fn crc_tables() -> [[u32; 256]; 16] {
    let mut t = [[0u32; 256]; 16];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                (c >> 1) ^ 0xedb8_8320
            } else {
                c >> 1
            };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut j = 1;
    while j < 16 {
        let mut i = 0;
        while i < 256 {
            let c = t[j - 1][i];
            t[j][i] = (c >> 8) ^ t[0][(c & 0xff) as usize];
            i += 1;
        }
        j += 1;
    }
    t
}

static CRC: [[u32; 256]; 16] = crc_tables();

/// A running CRC-32 (IEEE), Go's `crc32.NewIEEE`.
#[derive(Clone, Default)]
pub struct Crc32(u32);

impl Crc32 {
    /// A new checksum of nothing.
    pub fn new() -> Crc32 {
        Crc32(0)
    }
    /// Adds `b` to the checksum (sixteen table lookups per 16 bytes).
    pub fn write(&mut self, b: &[u8]) {
        let mut c = !self.0;
        let (blocks, rest) = b.as_chunks::<16>();
        for p in blocks {
            let x = c ^ u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
            c = CRC[15][(x & 0xff) as usize]
                ^ CRC[14][(x >> 8 & 0xff) as usize]
                ^ CRC[13][(x >> 16 & 0xff) as usize]
                ^ CRC[12][(x >> 24) as usize]
                ^ CRC[11][p[4] as usize]
                ^ CRC[10][p[5] as usize]
                ^ CRC[9][p[6] as usize]
                ^ CRC[8][p[7] as usize]
                ^ CRC[7][p[8] as usize]
                ^ CRC[6][p[9] as usize]
                ^ CRC[5][p[10] as usize]
                ^ CRC[4][p[11] as usize]
                ^ CRC[3][p[12] as usize]
                ^ CRC[2][p[13] as usize]
                ^ CRC[1][p[14] as usize]
                ^ CRC[0][p[15] as usize];
        }
        for &v in rest {
            c = CRC[0][((c ^ v as u32) & 0xff) as usize] ^ (c >> 8);
        }
        self.0 = !c;
    }
    /// The checksum so far (Go's `Sum32`).
    pub fn sum(&self) -> u32 {
        self.0
    }
}

/// CRC-32 (IEEE) of `b`, Go's `crc32.ChecksumIEEE`.
pub fn crc32(b: &[u8]) -> u32 {
    let mut c = Crc32::new();
    c.write(b);
    c.sum()
}

/// The block buffering SHA-256 and MD5 share.
#[derive(Clone)]
struct Blocks {
    buf: [u8; 64],
    n: usize,
    len: u64,
}

impl Blocks {
    const NEW: Blocks = Blocks {
        buf: [0; 64],
        n: 0,
        len: 0,
    };

    /// Calls `f` for each full block of the stream extended by `b`.
    fn write(&mut self, mut b: &[u8], mut f: impl FnMut(&[[u8; 64]])) {
        self.len = self.len.wrapping_add(b.len() as u64);
        if self.n > 0 {
            let k = b.len().min(64 - self.n);
            self.buf[self.n..self.n + k].copy_from_slice(&b[..k]);
            self.n += k;
            b = &b[k..];
            if self.n < 64 {
                return;
            }
            f(std::slice::from_ref(&self.buf));
            self.n = 0;
        }
        let (blocks, rest) = b.as_chunks::<64>();
        if !blocks.is_empty() {
            f(blocks);
        }
        self.buf[..rest.len()].copy_from_slice(rest);
        self.n = rest.len();
    }

    /// The last one or two blocks: the rest, 0x80, zeros and `bits`.
    fn finish(&self, bits: [u8; 8]) -> ([[u8; 64]; 2], usize) {
        let mut out = [[0u8; 64]; 2];
        out[0][..self.n].copy_from_slice(&self.buf[..self.n]);
        out[0][self.n] = 0x80;
        let k = if self.n < 56 { 1 } else { 2 };
        out[k - 1][56..].copy_from_slice(&bits);
        (out, k)
    }
}

const SHA_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA_K by the sixteen rounds that go through the message schedule once.
const SHA_K16: [[u32; 16]; 4] = {
    let mut k = [[0; 16]; 4];
    let mut i = 0;
    while i < 64 {
        k[i / 16][i % 16] = SHA_K[i];
        i += 1;
    }
    k
};

/// Hashes full blocks. Every round is written out with the schedule in
/// sixteen variables, which the compiler keeps in registers where it can;
/// indexing them instead, or looping over the rounds, costs a fifth of the
/// speed or more.
fn sha_blocks(st: &mut [u32; 8], blocks: &[[u8; 64]]) {
    for p in blocks {
        let words = p.as_chunks::<4>().0;
        let [
            mut w0,
            mut w1,
            mut w2,
            mut w3,
            mut w4,
            mut w5,
            mut w6,
            mut w7,
            mut w8,
            mut w9,
            mut w10,
            mut w11,
            mut w12,
            mut w13,
            mut w14,
            mut w15,
        ] = std::array::from_fn(|i| u32::from_be_bytes(words[i]));
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *st;
        // The round of word $w, with the constant $k[$i].
        macro_rules! round {
            ($a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident, $w:ident $w1:ident $w9:ident $w14:ident $i:literal, $k:ident) => {
                let t = $h
                    .wrapping_add($w.wrapping_add($k[$i]))
                    .wrapping_add($e.rotate_right(6) ^ $e.rotate_right(11) ^ $e.rotate_right(25))
                    .wrapping_add($g ^ ($e & ($f ^ $g)));
                $d = $d.wrapping_add(t);
                $h = t
                    .wrapping_add($a.rotate_right(2) ^ $a.rotate_right(13) ^ $a.rotate_right(22))
                    .wrapping_add($a & $b)
                    .wrapping_add($c & ($a ^ $b));
            };
        }
        // The same with the word that follows $w sixteen rounds later,
        // from those 1, 9 and 14 after it.
        macro_rules! next {
            ($a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident, $w:ident $w1:ident $w9:ident $w14:ident $i:literal, $k:ident) => {
                $w = $w
                    .wrapping_add($w1.rotate_right(7) ^ $w1.rotate_right(18) ^ ($w1 >> 3))
                    .wrapping_add($w9)
                    .wrapping_add($w14.rotate_right(17) ^ $w14.rotate_right(19) ^ ($w14 >> 10));
                round!($a $b $c $d $e $f $g $h, $w $w1 $w9 $w14 $i, $k);
            };
        }
        macro_rules! sixteen {
            ($step:ident $k:ident) => {
                $step!(a b c d e f g h, w0 w1 w9 w14 0, $k);
                $step!(h a b c d e f g, w1 w2 w10 w15 1, $k);
                $step!(g h a b c d e f, w2 w3 w11 w0 2, $k);
                $step!(f g h a b c d e, w3 w4 w12 w1 3, $k);
                $step!(e f g h a b c d, w4 w5 w13 w2 4, $k);
                $step!(d e f g h a b c, w5 w6 w14 w3 5, $k);
                $step!(c d e f g h a b, w6 w7 w15 w4 6, $k);
                $step!(b c d e f g h a, w7 w8 w0 w5 7, $k);
                $step!(a b c d e f g h, w8 w9 w1 w6 8, $k);
                $step!(h a b c d e f g, w9 w10 w2 w7 9, $k);
                $step!(g h a b c d e f, w10 w11 w3 w8 10, $k);
                $step!(f g h a b c d e, w11 w12 w4 w9 11, $k);
                $step!(e f g h a b c d, w12 w13 w5 w10 12, $k);
                $step!(d e f g h a b c, w13 w14 w6 w11 13, $k);
                $step!(c d e f g h a b, w14 w15 w7 w12 14, $k);
                $step!(b c d e f g h a, w15 w0 w8 w13 15, $k);
            };
        }
        let [k0, k1, k2, k3] = &SHA_K16;
        sixteen!(round k0);
        sixteen!(next k1);
        sixteen!(next k2);
        sixteen!(next k3);
        for (s, v) in st.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
}

/// A running SHA-256.
#[derive(Clone)]
pub struct Sha256 {
    h: [u32; 8],
    b: Blocks,
}

impl Default for Sha256 {
    fn default() -> Self {
        Sha256::new()
    }
}

impl Sha256 {
    /// A new hash of nothing.
    pub fn new() -> Sha256 {
        Sha256 {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            b: Blocks::NEW,
        }
    }
    /// Adds `b` to the hash.
    pub fn write(&mut self, b: &[u8]) {
        let h = &mut self.h;
        self.b.write(b, |p| sha_blocks(h, p));
    }
    /// The hash so far.
    pub fn sum(&self) -> [u8; 32] {
        let mut h = self.h;
        let (p, n) = self.b.finish(self.b.len.wrapping_mul(8).to_be_bytes());
        sha_blocks(&mut h, &p[..n]);
        let mut out = [0u8; 32];
        for (o, v) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
            *o = v.to_be_bytes();
        }
        out
    }
}

/// SHA-256 of `b`, Go's `sha256.Sum256`.
pub fn sha256(b: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.write(b);
    h.sum()
}

const MD5_S: [[u32; 4]; 4] = [
    [7, 12, 17, 22],
    [5, 9, 14, 20],
    [4, 11, 16, 23],
    [6, 10, 15, 21],
];
const MD5_K: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

fn md5_blocks(h: &mut [u32; 4], blocks: &[[u8; 64]]) {
    for p in blocks {
        let mut w = [0u32; 16];
        for (w, c) in w.iter_mut().zip(p.as_chunks::<4>().0) {
            *w = u32::from_le_bytes(*c);
        }
        let [mut a, mut b, mut c, mut d] = *h;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), 5 * i + 1),
                2 => (b ^ c ^ d, 3 * i + 5),
                _ => (c ^ (b | !d), 7 * i),
            };
            let x = a
                .wrapping_add(f)
                .wrapping_add(MD5_K[i])
                .wrapping_add(w[g & 15]);
            (a, d, c, b) = (d, c, b, b.wrapping_add(x.rotate_left(MD5_S[i / 16][i % 4])));
        }
        for (h, v) in h.iter_mut().zip([a, b, c, d]) {
            *h = h.wrapping_add(v);
        }
    }
}

/// A running MD5.
#[derive(Clone)]
pub struct Md5 {
    h: [u32; 4],
    b: Blocks,
}

impl Default for Md5 {
    fn default() -> Self {
        Md5::new()
    }
}

impl Md5 {
    /// A new hash of nothing.
    pub fn new() -> Md5 {
        Md5 {
            h: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476],
            b: Blocks::NEW,
        }
    }
    /// Adds `b` to the hash.
    pub fn write(&mut self, b: &[u8]) {
        let h = &mut self.h;
        self.b.write(b, |p| md5_blocks(h, p));
    }
    /// The hash so far.
    pub fn sum(&self) -> [u8; 16] {
        let mut h = self.h;
        let (p, n) = self.b.finish(self.b.len.wrapping_mul(8).to_le_bytes());
        md5_blocks(&mut h, &p[..n]);
        let mut out = [0u8; 16];
        for (o, v) in out.as_chunks_mut::<4>().0.iter_mut().zip(h) {
            *o = v.to_le_bytes();
        }
        out
    }
}

/// MD5 of `b`, Go's `md5.Sum`.
pub fn md5(b: &[u8]) -> [u8; 16] {
    let mut h = Md5::new();
    h.write(b);
    h.sum()
}

/// A running 32-bit FNV-1a, Go's `fnv.New32a`.
#[derive(Clone)]
pub struct Fnv32a(u32);

impl Default for Fnv32a {
    fn default() -> Self {
        Fnv32a::new()
    }
}

impl Fnv32a {
    /// A new hash of nothing.
    pub fn new() -> Fnv32a {
        Fnv32a(0x811c9dc5)
    }
    /// Adds `b` to the hash.
    pub fn write(&mut self, b: &[u8]) {
        for &c in b {
            self.0 = (self.0 ^ c as u32).wrapping_mul(0x01000193);
        }
    }
    /// The hash so far (Go's `Sum32`).
    pub fn sum(&self) -> u32 {
        self.0
    }
}

/// A running 64-bit FNV-1a, Go's `fnv.New64a`.
#[derive(Clone)]
pub struct Fnv64a(u64);

impl Default for Fnv64a {
    fn default() -> Self {
        Fnv64a::new()
    }
}

impl Fnv64a {
    /// A new hash of nothing.
    pub fn new() -> Fnv64a {
        Fnv64a(0xcbf29ce484222325)
    }
    /// Adds `b` to the hash.
    pub fn write(&mut self, b: &[u8]) {
        for &c in b {
            self.0 = (self.0 ^ c as u64).wrapping_mul(0x100000001b3);
        }
    }
    /// The hash so far (Go's `Sum64`).
    pub fn sum(&self) -> u64 {
        self.0
    }
}

/// 32-bit FNV-1a of `b`.
pub fn fnv32a(b: &[u8]) -> u32 {
    let mut h = Fnv32a::new();
    h.write(b);
    h.sum()
}

/// 64-bit FNV-1a of `b`.
pub fn fnv64a(b: &[u8]) -> u64 {
    let mut h = Fnv64a::new();
    h.write(b);
    h.sum()
}

macro_rules! io_write {
    ($($t:ty)+) => {$(
        impl io::Write for $t {
            fn write(&mut self, b: &[u8]) -> io::Result<usize> {
                <$t>::write(self, b);
                Ok(b.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
    )+};
}
io_write!(Crc32 Sha256 Md5 Fnv32a Fnv64a);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex;

    #[test]
    fn known() {
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
        assert_eq!(
            hex::encode_to_string(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hex::encode_to_string(&md5(b"abc")),
            "900150983cd24fb0d6963f7d28e17f72"
        );
        assert_eq!(fnv32a(b"a"), 0xe40c292c);
        assert_eq!(fnv64a(b"a"), 0xaf63dc4c8601ec8c);
    }

    #[test]
    fn chunked() {
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
        for n in [1, 3, 63, 64, 65, 200] {
            let (mut c, mut s, mut m) = (Crc32::new(), Sha256::new(), Md5::new());
            for p in data.chunks(n) {
                c.write(p);
                s.write(p);
                m.write(p);
            }
            assert_eq!(
                (c.sum(), s.sum(), m.sum()),
                (crc32(&data), sha256(&data), md5(&data))
            );
        }
    }

    /// The vectors of FIPS 180-4 and its examples: one block, two, many.
    #[test]
    fn sha256_vectors() {
        let two = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        for (b, want) in [
            (
                &b""[..],
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                &two[..],
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            (
                &[b'a'; 1_000_000][..],
                "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
            ),
        ] {
            assert_eq!(hex::encode_to_string(&sha256(b)), want);
        }
    }

    /// Random blocks from random states hash as the plain loop over the
    /// rounds hashes them.
    #[test]
    fn sha256_rounds() {
        let mut x = 1u64;
        let mut next = || {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (x >> 32) as u32
        };
        for _ in 0..2000 {
            let n = next() % 9;
            let blocks: Vec<[u8; 64]> = (0..n)
                .map(|_| std::array::from_fn(|_| next() as u8))
                .collect();
            let mut got: [u32; 8] = std::array::from_fn(|_| next());
            let mut want = got;
            sha_blocks(&mut got, &blocks);
            sha_blocks_looped(&mut want, &blocks);
            assert_eq!(got, want);
        }
    }

    /// The compression function as a loop, to compare with.
    fn sha_blocks_looped(h: &mut [u32; 8], blocks: &[[u8; 64]]) {
        for p in blocks {
            let mut w = [0u32; 16];
            for (w, c) in w.iter_mut().zip(p.as_chunks::<4>().0) {
                *w = u32::from_be_bytes(*c);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
            macro_rules! round {
                ($a:ident $b:ident $c:ident $d:ident $e:ident $f:ident $g:ident $h:ident $i:expr) => {
                    let t1 = $h
                        .wrapping_add(
                            $e.rotate_right(6) ^ $e.rotate_right(11) ^ $e.rotate_right(25),
                        )
                        .wrapping_add($g ^ ($e & ($f ^ $g)))
                        .wrapping_add(SHA_K[$i])
                        .wrapping_add(w[$i & 15]);
                    let t2 = ($a.rotate_right(2) ^ $a.rotate_right(13) ^ $a.rotate_right(22))
                        .wrapping_add(($a & $b) | ($c & ($a | $b)));
                    $d = $d.wrapping_add(t1);
                    $h = t1.wrapping_add(t2);
                };
            }
            let mut i = 0;
            while i < 64 {
                if i >= 16 {
                    for j in 0..16 {
                        let x = w[(j + 1) & 15];
                        let y = w[(j + 14) & 15];
                        w[j] = w[j]
                            .wrapping_add(x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3))
                            .wrapping_add(w[(j + 9) & 15])
                            .wrapping_add(y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10));
                    }
                }
                for k in [i, i + 8] {
                    round!(a b c d e f g hh k);
                    round!(hh a b c d e f g k + 1);
                    round!(g hh a b c d e f k + 2);
                    round!(f g hh a b c d e k + 3);
                    round!(e f g hh a b c d k + 4);
                    round!(d e f g hh a b c k + 5);
                    round!(c d e f g hh a b k + 6);
                    round!(b c d e f g hh a k + 7);
                }
                i += 16;
            }
            for (h, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
                *h = h.wrapping_add(v);
            }
        }
    }
}
