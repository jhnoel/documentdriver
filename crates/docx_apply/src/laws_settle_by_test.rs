//! The laws of settling revisions by author and by paragraph.
use crate::laws_section_test::stored_section_ids;
use crate::laws_test::*;
use crate::*;
use docx_model as model;
use gostd::json::Value;
use laws::{ModeClass, ModeSuite, TempDir};
use ooxml_tree::Node;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

/// settle_ops is one revision.accept or revision.reject operation as a
/// plan's ops: every revision, or those of the paragraphs ids; by author
/// alone when author is not "".
fn settle_ops(action: &str, author: &str, ids: Option<&[String]>) -> String {
    let mut op = BTreeMap::from([(
        "op".to_string(),
        Value::from(format!("revision.{action}").as_str()),
    )]);
    match ids {
        None => op.insert("all".into(), Value::Bool(true)),
        Some(ids) => op.insert(
            "at".into(),
            Value::Array(ids.iter().map(|id| Value::from(id.as_str())).collect()),
        ),
    };
    if !author.is_empty() {
        op.insert("author".into(), author.into());
    }
    docx_read::encode(&Value::Array(vec![Value::Object(op)]), false).unwrap()
}

/// RevisionFacts are what the laws pick their plans from.
struct RevisionFacts {
    /// authors are the revision authors, sorted.
    authors: Vec<String>,
    /// all_authors reports whether every revision has one.
    all_authors: bool,
    /// owning are the stable addresses of the body paragraphs that own a
    /// revision, in body order.
    owning: Vec<String>,
}

