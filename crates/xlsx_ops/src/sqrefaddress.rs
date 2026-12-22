use crate::*;
use xlsx_sheet::SheetBox;

/// SqrefAddress is one or more areas of one sheet, as a data validation
/// stores them (ST_Sqref): the first range sheet-qualified and each
/// other one after a space, without sheet and without "$":
/// "Budget!A2:A10", "Budget!A2:A10 C2 D1:D5". A range may be a cell, an
/// area, whole rows or whole columns; Areas holds each one's bounds, in
/// the order written (whole rows and columns as the grid's: Budget!A:A
/// is A1:A1048576, the form Excel stores).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SqrefAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "Areas")]
    pub areas: Vec<SheetBox>,
}

impl SqrefAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        let Some(s) = address_string(d, v, path) else {
            return;
        };
        match parse_sqref_address(&s) {
            Ok(got) => *self = got,
            Err(e) => bad_address(
                d,
                v,
                path,
                Some(&e),
                "a sheet-qualified range, or several separated by spaces with the sheet given once, such as Budget!A2:A10 C2",
            ),
        }
    }
}

/// ParseSqrefAddress parses s as a SqrefAddress: the shortest prefix of
/// s up to a space that model.ParseRef reads as a range (so that a
/// quoted sheet name may hold spaces), then the space-separated ranges
/// after it, each an A1 range without "!" or "$". The error is a
/// *model.AddressError.
pub fn parse_sqref_address(s: &str) -> std::result::Result<SqrefAddress, gostd::Error> {
    let mut found = None;
    let mut fault = None;
    for i in s.match_indices(' ').map(|(i, _)| i).chain([s.len()]) {
        match parse_range(&s[..i]) {
            Ok(r) => {
                found = Some((r, &s[i..]));
                break;
            }
            Err(e) if fault.is_none() || i == s.len() => fault = Some(e),
            Err(_) => {}
        }
    }
    let Some((first, rest)) = found else {
        return Err(fault.unwrap_or_else(|| address_error(s, "not a range")));
    };
    let (r1, c1, r2, c2) = first.range.bounds();
    let mut out = SqrefAddress {
        raw: s.into(),
        sheet: first.sheet,
        areas: vec![SheetBox { r1, c1, r2, c2 }],
    };
    if !rest.is_empty() && gostd::strings::trim_space(rest).is_empty() {
        return Err(address_error(s, "trailing spaces are not accepted"));
    }
    for f in gostd::strings::fields_seq(rest) {
        if f.contains(['!', '$', '\'']) {
            return Err(address_error(
                s,
                "give the sheet once, before the first range, and no $: Budget!A1:A10 C1",
            ));
        }
        match xlsx_sheet::sqref_boxes(f) {
            Some(boxes) => out.areas.extend(boxes),
            None => {
                return Err(address_error(
                    s,
                    format!("the range {f} is not an A1 range"),
                ));
            }
        }
    }
    Ok(out)
}

/// AtSqref is SqrefAddress s, for tests and NewPlan; it panics on an
/// address that does not parse (a test's own mistake, never input).
pub fn at_sqref(s: &str) -> SqrefAddress {
    parse_sqref_address(s).unwrap_or_else(|e| panic!("ops: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses() {
        let bx = |r1, c1, r2, c2| SheetBox { r1, c1, r2, c2 };
        for (s, sheet, areas) in [
            ("Budget!A1", "Budget", vec![bx(1, 1, 1, 1)]),
            (
                "Budget!B2:A1 C3",
                "Budget",
                vec![bx(1, 1, 2, 2), bx(3, 3, 3, 3)],
            ),
            (
                "'My Sheet'!A1 B2:C3  D4",
                "My Sheet",
                vec![bx(1, 1, 1, 1), bx(2, 2, 3, 3), bx(4, 4, 4, 4)],
            ),
            (
                "Budget!C:C 2:2",
                "Budget",
                vec![bx(1, 3, 1048576, 3), bx(2, 1, 2, 16384)],
            ),
            ("'A1 B2'!C3", "A1 B2", vec![bx(3, 3, 3, 3)]),
        ] {
            assert_eq!(
                parse_sqref_address(s).unwrap(),
                SqrefAddress {
                    raw: s.into(),
                    sheet: sheet.into(),
                    areas
                },
                "{s}"
            );
        }
        for bad in [
            "",
            "A1",
            "Budget!A1 ",
            "Budget!A1 Other!B2",
            "Budget!A1 $B$2",
            "Budget!A1 B",
            "Budget!$A$1",
            "sheet:Budget",
            "Budget!A1 'x'",
        ] {
            assert!(parse_sqref_address(bad).is_err(), "{bad}");
        }
    }
}
