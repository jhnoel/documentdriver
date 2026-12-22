//! Port of Go's pattern-defeating quicksort, behind `sort.Slice` and
//! `slices.SortFunc`. It is unstable, so where elements compare equal their
//! final order is this algorithm's: std's sorts leave another. Use it where
//! ties can reach output; `slices.SortStableFunc` is std's `sort_by`.
use std::cmp::Ordering;

/// Go's `slices.SortFunc`.
pub fn sort_func<T>(x: &mut [T], mut cmp: impl FnMut(&T, &T) -> Ordering) {
    slice(x, |a, b| cmp(a, b) == Ordering::Less);
}

/// Go's `sort.Slice`, with a `less` of the elements rather than of their
/// indexes.
pub fn slice<T>(x: &mut [T], mut less: impl FnMut(&T, &T) -> bool) {
    let n = x.len();
    Sorter {
        data: x,
        less: &mut less,
    }
    .pdqsort(0, n, bit_len(n));
}

/// Go's `bits.Len`.
fn bit_len(n: usize) -> u32 {
    usize::BITS - n.leading_zeros()
}

/// What choosing a pivot said of the order of the elements.
#[derive(Clone, Copy, PartialEq)]
enum Hint {
    Unknown,
    Increasing,
    Decreasing,
}

struct Sorter<'a, T, F> {
    data: &'a mut [T],
    less: &'a mut F,
}

