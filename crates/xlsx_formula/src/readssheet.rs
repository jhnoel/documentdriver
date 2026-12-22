use crate::*;
use gostd::strings;

/// ReadsSheet reports whether src holds a reference qualified by sheet
/// name (ignoring case) of this workbook, or by a 3-D span, which may
/// hold it: the references of a formula on another sheet that an edit of
/// name can move. Text that Translate makes from src has the same
/// prefixes, so the answer for a shared formula's master holds for every
/// member of its group.
pub fn reads_sheet(src: &str, name: &str) -> bool {
    lex(src)
        .iter()
        .filter(|t| t.kind == Kind::Ref)
        .filter_map(|t| split_qualified(t.text))
        .any(|(pre, _)| {
            !pre.has_book
                && (pre.three_d() || pre.has_sheet() && strings::equal_fold(&pre.first, name))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_references() {
        for (src, want) in [
            ("Budget!A1", true),
            ("1+'budget'!$A:$B", true),
            ("SUM(Jan:Mar!A1)", true),
            ("A1+Other!A1", false),
            ("[1]Budget!A1", false),
            (r#"INDIRECT("Budget!A")"#, false),
            ("Budget!Rate", false),
        ] {
            assert_eq!(reads_sheet(src, "Budget"), want, "{src}");
        }
    }
}
