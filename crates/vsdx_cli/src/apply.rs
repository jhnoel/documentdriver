use crate::*;
use gostd::Result;
use std::io::Write;

/// applyCommand is the grammar and help of vsdx apply.
pub(crate) fn apply_command() -> cli::Command {
    let help = [
        "Applies a plan (a JSON file, or - for stdin) to the drawing and prints
the edit result: base and new_base (the drawing's hash before and after),
the addresses given to aliases, everything that is new or reads
differently (pages, layers, objects, shape data, and the document for its
properties), once, as ",
        &cli::spell("vsdx", "read"),
        r#" shows
it, deleted addresses, the hazards on the drawing after the plan (new
marks those the plan introduced), the parts touched and unchanged
({"parts": n}, the parts that are as they were). Without -o the drawing
is replaced in place, atomically; --dry-run prints the result and writes
nothing. A plan that fails changes no file. .vsdx, .vsdm, .vstx and
.vstm are edited; stencils (.vssx, .vssm) are read only.

plan: {"ops":[{"op":"object.move","at":"page0/s5","dx":10,"dy":0}]}
optional plan fields: base (the hash "#,
        &cli::spell("vsdx", "read"),
        " shows: the plan is refused
if the drawing has changed), units (pt, the default, or in).

For every operation:
  - $name takes what follows the address it stands for: $r/prop:Cost,
    $r/field:1, $p/s5, $r:2.
  - A value equal to what read shows writes nothing, also where a new
    value would be refused.
  - A coordinate or distance beyond 1e300 is invalid_operation.
  - What its help lists under refuses is operation_failed, at the
    operation or the field, unless the line says otherwise. For a cell
    bound to a formula, detail lists each one, as Width
    F=User.DefaultWidth.

In the result a changed page is its entry in read's summary, and a shape
data row its entry in props. units is there when the plan sets it.
",
        &vsdx_apply::hazards_help("vsdx"),
        "
`",
        &cli::spell("vsdx", "help ops"),
        "` lists the operations; `",
        &cli::spell("vsdx", "help <op>"),
        "` gives one.
See the contract: docs/contract.md, sections 3 and 4.",
    ]
    .concat();
    cli::Command {
        name: "apply".into(),
        args: vec!["drawing.vsdx".into(), "plan.json|-".into()],
        flags: vec![
            cli::Flag {
                name: "dry-run".into(),
                help: "do everything except write".into(),
                ..Default::default()
            },
            cli::out_flag(),
            cli::Flag {
                name: "changed".into(),
                value: "ids|full".into(),
                enum_: vec!["ids".into(), "full".into()],
                help: "show changed units as addresses only, or as read shows them (default)"
                    .into(),
                ..Default::default()
            },
            cli::Flag {
                name: "seed".into(),
                value: "n".into(),
                hidden: true,
                ..Default::default()
            },
            cli::Flag {
                name: "clock".into(),
                value: "rfc3339".into(),
                hidden: true,
                ..Default::default()
            },
        ],
        json: true,
        summary: "apply a plan of operations, all or nothing".into(),
        help,
        ..Default::default()
    }
}

/// runApply is the apply handler (chunk A2): the plan through
/// ops.ParsePlan, apply.Run, the result as pptx apply prints it.
pub(crate) fn run_apply(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let opt = vsdx_apply::Options {
        dry_run: p.has("dry-run"),
        out: p.get("out").to_string(),
        changed_ids: p.get("changed") == "ids",
        // Hidden: deterministic mode, as pptx apply's.
        ids: cli::seed_clock(p)?,
    };
    let text = cli::read_plan(&p.args[1], &mut std::io::stdin())?;
    let plan = parse_plan(&text)?;
    let mut res = vsdx_apply::run(&p.args[0], plan.as_ref(), &opt).map_err(|err| {
        let value = |path: &str| cli::plan_text(&text, path);
        cli::with_existing(err, value, |_, address| {
            vsdx_read::there(&crate::read_input(&p.args[0]).ok()?, address)
        })
    })?;
    let units = plan.map_or(String::new(), |plan| plan.units);
    let b = vsdx_apply::result_json(&mut res, &units, false)?;
    p.write_result(stdout, &compact_result(&b)?)
}

/// The plan that text holds.
pub(crate) fn parse_plan(text: &[u8]) -> Result<Option<vsdx_ops::Plan>> {
    let (plan, errs) = vsdx_ops::parse_plan(text);
    if !errs.is_empty() {
        return Err(errs.into());
    }
    Ok(plan)
}
