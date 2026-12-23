/// How many addresses a hint lists.
const EXIST_MOST: usize = 20;

/// The hint of an address that is not in a file: the addresses of that kind
/// (`kind` is a plural, "pages") that are, the first `EXIST_MOST` of them
/// and how many there are.
pub fn exist<S: AsRef<str>>(kind: &str, ids: &[S]) -> String {
    let shown: Vec<&str> = ids.iter().take(EXIST_MOST).map(AsRef::as_ref).collect();
    match ids.len() {
        0 => format!("the file has no {kind}"),
        n if n > EXIST_MOST => {
            let shown = shown.join(", ");
            format!("{kind} of the file: {shown}, ... ({n} in all)")
        }
        _ => format!("{kind} of the file: {}", shown.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hint for none, some and more than a hint lists.
    #[test]
    fn exist_lists() {
        let ids: Vec<String> = (0..25).map(|i| format!("p{i}")).collect();
        for (n, want) in [
            (0, "the file has no pages"),
            (2, "pages of the file: p0, p1"),
            (
                25,
                "pages of the file: p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11, p12, p13, p14, p15, p16, p17, p18, p19, ... (25 in all)",
            ),
        ] {
            assert_eq!(exist("pages", &ids[..n]), want);
        }
    }
}
