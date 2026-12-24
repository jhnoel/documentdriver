//! The other names a pptx plan takes, and lengths written with a unit: each
//! writes what the standard spelling writes.
use crate::deck_test::{deck, shape, slide};
use crate::laws_test::*;
use laws::TempDir;

/// Two spellings of the fields of an object.set: with other names or units,
/// and the standard one.
const PAIRS: &[(&str, &str)] = &[
    (r#""alt_text":"A chart""#, r#""descr":"A chart""#),
    (r##""fill":{"rgb":"#112233"}"##, r##""fill":"#112233""##),
    (
        r#""line":{"w":2,"color":{"rgb":"445566"},"cap":"round"}"#,
        r#""line":{"width":2,"color":"445566","cap":"rnd"}"#,
    ),
    (
        r#""line":{"width":"1in","cap":"square"}"#,
        r#""line":{"width":72,"cap":"sq"}"#,
    ),
    (
        r#""text_block":{"anchor":"ctr","insets":{"l_ins":"1in","t_ins":2,"r_ins":3,"b_ins":4}}"#,
        r#""text_block":{"valign":"middle","insets":{"left":72,"top":2,"right":3,"bottom":4}}"#,
    ),
    (
        r#""text_block":{"insets":"0.5in"}"#,
        r#""text_block":{"insets":36}"#,
    ),
    (
        r#""text_block":{"valign":"center"}"#,
        r#""text_block":{"valign":"middle"}"#,
    ),
    (
        r#""text_block":{"valign":"t"}"#,
        r#""text_block":{"valign":"top"}"#,
    ),
    (
        r#""text_block":{"valign":"b"}"#,
        r#""text_block":{"valign":"bottom"}"#,
    ),
    (
        r#""text_block":{"valign":"just"}"#,
        r#""text_block":{"valign":"justify"}"#,
    ),
    (
        r#""text_block":{"valign":"dist"}"#,
        r#""text_block":{"valign":"distributed"}"#,
    ),
    (
        r#""text_block":{"num_col":2,"spc_col":"25.4mm"}"#,
        r#""text_block":{"num_col":2,"spc_col":72}"#,
    ),
    (
        r#""box":["1in",72,"2.54cm","72pt"]"#,
        r#""box":[72,72,72,72]"#,
    ),
];

/// The same for the ends of a connector's line, and its places.
const LINES: &[(&str, &str)] = &[
    (
        r#""line":{"begin":{"arrow":"oval","size":"sm"},"end":{"arrow":"oval","size":"lg"}}"#,
        r#""line":{"begin":{"arrow":"oval","size":"small"},"end":{"arrow":"oval","size":"large"}}"#,
    ),
    (
        r#""line":{"end":{"arrow":"oval","size":"med"}}"#,
        r#""line":{"end":{"arrow":"oval","size":"medium"}}"#,
    ),
    (
        r#""line":{"begin":{"arrow":"oval","size":{"width":"sm","length":"med"}},"end":{"arrow":"oval","size":{"width":"med","length":"lg"}}}"#,
        r#""line":{"begin":{"arrow":"oval","size":{"width":"small","length":"medium"}},"end":{"arrow":"oval","size":{"width":"medium","length":"large"}}}"#,
    ),
    (
        r#""line":{"begin":{"arrow":"oval","size":{"width":"lg","length":"sm"}}}"#,
        r#""line":{"begin":{"arrow":"oval","size":{"width":"large","length":"small"}}}"#,
    ),
    (
        r#""from":["1in",10],"to":[200,"5.08cm"]"#,
        r#""from":[72,10],"to":[200,144]"#,
    ),
];

/// The names of operations that are others' names.
const OPS: &[(&str, &str)] = &[
    (
        r#"{"op":"group.create","at":["slide1/s2","slide1/s3"]}"#,
        r#"{"op":"object.group","at":["slide1/s2","slide1/s3"]}"#,
    ),
    (
        r#"{"op":"group.fit","at":"slide1/s9"}"#,
        r#"{"op":"object.fit","at":"slide1/s9"}"#,
    ),
    (
        r#"{"op":"group.ungroup","at":"slide1/s9"}"#,
        r#"{"op":"object.ungroup","at":"slide1/s9"}"#,
    ),
    (
        r#"{"op":"object_delete","at":"slide1/s2"}"#,
        r#"{"op":"object.delete","at":"slide1/s2"}"#,
    ),
    (
        r#"{"op":"slide.copy","at":"slide1"}"#,
        r#"{"op":"slide.duplicate","at":"slide1"}"#,
    ),
];

/// Every other name, and every unit, writes what the standard one writes;
/// and no row of the table is left out here.
#[test]
fn aliases_and_lengths() {
    let dir = TempDir::new();
    let line = r#"<p:cxnSp><p:nvCxnSpPr><p:cNvPr id="4" name="Line"/><p:cNvCxnSpPr/><p:nvPr/></p:nvCxnSpPr><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="line"><a:avLst/></a:prstGeom><a:ln/></p:spPr></p:cxnSp>"#;
    let path = deck(&slide(&[shape(2, "One"), shape(3, "Two"), line.into()]));
    let write = |name: &str, at: &str, fields: &str| {
        let dst = dir.file(name);
        let op = format!(r#"{{"op":"object.set","at":"{at}",{fields}}}"#);
        apply_plan(&path, &dst, &[op]).unwrap_or_else(|e| panic!("{fields}: {e}"));
        laws::parts(&dst).unwrap()["/ppt/slides/slide1.xml"].clone()
    };
    let shapes = PAIRS.iter().map(|p| ("slide1/s2", p));
    for (at, (other, standard)) in shapes.chain(LINES.iter().map(|p| ("slide1/s4", p))) {
        let (got, want) = (write("a.pptx", at, other), write("b.pptx", at, standard));
        assert_eq!(got, want, "{other}");
    }
    for (other, standard) in OPS {
        let name = |op: &str| match compile(&[op.to_string()]) {
            Ok(ops) => format!("{:?}", ops.iter().map(|o| o.name()).collect::<Vec<_>>()),
            Err(e) => e.to_string(),
        };
        assert_eq!(name(other), name(standard));
        assert!(!name(other).contains("unknown"), "{}", name(other));
    }
    let used: String = [PAIRS, LINES, OPS]
        .concat()
        .iter()
        .map(|(a, _)| *a)
        .collect();
    for a in pptx_ops::ALIASES {
        assert!(
            used.contains(&format!("\"{}\"", a.name)),
            "{} is not tried",
            a.name
        );
    }
}