/// facts_of are the facts of the document at path.
fn facts_of(path: &str) -> RevisionFacts {
    let d = model::open_document(&read_file(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut authors: BTreeSet<String> = d
        .xml
        .revision_elements()
        .into_iter()
        .map(|n| model::attr_or(n, "author").into())
        .collect();
    let all_authors = !authors.remove("");
    let owners: HashSet<Node> = docx_revise::revisions(d.xml.body())
        .into_iter()
        .flat_map(docx_revise::owners)
        .collect();
    let ids = d.para_ids();
    let owning = d
        .xml
        .all_paragraphs()
        .into_iter()
        .filter(|p| owners.contains(p) && !ids.unstable.contains_key(p));
    let owning = owning
        .filter_map(|p| Some(ids.ids.get(&p)?.id.clone()))
        .collect();
    RevisionFacts {
        authors: authors.into_iter().collect(),
        all_authors,
        owning,
    }
}

/// The laws of settling by author and by paragraph on the inputs: the
/// change-mode law of each plan; accepting each author's revisions in turn
/// equals accepting all; settling paragraphs leaves every other paragraph
/// byte for byte; and, through tracked edits, accepting by author equals
/// the direct form, and rejecting all the input.
#[test]
fn settle_by_laws() {
    let (mut partitions, mut kept) = (0, 0);
    for input in law_inputs() {
        let f = facts_of(&input);
        let ends = |f: &RevisionFacts| {
            [f.owning.first(), f.owning.last()].map(|id| id.cloned().unwrap_or_default())
        };
        for action in ["accept", "reject"] {
            let check = |author: &str, ids: Option<&[String]>| {
                let ops = settle_ops(action, author, ids);
                same_modes(&ops, &ops).check(&input);
            };
            for author in f.authors.iter().take(2) {
                check(author, None);
            }
            if !f.owning.is_empty() {
                check("", Some(&f.owning[..1]));
                check("", Some(&ends(&f)));
                if let Some(author) = f.authors.first() {
                    check(author, Some(&f.owning));
                }
            }
        }
        if f.all_authors && f.authors.len() > 1 {
            partitions += partition_law(&input, &f.authors);
        }
        if !f.owning.is_empty() {
            let mut targets = ends(&f).to_vec();
            targets.dedup();
            kept += kept_law(&input, &targets);
        }
        let first = body_paragraph_ids(&input).into_iter().next();
        let delete = |id: &String| format!(r#"[{{"op":"paragraph.delete","at":["{id}"]}}]"#);
        let format = |id: &String| {
            format!(r#"[{{"op":"paragraph.format","at":"{id}","alignment":"right"}}]"#)
        };
        for ops in [
            first.as_ref().map(delete),
            first.as_ref().map(format),
            f.owning.first().map(delete),
        ]
        .into_iter()
        .flatten()
        {
            let by_author = |src: &str, dst: &str| {
                run_plan(
                    src,
                    dst,
                    laws::DIRECT,
                    &settle_ops("accept", LAW_AUTHOR, None),
                )
            };
            ModeSuite {
                class: ModeClass::Whole,
                accept_authored: Some(Box::new(by_author)),
                ..joined_suite(format!("accept by author {ops}"), ops)
            }
            .check(&input);
        }
    }
    assert_eq!(
        (partitions, kept),
        (2, 4),
        "the partitions and the paragraph settlings checked"
    );
}

/// settled runs a settling plan; false when it is refused.
fn settled(src: &str, dst: &str, ops: &str) -> bool {
    match run_plan(src, dst, laws::DIRECT, ops) {
        Err(e) if refusal(&e).is_none() => panic!("{src}: {ops}: {e}"),
        r => r.is_ok(),
    }
}

/// partition_law: accepting (or rejecting) every author's revisions, one
/// author per plan, equals accepting (or rejecting) all of them. It
/// returns how many actions were compared.
fn partition_law(input: &str, authors: &[String]) -> usize {
    let mut compared = 0;
    for action in ["accept", "reject"] {
        let dir = TempDir::new();
        let all = dir.file("all.docx");
        if !settled(input, &all, &settle_ops(action, "", None)) {
            continue;
        }
        let mut cur = input.to_string();
        for (i, author) in authors.iter().enumerate() {
            let next = dir.file(&format!("by{i}.docx"));
            run_plan(&cur, &next, laws::DIRECT, &settle_ops(action, author, None))
                .unwrap_or_else(|e| panic!("{input}: {action} by {author}: {e}"));
            cur = next;
        }
        assert_eq!(
            project_no_source(&all).unwrap(),
            project_no_source(&cur).unwrap(),
            "{input}: {action} author by author differs from {action} all"
        );
        compared += 1;
    }
    compared
}

/// kept_law settles the paragraphs targets (on a copy with the paragraph
/// ids stored, so the save writes nothing else) and checks that every
/// other paragraph, and every part but the document, the numbering and the
/// notes, keeps its bytes. It returns how many actions were checked.
fn kept_law(input: &str, targets: &[String]) -> usize {
    let src = &stored_section_ids(input);
    let d = model::open_document(&read_file(&src.path)).unwrap();
    let owned = owned_by(&d, targets);
    let part = d.pkg.document_part_name();
    // A unit inside an owned paragraph (its section properties, a text
    // box's paragraphs) is the paragraph's.
    let owns = |e: Node| {
        let mut around =
            std::iter::successors(Some(e), |n| n.parent()).filter(|&n| model::is_w(n, "p"));
        around.any(|p| stored_id(p).is_some_and(|id| owned.contains(&id)))
    };
    let mut checked = 0;
    for action in ["accept", "reject"] {
        let dir = TempDir::new();
        let dst = dir.file("settled.docx");
        if !settled(&src.path, &dst, &settle_ops(action, "", Some(targets))) {
            continue;
        }
        let others = other_parts_same(
            &src.path,
            &dst,
            &[
                &part,
                &d.pkg.numbering_part_name(),
                "word/footnotes.xml",
                "word/endnotes.xml",
            ],
        );
        for res in [
            laws::kept(&src.path, &dst, &part, &*docx_edit::units(), &owns),
            others,
            notes_kept(&d, &src.path, &dst, &owned),
        ] {
            res.unwrap_or_else(|e| panic!("{input}: {action} {targets:?}: {e}"));
        }
        checked += 1;
    }
    checked
}

/// stored_id is the paragraph's stored w14:paraId, in upper case.
fn stored_id(p: Node) -> Option<String> {
    p.attr_ns(docx_edit::w14().uris[0], "paraId")
        .map(|id| id.to_uppercase())
}

/// owned_by is what settling the paragraphs ids may change, by stored id:
/// the paragraphs, those their marks join into, those holding range
/// markers of their moves and those sharing a complex field with them.
fn owned_by(d: &model::Document, ids: &[String]) -> HashSet<String> {
    let known = d.para_ids().ids.clone();
    let all = d.xml.all_paragraphs();
    let (mut owned, mut moves) = (HashSet::new(), HashSet::new());
    for &p in all
        .iter()
        .filter(|p| known.get(p).is_some_and(|id| ids.contains(&id.id)))
    {
        owned.insert(p);
        for q in std::iter::successors(Some(p), |&q| model::paragraph_join_target(q)) {
            owned.insert(q);
            if model::paragraph_mark_del(q).is_none() && model::paragraph_mark_ins(q).is_none() {
                break;
            }
        }
        let moved = model::descendants(p, &mut |n| {
            model::is_w(n, "moveFrom") || model::is_w(n, "moveTo")
        });
        moves.extend(
            moved
                .into_iter()
                .chain(model::paragraph_mark_del(p))
                .chain(model::paragraph_mark_ins(p))
                .map(|n| model::attr_or(n, "id")),
        );
    }
    let marker = |n: Node| {
        [
            "moveFromRangeStart",
            "moveFromRangeEnd",
            "moveToRangeStart",
            "moveToRangeEnd",
        ]
        .iter()
        .any(|m| model::is_w(n, m))
    };
    owned.extend(all.iter().filter(|&&p| {
        !model::descendants(p, &mut |n| {
            marker(n) && moves.contains(&model::attr_or(n, "id"))
        })
        .is_empty()
    }));
    // A complex field that spans paragraphs is one thing: settling the
    // revision that holds one of its parts drops the others (a field
    // without its end), so the paragraphs it spans go with an owned one.
    for span in field_spans(d.xml.body().expect("a law input has a body")) {
        if span.iter().any(|p| owned.contains(p)) {
            owned.extend(span);
        }
    }
    owned.into_iter().filter_map(stored_id).collect()
}

/// field_spans lists, per outermost complex field under scope that spans
/// more than one paragraph, the paragraphs it touches, from its begin to
/// its end fldChar in document order.
fn field_spans(scope: Node) -> Vec<Vec<Node>> {
    let (mut out, mut cur, mut depth) = (Vec::new(), Vec::new(), 0);
    for c in model::descendants(scope, &mut |n| model::is_w(n, "fldChar")) {
        let p = std::iter::successors(c.parent(), |n| n.parent()).find(|&n| model::is_w(n, "p"));
        if depth > 0 && p.is_some() && cur.last() != p.as_ref() {
            cur.extend(p);
        }
        match model::attr_or(c, "fldCharType").as_ref() {
            "begin" => {
                if depth == 0 && p.is_some() {
                    cur = Vec::from_iter(p);
                }
                depth += 1;
            }
            "end" if depth > 0 => {
                depth -= 1;
                if depth == 0 && cur.len() > 1 {
                    out.push(cur.clone());
                }
            }
            _ => {}
        }
    }
    out
}

/// other_parts_same fails unless src and dst have the same parts, each but
/// except byte for byte.
fn other_parts_same(src: &str, dst: &str, except: &[&str]) -> Result<(), String> {
    let [mut a, mut b] = [src, dst].map(|p| laws::parts(p).unwrap());
    if a.len() != b.len() {
        return Err("the part count changed".into());
    }
    for parts in [&mut a, &mut b] {
        parts.retain(|n, _| {
            !except
                .iter()
                .any(|e| !e.is_empty() && opc::part_key(e) == opc::part_key(n))
        });
    }
    match a.iter().find(|(n, x)| b.get(*n) != Some(x)) {
        Some((n, _)) => Err(format!("part {n} changed")),
        None => Ok(()),
    }
}

/// NOTE_KINDS are the kinds of notes.
const NOTE_KINDS: [&str; 2] = ["footnote", "endnote"];

/// note_refs are the notes referenced under n, as kind and id.
fn note_refs(n: Node) -> HashSet<(&'static str, String)> {
    let mut out = HashSet::new();
    n.walk(&mut |n| {
        let kind = NOTE_KINDS
            .into_iter()
            .find(|kind| model::is_w(n, &format!("{kind}Reference")));
        out.extend(kind.map(|kind| (kind, model::attr_or(n, "id").into())));
        true
    });
    out
}

/// notes_kept fails unless the notes parts of dst differ from those of src
/// (the document d) only by the notes whose references the owned
/// paragraphs held and settling removed: a note goes with its last
/// reference (docs/contract.md, section 7).
fn notes_kept(
    d: &model::Document,
    src: &str,
    dst: &str,
    owned: &HashSet<String>,
) -> Result<(), String> {
    let ids = d.para_ids().ids.clone();
    let held = d
        .xml
        .all_paragraphs()
        .into_iter()
        .filter(|p| ids.get(p).is_some_and(|id| owned.contains(&id.id)));
    let held: HashSet<_> = held.flat_map(note_refs).collect();
    let [before, after] = [src, dst].map(|p| laws::parts(p).unwrap());
    let trees = after
        .iter()
        .filter(|(n, _)| n.ends_with(".xml"))
        .filter_map(|(_, b)| ooxml_tree::parse(b).ok());
    let left: HashSet<_> = trees.flat_map(|doc| note_refs(doc.node())).collect();
    for kind in NOTE_KINDS {
        let name = format!("word/{kind}s.xml");
        let part = |parts: &BTreeMap<String, Vec<u8>>| {
            parts
                .iter()
                .find(|(n, _)| opc::part_key(n) == opc::part_key(&name))
                .map(|(_, b)| b.clone())
        };
        let notes = |part: &Option<Vec<u8>>| -> BTreeMap<String, Vec<u8>> {
            let root = part
                .as_ref()
                .and_then(|b| ooxml_tree::parse(b).ok()?.root());
            let notes = root
                .into_iter()
                .flat_map(|r| r.elements())
                .filter(|&e| model::is_w(e, kind));
            notes
                .map(|e| (model::attr_or(e, "id").into(), e.bytes()))
                .collect()
        };
        let (was, is) = (part(&before), part(&after));
        let (old, new) = (notes(&was), notes(&is));
        for (id, note) in &old {
            let key = (kind, id.clone());
            match new.get(id) {
                None if !held.contains(&key) || left.contains(&key) => {
                    return Err(format!(
                        "{kind} {id} went, though settling did not remove its reference"
                    ));
                }
                Some(now) if now != note => return Err(format!("{kind} {id} changed")),
                _ => {}
            }
        }
        if new.len() > old.len() {
            return Err(format!("{name} gained a note"));
        }
        if old.is_empty() && was != is {
            return Err(format!("{name} changed"));
        }
    }
    Ok(())
}

/// SMALL is the body of a small document with four revisions by two
/// authors.
const SMALL: &str = concat!(
    r#"<w:p w14:paraId="0000000A"><w:ins w:id="1" w:author="Ann"><w:r><w:t>a</w:t></w:r></w:ins>"#,
    r#"<w:del w:id="2" w:author="Bob"><w:r><w:delText>b</w:delText></w:r></w:del></w:p>"#,
    r#"<w:p w14:paraId="0000000B"><w:ins w:id="3" w:author="Bob"><w:r><w:t>c</w:t></w:r></w:ins></w:p>"#,
    r#"<w:p w14:paraId="0000000C"><w:pPr><w:rPr><w:del w:id="4" w:author="Ann"/></w:rPr></w:pPr><w:r><w:t>d</w:t></w:r></w:p>"#,
    r#"<w:p w14:paraId="0000000D"><w:r><w:t>e</w:t></w:r></w:p>"#,
);

/// plan_json is a direct-mode plan of ops on the file at path.
fn plan_json(path: &str, ops: &str) -> String {
    format!(
        r#"{{"base":"{}","author":"{LAW_AUTHOR}","change_mode":"direct","ops":{ops}}}"#,
        docx_read::source_hash(&read_file(path))
    )
}

/// review runs the plan ops on the file at path without committing.
fn review(path: &str, ops: &str) -> gostd::Result<ApplyResult> {
    run_text(
        path,
        &plan_json(path, ops),
        Options {
            view: view_opt(),
            ..Default::default()
        },
    )
}

/// Settling by author and by paragraph on a small document: what is
/// settled (the body's text, every change shown, paragraphs joined by |)
/// and how many revisions are left.
#[test]
fn settle_by() {
    let by = |action: &str, author: &str, ids: &[&str]| {
        settle_ops(
            action,
            author,
            Some(&ids.iter().map(|id| id.to_string()).collect::<Vec<_>>()),
        )
    };
    for (name, ops, text, left) in [
        (
            "accept Ann",
            settle_ops("accept", "Ann", None),
            "ab|c|de",
            2,
        ),
        (
            "reject Bob",
            settle_ops("reject", "Bob", None),
            "ab||d|e",
            2,
        ),
        (
            "accept one paragraph",
            by("accept", "", &["0000000A"]),
            "a|c|d|e",
            2,
        ),
        (
            "reject a paragraph by author",
            by("reject", "Bob", &["0000000A", "0000000B"]),
            "ab||d|e",
            2,
        ),
        (
            "accept a joining mark",
            by("accept", "", &["0000000C"]),
            "ab|c|de",
            3,
        ),
        (
            "nothing by that author",
            settle_ops("accept", "Cy", None),
            "ab|c|d|e",
            4,
        ),
    ] {
        let (dir, path) = write_docx(SMALL);
        let dst = dir.file("out.docx");
        run_plan(&path, &dst, laws::DIRECT, &ops).unwrap_or_else(|e| panic!("{name}: {e}"));
        let out = read_file(&dst);
        let d = model::open_document(&out).unwrap();
        let paragraphs = model::paragraphs_in(d.xml.body().unwrap());
        let got: Vec<String> = paragraphs
            .iter()
            .map(|p| model::paragraph_text(p.node, model::View::All))
            .collect();
        assert_eq!(
            (got.join("|").as_str(), d.xml.revision_elements().len()),
            (text, left),
            "{name}"
        );
        assert_eq!(
            out == read_file(&path),
            left == 4,
            "{name}: only settling nothing writes nothing"
        );
    }
    for (name, ops, code, at) in [
        (
            "author with one revision",
            r#"[{"op":"revision.accept","at":"revision:1","author":"Ann"}]"#,
            "invalid_operation",
            "ops[0].author",
        ),
        (
            "no paragraphs",
            r#"[{"op":"revision.reject","at":[]}]"#,
            "invalid_operation",
            "ops[0].at",
        ),
        (
            "author alone",
            r#"[{"op":"revision.accept","author":"Ann"}]"#,
            "invalid_operation",
            "ops[0].at",
        ),
        (
            "unknown paragraph",
            &by("accept", "", &["0000000F"]),
            "not_found",
            "ops[0].at",
        ),
        (
            "empty author",
            r#"[{"op":"revision.accept","all":true,"author":""}]"#,
            "invalid_plan",
            "ops[0].author",
        ),
    ] {
        let (_dir, path) = write_docx(SMALL);
        let r = review(&path, ops).unwrap();
        let d = r.diagnostic.unwrap_or_default();
        assert_eq!(
            (r.outcome, d.code.as_str(), d.path.as_str()),
            (REJECTED, code, at),
            "{name}: {}",
            d.message
        );
    }
}

/// A plan that settles by author or by paragraph and then fails, or that
/// fails first, writes nothing; a fault at each save stage leaves the file
/// as it was.
#[test]
fn settle_by_atomicity() {
    let [_, src, _] = law_inputs();
    let f = facts_of(&src);
    assert!(
        !f.authors.is_empty() && !f.owning.is_empty(),
        "mixed.docx has no revisions to settle"
    );
    let fail = r#"{"op":"paragraph.format","at":"0FFFFFFF","alignment":"right"}"#;
    for settle in [
        settle_ops("accept", &f.authors[0], None),
        settle_ops("reject", "", Some(&f.owning)),
    ] {
        let inner = &settle[1..settle.len() - 1];
        for ops in [format!("[{inner},{fail}]"), format!("[{fail},{inner}]")] {
            let doc = laws::private(&src);
            let before = laws::snapshot(&doc.path);
            let r = review(&doc.path, &ops).unwrap();
            let code = r.diagnostic.unwrap_or_default().code;
            assert_eq!((r.outcome, code.as_str()), (REJECTED, "not_found"), "{ops}");
            before
                .same(&doc.path)
                .unwrap_or_else(|e| panic!("{ops}: {e}"));
        }
        for stage in [
            opc::STAGE_CREATE,
            opc::STAGE_WRITE,
            opc::STAGE_SYNC,
            opc::STAGE_CLOSE,
            opc::STAGE_RENAME,
        ] {
            let doc = laws::private(&src);
            let before = laws::snapshot(&doc.path);
            let hook = move |st: &str, _: &str| {
                if st == stage {
                    Err(gostd::errorf!("injected at {}", st))
                } else {
                    Ok(())
                }
            };
            let restore = opc::set_fault_hook_for(&doc.path, Rc::new(hook));
            let commit = Options {
                commit: true,
                now: "2026-01-01T00:00:00Z".into(),
                view: view_opt(),
                ..Default::default()
            };
            let r = review(&doc.path, &settle).and_then(|r| {
                if r.outcome == REJECTED {
                    Ok(r)
                } else {
                    run_text(&doc.path, &plan_json(&doc.path, &settle), commit)
                }
            });
            restore();
            assert!(
                !r.is_ok_and(|r| r.outcome == COMMITTED),
                "{settle}: committed with a fault at {stage}"
            );
            before
                .same(&doc.path)
                .unwrap_or_else(|e| panic!("{settle}: fault at {stage}: {e}"));
        }
    }
}

/// STRUCTURE_BODY holds a tracked change of each kind a table, row, cell
/// and section can have, by Ann and Bob.
const STRUCTURE_BODY: &str = concat!(
    r#"<w:p w14:paraId="0A000001"><w:r><w:t>one</w:t></w:r></w:p><w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/><w:jc w:val="center"/><w:tblPrChange w:id="1" w:author="Ann"><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr></w:tblPrChange></w:tblPr>"#,
    r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:tblGridChange w:id="2"><w:tblGrid><w:gridCol w:w="1500"/><w:gridCol w:w="1500"/></w:tblGrid></w:tblGridChange></w:tblGrid>"#,
    r#"<w:tr><w:trPr><w:tblHeader/><w:trPrChange w:id="3" w:author="Ann"><w:trPr/></w:trPrChange></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:shd w:val="clear" w:color="auto" w:fill="FF0000"/><w:tcPrChange w:id="4" w:author="Ann"><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr></w:tcPrChange></w:tcPr><w:p><w:r><w:t>a1</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellIns w:id="5" w:author="Bob"/></w:tcPr><w:p><w:r><w:t>b1</w:t></w:r></w:p></w:tc></w:tr>"#,
    r#"<w:tr><w:trPr><w:ins w:id="6" w:author="Ann"/><w:del w:id="7" w:author="Bob"/></w:trPr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>a2</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>b2</w:t></w:r></w:p></w:tc></w:tr>"#,
    r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellMerge w:id="8" w:author="Ann" w:vMerge="rest"/></w:tcPr><w:p><w:r><w:t>a3</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellDel w:id="9" w:author="Ann"/></w:tcPr><w:p><w:r><w:t>b3</w:t></w:r></w:p></w:tc></w:tr>"#,
    r#"<w:tr><w:tblPrEx><w:jc w:val="right"/><w:tblPrExChange w:id="10" w:author="Ann"><w:tblPrEx/></w:tblPrExChange></w:tblPrEx><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:cellMerge w:id="11" w:author="Ann" w:vMerge="cont"/></w:tcPr><w:p><w:r><w:t>a4</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>b4</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    r#"<w:p w14:paraId="0A000002"><w:pPr><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="700" w:header="720" w:footer="720" w:gutter="0"/><w:sectPrChange w:id="12" w:author="Ann"><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr></w:sectPrChange></w:sectPr></w:pPr><w:r><w:t>two</w:t></w:r></w:p>"#,
    r#"<w:p w14:paraId="0A000003"><w:r><w:t>three</w:t></w:r></w:p>"#,
);

/// The settling laws on STRUCTURE_BODY: each revision alone, all, and
/// author by author; settling all leaves none.
#[test]
fn settle_structure_laws() {
    let (dir, input) = write_docx(STRUCTURE_BODY);
    for action in ["accept", "reject"] {
        let one = (1..=12).map(|id| format!(r#""at":"revision:{id}""#));
        for target in one.chain([r#""all":true"#.to_string()]) {
            let ops = format!(r#"[{{"op":"revision.{action}",{target}}}]"#);
            mode_suite(&ops, ModeClass::Same, &ops).check(&input);
        }
        let out = dir.file(action);
        run_plan(&input, &out, laws::DIRECT, &settle_ops(action, "", None)).unwrap();
        let d = model::open_document(&read_file(&out)).unwrap();
        assert!(docx_revise::revisions(d.xml.body().unwrap()).is_empty());
    }
    let authors = ["Ann", "Bob"].map(String::from);
    assert_eq!(partition_law(&input, &authors), 2);
}
