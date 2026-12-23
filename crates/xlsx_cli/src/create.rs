use crate::*;
use gostd::Result;
use gostd::json::RawMessage;
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;

/// createHelp is `xlsx help create`'s body (chunk G19b).
pub(crate) const CREATE_HELP: &str = "Writes a new workbook with one empty sheet, Sheet1, and applies the plan to it when one is given (a plan of apply's form, without base).

The result has dry_run, saved and new_base (the new file's hash); with a plan also its aliases, changed, deleted and hazards, as apply prints them.";

/// Created is create's result without a plan.
#[derive(godrive::ToJson)]
struct Created<'a> {
    #[tag(json = "dry_run")]
    dry_run: bool,
    #[tag(json = "saved,omitempty")]
    saved: &'a str,
    #[tag(json = "new_base,omitempty")]
    new_base: &'a str,
}

/// CreatedWithPlan is create's result with a plan.
#[derive(godrive::ToJson)]
struct CreatedWithPlan<'a> {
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
}

/// runCreate is the create handler (chunk G19b): -o is required (usage,
/// path -o, without it); the optional plan through ops.ParsePlan; a plan
/// with base is invalid_plan (path base); create.Run; the result
/// {"dry_run","saved","new_base"} plus the plan's aliases, changed,
/// deleted and hazards when there is a plan.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let out = p.get("out");
    if out.is_empty() {
        return Err(cli::err!(
            cli::CODE_USAGE,
            "-o",
            "create needs -o, the workbook to write"
        )
        .into());
    }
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
    };
    let res = xlsx_create::run(plan.as_mut(), &opt)?;
    if plan.is_none() {
        return print(
            p,
            stdout,
            &Created {
                dry_run: res.dry_run,
                saved: &res.saved,
                new_base: &res.new_base,
            },
        );
    }
    let out = CreatedWithPlan {
        dry_run: res.dry_run,
        saved: &res.saved,
        new_base: &res.new_base,
        aliases: &res.aliases,
        changed: &res.changed,
        deleted: &res.deleted,
        hazards: &res.hazards,
    };
    print(p, stdout, &out)
}
