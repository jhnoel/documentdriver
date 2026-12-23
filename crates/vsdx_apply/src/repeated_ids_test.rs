//! Operations on groups whose children have IDs the page repeats.
use crate::testdrawing::{Drawing, patched};

/// PAGE is the page part of the fixtures.
const PAGE: &str = "visio/pages/page1.xml";

/// UNTURNED are the cells of a shape that is not rotated or flipped.
const UNTURNED: &str = "<Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/>";

/// page_xml is the text of the page part of the drawing at path.
fn page_xml(path: &str) -> String {
    let pkg = opc::open(path).unwrap();
    let part = pkg.part(PAGE).unwrap();
    String::from_utf8(part.bytes().unwrap().to_vec()).unwrap()
}

/// apply runs the plan text on d and returns the result and the page it
/// wrote.
fn apply(d: &Drawing, text: &str) -> gostd::Result<(plan::PlanResult, String)> {
    let (plan, errs) = vsdx_ops::parse_plan(text.as_bytes());
    assert!(errs.is_empty(), "{errs:?}");
    let out = d.dir.file("out.vsdx");
    let opt = crate::Options {
        out: out.clone(),
        ..Default::default()
    };
    crate::run(&d.path, plan.as_ref(), &opt).map(|res| (res, page_xml(&out)))
}

/// repeated_id_page is v1-minimal with a group of ID gid whose one child
/// has the ID of the page's first shape, 1, and cells bound to the
/// group's size.
fn repeated_id_page(gid: &str) -> Drawing {
    let r = format!("Sheet.{gid}!");
    let group = format!(
        "</Shape><Shape ID='{gid}' Type='Group'><Cell N='PinX' V='4'/><Cell N='PinY' V='5'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/>\
         <Cell N='LocPinX' V='1' F='Width*0.5'/><Cell N='LocPinY' V='0.5' F='Height*0.5'/>{UNTURNED}<Shapes>\
         <Shape ID='1' Type='Shape'><Cell N='PinX' V='1' F='{r}Width*0.5'/><Cell N='PinY' V='0.5' F='{r}Height*0.5'/>\
         <Cell N='Width' V='2' F='{r}Width*1'/><Cell N='Height' V='1' F='{r}Height*1'/>\
         <Cell N='LocPinX' V='1' F='Width*0.5'/><Cell N='LocPinY' V='0.5' F='Height*0.5'/>{UNTURNED}</Shape></Shapes></Shape></Shapes>"
    );
    patched("v1-minimal", &[(PAGE, "</Shape></Shapes>", &group)])
}

/// Resizing and ungrouping a group act on its own child when the child's
/// ID is also that of a shape before the group, or of the group itself:
/// the other shape keeps its bytes and the child is written.
#[test]
fn group_child_repeated_id() {
    const RESIZE: &str = r#"{"ops":[{"op":"object.set","at":"page0/s3","box":[216,396,288,72]}]}"#;
    const MOVED: &str = "<Shape ID='1' Type='Shape'><Cell N='PinX' V='4'/><Cell N='PinY' V='5'/>";
    for (gid, plan, want) in [
        ("3", RESIZE, "<Cell N='Width' V='4' F='Sheet.3!Width*1'/>"),
        (
            "3",
            r#"{"ops":[{"op":"object.ungroup","at":"page0/s3"}]}"#,
            MOVED,
        ),
        (
            "1",
            r#"{"ops":[{"op":"object.ungroup","at":"page0/s1~2"}]}"#,
            MOVED,
        ),
    ] {
        let d = repeated_id_page(gid);
        let (res, page) = apply(&d, plan).unwrap();
        let before = page_xml(&d.path);
        let (first, _) = before.split_once("</Shape>").unwrap();
        assert!(
            page.starts_with(first),
            "{plan}: the first shape changed: {page}"
        );
        assert!(page.contains(want), "{plan}: no {want}: {page}");
        let last = format!("{:?}", String::from_utf8_lossy(res.changed.last().unwrap()));
        assert!(last.contains("page0/s1~2"), "{plan}: changed {last}");
    }
}

/// An instance of a group master takes one run of new IDs for the group
/// and its two sub-shapes, past an ID a deleted shape of the page holds,
/// and is refused when the run does not fit below 4294967295.
#[test]
fn instance_ids() {
    const ADD: &str = r#"{"ops":[{"op":"object.add","at":"page0","master":"master3","box":[100,100,80,40],"as":"n"}]}"#;
    const SUB: &str = "<Shape ID='4' Type='Shape' MasterShape='6'/>";
    let with_id = |id: &str| SUB.replace("'4'", &format!("'{id}'"));
    for (shape, first) in [
        (SUB.to_string(), 6u32),
        (format!("{SUB}<Shape ID='7' Type='Shape' Del='1'/>"), 8),
        (with_id("4294967292"), 4294967293),
    ] {
        let d = patched("v2-master", &[(PAGE, SUB, &shape)]);
        let (res, page) = apply(&d, ADD).unwrap();
        assert_eq!(res.aliases["n"], format!("page0/s{first}"));
        for id in first..=first + 2 {
            let n = page.matches(&format!("<Shape ID='{id}'")).count();
            assert_eq!(n, 1, "shapes with ID {id} in {page}");
        }
    }
    let d = patched("v2-master", &[(PAGE, SUB, &with_id("4294967293"))]);
    let err = apply(&d, ADD).unwrap_err().to_string();
    let want = "page0 has no 3 shape IDs above 4294967293 (held by page0/s4294967293)";
    assert!(
        err.contains("operation_failed") && err.contains(want),
        "{err}"
    );
}

/// An instance stores the Type and ID of its master's shapes as attribute
/// text, whatever characters they hold.
#[test]
fn instance_attributes_escaped() {
    const ODD: &str = "a&apos; b=&apos;&lt;&amp;";
    const LEFT: &str = "<Shape ID='6' NameU='Left' Name='Left' Type='Shape'";
    let d = patched(
        "v2-master",
        &[
            (
                "visio/masters/master1.xml",
                "Type='Shape'",
                &format!("Type='{ODD}'"),
            ),
            (
                "visio/masters/master2.xml",
                LEFT,
                &format!("<Shape ID='{ODD}' NameU='Left' Name='Left' Type='{ODD}'"),
            ),
        ],
    );
    for (master, want) in [
        ("master2", format!(" Type='{ODD}' Master='2'>")),
        ("master3", format!(" Type='{ODD}' MasterShape='{ODD}'")),
    ] {
        let plan = format!(
            r#"{{"ops":[{{"op":"object.add","at":"page0","master":"{master}","box":[100,100,80,40]}}]}}"#
        );
        let (_, page) = apply(&d, &plan).unwrap();
        assert!(page.contains(&want), "{master}: no {want}: {page}");
    }
}
