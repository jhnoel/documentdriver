use crate::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;

/// The keys of what apply prints.
const APPLY_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &cli::APPLY_KEYS,
    keys: &[
        cli::key(
            "unchanged",
            "how many paragraphs, tables, sections, comments, bookmarks and parts are as they were",
        ),
        cli::maybe(
            "author",
            "the name on tracked changes and comments, when the plan gives one",
        ),
        cli::key("change_mode", "track or direct, as the plan says"),
        cli::maybe("redline", "diff or exact, when the plan sets it"),
    ],
}];

/// changed_flag is --changed, how apply and diff show changed units.
pub(crate) fn changed_flag() -> cli::Flag {
    cli::Flag {
        name: "changed".into(),
        value: "ids|full".into(),
        enum_: vec!["ids".into(), "full".into()],
        help: "show changed units as addresses only, or as read shows them (default)".into(),
        ..Default::default()
    }
}

/// applyCommand is the grammar and help of docx apply.
pub(crate) fn apply_command() -> cli::Command {
    cli::Command {
        name: "apply".into(),
        args: vec!["file.docx".into(), "plan.json|-".into()],
        json: true,
        results: APPLY_RESULTS,
        summary: "apply a plan of operations, all or nothing".into(),
        flags: vec![
            cli::Flag {
                name: "dry-run".into(),
                help: "do everything except write".into(),
                ..Default::default()
            },
            cli::out_flag(),
            changed_flag(),
            cli::Flag {
                name: "clock".into(),
                value: "rfc3339".into(),
                hidden: true,
                ..Default::default()
            },
        ],
        help: [
            r#"Applies a plan (a JSON file, or - for stdin) to the document and prints
what it did, each thing that is new or changed once: a paragraph as its id
and html, a new style as style: and its id, and id document with the
properties that changed. A renamed bookmark has was, its old address. A
row, column or table that is gone stands for what it held.
Without -o the document is replaced in place, atomically; --dry-run prints
the result and writes nothing. A plan that fails changes no file.

plan: {"author": "Ada", "change_mode": "track",
       "ops": [{"op": "text.replace", "at": "0A1B2C3D", "select": "teh", "with": "the"}]}

base, optional, is the hash docx read shows: the plan is refused if the
document has changed since. The other members:
"#,
            &cli::fields_help(&settings()),
            "\n",
            &docx_apply::hazards_help("docx"),
            r#"
A direct plan with a style of its own:
"styles":[{"id":"Callout","css":"font-weight:bold;margin-bottom:6pt;"}]
and then "style":"Callout" in paragraph.format, or <p data-style="Callout">.
Formatting on the text itself wins over its style.

`"#,
            &cli::spell("docx", "help ops"),
            "` lists the operations; `",
            &cli::spell("docx", "help <op>"),
            "` gives one;
`",
            &cli::spell("docx", "help schema"),
            "` prints the plan's JSON Schema.",
        ]
        .concat(),
        ..Default::default()
    }
}

/// opsIntro returns the text above the generated operation list.
pub(crate) fn ops_intro() -> String {
    [
        "Operations of a docx plan. Required fields first, optional in brackets.
at is an address as ",
        &cli::spell("docx", "read <file> --ids"),
        " shows it: a paragraph (0A1B2C3D), table:1,
table:1/row:2, table:1/column:3, table:1/row:2/cell:1, section:2,
comment:3, revision:7, bookmark:Name, 0A1B2C3D/equation:2, and
0A1B2C3D~2 for the second thing with one stored id. One that names
nothing is not_found, one of another form invalid_operation. A cell that
holds one paragraph is taken where a paragraph is; with several it is
ambiguous. as names what an operation makes (ASCII letters, digits, _
and -), and later operations address it: $name, $name/paragraph:2 for the
second paragraph of a list html, $name/row:1/cell:2 in a table. select is exact text of the
paragraph's final view: a tab is \\t, a line break \\n, an equation or
other placeholder U+FFFC; html is content in the HTML ",
        &cli::spell("docx", "read"),
        " shows; with
is plain text. Lengths are points.",
    ]
    .concat()
}

