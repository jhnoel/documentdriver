//! The table driven match finders of levels 5 and 6 (Go's deflatefast.go,
//! level5.go and level6.go).
use super::tokens::{Tokens, boxed};

const TABLE_BITS: u32 = 15;
const TABLE_SIZE: usize = 1 << TABLE_BITS;
const BASE_MATCH_OFFSET: i32 = 1;
const MAX_MATCH_LENGTH: i32 = 258;
const MAX_MATCH_OFFSET: i32 = 1 << 15;
const MAX_STORE_BLOCK_SIZE: i32 = 65535;
const ALLOC_HISTORY: usize = MAX_STORE_BLOCK_SIZE as usize * 5;
/// The position at which the tables are rebased.
const BUFFER_RESET: i32 = ((1i64 << 31) - ALLOC_HISTORY as i64 - 65535 - 1) as i32;
const INPUT_MARGIN: i32 = 12 - 1;
const MIN_NON_LITERAL_BLOCK_SIZE: usize = 1 + 1 + INPUT_MARGIN as usize;

/// The last two positions seen with a long hash.
#[derive(Clone, Copy, Default)]
struct Pair {
    cur: i32,
    prev: i32,
}

/// The match finder of level 5 or 6 with its tables and history.
pub(super) struct FastEncoder {
    hist: Vec<u8>,
    cur: i32,
    table: Box<[i32; TABLE_SIZE]>,
    long: Box<[Pair; TABLE_SIZE]>,
}

#[inline(always)]
pub(super) fn load32(b: &[u8], i: i32) -> u32 {
    let i = i as usize;
    let b: &[u8; 4] = b[i..i + 4].try_into().expect("four bytes");
    u32::from_le_bytes(*b)
}

#[inline(always)]
fn load64(b: &[u8], i: i32) -> u64 {
    let i = i as usize;
    let b: &[u8; 8] = b[i..i + 8].try_into().expect("eight bytes");
    u64::from_le_bytes(*b)
}

/// The hash of the first 4 bytes of `u`.
#[inline(always)]
fn hash_short(u: u64) -> usize {
    ((u as u32).wrapping_mul(2654435761) >> (32 - TABLE_BITS)) as usize
}

/// The hash of the first 7 bytes of `u`.
#[inline(always)]
fn hash_long(u: u64) -> usize {
    ((u << 8).wrapping_mul(58295818150454627) >> (64 - TABLE_BITS)) as usize
}

/// The length of the common prefix of `a` and `b`; `a` is the shorter.
#[inline(always)]
pub(super) fn match_len(a: &[u8], b: &[u8]) -> i32 {
    let b = &b[..a.len()];
    let (x, xr) = a.as_chunks::<8>();
    let (y, yr) = b.as_chunks::<8>();
    let mut n = 0;
    for (p, q) in x.iter().zip(y) {
        let d = u64::from_le_bytes(*p) ^ u64::from_le_bytes(*q);
        if d != 0 {
            return n + (d.trailing_zeros() >> 3) as i32;
        }
        n += 8;
    }
    for (p, q) in xr.iter().zip(yr) {
        if p != q {
            break;
        }
        n += 1;
    }
    n
}

/// The match length at `s` and `t`, at most a match less 4.
#[inline(always)]
fn match_limited(s: i32, t: i32, src: &[u8]) -> i32 {
    let end = (s as usize + MAX_MATCH_LENGTH as usize - 4).min(src.len());
    match_len(&src[s as usize..end], &src[t as usize..])
}

/// The match length at `s` and `t`.
#[inline(always)]
fn match_long(s: i32, t: i32, src: &[u8]) -> i32 {
    match_len(&src[s as usize..], &src[t as usize..])
}

/// Enters position `v` for long hash `h`.
#[inline(always)]
fn put_long(long: &mut [Pair; TABLE_SIZE], h: usize, v: i32) {
    let e = &mut long[h];
    *e = Pair {
        cur: v,
        prev: e.cur,
    };
}

impl FastEncoder {
    pub(super) fn new() -> FastEncoder {
        FastEncoder {
            hist: Vec::with_capacity(ALLOC_HISTORY),
            cur: MAX_STORE_BLOCK_SIZE,
            table: boxed(),
            long: boxed(),
        }
    }

    /// Puts everything seen so far out of reach.
    pub(super) fn reset(&mut self) {
        // At or above BUFFER_RESET the next encode clears the tables.
        if self.cur <= BUFFER_RESET {
            self.cur += MAX_MATCH_OFFSET + self.hist.len() as i32;
        }
        self.hist.clear();
    }

