/// compactResult returns the edit result b (plan.Result's one key per
/// line layout) as compact JSON, the default layout of contract §2;
/// cli.WriteJSON re-indents it for --pretty.
pub(crate) fn compact_result(b: &[u8]) -> gostd::Result<Vec<u8>> {
    gostd::json::compact(b)
        .map_err(|err| gostd::errorf!(wrap err; "vsdx: compact the result: {err}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the space between tokens goes; bad JSON is an error.
    #[test]
    fn compacts() {
        assert_eq!(
            compact_result(b"{\n  \"a b\": [1, \"<\"]\n}").unwrap(),
            b"{\"a b\":[1,\"<\"]}"
        );
        assert!(
            compact_result(b"{")
                .unwrap_err()
                .to_string()
                .starts_with("vsdx: compact the result: ")
        );
    }
}