/// opDocs returns the reference of every operation `docx help ops` lists, as
/// help prints it: the facts crates/sdkgen generates the Python package's
/// plan builder from.
pub fn op_docs() -> Vec<cli::OpDoc> {
    let doc = |d: &docx_ops::OpDef| {
        let mut rules: Vec<String> = Vec::new();
        for r in &d.rules {
            // A rule several fields share (one per field) is listed once.
            if !rules.contains(&r.msg) {
                rules.push(r.msg.clone());
            }
        }
        let mut fields = docx_ops::field_docs(&*d.new_spec(), Some(&type_name));
        rules.extend(crate::refusals::refusals(d, &fields));
        name_lengths(&mut fields);
        cli::OpDoc {
            name: d.name.clone(),
            summary: d.description(),
            fields,
            rules,
            refuses: d.refuses.iter().map(|r| r.help()).collect(),
            example: cli::example(docs::DOCX_EXAMPLES, &d.name),
        }
    };
    docx_ops::ops().iter().map(doc).collect()
}

/// name_lengths names the type of a length, which an operation's decoder
/// takes with its unit too.
fn name_lengths(fields: &mut [cli::FieldDoc]) {
    for f in fields {
        f.type_ = f.type_.replace("points", "length");
        name_lengths(&mut f.fields);
    }
}

/// typeName names a field's type for the reference: the plan's own types
/// by what they hold.
pub(crate) fn type_name(t: &cli::Type) -> String {
    let t = t.deref();
    match t.name() {
        "Points" | "SignedPoints" => "points".into(),
        "ParagraphAddress" | "InsertAnchor" | "SectionAddress" | "CommentAddress"
        | "BookmarkAddress" | "EquationAddress" | "TextPlace" => "address".into(),
        "RevisionScope" | "ParagraphTargets" => "address or list of addresses".into(),
        "ParagraphContent" => "html, or a list of html".into(),
        "HighlightColor" | "RevisionAuthor" => "string".into(),
        _ => match t.elem() {
            Some(elem) if t.kind == cli::TypeKind::Slice => format!("list of {}", type_name(&elem)),
            _ => cli::type_name(&t),
        },
    }
}

/// opsHelp returns the full operations help text.
pub(crate) fn ops_help() -> String {
    cli::ops_help("docx", &ops_intro(), &op_docs())
}

/// opHelp returns the help text for one named operation and whether it exists.
pub(crate) fn op_help(name: &str) -> Option<String> {
    cli::find_op_help(&op_docs(), name)
}

/// applyResult is the edit result as the contract shapes it (section 4).
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct ApplyResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "author,omitempty")]
    pub author: String,
    #[tag(json = "change_mode")]
    pub change_mode: String,
    #[tag(json = "redline,omitempty")]
    pub redline: String,
    #[tag(json = "new_base,omitempty")]
    pub new_base: String,
    #[tag(json = "dry_run")]
    pub dry_run: bool,
    #[tag(json = "saved,omitempty")]
    pub saved: String,
    #[tag(json = "aliases")]
    pub aliases: BTreeMap<String, String>,
    #[tag(json = "changed")]
    pub changed: Vec<gostd::json::Value>,
    #[tag(json = "deleted")]
    pub deleted: Vec<String>,
    #[tag(json = "hazards")]
    pub hazards: Vec<docx_apply::Hazard>,
    #[tag(json = "parts")]
    pub parts: Vec<String>,
    #[tag(json = "unchanged")]
    pub unchanged: Unchanged,
}

/// Changes are the lists of the edit result.
pub(crate) struct Changes {
    pub changed: Vec<gostd::json::Value>,
    pub deleted: Vec<String>,
    pub hazards: Vec<docx_apply::Hazard>,
    /// kept counts the units the plan left as they were.
    pub kept: docx_apply::Kept,
}

