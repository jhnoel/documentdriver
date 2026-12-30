use crate::*;
use docx_create::BLANK_PARAGRAPH;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::rc::Rc;

/// The keys of what create prints.
const CREATE_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &cli::CREATE_KEYS,
    keys: &[
        cli::maybe(
            "author",
            "the name on tracked changes and comments, when the plan gives one",
        ),
        cli::key("change_mode", "track or direct, as the plan says"),
        cli::maybe("redline", "diff or exact, when the plan sets it"),
        cli::key(
            "contents",
            "how much the body holds: {\"paragraphs\", \"tables\", \"pictures\"}",
        ),
    ],
}];

/// createCommand is the grammar and help of docx create.
pub(crate) fn create_command() -> cli::Command {
    let flag = |name: &str, value: &str, help: &str| cli::Flag {
        name: name.into(),
        value: value.into(),
        help: help.into(),
        ..Default::default()
    };
    cli::Command {
        name: "create".into(),
        no_document: true,
        optional: vec!["plan.json|-".into()],
        json: true,
        results: CREATE_RESULTS,
        summary: "write a new document, optionally with a plan applied".into(),
        flags: vec![
            flag("dry-run", "", "check and write nothing"),
            cli::required_out_flag(),
            flag("html", "doc.html|-", "the body of the new document"),
            cli::Flag {
                hidden: true,
                ..flag("clock", "rfc3339", "")
            },
        ],
        help: create_help(),
        ..Default::default()
    }
}

/// create_help is the text of docx create's help.
fn create_help() -> String {
    format!(
        r#"Writes a new document and applies the plan to it when one is given. The
document has one empty paragraph, {BLANK_PARAGRAPH}, on Letter paper with margins
of 72 points, or with --html the body the HTML gives. The plan must not have
base, and may leave change_mode out: it is then direct.

changed is what the plan changed, not what the HTML gave.

A plan for a new document:
{{"ops": [
  {{"op": "paragraph.replace", "at": "{BLANK_PARAGRAPH}", "html": "<h1>Report</h1>"}},
  {{"op": "paragraph.insert", "at": "{BLANK_PARAGRAPH}", "position": "after",
   "html": ["First.", "Second."], "as": "text"}},
  {{"op": "table.insert", "at": "$text/paragraph:2", "position": "after",
   "cells": [["Rent", "1200"]]}}
]}}

--html takes the dialect {read} shows ({html}).

{scope}"#,
        read = cli::spell("docx", "read"),
        html = cli::spell("docx", "help html"),
        scope = docx_create::scope(),
    )
}

/// CreateResult is what create prints: the edit result without base, and
/// contents.
#[derive(Default, godrive::ToJson)]
struct CreateResult {
    #[tag(json = "author,omitempty")]
    author: String,
    #[tag(json = "change_mode")]
    change_mode: String,
    #[tag(json = "redline,omitempty")]
    redline: String,
    #[tag(json = "new_base,omitempty")]
    new_base: String,
    #[tag(json = "dry_run")]
    dry_run: bool,
    #[tag(json = "saved,omitempty")]
    saved: String,
    #[tag(json = "aliases")]
    aliases: BTreeMap<String, String>,
    #[tag(json = "changed")]
    changed: Vec<gostd::json::Value>,
    #[tag(json = "deleted")]
    deleted: Vec<String>,
    #[tag(json = "hazards")]
    hazards: Vec<docx_apply::Hazard>,
    #[tag(json = "parts")]
    parts: Vec<String>,
    #[tag(json = "contents")]
    contents: CreateContents,
}

/// CreateContents counts what the new document's body holds.
#[derive(Default, godrive::ToJson)]
struct CreateContents {
    #[tag(json = "paragraphs")]
    paragraphs: i64,
    #[tag(json = "tables")]
    tables: i64,
    #[tag(json = "pictures")]
    pictures: i64,
}

/// html_text is the HTML as text. Bytes that are not UTF-8 are refused as
/// create refuses a character a document cannot store: whichever comes
/// first in the input is the one named.
fn html_text(b: &[u8]) -> gostd::Result<&str> {
    std::str::from_utf8(b).map_err(|e| {
        let n = e.valid_up_to();
        let mut fault = cli::char_fault("html", &String::from_utf8_lossy(&b[..n]));
        if fault.is_empty() {
            fault = format!("html is not valid UTF-8 at byte {n}");
        }
        cli::Error::new(cli::CODE_INVALID_OPERATION, "html", fault).into()
    })
}

/// read_html is the HTML named by --html: a file, or stdin for "-".
fn read_html(name: &str) -> gostd::Result<Vec<u8>> {
    let html = if name == "-" {
        let mut b = Vec::new();
        std::io::stdin()
            .read_to_end(&mut b)
            .map(|_| b)
            .map_err(|e| gostd::errors::path_error("read", "/dev/stdin", e))
    } else {
        docx_apply::read_input(name)
    };
    html.map_err(|err| cli::err!(cli::CODE_IO, "--html", "read the HTML: {err}").into())
}

