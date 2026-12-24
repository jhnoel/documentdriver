//! What the docx law suites share, and the laws of settling revisions.
use crate::affected_law_test::same_affected;
use crate::*;
use docx_model as model;
use gostd::Result;
use laws::{ModeClass, ModeSuite, TempDir};
use ooxml_tree::{Document, Node};
use std::rc::Rc;

/// LAW_AUTHOR is the author the law plans write as.
pub(crate) const LAW_AUTHOR: &str = "Law Author";

/// view_opt renders the reports' markup with the CLI's equation converter.
pub(crate) fn view_opt() -> docx_view::Options {
    docx_view::Options {
        equation: Some(Rc::new(|n: Node| docx_math::omml_to_la_te_x(n))),
        ..Default::default()
    }
}

/// Refusal is a plan the pipeline rejected.
#[derive(Debug)]
pub(crate) struct Refusal(pub(crate) Diagnostic);

impl gostd::ErrorValue for Refusal {
    fn message(&self) -> String {
        format!("{}: {}", self.0.code, self.0.message)
    }
}

/// Reports whether the document, not the plan's shape, refused the plan: a
/// law's plan that is malformed tests nothing.
pub(crate) fn refused(e: &gostd::Error) -> bool {
    refusal(e).is_some_and(|d| d.code != cli::CODE_INVALID_PLAN)
}

/// refusal is the diagnostic of a plan the pipeline rejected.
pub(crate) fn refusal(e: &gostd::Error) -> Option<Diagnostic> {
    e.find::<Refusal>()
        .map(|r| r.downcast_ref::<Refusal>().expect("a Refusal").0.clone())
}

/// run_text runs the plan text on the document at path, checking on the
/// way that the lazy gate is the eager one and that the narrowed list of
/// changed paragraphs is the full one.
pub(crate) fn run_text(path: &str, text: &str, opt: Options) -> Result<ApplyResult> {
    let (plan, errs) = docx_ops::parse_plan(text.as_bytes());
    let Some(plan) = plan.filter(|_| errs.0.is_empty()) else {
        let e = &errs.0[0];
        let diagnostic = Diagnostic {
            code: e.code.to_string(),
            message: e.message.to_string(),
            path: e.path.to_string(),
            ..Default::default()
        };
        return Ok(ApplyResult {
            outcome: REJECTED,
            diagnostic: Some(diagnostic),
            ..Default::default()
        });
    };
    run(
        path,
        plan,
        &Options {
            gate: Some(Rc::new(lazy_is_eager)),
            cross_check: true,
            ..opt
        },
    )
}

/// lazy_is_eager is the commit gate that also runs the reference one, eager
/// and serialising the working trees again, and fails the run when they
/// disagree: checking the input only when the output has findings, and
/// trusting the sealed bytes to be the trees', give the same findings and
/// the same refusal.
fn lazy_is_eager(
    before: &[u8],
    after: &[u8],
    ws: &dyn docx_integrity::Workspace,
    log: &docx_integrity::OpLog,
    o: &docx_integrity::GateOptions,
) -> Result<Rc<docx_integrity::Findings>> {
    let lazy = docx_integrity::gate_edit_with(before, after, ws, log, o);
    let eager = docx_integrity::gate_edit_with(
        before,
        after,
        ws,
        log,
        &docx_integrity::GateOptions {
            eager: true,
            sealed: false,
            mark: None,
            limits: o.limits,
        },
    );
    match (&lazy, &eager) {
        (Ok(a), Ok(b)) => {
            let sorted = |f: &docx_integrity::Findings| {
                let mut out: Vec<String> = f
                    .instances()
                    .iter()
                    .map(|i| format!("{} {} {:?}", i.finding.part, i.finding.message, i.nodes))
                    .collect();
                out.sort();
                out
            };
            if sorted(a) != sorted(b) {
                return Err(gostd::errorf!(
                    "lazy gate findings {:?}, eager {:?}",
                    sorted(a),
                    sorted(b)
                ));
            }
        }
        (Err(a), Err(b)) if a.to_string() == b.to_string() => {}
        _ => {
            return Err(gostd::errorf!(
                "lazy gate {:?}, eager {:?}",
                lazy.as_ref().err(),
                eager.as_ref().err()
            ));
        }
    }
    lazy
}

