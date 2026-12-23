use crate::*;
use gostd::strconv;

/// ArrowMax is the largest built-in arrowhead index Visio stores in
/// BeginArrow and EndArrow.
///
/// Provenance: Microsoft, "BeginArrow Cell (Line Format Section)",
/// office-developer-client-docs commit
/// f8c5dfed613fafd2fb8c8f9b1e43454f29517831 (the commit the MS-VSDX
/// schema cache is pinned to, corpus/vsdx-schema/SOURCE.tsv),
/// docs/visio/beginarrow-cell-line-format-section.md: "a number from 0
/// to 45"; 0 is no arrowhead and 1 to 45 are "assorted arrowhead
/// styles" of the Line dialog, which the page does not name. A custom
/// line end (USE("name")) is a formula, not an index, and is not
/// covered.
pub const ARROW_MAX: i64 = 45;

/// ArrowSizeMax is the largest BeginArrowSize or EndArrowSize: the same
/// documentation's BeginArrowSize page lists 0 (very small) to 6
/// (colossal).
pub const ARROW_SIZE_MAX: i64 = 6;

/// ArrowStored returns the BeginArrow or EndArrow value a plan's arrow
/// writes: a name of ArrowIndex gives its index, and an index in
/// canonical decimal form from 0 to ArrowMax ("13", not "013" or
/// "13.0") gives itself. ok is false for anything else.
pub fn arrow_stored(arrow: &str) -> Option<String> {
    if let Some(ix) = ARROW_INDEX.get(arrow) {
        return Some(ix.to_string());
    }
    let n = strconv::atoi(arrow).ok()?;
    if !(0..=ARROW_MAX).contains(&n) || strconv::itoa(n) != arrow {
        return None;
    }
    Some(arrow.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names give their index, plain indexes 0 to 45 themselves, and
    /// anything else is refused.
    #[test]
    fn stores_arrows() {
        for (s, want) in [
            ("none", "0"),
            ("triangle", "4"),
            ("stealth", "5"),
            ("dot", "10"),
            ("0", "0"),
            ("45", "45"),
        ] {
            assert_eq!(arrow_stored(s).as_deref(), Some(want));
        }
        for s in [
            "46", "-1", "-0", "013", "13.0", "+3", " 3", "1e1", "", "Triangle",
        ] {
            assert_eq!(arrow_stored(s), None, "{s}");
        }
    }
}
