use crate::*;

/// The template and the save take one time: a plan that sets no property
/// does not change the core properties, however long the run takes.
#[test]
fn one_time_in_a_run() {
    let plan = br#"{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[9,9,80,40]}]}"#;
    let (plan, errs) = vsdx_ops::parse_plan(plan);
    assert!(errs.is_empty(), "{errs}");
    let clock = gostd::time::date(2026, 1, 2, 3, 4, 5, 0);
    let opt = Options {
        dry_run: true,
        ids: Some(ids::advancing(clock)),
        ..Options::default()
    };
    let res = run(plan.as_ref(), &opt).unwrap();
    assert_eq!(res.parts, ["/visio/pages/page1.xml"]);
}
