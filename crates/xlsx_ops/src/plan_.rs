use crate::*;

/// Plan is a decoded xlsx plan: ops, the shared base (contract is checked
/// by the envelope and not kept) and the author.
#[derive(Default)]
pub struct Plan {
    /// Base is the plan's base hash ("" when it has none).
    pub base: String,
    /// Author is the name new comments are by ("" when the plan has none:
    /// then it adds no comment).
    pub author: String,
    pub ops: Vec<Op>,
}

/// Op is one decoded operation.
pub struct Op {
    pub name: String,
    pub spec: Box<dyn Spec>,
}

impl Op {
    /// Def returns the operation's table entry.
    pub fn def(&self) -> OpDef {
        lookup(&self.name).cloned().unwrap_or_else(|| OpDef {
            name: self.name.clone(),
            ..OpDef::default()
        })
    }
}

/// ParsePlan decodes and checks a plan's text: the envelope (cli.ParsePlan:
/// JSON, duplicate keys, ops, base, contract), every op's fields (the
/// shared decoder: unknown and missing fields, types, null, and the
/// address and value forms) and then every op's rules. All the
/// document-independent faults come back together, in plan order, as
/// cli.Errors; nil errors means the plan is valid.
pub fn parse_plan(text: &[u8]) -> (Option<Plan>, cli::Errors) {
    let (env, mut d) = cli::parse_plan(
        text,
        &cli::Grammar {
            settings: &[("author", &[])],
            aliases: ALIASES,
            no_ops: NO_OPS,
            fields: &|op| lookup(op).map(|d| cli::field_docs(&*d.zero(), None)),
        },
    );
    let Some(env) = env else {
        return (None, d.errs().clone());
    };
    let mut p = Plan {
        base: env.base,
        ..Plan::default()
    };
    let author = env.settings.get("author");
    if let Some(v) = author {
        let n = d.errs().len();
        d.value(v, "author", &mut p.author);
        if d.errs().len() == n && !link_text(&p.author) {
            d.fail(
                cli::CODE_INVALID_PLAN,
                "author",
                &**v,
                "author must be a non-empty text without control characters",
            );
        }
    }
    let mut comments = false;
    for (i, (v, name)) in env.ops.iter().zip(&env.names).enumerate() {
        if name.is_empty() {
            continue; // the envelope reported it
        }
        let path = cli::index("ops", i as i64);
        let Some(def) = lookup(name) else {
            d.unknown_op(i as i64, v, "xlsx", &op_names());
            continue;
        };
        comments = comments || name == "comment.add";
        let mut spec = def.zero();
        let n = d.errs().len();
        d.struct_(v, &path, &mut *spec, &["op"]);
        if d.errs().len() > n {
            continue;
        }
        spec.respell();
        if let Some(r) = def.check(&*spec) {
            let (at, val) = if r.path.is_empty() {
                (path, Some(&**v))
            } else {
                (cli::join(&path, &r.path), v.get(&r.path).map(|v| &**v))
            };
            let refused = |msg: &str| cli::err!(cli::CODE_INVALID_OPERATION, at, "{msg}");
            let err = match r.why.as_ref().and_then(|why| why(&*spec)) {
                Some((msg, hint)) => refused(&msg).with_hint(hint),
                None => refused(&r.msg),
            };
            d.add(err, val);
            continue;
        }
        p.ops.push(Op {
            name: name.clone(),
            spec,
        });
    }
    if comments && author.is_none() {
        let err = cli::err!(
            cli::CODE_INVALID_PLAN,
            "author",
            "missing field \"author\": a plan that adds a comment names who made it"
        );
        d.add(err.with_hint(AUTHOR_HINT), Some(&*env.root));
    }
    if !d.errs().is_empty() {
        return (None, d.errs().clone());
    }
    (Some(p), cli::Errors::default())
}

/// AUTHOR_HINT is the line a plan without an author needs.
const AUTHOR_HINT: &str =
    r#"beside "ops", add "author": "Your Name" (the name to show on the comment)"#;