impl Changes {
    /// of is what the run res did to a document that was before, with what
    /// changed by address alone when ids_only.
    pub fn of(
        res: &docx_apply::ApplyResult,
        before: &docx_apply::Things,
        ids_only: bool,
    ) -> Changes {
        let after = res.output.as_ref().map(docx_apply::things);
        let mut kept = docx_apply::Kept::default();
        let same_section =
            |old: &docx_read::Object, now: &docx_read::Object| res.same_section(old, now);
        let changes = docx_apply::Changes {
            changed: &res.changed,
            gone: &res.deleted,
            markup: Some(&res.markup),
            renamed: Some(&res.renamed),
            same_section: Some(&same_section),
            ids_only,
        };
        let (changed, deleted) = changes.lists(before, after.as_ref(), &mut kept);
        Changes {
            changed,
            deleted,
            hazards: res.hazards.clone(),
            kept,
        }
    }
}

/// contract_code maps the pipeline's own diagnostic codes onto the
/// contract's; a code that is already the contract's passes through, and
/// any other is operation_failed.
pub(crate) fn contract_code(code: &str) -> &'static str {
    const SHARED: [&str; 12] = [
        cli::CODE_NOT_FOUND,
        cli::CODE_AMBIGUOUS,
        cli::CODE_REFUSED_IN_MODE,
        cli::CODE_UNREADABLE_TARGET,
        cli::CODE_OPERATION_FAILED,
        cli::CODE_INVALID_OUTPUT,
        cli::CODE_INVALID_DOCUMENT,
        cli::CODE_STALE_BASE,
        cli::CODE_INVALID_OPERATION,
        cli::CODE_INVALID_PLAN,
        cli::CODE_USAGE,
        cli::CODE_INTERNAL,
    ];
    match code {
        "source_mismatch" => cli::CODE_STALE_BASE,
        "integrity_regression" => cli::CODE_INVALID_OUTPUT,
        "source_invalid" | "paragraph_id_allocation" | "paragraph_id_repair" => {
            cli::CODE_INVALID_DOCUMENT
        }
        "invalid_now" => cli::CODE_USAGE,
        _ => SHARED
            .into_iter()
            .find(|c| *c == code)
            .unwrap_or(cli::CODE_OPERATION_FAILED),
    }
}

/// refusals turns a rejected run's diagnostics into the contract's errors.
pub(crate) fn refusals(
    first: docx_apply::Diagnostic,
    more: Vec<docx_apply::Diagnostic>,
) -> gostd::Error {
    let all = std::iter::once(first).chain(more);
    cli::Errors(all.map(refusal).collect()).into()
}

/// refusal turns one diagnostic of a rejected run into the contract's error.
fn refusal(d: docx_apply::Diagnostic) -> cli::Error {
    let code = contract_code(&d.code);
    let path = if code == cli::CODE_USAGE {
        "--clock"
    } else {
        &d.path
    };
    cli::Error {
        detail: d.detail,
        hint: d.hint.into(),
        matches: d.matches,
        ..cli::Error::new(code, path, d.message)
    }
}