    /// Rebases the tables before positions overflow.
    fn rebase(&mut self) {
        if self.cur < BUFFER_RESET {
            return;
        }
        if self.hist.is_empty() {
            self.table.fill(0);
            self.long.fill(Pair::default());
            self.cur = MAX_MATCH_OFFSET;
            return;
        }
        let min_off = self.cur + self.hist.len() as i32 - MAX_MATCH_OFFSET;
        let cur = self.cur;
        let shift = |v: i32| {
            if v <= min_off {
                0
            } else {
                v - cur + MAX_MATCH_OFFSET
            }
        };
        for v in self.table.iter_mut() {
            *v = shift(*v);
        }
        for p in self.long.iter_mut() {
            // A dropped cur drops prev, which is older.
            *p = if p.cur <= min_off {
                Pair::default()
            } else {
                Pair {
                    cur: shift(p.cur),
                    prev: shift(p.prev),
                }
            };
        }
        self.cur = MAX_MATCH_OFFSET;
    }

    /// Appends `src` to the history and returns where it starts.
    fn add_block(&mut self, src: &[u8]) -> i32 {
        if self.hist.len() + src.len() > ALLOC_HISTORY {
            let offset = self.hist.len() - MAX_MATCH_OFFSET as usize;
            self.hist.copy_within(offset.., 0);
            self.cur += offset as i32;
            self.hist.truncate(MAX_MATCH_OFFSET as usize);
        }
        let s = self.hist.len() as i32;
        self.hist.extend_from_slice(src);
        s
    }

