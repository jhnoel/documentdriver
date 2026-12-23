//! Locations of links to sheets with "$" in their name.
use crate::laws_hyperlinks_test::hl_book;
use crate::laws_test::*;
use xlsx_ops::{RangeSetHyperlink, at_range};

/// The "$" of a location's range is not part of the reference, the "$" of
/// its sheet name is.
#[test]
fn hyperlink_location_dollar() {
    let mut b = hl_book();
    b.sheets[1].name = "US$".into();
    b.sheets[0].tail.clear();
    b.sheets[0].rels.clear();
    let missing = Some(cli::CODE_NOT_FOUND.to_string());
    for (location, want) in [
        ("'US$'!$A$1", &None),
        ("'US$'!A1:$B$2", &None),
        ("Budget!$A$1", &None),
        ("US!A1", &missing),
        ("'U$S'!A1", &missing),
    ] {
        let op = law_op(RangeSetHyperlink {
            at: at_range("Budget!A1"),
            location: Some(location.into()),
            ..Default::default()
        });
        let got = book_run(&b, &[op]).err();
        let code = got.as_ref().map(|e| refusal(e).expect(location).code);
        assert_eq!(&code, want, "{location}: {got:?}");
    }
}
