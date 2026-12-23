use crate::*;
use gostd::Result;
use std::io::Write;

/// createCommand is the grammar and help of vsdx create.
pub(crate) fn create_command() -> cli::Command {
    let help = "Writes a new drawing with one empty page, Page-1 (portrait, 612 x 792 pt),
no masters, and applies the plan to it when one is given. Prints
dry_run, saved, new_base and units, and with a plan its aliases, changed,
deleted, hazards and parts. The plan must not have base. The page is
page0; object.add with a master is not_found until there is one, which
only a drawing that has masters can give. A box is [x, y, width, height]
in points (72 to an inch) from the page's top left corner, y down,
unless the plan sets units."
        .to_string();
    cli::Command {
        name: "create".into(),
        optional: vec!["plan.json|-".into()],
        flags: vec![
            cli::Flag {
                name: "dry-run".into(),
                help: "check and write nothing".into(),
                ..Default::default()
            },
            cli::required_out_flag(),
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
        no_document: true,
        summary: "write a new drawing, optionally with a plan applied".into(),
        help,
        ..Default::default()
    }
}

/// The result of a create without a plan.
#[derive(cli::ToJson)]
struct Created {
    #[tag(json = "new_base,omitempty")]
    new_base: String,
    #[tag(json = "units")]
    units: &'static str,
    #[tag(json = "dry_run")]
    dry_run: bool,
    #[tag(json = "saved,omitempty")]
    saved: String,
}

/// runCreate is the create handler (chunk CR1): -o required (usage, path
/// -o), the optional plan through ops.ParsePlan, create.Run, the result
/// as xlsx create prints it; --seed and --clock as pptx apply's hidden
/// flags (ids.Fixed) for deterministic output.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let out = p.get("out");
    if out.is_empty() {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "-o",
            "create needs -o, the drawing to write"
        )
        .into());
    }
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
    let Some(plan) = plan else {
        let b = cli::marshal(&Created {
            new_base: res.new_base,
            units: "pt",
            dry_run: res.dry_run,
            saved: res.saved,
        })?;
        return p.write_result(stdout, &b);
    };
    let b = vsdx_apply::result_json(&mut res, &plan.units, true)?;
    p.write_result(stdout, &compact_result(&b)?)
}
