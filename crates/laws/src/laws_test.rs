//! The harness's own tests run a law suite for paragraph alignment (w:jc)
//! on a small WordprocessingML format whose operations edit the text of
//! the document part.
use crate::*;
use gostd::Result;
use ooxml_tree::{Document, Node};
use plan::Units;
use std::rc::Rc;

const DOC: &str = "/word/document.xml";

/// Blocks are the units of a document: the body and its paragraphs.
struct Blocks;

impl Units for Blocks {
    fn describe(&self, e: Node) -> String {
        e.name().to_string()
    }
    fn has_units(&self, _: Document) -> bool {
        true
    }
    fn is_unit(&self, e: Node) -> bool {
        e.name() == "w:body" || e.name() == "w:p"
    }
}

/// docx writes a WordprocessingML package with the given paragraphs.
fn docx(paras: &[&str]) -> (TempDir, String) {
    let body = format!(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{}<w:sectPr/></w:body></w:document>"#,
        paras.join("\n")
    );
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let rels = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let dir = TempDir::new();
    let path = dir.file("doc.docx");
    let members = [
        ("[Content_Types].xml", types),
        ("_rels/.rels", rels),
        ("word/document.xml", &body),
    ]
    .map(|(name, data)| opc::ZipMember {
        name: name.into(),
        body: data.into(),
    });
    std::fs::write(&path, opc::build_zip(&members).unwrap()).unwrap();
    (dir, path)
}

