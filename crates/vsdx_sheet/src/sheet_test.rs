use crate::*;
use std::rc::Rc;

/// Parses src and indexes its root element.
fn index_xml(src: &str) -> (Rc<Sheet>, Vec<String>) {
    index(ooxml_tree::parse(src.as_bytes()).unwrap().root())
}

/// Indexes src, which skips nothing.
fn clean(src: &str) -> Rc<Sheet> {
    let (s, skipped) = index_xml(src);
    assert!(skipped.is_empty(), "{skipped:?}");
    s
}

/// The V stored at k.
fn v(s: &Sheet, k: &Key) -> Option<String> {
    s.cell(k).map(|c| c.v.into_owned())
}

/// Shape-level cells, never those of a nested shape.
#[test]
fn indexes_shape_cells() {
    let s = clean(
        "<Shape><Cell N='PinX' V='2' U='IN'/><Cell N='Width' V='1' F='Inh'/>\
         <Shapes><Shape><Cell N='PinX' V='9'/><Cell N='Height' V='9'/></Shape></Shapes></Shape>",
    );
    let pin = s.cell(&shape_cell("PinX")).unwrap();
    assert_eq!(
        (&*pin.n, &*pin.v, &*pin.u, pin.has_v, pin.has_f),
        ("PinX", "2", "IN", true, false)
    );
    assert!(pin.node.is_some() && !pin.inherited());
    assert!(s.cell(&shape_cell("Width")).unwrap().inherited());
    assert_eq!(s.cell(&shape_cell("Height")), None);
}

/// Cells of named rows, indexed rows and sections, and the rows listed.
#[test]
fn indexes_sections() {
    let s = clean(
        "<Shape><Section N='Property'><Row N='Cost'><Cell N='Value' V='12.5'/></Row></Section>\
         <Section N='Geometry' IX='0'><Cell N='NoFill' V='0'/><Row IX='1'><Cell N='X' V='3'/></Row><Row IX='2'/></Section>\
         <Section N='Geometry' IX='1'><Row IX='1'/></Section></Shape>",
    );
    assert_eq!(
        v(&s, &named_row_cell("Property", "Cost", "Value")).as_deref(),
        Some("12.5")
    );
    assert_eq!(
        v(&s, &indexed_row_cell("Geometry", 0, 1, "X")).as_deref(),
        Some("3")
    );
    assert_eq!(
        v(&s, &indexed_row_cell("Geometry", 0, -1, "NoFill")).as_deref(),
        Some("0")
    );
    assert_eq!(s.rows("Property"), [named_row_cell("Property", "Cost", "")]);
    assert_eq!(
        s.rows("Geometry"),
        [(0, 1), (0, 2), (1, 1)].map(|(sec, row)| indexed_row_cell("Geometry", sec, row, ""))
    );
}

/// A deleted section deletes its rows, a deleted row only itself.
#[test]
fn reports_deletions() {
    let s = clean(
        "<Shape><Section N='Geometry' IX='1' Del='1'/><Section N='Character'><Row IX='0' Del='1'/>\
         <Row IX='1'><Cell N='Size' V='1'/></Row></Section><Section N='Property'><Row N='A' Del='1'/></Section></Shape>",
    );
    assert!(s.deleted(&indexed_row_cell("Geometry", 1, 3, "X")));
    assert!(s.deleted(&indexed_row_cell("Geometry", 1, -1, "NoFill")));
    assert!(!s.deleted(&indexed_row_cell("Geometry", 0, 1, "X")));
    assert!(s.deleted(&indexed_row_cell("Character", -1, 0, "Size")));
    assert!(!s.deleted(&indexed_row_cell("Character", -1, 1, "Size")));
    assert!(s.deleted(&named_row_cell("Property", "A", "Value")));
    assert!(!s.deleted(&named_row_cell("Property", "B", "Value")));
}

/// Repeated cells and elements without their key are skipped and named.
#[test]
fn reports_what_it_skips() {
    let (s, skipped) = index_xml(
        "<Shape><Cell V='1'/><Cell N='PinX' V='2'/><Cell N='PinX' V='9'/><Section/><Section N='G' IX='-1'/>\
         <Section N='Character'><Cell/><Row><Cell N='Size' V='1'/></Row><Row IX='3'><Cell N='Size' V='1'/><Cell/></Row>\
         <Row IX='3'><Cell N='Size' V='9'/></Row></Section></Shape>",
    );
    assert_eq!(
        skipped,
        [
            "cell without N",
            "duplicate cell /-1//-1/PinX",
            "section without N",
            "section G: bad IX -1",
            "cell without N in section Character",
            "row without N or IX in section Character",
            "cell without N in section Character",
            "duplicate cell Character/-1//3/Size",
        ]
    );
    assert_eq!(v(&s, &shape_cell("PinX")).as_deref(), Some("2"));
    assert_eq!(
        s.rows("Character"),
        [indexed_row_cell("Character", -1, 3, "")]
    );
    let (s, skipped) = index(None);
    assert!(
        skipped.is_empty()
            && s.cell(&shape_cell("PinX")).is_none()
            && s.rows("Property").is_empty()
    );
}

/// Rows and cells are indexed the same above the lookup threshold.
#[test]
fn indexes_large_sheets() {
    let rows: String = (0..200)
        .map(|i| format!("<Row IX='{}'><Cell N='X' V='{i}'/></Row>", i % 100))
        .collect();
    let (s, skipped) = index_xml(&format!(
        "<Shape><Section N='Geometry' IX='0'>{rows}</Section></Shape>"
    ));
    assert_eq!(skipped.len(), 100);
    assert_eq!(s.rows("Geometry").len(), 100);
    assert_eq!(
        v(&s, &indexed_row_cell("Geometry", 0, 99, "X")).as_deref(),
        Some("99")
    );
}

/// without hides the one cell and leaves the sheet as it was.
#[test]
fn hides_one_cell() {
    for n in [3, MAP_THRESHOLD + 5] {
        let cells: String = (0..n)
            .map(|i| format!("<Cell N='C{i}' V='{i}'/>"))
            .collect();
        let s = clean(&format!(
            "<Shape>{cells}<Section N='Geometry' IX='0'><Row IX='1'><Cell N='X' V='7'/></Row></Section></Shape>"
        ));
        let gone = shape_cell("C1");
        let w = s.without(&gone).unwrap();
        assert_eq!(w.cell(&gone), None);
        assert_eq!(v(&s, &gone).as_deref(), Some("1"));
        for i in (0..n).filter(|&i| i != 1) {
            assert_eq!(v(&w, &shape_cell(format!("C{i}"))), Some(i.to_string()));
        }
        assert_eq!(
            v(&w, &indexed_row_cell("Geometry", 0, 1, "X")).as_deref(),
            Some("7")
        );
        assert_eq!(w.rows("Geometry").len(), 1);
        assert!(Rc::ptr_eq(&s.without(&shape_cell("Absent")).unwrap(), &s));
    }
}
