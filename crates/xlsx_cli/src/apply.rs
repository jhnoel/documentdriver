use gostd::Result;
use gostd::json::ToJson;
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;

/// applyHelp is `xlsx help apply`'s body (chunk G19a writes it: the plan
/// envelope, an example, --dry-run, -o, --changed, --recalc, hazards).
pub(crate) fn apply_help() -> String {
    format!(
        "{}{}\n`{}` lists the operations; `{}` lists the cell value forms.",
        r##"Applies a plan (a JSON file, or - for stdin) to the workbook and prints the edit result: base and new_base (the file's hash before and after), dry_run, saved, aliases, changed, deleted, hazards, parts (the parts the plan changed) and unchanged ({"parts": n}, the parts that are as they were).

plan: {"ops": [{"op": "cell.set", "at": "Budget!B1", "value": "=A1*2"}]}
The plan envelope has ops, and optionally base (the hash read shows) and author (the name comments are by; required when the plan adds one). A plan that fails changes no file.

Without -o the workbook is replaced in place, atomically; --dry-run does everything except write (with --recalc LibreOffice still runs). --changed ids prints each changed unit's id only; full (the default) prints each unit as read shows it. --recalc computes formula values with LibreOffice (soffice from DD_SOFFICE or PATH) and stores them; when every formula got one, the workbook does not ask Excel to recalculate and there is no stale_values hazard; without LibreOffice --recalc is operation_failed at --recalc and nothing is written.

changed has one unit for each thing the plan changed, at its address in the saved file: a cell or range {"id","cells"} (at most 10,000 cells, then truncated) with the lists of read the plan changed in it (merges, hyperlinks, validations, conditional_formats, auto_filter, comments, styles; an empty list, or an empty auto_filter, says there is none now); rows and columns that got a size or were hidden or shown, {"id","rows" or "columns","hidden"}; a sheet, a name and a table as read lists them, with an id, a sheet also with formulas_adjusted; the workbook's properties that changed, {"id":"document","properties"}. A sheet that was renamed, and a name that belongs to it, has also was, its old address; deleted does not list it. Comments, hyperlinks, validations, merges, conditional formats and filters have no address of their own: one that was removed is missing from the entry of its cells, and deleted lists only sheets, names, tables, rows and columns (a deleted sheet stands for what was on it). Both lists are in the workbook's order, a sheet before what is on it. A range inside another one listed is part of that entry, and everything is shown as the plan leaves it. What a later operation deleted is left out, and a plan that changes nothing has "changed": []. aliases gives the address of each sheet a plan named with as (sheet.add, sheet.duplicate); $name follows its sheet through renames. A VBA project is copied as it is.

An address of an operation names its sheet (Budget!B2; 'Q1 Budget'!B2, a quote in the name doubled), has no $, and is not name: or a table's range. Operations run in order: after a row.insert the next operation sees the new row numbers.

"##,
        plan::hazards_help("xlsx"),
        cli::spell("xlsx", "help ops"),
        cli::spell("xlsx", "help values"),
    )
}

/// EditResult is the edit result as the contract shapes it (draft §4).
///
/// (Go: `applyResult`)
#[derive(godrive::ToJson)]
pub(crate) struct EditResult<'a> {
    #[tag(json = "base")]
    pub base: &'a str,
    #[tag(json = "new_base,omitempty")]
    pub new_base: &'a str,
    #[tag(json = "dry_run")]
    pub dry_run: bool,
    #[tag(json = "saved,omitempty")]
    pub saved: &'a str,
    #[tag(json = "aliases")]
    pub aliases: &'a BTreeMap<String, String>,
    #[tag(json = "changed")]
    pub changed: &'a dyn ToJson,
    #[tag(json = "deleted")]
    pub deleted: &'a [String],
    #[tag(json = "hazards")]
    pub hazards: &'a [plan::Hazard],
    #[tag(json = "parts")]
    pub parts: &'a [String],
    #[tag(json = "unchanged")]
    pub unchanged: plan::Unchanged,
}

/// print writes v as p's result.
pub(crate) fn print(p: &cli::Parsed, stdout: &mut dyn Write, v: &dyn ToJson) -> Result<()> {
    p.write_result(stdout, &cli::marshal(v)?)
}

/// plan_arg decodes the plan that text holds.
pub(crate) fn plan_arg(text: &[u8]) -> Result<xlsx_ops::Plan> {
    match xlsx_ops::parse_plan(text) {
        (Some(plan), errs) if errs.is_empty() => Ok(plan),
        (_, errs) => Err(errs.into()),
    }
}

/// soffice_env is the LibreOffice binary DD_SOFFICE names, "" when unset.
pub(crate) fn soffice_env() -> String {
    gostd::os::text(&std::env::var_os("DD_SOFFICE").unwrap_or_default())
}

/// runApply is the apply handler (chunk G19a; the hidden --seed and
/// --clock select a deterministic id source): cli.ReadPlan, ops.ParsePlan
/// (its cli.Errors as they are), apply.Run with --dry-run, -o and
/// --recalc (apply.RecalcOptions{} with the binary from DD_SOFFICE, read
/// here and passed in), then the result as docs/xlsx-contract-draft.md §4
/// shapes it: base, new_base, dry_run, saved, aliases, changed (each unit's
/// JSON, or with --changed ids its id string only), deleted, hazards
/// (plan.Hazard), parts (the package part names, with their leading
/// slash, as docx and pptx print them). Output through
/// cli.Marshal and cli.WriteJSON with --pretty.
pub(crate) fn run_apply(p: &cli::Parsed, stdout: &mut dyn Write) -> Result<()> {
    let text = cli::read_plan(&p.args[1], &mut std::io::stdin().lock())?;
    let mut decoded = plan_arg(&text)?;
    let mut opt = xlsx_apply::Options::default();
    opt.dry_run = p.has("dry-run");
    opt.out = p.get("out").to_string();
    // Hidden: deterministic mode, as pptx apply's (the GUIDs of a
    // sheet.duplicate copy).
    opt.ids = cli::seed_clock(p)?;
    if p.has("recalc") {
        let bin = soffice_env();
        let found = if bin.is_empty() {
            soffice::find("", "soffice", soffice::DEFAULT_PATHS)
        } else {
            soffice::find("", &bin, &[])
        };
        if found.is_empty() {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "--recalc",
                "LibreOffice (soffice) is not available"
            )
            .with_hint("install LibreOffice or set DD_SOFFICE")
            .into());
        }
        opt.recalc = Some(Rc::new(xlsx_apply::RecalcOptions {
            soffice: bin,
            ..Default::default()
        }));
    }
    let res = xlsx_apply::run(&p.args[0], &mut decoded, &opt)
        .map_err(|err| crate::with_there(p, err, |path| cli::plan_text(&text, path)))?;
    let changed: &dyn ToJson = if p.get("changed") == "ids" {
        &res.changed_ids
    } else {
        &res.changed
    };
    let out = EditResult {
        base: &res.base,
        new_base: &res.new_base,
        dry_run: res.dry_run,
        saved: &res.saved,
        aliases: &res.aliases,
        changed,
        deleted: &res.deleted,
        hazards: &res.hazards,
        parts: &res.parts,
        unchanged: res.unchanged,
    };
    print(p, stdout, &out)
}
