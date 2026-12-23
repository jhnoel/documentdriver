//! Plans that write cells of a page and then delete it.
use crate::testdrawing::fixture;
use crate::*;

/// Writing cells of a page's shapes and then deleting the page gives the
/// file that deleting the page alone gives.
#[test]
fn cells_written_then_page_deleted() {
    const DELETE: &str = r#"{"op":"page.delete","at":"page0"}"#;
    let d = fixture("v8-pages");
    let apply = |ops: &str| {
        let opt = Options {
            out: d.dir.file("out.vsdx"),
            ..Default::default()
        };
        let (plan, errs) = vsdx_ops::parse_plan(format!(r#"{{"ops":[{ops}]}}"#).as_bytes());
        assert!(errs.is_empty(), "{errs:?}");
        run(&d.path, plan.as_ref(), &opt).unwrap_or_else(|e| panic!("{ops}: {e}"));
        std::fs::read(&opt.out).unwrap()
    };
    let want = apply(DELETE);
    for edit in [
        r#"{"op":"object.move","at":"page0/s1","dx":10,"dy":10}"#,
        r#"{"op":"object.set","at":"page0/s1","box":[20,20,60,40]}"#,
    ] {
        assert!(
            apply(&format!("{edit},{DELETE}")) == want,
            "{edit} then page.delete differs from page.delete alone"
        );
    }
}