impl<T, F: FnMut(&T, &T) -> bool> Sorter<'_, T, F> {
    fn less(&mut self, i: usize, j: usize) -> bool {
        (self.less)(&self.data[i], &self.data[j])
    }

    fn insertion_sort(&mut self, a: usize, b: usize) {
        for i in a + 1..b {
            let mut j = i;
            while j > a && self.less(j, j - 1) {
                self.data.swap(j, j - 1);
                j -= 1;
            }
        }
    }

    fn sift_down(&mut self, lo: usize, hi: usize, first: usize) {
        let mut root = lo;
        loop {
            let mut child = 2 * root + 1;
            if child >= hi {
                return;
            }
            if child + 1 < hi && self.less(first + child, first + child + 1) {
                child += 1;
            }
            if !self.less(first + root, first + child) {
                return;
            }
            self.data.swap(first + root, first + child);
            root = child;
        }
    }

    fn heap_sort(&mut self, a: usize, b: usize) {
        let hi = b - a;
        for i in (0..=(hi - 1) / 2).rev() {
            self.sift_down(i, hi, a);
        }
        for i in (0..hi).rev() {
            self.data.swap(a, a + i);
            self.sift_down(0, i, a);
        }
    }

    /// Sorts a..b; limit is how many bad pivots it takes before it falls
    /// back to heapsort, which also bounds the recursion.
    fn pdqsort(&mut self, mut a: usize, mut b: usize, mut limit: u32) {
        const MAX_INSERTION: usize = 12;
        let (mut was_balanced, mut was_partitioned) = (true, true);
        loop {
            let length = b - a;
            if length <= MAX_INSERTION {
                return self.insertion_sort(a, b);
            }
            if limit == 0 {
                return self.heap_sort(a, b);
            }
            if !was_balanced {
                self.break_patterns(a, b);
                limit -= 1;
            }
            let (mut pivot, mut hint) = self.choose_pivot(a, b);
            if hint == Hint::Decreasing {
                self.data[a..b].reverse();
                pivot = (b - 1) - (pivot - a);
                hint = Hint::Increasing;
            }
            if was_balanced
                && was_partitioned
                && hint == Hint::Increasing
                && self.partial_insertion_sort(a, b)
            {
                return;
            }
            if a > 0 && !self.less(a - 1, pivot) {
                a = self.partition_equal(a, b, pivot);
                continue;
            }
            let (mid, already) = self.partition(a, b, pivot);
            was_partitioned = already;
            let (left, right) = (mid - a, b - mid);
            let threshold = length / 8;
            if left < right {
                was_balanced = left >= threshold;
                self.pdqsort(a, mid, limit);
                a = mid + 1;
            } else {
                was_balanced = right >= threshold;
                self.pdqsort(mid + 1, b, limit);
                b = mid;
            }
        }
    }

    /// One quicksort partition: the pivot's final place, and whether the
    /// elements were partitioned already.
    fn partition(&mut self, a: usize, b: usize, pivot: usize) -> (usize, bool) {
        self.data.swap(a, pivot);
        let (mut i, mut j) = (a + 1, b - 1);
        let mut already = true;
        loop {
            while i <= j && self.less(i, a) {
                i += 1;
            }
            while i <= j && !self.less(j, a) {
                j -= 1;
            }
            if i > j {
                self.data.swap(j, a);
                return (j, already);
            }
            self.data.swap(i, j);
            already = false;
            i += 1;
            j -= 1;
        }
    }

    /// Partitions into the elements equal to the pivot, then the greater.
    fn partition_equal(&mut self, a: usize, b: usize, pivot: usize) -> usize {
        self.data.swap(a, pivot);
        let (mut i, mut j) = (a + 1, b - 1);
        loop {
            while i <= j && !self.less(a, i) {
                i += 1;
            }
            while i <= j && self.less(a, j) {
                j -= 1;
            }
            if i > j {
                return i;
            }
            self.data.swap(i, j);
            i += 1;
            j -= 1;
        }
    }

    /// Sorts a nearly sorted range in a few steps, or reports that it could not.
    fn partial_insertion_sort(&mut self, a: usize, b: usize) -> bool {
        const MAX_STEPS: usize = 5;
        const SHORTEST_SHIFTING: usize = 50;
        let mut i = a + 1;
        for _ in 0..MAX_STEPS {
            while i < b && !self.less(i, i - 1) {
                i += 1;
            }
            if i == b {
                return true;
            }
            if b - a < SHORTEST_SHIFTING {
                return false;
            }
            self.data.swap(i, i - 1);
            if i - a >= 2 {
                for j in (1..i).rev() {
                    if !self.less(j, j - 1) {
                        break;
                    }
                    self.data.swap(j, j - 1);
                }
            }
            if b - i >= 2 {
                for j in i + 1..b {
                    if !self.less(j, j - 1) {
                        break;
                    }
                    self.data.swap(j, j - 1);
                }
            }
        }
        false
    }

    /// Scatters some elements to break patterns that unbalance partitions.
    fn break_patterns(&mut self, a: usize, b: usize) {
        let length = b - a;
        if length < 8 {
            return;
        }
        let mut random = length as u64;
        let modulus = 1u64 << bit_len(length);
        let idx = a + (length / 4) * 2 - 1;
        for idx in idx..idx + 3 {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let mut other = (random & (modulus - 1)) as usize;
            if other >= length {
                other -= length;
            }
            self.data.swap(idx, a + other);
        }
    }

    fn choose_pivot(&mut self, a: usize, b: usize) -> (usize, Hint) {
        const SHORTEST_NINTHER: usize = 50;
        const MAX_SWAPS: u32 = 4 * 3;
        let l = b - a;
        let mut swaps = 0;
        let (mut i, mut j, mut k) = (a + l / 4, a + l / 4 * 2, a + l / 4 * 3);
        if l >= 8 {
            if l >= SHORTEST_NINTHER {
                i = self.median(i - 1, i, i + 1, &mut swaps);
                j = self.median(j - 1, j, j + 1, &mut swaps);
                k = self.median(k - 1, k, k + 1, &mut swaps);
            }
            j = self.median(i, j, k, &mut swaps);
        }
        let hint = match swaps {
            0 => Hint::Increasing,
            MAX_SWAPS => Hint::Decreasing,
            _ => Hint::Unknown,
        };
        (j, hint)
    }

    fn order2(&mut self, a: usize, b: usize, swaps: &mut u32) -> (usize, usize) {
        if self.less(b, a) {
            *swaps += 1;
            return (b, a);
        }
        (a, b)
    }

    fn median(&mut self, a: usize, b: usize, c: usize, swaps: &mut u32) -> usize {
        let (a, b) = self.order2(a, b, swaps);
        let (b, _) = self.order2(b, c, swaps);
        self.order2(a, b, swaps).1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The keys of one test input: `shape` picks random, sorted, reversed,
    /// organ-pipe or sawtooth keys, with many ties.
    fn keys(n: u64, shape: u64) -> Vec<(u64, u64)> {
        let mut r = n * 31 + shape;
        (0..n)
            .map(|i| {
                r = r
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let key = match shape {
                    0 => (r >> 33) % (n / 3 + 1),
                    1 => i / 3,
                    2 => (n - i) / 3,
                    3 => i.min(n - i),
                    4 => i % 7,
                    _ => {
                        if (r >> 33).is_multiple_of(10) {
                            r >> 60
                        } else {
                            i / 2
                        }
                    }
                };
                (key, i)
            })
            .collect()
    }

    /// The hash of the order of the original indexes after sorting every
    /// input, as the same program in Go prints it for `sort.Slice` and for
    /// `slices.SortFunc`.
    #[test]
    fn ties_land_as_in_go() {
        let mut order = Vec::new();
        for n in (0..200).chain([1000, 4096, 20_000]) {
            for shape in 0..6 {
                let mut x = keys(n, shape);
                sort_func(&mut x, |a, b| a.0.cmp(&b.0));
                assert!(x.is_sorted_by_key(|k| k.0), "{n} {shape}");
                order.extend(x.iter().flat_map(|k| (k.1 as u32).to_le_bytes()));
            }
        }
        assert_eq!(crate::hash::fnv64a(&order), WANT);
    }

    const WANT: u64 = 0x8c9472e691f21691;
}