/// para is a paragraph aligned to jc.
fn para(jc: &str, text: &str) -> String {
    format!(r#"<w:p><w:pPr><w:jc w:val="{jc}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#)
}

/// text is the document part's text.
fn text(path: &str) -> Result<String> {
    Ok(String::from_utf8(parts(path)?.remove(DOC).unwrap()).unwrap())
}

/// Op sets paragraph .0's alignment to .1, or fails.
type Op = Option<(usize, String)>;

/// apply applies ops to the document's text and saves it if it changed.
fn apply(src: &str, dst: &str, ops: &[Op]) -> Result<()> {
    let old = text(src)?;
    let mut pieces: Vec<String> = old.split(r#"w:val=""#).map(String::from).collect();
    for op in ops {
        let (k, v) = op.as_ref().ok_or_else(|| gostd::errorf!("injected"))?;
        let rest = pieces[k + 1].split_once('"').unwrap().1.to_string();
        pieces[k + 1] = format!("{v}\"{rest}");
    }
    let new = pieces.join(r#"w:val=""#);
    let pkg = opc::open(src)?;
    if new != old {
        pkg.part(DOC)?.set_bytes(new.as_bytes());
    }
    if dst == src {
        pkg.save()
    } else {
        pkg.save_as(dst)
    }
}

/// align_suite is the law suite of the test format; owner is the
/// paragraph a target owns, counted from its own.
fn align_suite(owner: usize) -> Suite<'static, String, Op> {
    let index = |t: &Target| t.addr[1..].parse::<usize>().unwrap();
    Suite {
        name: "align".into(),
        read: Box::new(|path| {
            let t = text(path)?;
            let vals = t.split(r#"w:val=""#).skip(1).enumerate();
            Ok(vals
                .map(|(k, s)| {
                    (
                        Target {
                            part: DOC.into(),
                            addr: format!("p{k}"),
                        },
                        s.split_once('"').unwrap().0.into(),
                    )
                })
                .collect())
        }),
        show: Box::new(|v| v.clone()),
        set: Box::new(move |t, v| Some((index(t), v.clone()))),
        vary: Box::new(|rng, _, cur| {
            let others: Vec<&str> = ["left", "center", "right", "both"]
                .into_iter()
                .filter(|v| v != cur)
                .collect();
            others[rng.int_n(others.len() as i64) as usize].into()
        }),
        apply: Box::new(apply),
        refused: Box::new(|_| false),
        units: Rc::new(Blocks),
        owns: Box::new(move |t, e| {
            let ps = e
                .parent()
                .unwrap()
                .children_seq()
                .filter(|c| c.name() == "w:p");
            e.name() == "w:p" && ps.take_while(|&c| c != e).count() == index(t) + owner
        }),
        fail: Box::new(|| None),
        undo: Some(Box::new(move |_, t| {
            (
                Some((index(t), "both".into())),
                Some((index(t), "left".into())),
            )
        })),
        sticky: None,
        budget: 0,
    }
}

/// three is a document of three left-aligned paragraphs.
fn three() -> (TempDir, String) {
    let ps = ["one", "two", "three"].map(|t| para("left", t));
    docx(&[&ps[0], &ps[1], &ps[2]])
}

#[test]
fn suite_exercises_every_law() {
    let rep = align_suite(0).check(&three().1, 1);
    assert_eq!(
        (
            rep.identity_plans,
            rep.inverse_ok,
            rep.undo_plans,
            rep.sequence_pairs
        ),
        (1, 3, 3, 1),
        "{rep:?}"
    );
    assert_eq!(rep.atomic_plans, 4);
    assert!(rep.atomic_stages >= 6, "{rep:?}");
}

#[test]
fn suite_reports_each_broken_law() {
    let doc = three();
    let broken = |change: &dyn Fn(&mut Suite<'static, String, Op>), want: &str| {
        let mut s = align_suite(0);
        change(&mut s);
        let errs = s.run(&doc.1, 1).1;
        assert!(
            errs.iter().any(|e| e.contains(want)),
            "want {want:?} in {errs:?}"
        );
    };
    broken(
        &|s| s.set = Box::new(|t, _| Some((t.addr[1..].parse().unwrap(), "end".into()))),
        "identity plan: the file changed",
    );
    broken(
        &|s| s.set = Box::new(|t, _| Some((t.addr[1..].parse().unwrap(), "left".into()))),
        "reads back left",
    );
    broken(&|s| s.owns = align_suite(1).owns, "untargeted w:p changed");
    broken(
        &|s| {
            s.undo = Some(Box::new(|_, _| {
                (Some((0, "both".into())), Some((0, "end".into())))
            }))
        },
        "undo pair: the file changed",
    );
    broken(
        &|s| s.fail = Box::new(|| Some((0, "end".into()))),
        "a plan failing at operation 0 succeeded",
    );
    // A writer that ignores the save stages is not atomic.
    let in_place = |src: &str, dst: &str, ops: &[Op]| {
        let dir = TempDir::new();
        let tmp = dir.file("tmp.docx");
        apply(src, &tmp, ops)?;
        copy_file(&tmp, dst)
    };
    broken(&|s| s.apply = Box::new(in_place), "mtime changed");
}

#[test]
fn untargeted_catches_neighbours() {
    let (one, two) = (para("left", "one"), para("left", "two"));
    let a = docx(&[&one, &two]);
    let b = docx(&[&para("left", "ONE"), &two]);
    let has = |s: &'static str| {
        move |e: Node| e.name() == "w:p" && String::from_utf8_lossy(&e.bytes()).contains(s)
    };
    assert_eq!(untargeted(&a.1, &b.1, DOC, &Blocks, &has("one")), Ok(()));
    let err = untargeted(&a.1, &b.1, DOC, &Blocks, &has("two")).unwrap_err();
    assert!(err.contains("untargeted w:p changed"), "{err}");
    let c = docx(&[&one, &two, "<w:p/>"]);
    assert!(untargeted(&a.1, &c.1, DOC, &Blocks, &has("one")).is_err());
}

#[test]
fn kept_allows_owned_units_to_go() {
    let p = |t: &str| para("left", t);
    let a = docx(&[&p("one"), &p("two"), &p("three")]);
    let has = |s: &'static str| {
        move |e: Node| e.name() == "w:p" && String::from_utf8_lossy(&e.bytes()).contains(s)
    };
    let merged = docx(&[&p("onetwo"), "", &p("three")]);
    assert_eq!(
        kept(&a.1, &merged.1, DOC, &Blocks, &|e| has("one")(e)
            || has("two")(e)),
        Ok(())
    );
    let gone = docx(&["", &p("two"), &p("three")]);
    assert_eq!(kept(&a.1, &gone.1, DOC, &Blocks, &has("one")), Ok(()));
    let err = kept(&a.1, &merged.1, DOC, &Blocks, &has("one")).unwrap_err();
    assert!(err.contains("untargeted w:p changed or moved"), "{err}");
    let changed = docx(&[&p("one"), &p("two"), &p("THREE")]);
    assert!(kept(&a.1, &changed.1, DOC, &Blocks, &has("one")).is_err());
}

#[test]
fn snapshot_sees_writes() {
    let src = three();
    let doc = private(&src.1);
    let before = snapshot(&doc.path);
    apply(&doc.path, &doc.path, &[Some((0, "center".into()))]).unwrap();
    assert!(before.same(&doc.path).is_err());
    before.restore(&doc.path);
    assert_eq!(before.same(&doc.path), Ok(()));
    std::fs::write(std::path::Path::new(&doc.path).with_file_name("tmp"), "").unwrap();
    assert!(before.same(&doc.path).is_err());
}

#[test]
fn scaling_verdict() {
    assert_eq!(verdict("x", 10_000, 40_000), None);
    assert!(verdict("x", 10_000, 160_000).is_some());
    assert_eq!(verdict("x", 0, FLOOR_KB), None);
}

#[test]
fn scales_measures_a_child_process() {
    let hold = |per: fn(usize) -> usize| {
        move |n: usize| -> Result<Box<dyn Fn() -> Result<()>>> {
            Ok(Box::new(move || {
                std::hint::black_box(vec![1u8; per(n)]);
                Ok(())
            }))
        }
    };
    let test = "laws_test::scales_measures_a_child_process";
    scales(test, "linear", &hold(|n| n * 4096));
    let quadratic = std::panic::catch_unwind(|| scales(test, "quadratic", &hold(|n| n * n * 4)));
    assert!(quadratic.is_err() || !cfg!(target_os = "linux"));
}
