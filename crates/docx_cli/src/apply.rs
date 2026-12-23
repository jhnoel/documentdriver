use crate::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;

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
            "Applies a plan (a JSON file, or - for stdin) to the document and prints
the edit result: base and new_base (the file's hash before and after), the
addresses given to aliases, every changed unit as ",
            &cli::spell("docx", "read"),
            r#" shows it (a
paragraph as its id and html, a table, a section, a comment thread),
deleted addresses, hazards (the findings of the integrity check on the
parts the plan touched, and text direction a header or footer written
anew lost) and the parts changed. Without -o the document is
replaced in place, atomically; --dry-run prints the result and writes
nothing. A plan that fails changes no file.

plan: {"author": "Ada", "change_mode": "track",
       "ops": [{"op": "text.replace", "at": "0A1B2C3D", "select": "teh", "with": "the"}]}
change_mode is track (record revisions) or direct. author is required when
the plan tracks changes or adds a comment. base is optional: the hash docx
read shows; the plan is refused if the document has changed. redline is how
a tracked replacement is marked: auto (default) marks the words that differ,
exact strikes the whole old text and inserts the whole new text.

A direct plan can add persistent styles before its operations:
"styles":[{"id":"Callout","css":"font-weight:bold;margin-bottom:6pt;"}]
Use a new name. Reuse it with paragraph.format style or <p data-style="Callout">.
paragraph.format at accepts one address or a nonempty list. Use based_on to
inherit from an existing or earlier style of the same type. For inline styles
use type "character" with text.format style or <span data-style="Key">.
Existing direct formatting takes precedence.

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
        &cli::spell("docx", "read"),
        " shows it: a paragraph (0A1B2C3D), table:1,
table:1/row:2, table:1/column:3, table:1/row:2/cell:1, section:2,
comment:3, revision:7, bookmark:Name, 0A1B2C3D/equation:2. A cell that
holds one paragraph is taken where a paragraph is; with several it is
ambiguous. as names what an operation makes (ASCII letters, digits, _
and -), and later operations address it: $name, $name/paragraph:2 for the
second paragraph of a list html, $name/row:1/cell:2 in a table. select is exact text of the
paragraph's final view; html is content in the HTML ",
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
        rules.extend(d.refuses.iter().map(|r| r.help()));
        cli::OpDoc {
            name: d.name.clone(),
            summary: d.description(),
            fields: cli::field_docs(&*d.new_spec(), Some(&type_name)),
            rules,
            example: cli::example(docs::DOCX_EXAMPLES, &d.name),
        }
    };
    docx_ops::ops().iter().map(doc).collect()
}