    /// Finds the matches of `block` and adds its tokens to `dst`, none when
    /// there is no match.
    pub(super) fn encode<const SIX: bool>(&mut self, dst: &mut Tokens, block: &[u8]) {
        self.rebase();
        let mut s = self.add_block(block);
        if block.len() < MIN_NON_LITERAL_BLOCK_SIZE {
            dst.n = block.len() as u16;
            return;
        }
        let e_cur = self.cur;
        let table = &mut *self.table;
        let long = &mut *self.long;
        let src = &self.hist[..];
        // From here on literals are not worth looking at.
        let s_limit = src.len() as i32 - INPUT_MARGIN;
        let skip_log = if SIX { 7 } else { 6 };
        let mut next_emit = s;
        let mut cv = load64(src, s);
        let mut repeat = 1;

        'emit: loop {
            let mut next_s = s;
            let mut l = 0;
            let mut t;
            loop {
                let short_h = hash_short(cv);
                let long_h = hash_long(cv);
                s = next_s;
                next_s = s + 1 + ((s - next_emit) >> skip_log);
                if next_s > s_limit {
                    break 'emit;
                }
                let s_cand = table[short_h];
                let l_cand = long[long_h];
                let next = load64(src, next_s);
                table[short_h] = s + e_cur;
                long[long_h] = Pair {
                    cur: s + e_cur,
                    prev: l_cand.cur,
                };
                let short_h = hash_short(next);
                let long_h = hash_long(next);

                t = l_cand.cur - e_cur;
                if s - t < MAX_MATCH_OFFSET {
                    if cv as u32 == load32(src, t) {
                        // The long candidate matches at least 4 bytes; try
                        // the one before it too.
                        table[short_h] = next_s + e_cur;
                        put_long(long, long_h, next_s + e_cur);
                        let t2 = l_cand.prev - e_cur;
                        if s - t2 < MAX_MATCH_OFFSET && cv as u32 == load32(src, t2) {
                            l = match_limited(s + 4, t + 4, src) + 4;
                            let ml = match_limited(s + 4, t2 + 4, src) + 4;
                            if ml > l {
                                t = t2;
                                l = ml;
                            }
                        }
                        break;
                    }
                    t = l_cand.prev - e_cur;
                    if s - t < MAX_MATCH_OFFSET && cv as u32 == load32(src, t) {
                        table[short_h] = next_s + e_cur;
                        put_long(long, long_h, next_s + e_cur);
                        break;
                    }
                }

                t = s_cand - e_cur;
                if s - t < MAX_MATCH_OFFSET && cv as u32 == load32(src, t) {
                    // A short match; see whether the next position has a
                    // better long one.
                    l = match_limited(s + 4, t + 4, src) + 4;
                    let l_cand = long[long_h];
                    table[short_h] = next_s + e_cur;
                    put_long(long, long_h, next_s + e_cur);

                    if SIX {
                        // Check the repeated offset at s + 1.
                        let t2 = s - repeat + 1;
                        if load32(src, t2) == (cv >> 8) as u32 {
                            let ml = match_limited(s + 5, t2 + 4, src) + 4;
                            if ml > l {
                                t = t2;
                                l = ml;
                                s += 1;
                                break;
                            }
                        }
                    }

                    let mut t2 = l_cand.cur - e_cur;
                    if next_s - t2 < MAX_MATCH_OFFSET {
                        if load32(src, t2) == next as u32 {
                            let ml = match_limited(next_s + 4, t2 + 4, src) + 4;
                            if ml > l {
                                t = t2;
                                s = next_s;
                                l = ml;
                                if !SIX {
                                    break;
                                }
                            }
                        }
                        t2 = l_cand.prev - e_cur;
                        if next_s - t2 < MAX_MATCH_OFFSET && load32(src, t2) == next as u32 {
                            let ml = match_limited(next_s + 4, t2 + 4, src) + 4;
                            if ml > l {
                                t = t2;
                                s = next_s;
                                l = ml;
                            }
                        }
                    }
                    break;
                }
                cv = next;
            }

            // Extend the match as long as possible.
            if l == 0 {
                l = match_long(s + 4, t + 4, src) + 4;
            } else if l == MAX_MATCH_LENGTH {
                l += match_long(s + l, t + l, src);
            }

            // Look for a better match at the end of this one, letting its
            // first 2 bytes differ.
            let s_at = s + l;
            if s_at < s_limit && (SIX || l < 30) {
                const SKIP_BEGINNING: i32 = 2;
                let e = long[hash_long(load64(src, s_at))];
                let s2 = s + SKIP_BEGINNING;
                // Positions far out of reach may wrap, as in Go.
                let t2 = e.cur.wrapping_sub(e_cur).wrapping_sub(l) + SKIP_BEGINNING;
                let off = s2.wrapping_sub(t2);
                if off < MAX_MATCH_OFFSET {
                    if off > 0 && t2 >= 0 {
                        let l2 = match_long(s2, t2, src);
                        if l2 > l {
                            t = t2;
                            l = l2;
                            s = s2;
                        }
                    }
                    if SIX {
                        let t2 = e.prev.wrapping_sub(e_cur).wrapping_sub(l) + SKIP_BEGINNING;
                        let off = s2.wrapping_sub(t2);
                        if off > 0 && off < MAX_MATCH_OFFSET && t2 >= 0 {
                            let l2 = match_long(s2, t2, src);
                            if l2 > l {
                                t = t2;
                                l = l2;
                                s = s2;
                            }
                        }
                    }
                }
            }

            // Extend backwards.
            while t > 0 && s > next_emit && src[t as usize - 1] == src[s as usize - 1] {
                s -= 1;
                t -= 1;
                l += 1;
            }
            if next_emit < s {
                dst.add_literals(&src[next_emit as usize..s as usize]);
            }
            dst.add_match_long(l, (s - t - BASE_MATCH_OFFSET) as u32);
            repeat = s - t;
            s += l;
            next_emit = s;
            if next_s >= s {
                s = next_s + 1;
            }

            if SIX {
                if s >= s_limit {
                    // Index the rest for the next block.
                    let mut i = next_s + 1;
                    while i < src.len() as i32 - 8 {
                        let cv = load64(src, i);
                        table[hash_short(cv)] = i + e_cur;
                        put_long(long, hash_long(cv), i + e_cur);
                        i += 2;
                    }
                    break 'emit;
                }
                // Every long hash in between and every second short one.
                let mut i = next_s + 1;
                while i < s - 1 {
                    let cv = load64(src, i);
                    table[hash_short(cv)] = i + e_cur;
                    put_long(long, hash_long(cv), i + e_cur);
                    put_long(long, hash_long(cv >> 8), i + e_cur + 1);
                    i += 2;
                }
                cv = load64(src, s);
                continue;
            }

            if s >= s_limit {
                break 'emit;
            }
            // Every third hash in between.
            let mut i = s - l + 1;
            if i < s - 1 {
                let cv = load64(src, i);
                table[hash_short(cv)] = i + e_cur;
                put_long(long, hash_long(cv), i + e_cur);
                put_long(long, hash_long(cv >> 8), i + e_cur + 1);
                table[hash_short(cv >> 16)] = i + e_cur + 2;
                i += 4;
                while i < s - 1 {
                    let cv = load64(src, i);
                    put_long(long, hash_long(cv), i + e_cur);
                    table[hash_short(cv >> 8)] = i + e_cur + 1;
                    i += 3;
                }
            }
            let x = load64(src, s - 1);
            table[hash_short(x)] = e_cur + s - 1;
            put_long(long, hash_long(x), e_cur + s - 1);
            cv = x >> 8;
        }

        if (next_emit as usize) < src.len() && dst.n != 0 {
            dst.add_literals(&src[next_emit as usize..]);
        }
    }
}
