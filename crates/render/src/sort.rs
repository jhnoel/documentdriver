//! Port of Go's slices.SortFunc: pattern-defeating quicksort, which is
//! not stable, so elements that compare equal end in Go's order only with
//! Go's algorithm.

/// Hint is what the choice of a pivot learned of the order.
#[derive(Clone, Copy, PartialEq)]
enum Hint {
    Unknown,
    Increasing,
    Decreasing,
}

/// sort_func is Go's slices.SortFunc; less(a, b) is cmp(a, b) < 0.
pub(crate) fn sort_func<T>(data: &mut [T], mut less: impl FnMut(&T, &T) -> bool) {
    let n = data.len();
    pdqsort(data, 0, n, usize::BITS - n.leading_zeros(), &mut less);
}

/// insertion_sort sorts data[a..b] by insertion.
fn insertion_sort<T>(data: &mut [T], a: usize, b: usize, less: &mut impl FnMut(&T, &T) -> bool) {
    for i in a + 1..b {
        let mut j = i;
        while j > a && less(&data[j], &data[j - 1]) {
            data.swap(j, j - 1);
            j -= 1;
        }
    }
}

/// sift_down restores the heap on data[first+lo..first+hi].
fn sift_down<T>(
    data: &mut [T],
    lo: usize,
    hi: usize,
    first: usize,
    less: &mut impl FnMut(&T, &T) -> bool,
) {
    let mut root = lo;
    loop {
        let mut child = 2 * root + 1;
        if child >= hi {
            return;
        }
        if child + 1 < hi && less(&data[first + child], &data[first + child + 1]) {
            child += 1;
        }
        if !less(&data[first + root], &data[first + child]) {
            return;
        }
        data.swap(first + root, first + child);
        root = child;
    }
}

/// heap_sort sorts data[a..b] with a heap.
fn heap_sort<T>(data: &mut [T], a: usize, b: usize, less: &mut impl FnMut(&T, &T) -> bool) {
    let hi = b - a;
    for i in (0..=(hi - 1) / 2).rev() {
        sift_down(data, i, hi, a, less);
    }
    for i in (0..hi).rev() {
        data.swap(a, a + i);
        sift_down(data, 0, i, a, less);
    }
}

/// pdqsort sorts data[a..b]; after limit bad pivots it turns to a heap.
fn pdqsort<T>(
    data: &mut [T],
    mut a: usize,
    mut b: usize,
    mut limit: u32,
    less: &mut impl FnMut(&T, &T) -> bool,
) {
    let (mut balanced, mut partitioned) = (true, true);
    loop {
        let length = b - a;
        if length <= 12 {
            insertion_sort(data, a, b, less);
            return;
        }
        if limit == 0 {
            heap_sort(data, a, b, less);
            return;
        }
        if !balanced {
            break_patterns(data, a, b);
            limit -= 1;
        }
        let (mut pivot, mut hint) = choose_pivot(data, a, b, less);
        if hint == Hint::Decreasing {
            data[a..b].reverse();
            pivot = (b - 1) - (pivot - a);
            hint = Hint::Increasing;
        }
        if balanced
            && partitioned
            && hint == Hint::Increasing
            && partial_insertion_sort(data, a, b, less)
        {
            return;
        }
        if a > 0 && !less(&data[a - 1], &data[pivot]) {
            a = partition_equal(data, a, b, pivot, less);
            continue;
        }
        let (mid, already) = partition(data, a, b, pivot, less);
        partitioned = already;
        let (left, right) = (mid - a, b - mid);
        if left < right {
            balanced = left >= length / 8;
            pdqsort(data, a, mid, limit, less);
            a = mid + 1;
        } else {
            balanced = right >= length / 8;
            pdqsort(data, mid + 1, b, limit, less);
            b = mid;
        }
    }
}

/// partition splits data[a..b] around the pivot; it returns the pivot's
/// new place and whether the range was split already.
fn partition<T>(
    data: &mut [T],
    a: usize,
    b: usize,
    pivot: usize,
    less: &mut impl FnMut(&T, &T) -> bool,
) -> (usize, bool) {
    data.swap(a, pivot);
    let (mut i, mut j) = (a + 1, b - 1);
    let mut already = true;
    loop {
        while i <= j && less(&data[i], &data[a]) {
            i += 1;
        }
        while i <= j && !less(&data[j], &data[a]) {
            j -= 1;
        }
        if i > j {
            data.swap(j, a);
            return (j, already);
        }
        data.swap(i, j);
        i += 1;
        j -= 1;
        already = false;
    }
}

