use crate::*;
use gostd::strings;

/// SameReferences reports whether formula texts a and b differ at most
/// in how their sheet prefixes are spelt: both lex into the same tokens,
/// equal byte for byte except Ref, Name and Func tokens whose prefixes
/// name the same sheets of this workbook (quoted or not, a 3-D span
/// quoted whole or apart) before the same rest. With fold, sheet names
/// are compared ignoring case (strings.EqualFold, as Rename matches
/// them); without it, exactly. A prefix into another workbook must match
/// byte for byte. sheet.rename uses it to keep the input's spelling of a
/// formula that a plan's renames leave naming what it named.
pub fn same_references(a: &str, b: &str, fold: bool) -> bool {
    if a == b {
        return true;
    }
    let (ta, tb) = (lex(a), lex(b));
    ta.len() == tb.len()
        && ta.iter().zip(&tb).all(|(x, y)| {
            x.kind == y.kind
                && (x.text == y.text
                    || matches!(x.kind, Kind::Ref | Kind::Name | Kind::Func)
                        && same_prefixed(x.text, y.text, fold))
        })
}

/// samePrefixed reports whether two qualified token texts name the same
/// sheets (sameSheet) of this workbook before the same rest.
pub(crate) fn same_prefixed(x: &str, y: &str, fold: bool) -> bool {
    let (Some((px, rx)), Some((py, ry))) = (split_qualified(x), split_qualified(y)) else {
        return false;
    };
    if rx != ry || px.has_book || py.has_book || !px.has_sheet() || !py.has_sheet() {
        return false;
    }
    same_sheet(&px.first, &py.first, fold) && same_sheet(&px.last, &py.last, fold)
}

/// sameSheet compares two sheet names, ignoring case with fold.
pub(crate) fn same_sheet(x: &str, y: &str, fold: bool) -> bool {
    if fold {
        return strings::equal_fold(x, y);
    }
    x == y
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_references() {
        for (a, b, fold, want) in [
            (
                "'Sheet1'!A1+'Other'!B1",
                "Sheet1!A1+'Other'!B1",
                false,
                true,
            ),
            ("'Sheet1:Sheet3'!A1", "Sheet1:Sheet3!A1", false, true),
            ("'Sheet1':'Sheet3'!A1", "'Sheet1:Sheet3'!A1", false, true),
            ("SUM('Sheet1'!A1:B2)", "SUM(Sheet1!A1:B2)", false, true),
            ("'Sheet1'!Rate", "Sheet1!Rate", false, true),
            ("sheet1!#REF!", "Sheet1!#REF!", true, true),
            ("sheet1!#REF!", "Sheet1!#REF!", false, false),
            ("Sheet1!A1", "Sheet2!A1", true, false),
            ("Sheet1!A1", "Sheet1!A2", false, false),
            ("Sheet1:Sheet3!A1", "Sheet1:Sheet4!A1", false, false),
            ("Sheet1!A1", "Sheet1:Sheet3!A1", false, false),
            ("[1]Sheet1!A1", "[1]'Sheet1'!A1", false, false),
            ("[1]Sheet1!A1", "[2]Sheet1!A1", false, false),
            ("Sheet1!A1", "A1", false, false),
            ("Sheet1!A1+1", "Sheet1!A1+2", false, false),
            (r#""'Sheet1'!A1""#, r#""Sheet1!A1""#, false, false),
            ("Sheet1!A1 + 1", "Sheet1!A1+1", false, false),
        ] {
            assert_eq!(same_references(a, b, fold), want, "{a:?} {b:?} {fold}");
            assert_eq!(same_references(b, a, fold), want, "{b:?} {a:?} {fold}");
        }
    }
}