/// build is the document whose body is html, and what it holds. What it
/// cannot build is refused, every such fault together.
fn build(html: &[u8]) -> gostd::Result<(Vec<u8>, docx_create::Written)> {
    docx_create::build_counted(html_text(html)?).map_err(|err| {
        if let Some(several) = err.with_as(docx_create::Errors::clone) {
            let entry =
                |e: docx_create::Error| cli::Error::new(&e.code, &e.path, e.msg).with_hint(e.hint);
            return cli::Errors(several.0.into_iter().map(entry).collect()).into();
        }
        match err.with_as(docx_create::Error::clone) {
            Some(refused) => cli::Error {
                cause: Some(err),
                ..cli::Error::new(&refused.code, &refused.path, refused.msg).with_hint(refused.hint)
            }
            .into(),
            None if err.is(&opc::err_limit()) => cli::wrap(cli::CODE_INVALID_DOCUMENT, "", err),
            None => err,
        }
    })
}

/// read_create_plan is the plan at name, for a new document.
fn read_create_plan(name: &str) -> gostd::Result<docx_ops::Plan> {
    let text = cli::read_plan(name, &mut std::io::stdin())?;
    if text.trim_ascii_start().starts_with(b"<") {
        let msg = "the plan is HTML, not JSON: give the body of a new document as --html <file>";
        return Err(cli::Error::new(cli::CODE_USAGE, "", msg).into());
    }
    match docx_ops::parse_create_plan(&text) {
        (Some(plan), errs) if errs.is_empty() => Ok(plan),
        (_, errs) => Err(errs.into()),
    }
}

/// run_create builds the new document, applies the plan to it and writes the
/// JSON result.
pub(crate) fn run_create(
    p: &cli::Parsed,
    stdout: &mut dyn Write,
    ropt: &docx_read::Options,
) -> gostd::Result<()> {
    let (out, html, dry_run) = (p.created("document")?, p.get("html"), p.has("dry-run"));
    let plan = p.args.first().map(String::as_str);
    if html == "-" && plan == Some("-") {
        let msg = "the plan and the HTML cannot both be stdin: give one as a file";
        return Err(cli::Error::new(cli::CODE_USAGE, "--html", msg).into());
    }
    let plan = plan.map(read_create_plan).transpose()?;
    let (doc, mut written) = if p.has("html") {
        build(&read_html(html)?)?
    } else {
        let blank = docx_create::blank()?;
        let written = docx_create::Written::of(&*docx_model::open_document(&blank)?);
        (blank, written)
    };
    let mut result = CreateResult {
        dry_run,
        change_mode: docx_ops::MODE_DIRECT.into(),
        ..Default::default()
    };
    let mut doc = Rc::new(doc);
    if let Some(plan) = plan {
        (result.author, result.change_mode) = (plan.author.clone(), plan.change_mode.0.clone());
        result.redline = plan.redline.0.clone();
        let res = apply_new(&mut result, &doc, plan, p.get("clock"), ropt)?;
        if let Some(bytes) = res.snapshot {
            doc = bytes;
        }
        if let Some(d) = &res.output {
            written = docx_create::Written::of(d);
        }
    }
    result.contents = CreateContents {
        paragraphs: written.paragraphs,
        tables: written.tables,
        pictures: written.pictures,
    };
    if !dry_run {
        opc::write_file(out, &doc, 0o644).map_err(|err| cli::wrap(cli::CODE_IO, "-o", err))?;
        (result.saved, result.new_base) = (out.into(), cli::hash(&doc));
    }
    p.write_result(stdout, &cli::marshal(&result)?)
}

/// apply_new applies plan to the new document doc, with the time clock (the
/// real one for ""), and puts what it did in result.
fn apply_new(
    result: &mut CreateResult,
    doc: &Rc<Vec<u8>>,
    mut plan: docx_ops::Plan,
    clock: &str,
    ropt: &docx_read::Options,
) -> gostd::Result<docx_apply::ApplyResult> {
    let input = docx_apply::Known::shared(doc.clone());
    plan.base.0 = input.hash();
    let units = Rc::new(RefCell::new(docx_apply::Things::default()));
    let before = units.clone();
    let mut opt = docx_apply::Options::default();
    (opt.now, opt.preview_clock) = (clock.into(), true);
    opt.view.equation = ropt.equation.clone();
    opt.input = Some(Rc::new(move |d| {
        *units.borrow_mut() = docx_apply::things(d)
    }));
    let mut res = docx_apply::run_new(&input, plan, &opt)?;
    if let Some(d) = res.diagnostic.take() {
        return Err(refusals(d, std::mem::take(&mut res.more)));
    }
    let changes = Changes::of(&res, &before.take(), false);
    (result.changed, result.deleted, result.hazards) =
        (changes.changed, changes.deleted, changes.hazards);
    (result.aliases, result.parts) = (
        std::mem::take(&mut res.aliases),
        std::mem::take(&mut res.parts),
    );
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_byte_that_cannot_be_stored_is_named() {
        let fault = |b: &[u8]| {
            html_text(b)
                .unwrap_err()
                .with_as(cli::Error::clone)
                .unwrap()
        };
        for (html, want) in [
            (&b"<p>a\xffb</p>"[..], "html is not valid UTF-8 at byte 4"),
            (b"<p>\xe2\x82</p>", "html is not valid UTF-8 at byte 3"),
            (b"\xff\x01", "html is not valid UTF-8 at byte 0"),
            (
                b"<p>a\x01b\xff</p>",
                "html holds the character U+0001 at byte 4, which a document cannot store (XML has no such character)",
            ),
        ] {
            let e = fault(html);
            assert_eq!(
                (e.code.as_str(), e.path.as_str(), e.message.as_str()),
                ("invalid_operation", "html", want)
            );
        }
        assert_eq!(
            html_text("<p>\u{fffd}</p>".as_bytes()).unwrap(),
            "<p>\u{fffd}</p>"
        );
    }
}
