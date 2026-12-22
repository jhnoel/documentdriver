use std::hash::{BuildHasher, DefaultHasher, Hasher, RandomState};

/// Sum stands for what read shows of something, to compare it with another
/// Sum of the same run: a keyed hash of 128 bits, whose random keys no
/// document can know. It is never shown or kept.
pub(crate) type Sum = [u64; 2];

/// CHUNK is the number of bytes hashed at a time, so that the hash is that
/// of the bytes however they were written.
const CHUNK: usize = 512;

/// ReadHash takes the bytes of a [`Sum`].
pub(crate) struct ReadHash {
    halves: [DefaultHasher; 2],
    buf: [u8; CHUNK],
    len: usize,
}

impl ReadHash {
    /// new returns an empty hash with the run's keys.
    pub(crate) fn new() -> ReadHash {
        thread_local!(static KEYS: [RandomState; 2] = [RandomState::new(), RandomState::new()]);
        let halves = KEYS.with(|k| [k[0].build_hasher(), k[1].build_hasher()]);
        ReadHash {
            halves,
            buf: [0; CHUNK],
            len: 0,
        }
    }

    /// write appends b.
    pub(crate) fn write(&mut self, mut b: &[u8]) {
        while !b.is_empty() {
            let (now, later) = b.split_at(b.len().min(CHUNK - self.len));
            self.buf[self.len..self.len + now.len()].copy_from_slice(now);
            self.len += now.len();
            b = later;
            if self.len == CHUNK {
                self.flush();
            }
        }
    }

    /// flush hashes the buffered bytes.
    fn flush(&mut self) {
        for h in &mut self.halves {
            h.write(&self.buf[..self.len]);
        }
        self.len = 0;
    }

    /// sum is the hash of the bytes written.
    pub(crate) fn sum(mut self) -> Sum {
        self.flush();
        self.halves.map(|h| h.finish())
    }
}

/// read_sum is the [`Sum`] of b.
pub(crate) fn read_sum(b: &[u8]) -> Sum {
    let mut h = ReadHash::new();
    h.write(b);
    h.sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_is_of_the_bytes_however_written() {
        let text: Vec<u8> = (0..2000u32).map(|i| (i % 251) as u8).collect();
        for step in [1, 7, 511, 512, 513, 2000] {
            let mut h = ReadHash::new();
            text.chunks(step).for_each(|c| h.write(c));
            assert_eq!(h.sum(), read_sum(&text), "{step}");
        }
        assert_ne!(read_sum(&text[1..]), read_sum(&text));
        assert_ne!(read_sum(b""), read_sum(b"\0"));
    }
}