/// partition_equal splits data[a..b], which holds nothing below the pivot,
/// into the elements equal to it and the greater ones, whose start it
/// returns.
fn partition_equal<T>(
    data: &mut [T],
    a: usize,
    b: usize,
    pivot: usize,
    less: &mut impl FnMut(&T, &T) -> bool,
) -> usize {
    data.swap(a, pivot);
    let (mut i, mut j) = (a + 1, b - 1);
    loop {
        while i <= j && !less(&data[a], &data[i]) {
            i += 1;
        }
        while i <= j && less(&data[a], &data[j]) {
            j -= 1;
        }
        if i > j {
            return i;
        }
        data.swap(i, j);
        i += 1;
        j -= 1;
    }
}

/// partial_insertion_sort sorts data[a..b] when it is nearly sorted, and
/// returns whether it is sorted now.
fn partial_insertion_sort<T>(
    data: &mut [T],
    a: usize,
    b: usize,
    less: &mut impl FnMut(&T, &T) -> bool,
) -> bool {
    let mut i = a + 1;
    for _ in 0..5 {
        while i < b && !less(&data[i], &data[i - 1]) {
            i += 1;
        }
        if i == b {
            return true;
        }
        if b - a < 50 {
            return false;
        }
        data.swap(i, i - 1);
        if i - a >= 2 {
            for j in (1..i).rev() {
                if !less(&data[j], &data[j - 1]) {
                    break;
                }
                data.swap(j, j - 1);
            }
        }
        if b - i >= 2 {
            for j in i + 1..b {
                if !less(&data[j], &data[j - 1]) {
                    break;
                }
                data.swap(j, j - 1);
            }
        }
    }
    false
}

/// break_patterns scatters some elements, against patterns that unbalance
/// partitions.
fn break_patterns<T>(data: &mut [T], a: usize, b: usize) {
    let length = b - a;
    if length < 8 {
        return;
    }
    let mut random = length as u64;
    let mask = (1u64 << (u64::BITS - random.leading_zeros())) - 1;
    let mid = a + (length / 4) * 2;
    for idx in mid - 1..=mid + 1 {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        let mut other = (random & mask) as usize;
        if other >= length {
            other -= length;
        }
        data.swap(idx, a + other);
    }
}

/// choose_pivot chooses a pivot in data[a..b]: a median of three, or of
/// nine.
fn choose_pivot<T>(
    data: &[T],
    a: usize,
    b: usize,
    less: &mut impl FnMut(&T, &T) -> bool,
) -> (usize, Hint) {
    let l = b - a;
    let mut swaps = 0;
    let (mut i, mut j, mut k) = (a + l / 4, a + l / 4 * 2, a + l / 4 * 3);
    let mut median = |mut a: usize, mut b: usize, mut c: usize| {
        for step in 0..3 {
            let (x, y) = if step == 1 {
                (&mut b, &mut c)
            } else {
                (&mut a, &mut b)
            };
            if less(&data[*y], &data[*x]) {
                swaps += 1;
                std::mem::swap(x, y);
            }
        }
        b
    };
    if l >= 8 {
        if l >= 50 {
            i = median(i - 1, i, i + 1);
            j = median(j - 1, j, j + 1);
            k = median(k - 1, k, k + 1);
        }
        j = median(i, j, k);
    }
    let hint = match swaps {
        0 => Hint::Increasing,
        12 => Hint::Decreasing,
        _ => Hint::Unknown,
    };
    (j, hint)
}

#[cfg(test)]
mod tests {
    use super::sort_func;
    use gostd::hash::Fnv64a;
    use gostd::rand::Rand;

    /// Lists with many equal keys end in Go's order, by the hash of the
    /// order slices.SortFunc gives.
    #[test]
    fn same_order_as_go() {
        let mut r = Rand::new_pcg(3, 4);
        let mut h = Fnv64a::new();
        for round in 0..3000i64 {
            let n = r.int_n(400);
            let keys = 1 + r.int_n(n + 2);
            let mut v: Vec<(i64, i64)> = (0..n)
                .map(|i| match round % 4 {
                    0 => (r.int_n(keys), i),
                    1 => (i / 7, i),
                    2 => ((n - i) / 3, i),
                    _ => (if r.int_n(20) == 0 { r.int_n(keys) } else { i }, i),
                })
                .collect();
            sort_func(&mut v, |a, b| a.0 < b.0);
            assert!(v.is_sorted_by_key(|x| x.0));
            v.iter().for_each(|x| h.write(&(x.1 as u32).to_be_bytes()));
        }
        assert_eq!(h.sum(), 0x7215bc1241ca9468);
    }
}
