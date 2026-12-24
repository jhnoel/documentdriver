pub use cli::{Refusal, no};

/// What a write of cell values refuses, wherever the values come from.
pub(crate) const IN_ARRAY: Refusal = no(
    "a cell inside an array formula, a dynamic-array spill or a data table, its first cell included",
)
.detail("an array formula at B2:B5");
pub(crate) const IN_HEADER: Refusal =
    no("a cell in a table's header row").detail("the header of table Sales");
pub(crate) const SHARED_FORMULA: Refusal =
    no("a cell whose formula other cells share, when their own cannot be written out");
pub(crate) const NO_STYLES: Refusal =
    no("a date or time in a workbook whose styles cannot be read, or a Strict one without styles")
        .unreadable();
pub(crate) const CONTENT_TYPES: Refusal =
    no("a new part, when the package's content types cannot be read").unreadable();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(no("a cut").help(), "a cut");
        assert_eq!(
            no("a name").at("name").detail("table Sales").help(),
            "a name (at name); detail: table Sales"
        );
        assert_eq!(
            no("a part").unreadable().help(),
            "a part (unreadable_target)"
        );
        let missing = no("no such place").code(cli::CODE_NOT_FOUND).at("location");
        assert_eq!(missing.help(), "no such place (not_found at location)");
    }
}
