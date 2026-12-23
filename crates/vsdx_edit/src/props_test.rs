//! Tests of the shape data type table and row XML.
use super::*;
use crate::propdelete::prop_del_fragment;

#[test]
fn type_codes() {
    for code in 0..8 {
        assert_eq!(prop_type_code(&prop_type_name(code).unwrap()), Some(code));
    }
    assert_eq!(
        (
            prop_type_name(-1),
            prop_type_name(8),
            prop_type_code("text")
        ),
        (None, None, None)
    );
}

#[test]
fn row_fragments() {
    let mut p = PropAdd {
        name: "Cost".into(),
        label: "A & 'B'".into(),
        type_code: 2,
        v: "1".into(),
        u: "IN".into(),
        ..PropAdd::default()
    };
    let row = String::from_utf8(prop_row_fragment(&p)).unwrap();
    assert!(row.starts_with("<Row N='Cost'><Cell N='Value' V='1' U='IN'/><Cell N='Prompt' V=''/><Cell N='Label' V='A &amp; "), "{row}");
    assert!(
        row.contains("<Cell N='SortKey' V=''/><Cell N='Type' V='2'/><Cell N='Invisible' V='0'/>"),
        "{row}"
    );
    assert!(
        row.ends_with("<Cell N='LangID' V='en-US'/><Cell N='Calendar' V='0'/></Row>"),
        "{row}"
    );
    p.override_only_value = true;
    assert_eq!(
        prop_row_fragment(&p),
        b"<Row N='Cost'><Cell N='Value' V='1' U='IN'/></Row>"
    );
    assert_eq!(prop_del_fragment("Cost"), "<Row N='Cost' Del='1'/>");
}