/// same_hazards checks a run's hazards against a full check of its
/// snapshot, and its markup (same_affected).
pub(crate) fn same_hazards(r: &ApplyResult) -> Result<()> {
    same_affected(r)?;
    let Some(snapshot) = &r.snapshot else {
        return Ok(());
    };
    let changed = |part: &str| {
        r.parts
            .iter()
            .any(|p| plan::part_key(p) == plan::part_key(part))
    };
    let hazard = |k: docx_integrity::Finding| {
        let (reason, detail) = k
            .message
            .split_once(": ")
            .unwrap_or((&k.message, &k.message));
        Hazard {
            kind: "defect".into(),
            at: docx_model::rooted(&k.part),
            new: false,
            reason: reason.into(),
            detail: detail.into(),
        }
    };
    let want: Vec<Hazard> = docx_integrity::check(snapshot)
        .kinds()
        .into_iter()
        .filter(|k| changed(&k.part))
        .map(hazard)
        .collect();
    // A new one is a loss an operation reports, not a finding.
    if r.hazards.iter().filter(|h| !h.new).eq(&want) {
        Ok(())
    } else {
        Err(gostd::errorf!(
            "hazards {:?}, a full check gives {:?}",
            r.hazards,
            want
        ))
    }
}

/// read_file is the bytes of the file at path.
pub(crate) fn read_file(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// main_xml is the main document part of the file at path.
pub(crate) fn main_xml(path: &str) -> String {
    let d = docx_model::open_document(&read_file(path)).unwrap();
    String::from_utf8(d.xml.root().unwrap().bytes()).unwrap()
}

/// run_plan reviews and commits ops (a JSON array) in mode on a copy of src
/// written to dst.
pub(crate) fn run_plan(src: &str, dst: &str, mode: &str, ops: &str) -> Result<()> {
    if src != dst {
        laws::copy_file(src, dst)?;
    }
    let mut ops = ops.to_string();
    if mode == laws::DIRECT {
        // Only a tracked plan says how its changes are marked.
        for redline in ["diff", "exact"] {
            ops = ops.replace(&format!(r#""redline":"{redline}","#), "");
        }
    }
    let text = format!(
        r#"{{"base":"{}","author":"{LAW_AUTHOR}","change_mode":"{mode}","ops":{ops}}}"#,
        docx_read::source_hash(&read_file(dst))
    );
    for commit in [false, true] {
        let now = if commit { "2026-01-01T00:00:00Z" } else { "" };
        let r = run_text(
            dst,
            &text,
            Options {
                commit,
                now: now.into(),
                view: view_opt(),
                ..Default::default()
            },
        )?;
        if r.outcome == REJECTED {
            return Err(gostd::Error::of(Refusal(
                r.diagnostic.expect("a rejection has a diagnostic"),
            )));
        }
        if commit {
            same_hazards(&r)?;
        }
    }
    Ok(())
}

/// project is what a document means through the read side: the HTML
/// projection in the three views and the revision, comment and bookmark
/// listings, without the input hash.
pub(crate) fn project(path: &str) -> Result<String> {
    let b = read_file(path);
    let mut out = String::new();
    for (kind, view) in [
        ("document", ""),
        ("document", "final"),
        ("document", "original"),
        ("revisions", ""),
        ("comments", ""),
        ("bookmarks", ""),
    ] {
        let opt = docx_read::Options {
            equation: Some(Rc::new(|n: Node| docx_math::omml_to_la_te_x(n))),
            ..Default::default()
        };
        let mut o = docx_read::read(&b, kind, view, &opt)?.object();
        o.remove("base");
        o.remove("id_repairs_needed");
        out += &docx_read::encode(&gostd::json::Value::Object(o), false)?;
        out.push('\n');
    }
    Ok(out)
}

/// settle_file settles every revision of src into dst through the
/// pipeline; a refusal leaves dst a copy.
pub(crate) fn settle_file(src: &str, dst: &str, accept: bool) -> Result<()> {
    let action = if accept { "accept" } else { "reject" };
    match run_plan(
        src,
        dst,
        laws::DIRECT,
        &format!(r#"[{{"op":"revision.{action}","all":true}}]"#),
    ) {
        Err(e) if refusal(&e).is_some() => Ok(()),
        r => r,
    }
}

/// accept_authored accepts the law author's revisions of src in its story
/// parts, writing dst.
pub(crate) fn accept_authored(src: &str, dst: &str) -> Result<()> {
    let authored = |n: Node| model::attr(n, "author").as_deref() == Some(LAW_AUTHOR);
    settle_stories(
        src,
        dst,
        &docx_revise::Options {
            accept: true,
            select: Some(Rc::new(authored)),
            ..Default::default()
        },
    )
}

/// authored_story reports whether a part is a story operations write in.
fn authored_story(doc: Document) -> bool {
    docx_edit::units().has_units(doc)
        || doc
            .root()
            .is_some_and(|r| model::is_w(r, "footnotes") || model::is_w(r, "endnotes"))
}

/// settle_stories settles the revisions opt selects in every story part of
/// src (body, headers, footers, footnotes and endnotes), writing dst.
pub(crate) fn settle_stories(src: &str, dst: &str, opt: &docx_revise::Options) -> Result<()> {
    laws::copy_file(src, dst)?;
    let mut opened = None;
    let tx = plan::begin(
        dst,
        &mut |pkg| {
            let ws =
                docx_edit::new(pkg, docx_edit::Options::default()).expect("the law inputs open");
            opened = Some(ws.clone());
            ws
        },
        &[],
    )?;
    let ws = opened.expect("begin opens the workspace");
    for name in ws.package().names() {
        let Ok(doc) = ws.tree(&name) else { continue };
        if doc.root().is_none() || !authored_story(doc) {
            continue;
        }
        let x = model::XML { doc };
        let scope = docx_revise::scope(&x).expect("a story has a root");
        docx_revise::settle(&ws.core().story(&name, &name, scope), scope, opt)?;
    }
    // Settling a note reference away deletes its note, as revision.accept
    // and revision.reject do (docs/contract.md, a note goes with its last
    // reference).
    ws.drop_unreferenced_notes()?;
    tx.commit()
}

/// mode_suite is the change-mode suite of the plan ops, of class class.
pub(crate) fn mode_suite<'a>(
    name: impl Into<String>,
    class: ModeClass,
    ops: impl Into<String>,
) -> ModeSuite<'a> {
    let ops = ops.into();
    ModeSuite {
        name: name.into(),
        class,
        apply: Box::new(move |src, dst, mode| run_plan(src, dst, mode, &ops)),
        refused: Box::new(refused),
        guarded: None,
        project: Box::new(project),
        settle: Box::new(settle_file),
        accept_authored: Some(Box::new(accept_authored)),
    }
}

/// fixture is the path of the authored document testdata/docx/name.
pub(crate) fn fixture(name: &str) -> String {
    format!("{}/../../testdata/docx/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// stored_ids returns a copy of input whose paragraph ids are all stored (a
/// direct paragraph.format of its first body paragraph saves them): the
/// value laws' untargeted check holds a save to the target's own bytes, and
/// storing the ids is the one change a save makes beyond them.
pub(crate) fn stored_ids(input: &str) -> laws::Private {
    let doc = laws::private(input);
    let d = docx_model::open_document(&read_file(input)).unwrap_or_else(|e| panic!("{input}: {e}"));
    if !d.para_ids().repaired.is_empty()
        && let Some(id) = body_paragraph_ids(input).first()
    {
        run_plan(
            &doc.path,
            &doc.path,
            laws::DIRECT,
            &format!(r#"[{{"op":"paragraph.format","at":"{id}","alignment":"center"}}]"#),
        )
        .unwrap_or_else(|e| panic!("{input}: ids not stored: {e}"));
    }
    doc
}

/// law_inputs are the authored fixtures the suites run on, in Go's order:
/// rich.docx and the write fixtures (revisions of several authors,
/// sections, tables, comments).
pub(crate) fn law_inputs() -> [String; 3] {
    let source = |name: &str| {
        format!(
            "{}/../../tools/conformance/docx/sources/{name}",
            env!("CARGO_MANIFEST_DIR")
        )
    };
    [
        fixture("rich.docx"),
        source("mixed.docx"),
        source("sections.docx"),
    ]
}

/// project_no_source is project without any input hash: two files that mean
/// the same project the same.
pub(crate) fn project_no_source(path: &str) -> Result<String> {
    let text = project(path)?;
    let mut parts = text.split(r#""source":"sha256:"#);
    let mut out = parts.next().unwrap_or_default().to_string();
    for p in parts {
        out += r#""source":""#;
        out += p.trim_start_matches(|c: char| c.is_ascii_hexdigit());
    }
    Ok(out)
}

/// accept_authored_joined is accept_authored for operations whose accepted
/// revisions join paragraphs: the joins go through the workspace, as
/// direct mode's do, so a joined paragraph keeps the identity direct mode
/// gives it, and the ids are persisted as a save does.
pub(crate) fn accept_authored_joined(src: &str, dst: &str) -> Result<()> {
    laws::copy_file(src, dst)?;
    let mut opened = None;
    let tx = plan::begin(
        dst,
        &mut |pkg| {
            let ws =
                docx_edit::new(pkg, docx_edit::Options::default()).expect("the law inputs open");
            opened = Some(ws.clone());
            ws
        },
        &[],
    )?;
    let ws = opened.expect("begin opens the workspace");
    let joining = ws.clone();
    let opt = docx_revise::Options {
        accept: true,
        drop_emptied_links: true,
        select: Some(Rc::new(|n: Node| {
            model::attr(n, "author").as_deref() == Some(LAW_AUTHOR)
        })),
        join: Some(Rc::new(
            move |h: &ooxml_edit::Handle, survivor: Node, absorbed: Node, restored: bool| {
                joining
                    .join_paragraphs(h, survivor, absorbed, restored)
                    .map(drop)
            },
        )),
        ..Default::default()
    };
    for name in ws.package().names() {
        let Ok(doc) = ws.tree(&name) else { continue };
        if doc.root().is_none() || !authored_story(doc) {
            continue;
        }
        let scope = docx_revise::scope(&model::XML { doc }).expect("a story has a root");
        docx_revise::settle(&ws.core().story(&name, &name, scope), scope, &opt)?;
    }
    ws.drop_unreferenced_notes()?;
    ws.finish()?;
    tx.commit()
}

/// joined_suite is mode_suite for an operation whose accepted revisions can
/// join paragraphs.
pub(crate) fn joined_suite<'a>(name: impl Into<String>, ops: impl Into<String>) -> ModeSuite<'a> {
    let mut s = mode_suite(name, ModeClass::AcceptAuthored, ops);
    s.project = Box::new(project_no_source);
    s.accept_authored = Some(Box::new(accept_authored_joined));
    s
}

/// body_paragraph_ids are the addresses of the body's own paragraphs (not
/// in tables or other blocks), in order.
pub(crate) fn body_paragraph_ids(path: &str) -> Vec<String> {
    let d = model::open_document(&read_file(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let ids = d.para_ids().ids.clone();
    let body = d.xml.body().expect("a law input has a body");
    body.elements_seq()
        .filter(|&c| model::is_w(c, "p"))
        .filter_map(|c| Some(ids.get(&c)?.id.clone()))
        .collect()
}

/// write_docx writes a one-part package whose body is body to doc.docx in
/// a new directory.
pub(crate) fn write_docx(body: &str) -> (TempDir, String) {
    let members = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#.to_string(),
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#.to_string(),
        ),
        (
            "word/document.xml",
            format!(
                r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" mc:Ignorable="w14"><w:body>{body}<w:sectPr/></w:body></w:document>"#
            ),
        ),
    ]
    .map(|(name, xml)| opc::ZipMember { name: name.into(), body: format!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>{xml}"#) });
    let dir = TempDir::new();
    let path = dir.file("doc.docx");
    std::fs::write(&path, opc::build_zip(&members).unwrap()).unwrap();
    (dir, path)
}

/// listing is the list key of a read of kind of the document at path.
pub(crate) fn listing(path: &str, kind: &str, key: &str) -> Result<Vec<gostd::json::Value>> {
    let opt = docx_read::Options {
        equation: view_opt().equation,
        ..Default::default()
    };
    let o = docx_read::read(&read_file(path), kind, "", &opt)?.object();
    Ok(o.get(key)
        .and_then(|v| v.as_array())
        .map(<[_]>::to_vec)
        .unwrap_or_default())
}

/// same_modes is mode_suite for an operation that writes no revision:
/// both modes give one result.
pub(crate) fn same_modes<'a>(name: impl Into<String>, ops: impl Into<String>) -> ModeSuite<'a> {
    ModeSuite {
        project: Box::new(project_no_source),
        ..mode_suite(name, ModeClass::Same, ops)
    }
}

/// unique_word returns a word of at least three letters that occurs once in
/// the final text of one of the body paragraphs of the document at path,
/// after the paragraph's address.
pub(crate) fn unique_word(path: &str) -> Option<(String, String)> {
    let d = model::open_document(&read_file(path)).ok()?;
    let ids = d.para_ids().ids.clone();
    d.xml.paragraphs().iter().find_map(|p| {
        let text = model::paragraph_text(p.node, model::View::Current);
        let id = ids.get(&p.node)?.id.clone();
        let word = text.split_whitespace().find(|w| {
            w.len() >= 3 && text.matches(w).count() == 1 && !w.contains(['<', '"', '\\'])
        })?;
        Some((id, word.to_string()))
    })
}

/// first_id is the id of the first revision of the document at path.
fn first_id(path: &str) -> Option<String> {
    let d = model::open_document(&read_file(path)).ok()?;
    docx_revise::revisions(d.xml.body()?)
        .into_iter()
        .filter_map(|n| model::attr(n, "id"))
        .map(|id| id.to_string())
        .find(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

/// revision.accept and revision.reject write no revision, so both modes
/// give one result; settling twice writes nothing the second time.
#[test]
fn settle_laws() {
    let input = fixture("rich.docx");
    let id = first_id(&input).expect("the fixture has a revision");
    for action in ["accept", "reject"] {
        for target in [
            r#""all":true"#.to_string(),
            format!(r#""at":"revision:{id}""#),
        ] {
            let ops = format!(r#"[{{"op":"revision.{action}",{target}}}]"#);
            mode_suite(&ops, ModeClass::Same, &ops).check(&input);
        }
    }
    for accept in [true, false] {
        let dir = TempDir::new();
        let (once, twice) = (dir.file("once.docx"), dir.file("twice.docx"));
        settle_file(&input, &once, accept).unwrap();
        settle_file(&once, &twice, accept).unwrap();
        assert_ne!(
            read_file(&input),
            read_file(&once),
            "settling wrote nothing"
        );
        assert_eq!(
            read_file(&once),
            read_file(&twice),
            "settling all (accept {accept}) again wrote changes"
        );
    }
}
