use crate::*;
use gostd::Result;
use std::io::Write;

/// The keys of what create prints.
const CREATE_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &cli::CREATE_KEYS,
    keys: &[cli::maybe(
        "units",
        "the unit of lengths, when the plan sets it",
    )],
}];

/// createCommand is the grammar and help of vsdx create.
pub(crate) fn create_command() -> cli::Command {
    let help = format!(
        "Writes a new drawing with one empty page, Page-1 (portrait, 612 x 792 pt),
no masters, and applies the plan to it when one is given.
{}
Prints what
apply prints, without base and unchanged. The plan must not have base.
The page is page0; object.add with a master is not_found until there is
one, which only a drawing that has masters can give. A box is [x, y,
width, height] in points (72 to an inch) from the page's top left
corner, y down, unless the plan sets units.",
        cli::CREATE_INPUT
    );
    cli::Command {
        name: "create".into(),
        optional: vec!["plan.json|-".into()],
        flags: vec![
            cli::empty_flag(),
            cli::Flag {
                name: "dry-run".into(),
                help: "check and write nothing".into(),
                ..Default::default()
            },
            cli::out_flag(),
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
        results: CREATE_RESULTS,
        no_document: true,
        summary: "write a new drawing, optionally with a plan applied".into(),
        help,
        ..Default::default()
    }
}

/// runCreate is the create handler (chunk CR1): -o required unless it is a dry run (usage, path
/// -o), one input, the plan through ops.ParsePlan, create.Run, the result
/// as xlsx create prints it; --seed and --clock as pptx apply's hidden
/// flags (ids.Fixed) for deterministic output.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let out = p.created("drawing", false)?;
    let src = cli::seed_clock(p)?;
    let plan = match p.args.first() {
        Some(name) => parse_plan(&cli::read_plan(name, &mut std::io::stdin())?)?,
        None => None,
    };
    let opt = vsdx_create::Options {
        out: out.to_string(),
        dry_run: p.has("dry-run"),
        ids: src,
    };
    let mut res = vsdx_create::run(plan.as_ref(), &opt)?;
    let units = plan.map(|p| p.units).unwrap_or_default();
    let b = vsdx_apply::result_json(&mut res, &units, true)?;
    p.write_result(stdout, &compact_result(&b)?)
}
