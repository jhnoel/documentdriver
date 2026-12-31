use crate::*;
use gostd::Result;
use gostd::json::RawMessage;
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;

/// create_help is the text of xlsx create's help.
pub(crate) fn create_help() -> String {
    format!(
        "Writes a new workbook with one empty sheet, Sheet1, and applies the plan to it when one is given. {} Prints the edit result without base: dry_run, saved, new_base, aliases, changed, deleted, hazards and parts. The plan must not have base.",
        cli::CREATE_INPUT
    )
}

/// Created is create's result: the edit result without base.
#[derive(godrive::ToJson)]
struct Created<'a> {
    #[tag(json = "dry_run")]
    dry_run: bool,
    #[tag(json = "saved,omitempty")]
    saved: &'a str,
    #[tag(json = "new_base,omitempty")]
    new_base: &'a str,
    #[tag(json = "aliases")]
    aliases: &'a BTreeMap<String, String>,
    #[tag(json = "changed")]
    changed: &'a [RawMessage],
    #[tag(json = "deleted")]
    deleted: &'a [String],
    #[tag(json = "hazards")]
    hazards: &'a [plan::Hazard],
    #[tag(json = "parts")]
    parts: &'a [String],
}

/// runCreate is the create handler (chunk G19b): -o is required (usage,
/// path -o, without it) unless it is a dry run, and one input; the plan through ops.ParsePlan; a plan
/// with base is invalid_plan (path base); create.Run; the edit result
/// without base, with a plan or without.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let out = p.created("workbook", false)?;
    let mut plan = p
        .args
        .first()
        .map(|name| plan_arg(&cli::read_plan(name, &mut std::io::stdin().lock())?))
        .transpose()?;
    let recalc = p.has("recalc").then(|| {
        Rc::new(xlsx_apply::RecalcOptions {
            soffice: soffice_env(),
            ..Default::default()
        })
    });
    let opt = xlsx_create::Options {
        out: out.to_string(),
        dry_run: p.has("dry-run"),
        recalc,
        ids: cli::seed_clock(p)?,
    };
    let res = xlsx_create::run(plan.as_mut(), &opt)?;
    let out = Created {
        dry_run: res.dry_run,
        saved: &res.saved,
        new_base: &res.new_base,
        aliases: &res.aliases,
        changed: &res.changed,
        deleted: &res.deleted,
        hazards: &res.hazards,
        parts: &res.parts,
    };
    print(p, stdout, &out)
}
