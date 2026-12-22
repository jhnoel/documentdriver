use crate::edit_test::*;
use std::collections::BTreeMap;

/// Elements the schema table does not list go after the listed ones in the
/// order they are placed, and before the record that ends the content.
#[test]
fn place_unlisted() {
    for (have, want) in [
        ("", "<x:a/><x:b/>"),
        ("<w:b/>", "<w:b/><x:a/><x:b/>"),
        ("<w:b/><w:rPrChange/>", "<w:b/><x:a/><x:b/><w:rPrChange/>"),
        ("<w:rPrChange/>", "<x:a/><x:b/><w:rPrChange/>"),
    ] {
        let (ws, body) = open();
        let p = paras(body)[0];
        let h = ws.target(DOC_PART, "p", &[p]);
        let ns = BTreeMap::from([("x".to_string(), "urn:x".to_string())]);
        let parse = |xml: &str| ws.parse(p, xml.as_bytes(), &ns).unwrap();
        let ppr = h.ensure_in(p, &w("pPr")).unwrap();
        for n in parse(have) {
            ppr.append_child(n).unwrap();
        }
        for n in parse("<x:a/><x:b/>") {
            h.place_unlisted(ppr, n, &w("rPrChange")).unwrap();
        }
        let got: String = ppr
            .elements_seq()
            .map(|c| format!("<{}/>", c.name()))
            .collect();
        assert_eq!(got, want);
    }
}