/// NewPlan builds a plan from Go values, for tests and create: each spec
/// is a pointer to an op struct of the table. The rules are not checked
/// (a test of a rule decodes JSON); a spec that is not in the table
/// panics, as a test's own mistake.
pub fn new_plan(specs: Vec<Box<dyn Spec>>) -> Plan {
    let mut p = Plan::default();
    for spec in specs {
        let d = op_of(&*spec).expect("ops.NewPlan: the spec is an operation of the table");
        p.ops.push(Op {
            name: d.name.clone(),
            spec,
        });
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The code and path of each fault of the plan text.
    fn faults(text: &str) -> Vec<String> {
        parse_plan(text.as_bytes())
            .1
            .iter()
            .map(|e| format!("{}@{}", e.code, e.path))
            .collect()
    }

    /// Plans and the errors object the reference prints for each: code,
    /// path, message, hint and span, in plan order.
    #[test]
    fn plan_errors_are_the_recorded_ones() {
        let lines: Vec<&str> = include_str!("../testdata/plan_errors.jsonl")
            .lines()
            .collect();
        for pair in lines.chunks(2) {
            let (plan, errs) = parse_plan(pair[0].as_bytes());
            assert!(plan.is_none(), "{}", pair[0]);
            let mut out = Vec::new();
            cli::write_errors(&mut out, "xlsx", &errs.into());
            assert_eq!(
                String::from_utf8(out).unwrap().trim_end(),
                pair[1],
                "{}",
                pair[0]
            );
        }
    }

    #[test]
    fn plan_addresses() {
        let (p, errs) = parse_plan(
            br#"{"ops":[{"op":"row.delete","at":"'Q1 Budget'!7:5"},{"op":"column.delete","at":"Budget!E:C"},{"op":"name.delete","at":"name:Budget!Local"},{"op":"cell.merge","at":"Budget!B2:A1"}]}"#,
        );
        assert!(errs.is_empty(), "{errs}");
        let ops = p.unwrap().ops;
        let any = |i: usize| &*ops[i].spec as &dyn std::any::Any;
        let rows = &any(0).downcast_ref::<RowDelete>().unwrap().at;
        assert_eq!(
            (rows.sheet.as_str(), rows.from, rows.to),
            ("Q1 Budget", 5, 7)
        );
        let cols = &any(1).downcast_ref::<ColumnDelete>().unwrap().at;
        assert_eq!((cols.from, cols.to), (3, 5));
        let name = &any(2).downcast_ref::<NameDelete>().unwrap().at;
        assert_eq!(
            (name.name.as_str(), name.sheet.as_str()),
            ("Local", "Budget")
        );
        let merge = &any(3).downcast_ref::<CellMerge>().unwrap().at;
        assert_eq!((merge.r1, merge.c1, merge.r2, merge.c2), (1, 1, 2, 2));
    }

    #[test]
    fn optional_fields_and_defaults() {
        let (p, errs) = parse_plan(br#"{"ops":[{"op":"row.insert","at":"Budget!5:5","position":"after"},{"op":"text.replace","at":"sheet:Budget","select":"a","with":"b","occurrence":2}]}"#);
        assert!(errs.is_empty(), "{errs}");
        let ops = p.unwrap().ops;
        let any = |i: usize| &*ops[i].spec as &dyn std::any::Any;
        let insert = any(0).downcast_ref::<RowInsert>().unwrap();
        assert_eq!((insert.position.0.as_str(), insert.count), (AFTER, None));
        let replace = any(1).downcast_ref::<TextReplace>().unwrap();
        assert!(replace.at.whole && !replace.all && replace.occurrence == Some(2));
        assert_eq!(
            faults(
                r#"{"ops":[{"op":"text.replace","at":"sheet:Budget","select":"a","with":"b","occurrence":4294967296}]}"#
            ),
            ["invalid_plan@ops[0].occurrence"]
        );
    }

    #[test]
    fn new_plan_names_its_operations() {
        let p = new_plan(vec![
            Box::new(CellMerge {
                at: at_range("Budget!A1:B2"),
            }),
            Box::new(NameDelete {
                at: at_name("name:Tax"),
            }),
        ]);
        assert_eq!(
            p.ops.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
            ["cell.merge", "name.delete"]
        );
    }
}