/// runApply applies the parsed plan to the document and writes its JSON result.
pub(crate) fn run_apply(
    p: &cli::Parsed,
    stdout: &mut dyn Write,
    ropt: &docx_read::Options,
) -> gostd::Result<()> {
    let text = cli::read_plan(&p.args[1], &mut std::io::stdin())?;
    let (plan, errs) = docx_ops::parse_plan(&text);
    let mut plan = match plan {
        Some(plan) if errs.is_empty() => plan,
        _ => return Err(errs.into()),
    };
    let path = &p.args[0];
    let input = docx_apply::Known::of(read_file(path)?);
    let base = input.hash();
    if let Some(e) = cli::check_hash(&plan.base.0, &base) {
        return Err(e.into());
    }
    plan.base.0 = base.clone(); // no base means the file as it is
    let dry_run = p.has("dry-run");
    let units_before = Rc::new(RefCell::new(docx_apply::Things::default()));
    let units = units_before.clone();
    let mut opt = docx_apply::Options::default();
    // One run commits: a refusal, at an operation or at the gate,
    // writes nothing, so no separate review is needed.
    opt.commit = !dry_run;
    opt.out = p.get("out").into();
    opt.now = p.get("clock").into();
    opt.preview_clock = dry_run; // a dry run stamps the real clock
    opt.view.equation = ropt.equation.clone();
    opt.known = Some(input.clone());
    opt.input = Some(Rc::new(move |d| {
        *units.borrow_mut() = docx_apply::things(d);
    }));
    let mut out = ApplyResult {
        base,
        author: plan.author.clone(),
        change_mode: plan.change_mode.0.clone(),
        redline: plan.redline.0.clone(),
        dry_run,
        ..Default::default()
    };
    let mut res = docx_apply::run(path, plan, &opt)?;
    if let Some(d) = res.diagnostic.take() {
        return Err(refusals(d, std::mem::take(&mut res.more)));
    }
    if !dry_run {
        if res.parts.is_empty() {
            out.new_base = out.base.clone(); // a plan that changes nothing writes nothing
        } else {
            out.saved = if opt.out.is_empty() {
                path.clone()
            } else {
                opt.out.clone()
            };
            // The hash of the file as it is now, which is the output's
            // unless something else wrote it.
            let output = res
                .snapshot
                .clone()
                .zip(res.output.as_ref())
                .map(|(bytes, d)| docx_apply::Known {
                    bytes,
                    sum: d.source,
                });
            out.new_base = match output {
                // Not a file to read back.
                Some(output) if opc::writes_into(&out.saved) => output.hash(),
                Some(output) => output.again(read_file(&out.saved)?).hash(),
                None => cli::hash(&read_file(&out.saved)?),
            };
        }
    }
    // unchanged: every part of the output not in parts is checked against
    // the input, on a dry run too (contract section 4).
    check_parts(
        &input.bytes,
        res.snapshot.as_ref(),
        &res.parts,
        &mut out.unchanged,
    )?;
    // The paragraphs apply compared (of the output, or of the input when
    // nothing changed), counted there once.
    out.unchanged.paragraphs = res.paragraphs - res.changed.len() as i64;
    let changes = Changes::of(&res, &units_before.take(), p.get("changed") == "ids");
    out.unchanged.keep(changes.kept);
    (out.changed, out.deleted, out.hazards) = (changes.changed, changes.deleted, changes.hazards);
    (out.aliases, out.parts) = (res.aliases, res.parts);
    p.write_result(stdout, &cli::marshal(&out)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusals_have_the_contracts_codes() {
        for (code, want) in [
            ("source_mismatch", "stale_base"),
            ("source_invalid", "invalid_document"),
            ("ambiguous", "ambiguous"),
            ("package_write", "operation_failed"),
            ("", "operation_failed"),
        ] {
            assert_eq!(contract_code(code), want, "{code}");
        }
        let d = docx_apply::Diagnostic {
            code: "invalid_now".into(),
            path: "now".into(),
            message: "m".into(),
            ..Default::default()
        };
        let e = refusal(d);
        assert_eq!(
            (e.code.as_str(), e.path.as_str(), e.message.as_str()),
            ("usage", "--clock", "m")
        );
    }

    #[test]
    fn every_operation_has_a_reference_entry() {
        let docs = op_docs();
        assert_eq!(docs.len(), docx_ops::ops().len());
        let insert = docs.iter().find(|d| d.name == "paragraph.insert").unwrap();
        let types: Vec<_> = insert
            .fields
            .iter()
            .take(3)
            .map(|f| f.type_.as_str())
            .collect();
        assert_eq!(types, ["address", "string", "html, or a list of html"]);
        assert_eq!(insert.fields[1].enum_, ["before", "after"]);
        assert!(op_help("paragraph.insert").is_some() && op_help("paragraph.nope").is_none());
        let format = op_help("paragraph.format").unwrap();
        assert!(format.contains(" list of style|alignment|"), "{format}");
    }
}
