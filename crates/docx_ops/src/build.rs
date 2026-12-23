use crate::*;

/// NewPlan builds a plan from Go values instead of JSON text: the
/// operations are Spec values (&ReplaceText{At: "0A1B2C3D", Select: "a",
/// With: "b"}), each named by its type's entry in the operation table. The
/// plan is checked and normalised exactly as a decoded one is (an empty
/// plan, an empty author, then each operation's rules), so what NewPlan
/// returns is what ParsePlan would return for the same plan written
/// out. It is how tests and tools make plans; Plan.CanonicalJSON gives the
/// text when one is needed.
///
/// A Spec type that is not in the table is a programming error and
/// panics.
pub fn new_plan(
    base: &SourceHash,
    author: &str,
    mode: &ChangeMode,
    specs: Vec<Box<dyn Spec>>,
) -> std::result::Result<Plan, Diagnostic> {
    let mut p = Plan {
        base: base.clone(),
        author: author.into(),
        change_mode: mode.clone(),
        ..Default::default()
    };
    for (i, s) in specs.into_iter().enumerate() {
        let Some(d) = op_of(&*s) else {
            panic!("ops.NewPlan: operation {i} is not a Spec of the operation table");
        };
        p.ops.push(Op {
            name: d.name.clone(),
            spec: Some(s),
        });
    }
    match validate(&mut p) {
        Some(d) => Err(d),
        None => Ok(p),
    }
}

/// Ptr returns v as a set value, for the optional fields of a Spec.
pub fn ptr<T>(v: T) -> Option<T> {
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

    fn plan(author: &str, specs: Vec<Box<dyn Spec>>) -> std::result::Result<Plan, Diagnostic> {
        new_plan(
            &SourceHash(BASE.into()),
            author,
            &ChangeMode(MODE_TRACK.into()),
            specs,
        )
    }

    fn accept_all() -> Box<dyn Spec> {
        Box::new(AcceptRevisions {
            all: true,
            ..Default::default()
        })
    }

    /// A plan built from values is the plan its JSON parses to.
    #[test]
    fn built_plan_is_the_parsed_one() {
        let p = plan(
            "Ann",
            vec![
                Box::new(ReplaceText {
                    at: ParagraphAddress("0000000A".into()),
                    select: "a".into(),
                    with: "b".into(),
                    occurrence: ptr(Whole(2)),
                    ..Default::default()
                }),
                Box::new(InsertRows {
                    at: "table:1/row:2".into(),
                    position: InsertPosition("after".into()),
                    count: Whole(1),
                    cells: None,
                    alias: ptr("r".into()),
                }),
                accept_all(),
                Box::new(FormatParagraph {
                    at: one_paragraph(ParagraphAddress("0000000A".into())),
                    alignment: ptr("center".into()),
                    ..Default::default()
                }),
            ],
        )
        .expect("a valid plan");
        let want = format!(
            r#"{{"author":"Ann","base":"{BASE}","change_mode":"track","ops":[{}]}}"#,
            [
                r#"{"at":"0000000A","occurrence":2,"op":"text.replace","select":"a","with":"b"}"#,
                r#"{"as":"r","at":"table:1/row:2","count":1,"op":"row.insert","position":"after"}"#,
                r#"{"all":true,"op":"revision.accept"}"#,
                r#"{"alignment":"center","at":"0000000A","clear":[],"op":"paragraph.format"}"#,
            ]
            .join(",")
        );
        assert_eq!(p.canonical_json(), want);
        let (q, errs) = parse_plan(want.as_bytes());
        assert!(errs.is_empty());
        assert_eq!(q.map(|q| q.canonical_json()), Some(want));
    }

    #[test]
    fn built_plan_is_checked() {
        let fault = |p: std::result::Result<Plan, Diagnostic>| {
            p.err().map(|d| (d.code, d.path)).unwrap_or_default()
        };
        let rows = DeleteRows {
            at: "table:1".into(),
            count: Whole(1),
        };
        assert_eq!(
            fault(plan("Ann", vec![accept_all(), Box::new(rows)])),
            ("invalid_operation".into(), "ops[1].at".into())
        );
        assert_eq!(
            fault(plan("", vec![accept_all()])),
            ("invalid_author".into(), "author".into())
        );
        assert_eq!(
            fault(plan("Ann", vec![])),
            ("empty_plan".into(), "ops".into())
        );
    }
}