/// typeName names a field's type for the reference: the plan's own types
/// by what they hold.
pub(crate) fn type_name(t: &cli::Type) -> String {
    let t = t.deref();
    match t.name() {
        "Points" | "SignedPoints" => "points".into(),
        "ParagraphAddress" | "InsertAnchor" | "SectionAddress" | "CommentAddress"
        | "BookmarkAddress" | "EquationAddress" => "address".into(),
        "RevisionScope" | "ParagraphTargets" => "address or list of addresses".into(),
        "ParagraphContent" => "html, or a list of html".into(),
        "InsertPosition" => "before|after".into(),
        "Redline" => "auto|exact".into(),
        "ChromeKind" => "default|first|even".into(),
        "CommentStatus" => "open|resolved".into(),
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

/// htmlHelp is `docx help html`.
pub(crate) fn html_help() -> String {
    [
        "HTML in docx results and plans (docs/contract.md, section 7).

",
        &cli::spell("docx", "read"),
        r#" writes the document as HTML in markup; a plan writes content in
html. The input is HTML5: end tags HTML makes optional may be left out,
<br> needs no slash, attribute values need no quotes, named character
references work. Anything the document cannot store is refused, never
dropped: an unknown element, an end tag with nothing to close, an element
left open, a comment, a style on an element that has no formatting.

Elements a plan may write:
  <p>, <h1>..<h6>            a paragraph (h1..h6 by style)
  <ul>, <ol start type>, <li> lists
  <b> <strong> <i> <em> <u> <s> <strike> <sup> <sub> <mark>, <span style>
  <span data-style="Key">    a declared character style
  <a href>                   a hyperlink
  <br>                       a line break
  <table> <tr> <td> <th>     a table (no formatting attributes: use
                             table.format, row.format, cell.format)
  <equation display="inline|block">LaTeX</equation>
  <image src="data:<mime>;base64,..."/>
  <footnote>inline content</footnote>, <endnote>inline content</endnote>
                             a new footnote (endnote): its reference where
                             it stands, its content (inline, no image, no
                             note) the note's text; in a body paragraph
                             only (create, paragraph.insert,
                             paragraph.replace, text.insert), not in a
                             header, footer, text box, table.insert cell
                             or note
  <header> <footer> <section/> <page-number/> <page-count/>
                             only where an operation takes a whole document

A paragraph's html (paragraph.insert, each value or list item) is one
<p> or <h1>..<h6> as read shows it, whose style and paragraph CSS become
the paragraph's (id and the other data- attributes ignored), or bare
inline content, the content alone. Two paragraphs in one value are
refused: one paragraph per html value; use the list form for several.
In create, a top-level <equation display="block"> is a paragraph of its
own; an inline equation goes inside a <p>. text.insert's html is text,
<br>, <footnote> and <endnote> only.

Notes: read shows an existing note's reference as a placeholder, <sup
data-note data-note-id data-ref>, and its content in <aside data-notes>
(each paragraph with its id). Send the <sup> back to keep the note; a
<footnote> is only for a new note. Edit a note's text with the text ops
at its paragraph's id. create takes read's whole markup of a document
with notes: each <sup> with its note in the <aside> becomes a new
footnote or endnote with those paragraphs and tables (a note opens with
the paragraph holding its mark). The mark of a new note is <opaque
data-kind="note-mark">; a data-ref on it, as read shows, is accepted
and not used. paragraph.insert and paragraph.replace take the same form
for new notes: a <sup data-note data-note-id> with no data-ref and,
after the paragraph, its note in an <aside data-notes>, paragraphs only
(create also takes tables); a kept reference's note may be sent back
in the aside only as read shows it. paragraph.insert refuses a <sup
data-note> with data-ref: it names a note of the document; leave out
data-ref for a new note. A <footnote> is the short form of a note of
one paragraph: it holds inline content only.

Placeholders: content the HTML cannot edit (a drawing, a chart, an
object, a symbol, a note reference, a field, a content control, a ruby,
alternate content, an unknown element) carries its address in data-ref,
0A1B2C3D/opaque:N (opaque:N in a header or footer, counted across it):
on its rendering where read has one (<img>, <sup data-note>, <span
data-field>, a <span data-kind> around a content control's text), else
as an empty <opaque data-ref data-kind></opaque>. Sent back, any element
with that data-ref is that content, kept byte for byte and moved where
the html puts it; its text and other attributes are read's and cannot
be edited there. An <opaque> without data-ref (but a new note's mark),
or one naming nothing in the content being replaced, is refused. A replace or set op whose html
leaves out a placeholder or equation of the content it replaces is
refused unless its delete field lists the address.

Attributes: id is an element's address (a paragraph's id, table:1,
table:1/row:2, table:1/row:2/cell:1); data-ref on an equation is its
address (0A1B2C3D/equation:1; equation:N in a header or footer). data-style sets a paragraph or
character style by id. The other data- attributes read writes
(data-marker, data-author, data-revision, data-level, ...)
describe the document: send them back as read shows them, or leave them
out; they are not instructions. An attribute the input does not know is
refused by name, including the data-docx- names of docxdriver.
"#,
    ]
    .concat()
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
    pub hazards: Vec<Hazard>,
    #[tag(json = "parts")]
    pub parts: Vec<String>,
    #[tag(json = "unchanged")]
    pub unchanged: Unchanged,
}

/// Hazard is a finding of the integrity check on a part the plan touched.
#[derive(Clone, Default, godrive::ToJson)]
pub(crate) struct Hazard {
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "id")]
    pub id: String,
    #[tag(json = "detail")]
    pub detail: String,
    #[tag(json = "new")]
    pub new: bool,
}

/// Changes are the lists of the edit result.
pub(crate) struct Changes {
    pub changed: Vec<gostd::json::Value>,
    pub deleted: Vec<String>,
    pub hazards: Vec<Hazard>,
    /// kept counts the units the plan left as they were.
    pub kept: docx_apply::Kept,
}

impl Changes {
    /// of is what the run res did to a document whose units were before, with
    /// what changed by address alone when ids_only.
    pub fn of(
        res: &docx_apply::ApplyResult,
        before: &docx_read::Object,
        ids_only: bool,
    ) -> Changes {
        let after = res.output.as_ref().map(|d| docx_read::units(d));
        let mut kept = docx_apply::Kept::default();
        let same_section =
            |old: &docx_read::Object, now: &docx_read::Object| res.same_section(old, now);
        let (changed, deleted) = docx_apply::unit_changes(
            before,
            after.as_ref(),
            &res.changed,
            &res.deleted,
            &res.markup,
            ids_only,
            Some(&same_section),
            &mut kept,
        );
        let hazard = |h: &docx_apply::Hazard| Hazard {
            kind: h.kind.clone(),
            id: h.id.strip_prefix('/').unwrap_or(&h.id).into(),
            detail: h.detail.clone(),
            new: h.new,
        };
        Changes {
            changed,
            deleted,
            hazards: res.hazards.iter().map(hazard).collect(),
            kept,
        }
    }
}

/// contract_code maps the pipeline's own diagnostic codes onto the
/// contract's; a code that is already the contract's passes through, and
/// any other is operation_failed.
pub(crate) fn contract_code(code: &str) -> &'static str {
    const CONTRACT: [&str; 12] = [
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
        _ => CONTRACT
            .into_iter()
            .find(|c| *c == code)
            .unwrap_or(cli::CODE_OPERATION_FAILED),
    }
}

/// refusal turns a rejected run's diagnostic into the contract's error.
pub(crate) fn refusal(d: docx_apply::Diagnostic) -> gostd::Error {
    let code = contract_code(&d.code);
    let path = if code == cli::CODE_USAGE {
        "--clock"
    } else {
        &d.path
    };
    cli::Error {
        detail: d.detail,
        matches: d.matches,
        ..cli::Error::new(code, path, d.message)
    }
    .into()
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
    let units_before = Rc::new(RefCell::new(docx_read::Object::new()));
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
        let read = docx_read::units(d);
        *units.borrow_mut() = read;
    }));
    let mut out = ApplyResult {
        base,
        author: plan.author.clone(),
        change_mode: plan.change_mode.0.clone(),
        dry_run,
        ..Default::default()
    };
    let mut res = docx_apply::run(path, plan, &opt)?;
    if let Some(d) = res.diagnostic.take() {
        return Err(refusal(d));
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
        let e = refusal(d).with_as(cli::Error::clone).unwrap();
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
        assert_eq!(
            types,
            ["address", "before|after", "html, or a list of html"]
        );
        assert!(op_help("paragraph.insert").is_some() && op_help("paragraph.nope").is_none());
        let format = op_help("paragraph.format").unwrap();
        assert!(format.contains(" list of style|alignment|"), "{format}");
    }
}
