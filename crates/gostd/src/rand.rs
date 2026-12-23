//! Port of the parts of Go's `crypto/rand` and `math/rand/v2` the program
//! uses: system randomness, and the seeded PCG generator the property laws
//! draw their values from (the same sequence as Go for the same seeds).
use crate::Result;

/// Fills `b` with cryptographic randomness, from `/dev/urandom` on Unix.
///
/// Elsewhere (Windows, WASI, an empty root without devices) std offers no
/// direct call, so the bytes are SHA-256 over fresh `RandomState` keys, which
/// std seeds from the system generator once per thread and then steps by one.
/// That gives unique, unpredictable identifiers, not key material: std
/// promises no strength.
pub fn fill(b: &mut [u8]) -> Result<()> {
    fill_from("/dev/urandom", b)
}

/// fill, with the device's path. Only a missing device is made up for.
fn fill_from(device: &str, b: &mut [u8]) -> Result<()> {
    use std::io::Read;
    let read = match cfg!(unix) {
        true => std::fs::File::open(device).and_then(|mut f| f.read_exact(b)),
        false => Err(std::io::ErrorKind::NotFound.into()),
    };
    match read {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fill_from_hash_seeds(b);
            Ok(())
        }
        read => read.map_err(|e| crate::errors::path_error("read", device, e)),
    }
}

/// The portable source of [`fill`].
fn fill_from_hash_seeds(b: &mut [u8]) {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    for out in b.chunks_mut(32) {
        let mut h = crate::hash::Sha256::new();
        for i in 0..8u64 {
            let mut s = RandomState::new().build_hasher();
            s.write_u64(i);
            h.write(&s.finish().to_le_bytes());
        }
        if let Ok(t) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            h.write(&t.as_nanos().to_le_bytes());
        }
        out.copy_from_slice(&h.sum()[..out.len()]);
    }
}

/// Go's `rand.New(rand.NewPCG(seed1, seed2))`: a PCG-DXSM generator with
/// the methods of `*rand.Rand`.
#[derive(Clone, Debug)]
pub struct Rand {
    state: u128,
}

impl Rand {
    /// The generator `rand.New(rand.NewPCG(seed1, seed2))`.
    pub fn new_pcg(seed1: u64, seed2: u64) -> Rand {
        Rand {
            state: (seed1 as u128) << 64 | seed2 as u128,
        }
    }
    /// A uniform `u64`.
    pub fn uint64(&mut self) -> u64 {
        const MUL: u128 = 2549297995355413924 << 64 | 4865540595714422341;
        const INC: u128 = 6364136223846793005 << 64 | 1442695040888963407;
        const CHEAP: u64 = 0xda942042e4dd58b5;
        self.state = self.state.wrapping_mul(MUL).wrapping_add(INC);
        let (mut hi, lo) = ((self.state >> 64) as u64, self.state as u64);
        hi ^= hi >> 32;
        hi = hi.wrapping_mul(CHEAP);
        hi ^= hi >> 48;
        hi.wrapping_mul(lo | 1)
    }
    /// A uniform `u32`.
    pub fn uint32(&mut self) -> u32 {
        (self.uint64() >> 32) as u32
    }
    /// A uniform non-negative `i64`.
    pub fn int64(&mut self) -> i64 {
        (self.uint64() & !(1 << 63)) as i64
    }
    /// A uniform value in `[0, n)`; panics when `n` is 0.
    pub fn uint64_n(&mut self, n: u64) -> u64 {
        assert!(n != 0, "invalid argument to Uint64N");
        if n & (n - 1) == 0 {
            return self.uint64() & (n - 1);
        }
        let mut m = self.uint64() as u128 * n as u128;
        if (m as u64) < n {
            let thresh = n.wrapping_neg() % n;
            while (m as u64) < thresh {
                m = self.uint64() as u128 * n as u128;
            }
        }
        (m >> 64) as u64
    }
    /// A uniform value in `[0, n)`; panics when `n <= 0` (Go's `IntN`).
    pub fn int_n(&mut self, n: i64) -> i64 {
        assert!(n > 0, "invalid argument to IntN");
        self.uint64_n(n as u64) as i64
    }
    /// A uniform `f64` in `[0, 1)`.
    pub fn float64(&mut self) -> f64 {
        (self.uint64() << 11 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// A random permutation of `0..n`.
    pub fn perm(&mut self, n: usize) -> Vec<usize> {
        let mut p: Vec<usize> = (0..n).collect();
        self.shuffle(n, |i, j| p.swap(i, j));
        p
    }
    /// Shuffles `n` items through `swap`.
    pub fn shuffle(&mut self, n: usize, mut swap: impl FnMut(usize, usize)) {
        for i in (1..n).rev() {
            let j = self.uint64_n(i as u64 + 1) as usize;
            swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills() {
        let (mut a, mut b) = ([0u8; 40], [0u8; 40]);
        fill(&mut a).unwrap();
        fill(&mut b).unwrap();
        assert_ne!(a, b);
        fill_from("/dev/there is none", &mut a).unwrap();
        fill_from("/dev/there is none", &mut b).unwrap();
        assert_ne!(a, b);
        assert_ne!(a[..8], a[32..]);
        #[cfg(unix)]
        assert!(fill_from("/", &mut a).is_err(), "a device that fails");
    }

    #[test]
    fn matches_go() {
        // rand.New(rand.NewPCG(42, 7)) in Go 1.27.5.
        let mut r = Rand::new_pcg(42, 7);
        assert_eq!(r.uint64(), 13249578687571852481);
        assert_eq!(r.int_n(10), 5);
        assert_eq!(r.int_n((1 << 62) + 12345), 2724980521340282890);
        assert_eq!(r.float64(), 0.60316651582335);
        assert_eq!(r.perm(5), [2, 1, 0, 4, 3]);
        assert_eq!(r.uint32(), 2051833692);
        assert_eq!(r.int64(), 9092874795957242745);
        assert_eq!(r.uint64(), 15172300022053727040);
    }
}
