use crate::*;
use gostd::Result;
use ooxml_tree::{Document, Kind, Node};
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

pub(crate) const SLIDE1: &str = "/ppt/slides/slide1.xml";

/// Treats the shape tree (spTree) and its element children as units; it
/// stands in for a format's units, independent of any format crate.
pub(crate) struct ToyUnits;

impl Units for ToyUnits {
    fn has_units(&self, doc: Document) -> bool {
        sp_tree(doc).is_some()
    }
    fn is_unit(&self, e: Node) -> bool {
        e.kind() == Kind::ElementNode
            && (e.local() == "spTree"
                || e.parent()
                    .is_some_and(|p| p.kind() == Kind::ElementNode && p.local() == "spTree"))
    }
    fn describe(&self, e: Node) -> String {
        e.name().to_string()
    }
}

/// The first spTree of doc.
fn sp_tree(doc: Document) -> Option<Node> {
    let mut found = None;
    doc.node().walk(&mut |n| {
        if found.is_none() && n.kind() == Kind::ElementNode && n.local() == "spTree" {
            found = Some(n);
        }
        found.is_none()
    });
    found
}

/// Holds the package and the write set, as a format's edit layer would.
pub(crate) struct ToyWorkspace {
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) ws: Rc<WriteSet>,
}

impl Workspace for ToyWorkspace {
    fn verify(&self) -> Result<()> {
        verify(&self.pkg, &self.ws, &ToyUnits)
    }
}

/// A transaction over a fresh fixture deck aged into the past, so that any
/// write shows.
pub(crate) struct Fixture {
    pub(crate) tx: Rc<Tx>,
    pub(crate) w: Rc<ToyWorkspace>,
    pub(crate) path: String,
    pub(crate) bytes: Vec<u8>,
    mtime: SystemTime,
    dir: gostd::os::TempDir,
}

/// Returns the bytes of the minimal deck the Go tests use.
fn minimal() -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/decks/minimal");
    let mut files = Vec::new();
    let mut dirs = vec![root.clone()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p)
            } else {
                files.push(p)
            }
        }
    }
    let mut members: Vec<opc::ZipMember> = files
        .iter()
        .map(|p| opc::ZipMember {
            name: p.strip_prefix(&root).unwrap().to_str().unwrap().to_string(),
            body: std::fs::read_to_string(p).unwrap(),
        })
        .collect();
    members.push(opc::ZipMember {
        name: "ppt/media/image1.png".into(),
        body: "not read as an image".into(),
    });
    members.sort_by(|a, b| a.name.cmp(&b.name));
    opc::build_zip(&members).unwrap()
}

/// Opens a fixture.
pub(crate) fn begin_deck() -> Fixture {
    let dir = gostd::os::mkdir_temp("plan-test-").unwrap();
    let path = format!("{}/minimal.pptx", dir.path());
    let bytes = minimal();
    std::fs::write(&path, &bytes).unwrap();
    let old = SystemTime::now() - Duration::from_secs(48 * 3600);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
    let mut w = None;
    let open = &mut |pkg: &Rc<opc::Package>| -> Rc<dyn Workspace> {
        let ws = Rc::new(ToyWorkspace {
            pkg: pkg.clone(),
            ws: new_write_set(),
        });
        w = Some(ws.clone());
        ws
    };
    let tx = begin(&path, open, &[]).unwrap();
    Fixture {
        tx,
        w: w.unwrap(),
        path,
        bytes,
        mtime,
        dir,
    }
}

impl Fixture {
    pub(crate) fn assert_untouched(&self) {
        assert!(self.file() == self.bytes, "file bytes changed");
        assert_eq!(
            std::fs::metadata(&self.path).unwrap().modified().unwrap(),
            self.mtime,
            "file mtime changed"
        );
    }

    /// The bytes now at the fixture's path.
    fn file(&self) -> Vec<u8> {
        std::fs::read(&self.path).unwrap()
    }

    /// The slide's shape tree children (the toy units).
    pub(crate) fn shapes(&self) -> Vec<Node> {
        let doc = self.w.pkg.part(SLIDE1).unwrap().tree().unwrap();
        sp_tree(doc)
            .unwrap()
            .elements()
            .into_iter()
            .filter(|e| e.local() == "sp")
            .collect()
    }

    /// Runs an operation that targets and changes the first shape.
    fn change(&self) {
        let op = &mut || {
            let sp = self.shapes();
            self.w.ws.declare_target(SLIDE1, sp[0]);
            sp[0].set_attr("x", "1")
        };
        self.tx.run("test.set", op).unwrap();
    }

    fn out(&self) -> String {
        format!("{}/out.pptx", self.dir.path())
    }
}

#[test]
fn test_no_op_commit_writes_nothing() {
    let f = begin_deck();
    f.tx.run("noop", &mut || Ok(())).unwrap();
    f.tx.commit().unwrap();
    f.assert_untouched();
    assert!(f.tx.commit().unwrap_err().is(&err_tx_done()));
}

#[test]
fn test_failed_operation_poisons() {
    let f = begin_deck();
    let boom = gostd::errors::new("boom");
    let fail = &mut || {
        let sp = f.shapes()[0];
        f.w.ws.declare_target(SLIDE1, sp);
        sp.set_attr("x", "1").unwrap();
        Err(boom.clone())
    };
    let e = f.tx.run("test.fail", fail).unwrap_err();
    assert!(e.is(&boom));
    assert_eq!(e.to_string(), "test.fail: boom");
    assert!(
        f.tx.run("later", &mut || Ok(()))
            .unwrap_err()
            .is(&err_tx_failed())
    );
    let e = f.tx.commit().unwrap_err();
    assert!(e.is(&err_tx_failed()) && e.is(&boom), "{e}");
    assert_eq!(
        e.to_string(),
        "plan: an operation failed; nothing written: test.fail: boom"
    );
    f.assert_untouched();
}

#[test]
fn test_verifier_holds_the_write_set() {
    type Declare = fn(&ToyWorkspace, &[Node]);
    let cases: [(&str, Declare, Option<&str>); 5] = [
        (
            "undeclared part",
            |_, _| {},
            Some("part /ppt/slides/slide1.xml changed but no operation declared it"),
        ),
        (
            "part declared, unit not targeted",
            |w, _| w.ws.declare_part(SLIDE1),
            Some(" changed but was not targeted"),
        ),
        (
            "other unit targeted",
            |w, sp| w.ws.declare_target(SLIDE1, sp[1]),
            Some(" changed but was not targeted"),
        ),
        (
            "unit declared only as a container",
            |w, sp| w.ws.declare_container(SLIDE1, sp[0]),
            Some(" is a declared container but its own content changed"),
        ),
        (
            "unit targeted",
            |w, sp| w.ws.declare_target("PPT/slides/slide1.xml", sp[0]),
            None,
        ),
    ];
    for (name, declare, refused) in cases {
        let f = begin_deck();
        let op = &mut || {
            let sp = f.shapes();
            declare(&f.w, &sp);
            sp[0].set_attr("x", "1")
        };
        f.tx.run("test.set", op).unwrap();
        match (f.tx.commit(), refused) {
            (Ok(()), None) => assert!(f.file() != f.bytes, "{name}: commit wrote nothing"),
            (Err(e), Some(why)) => {
                assert!(
                    e.is(&err_undeclared()) && e.to_string().ends_with(why),
                    "{name}: {e}"
                );
                assert!(
                    e.to_string()
                        .starts_with("plan: commit: plan: change outside the plan's write set: "),
                    "{e}"
                );
                f.assert_untouched();
            }
            (r, _) => panic!("{name}: {r:?}"),
        }
    }
}

#[test]
fn test_removed_unit_must_be_targeted() {
    for target in [false, true] {
        let f = begin_deck();
        let op = &mut || {
            let sp = f.shapes()[0];
            let st = sp.parent().unwrap();
            f.w.ws.declare_container(SLIDE1, st);
            if target {
                f.w.ws.declare_target(SLIDE1, sp);
            }
            st.remove_child(sp)
        };
        f.tx.run("test.remove", op).unwrap();
        let r = f.tx.commit();
        if target {
            r.unwrap();
        } else {
            assert!(r.unwrap_err().is(&err_undeclared()));
            f.assert_untouched();
        }
    }
}

/// A finish_ build that checks the snapshot is there.
fn build(snap: &str) -> Result<PlanResult> {
    std::fs::metadata(snap)?;
    Ok(new_result())
}

#[test]
fn test_finish() {
    let f = begin_deck();
    f.change();
    let res =
        f.tx.finish(
            &Options {
                dry_run: true,
                ..Options::default()
            },
            &mut build,
        )
        .unwrap();
    assert!(res.dry_run && res.saved.is_empty(), "{res:?}");
    assert_eq!(res.parts, [SLIDE1]);
    f.tx.rollback();
    f.assert_untouched();

    let f = begin_deck();
    f.change();
    let out = f.out();
    let res =
        f.tx.finish(
            &Options {
                out: out.clone(),
                ..Options::default()
            },
            &mut build,
        )
        .unwrap();
    assert!(!res.dry_run && res.saved == out, "{res:?}");
    f.assert_untouched();
    assert!(std::fs::read(&out).unwrap() != f.bytes);

    let f = begin_deck();
    f.change();
    let res = f.tx.finish(&Options::default(), &mut build).unwrap();
    assert_eq!(res.saved, f.path);
    assert!(f.file() != f.bytes, "in-place commit wrote nothing");

    // Naming the input as the output commits in place.
    let f = begin_deck();
    f.change();
    f.tx.finish(
        &Options {
            out: f.path.clone(),
            ..Options::default()
        },
        &mut build,
    )
    .unwrap();
    assert!(f.file() != f.bytes, "commit to the input wrote nothing");

    // A failing build writes nothing.
    let f = begin_deck();
    f.change();
    f.tx.finish(&Options::default(), &mut |_| {
        Err(gostd::errors::new("no model"))
    })
    .unwrap_err();
    f.assert_untouched();
}

/// Finish of a transaction whose operations changed no part records no
/// saved file and, when -o is given, does not create it.
#[test]
fn test_finish_no_op_writes_nothing() {
    let f = begin_deck();
    let out = f.out();
    let res =
        f.tx.finish(
            &Options {
                out: out.clone(),
                ..Options::default()
            },
            &mut build,
        )
        .unwrap();
    assert!(!res.dry_run && res.saved.is_empty(), "{res:?}");
    assert!(!Path::new(&out).exists(), "no-op finish wrote {out}");
    f.assert_untouched();
}

/// finish_sealed builds from the sealed bytes and writes exactly those
/// bytes; once sealed, no operation runs; a failing build, a dry run and a
/// file changed on disk write nothing.
#[test]
fn test_finish_sealed() {
    let mut built = Vec::new();
    let mut build = |sealed: &std::rc::Rc<Vec<u8>>| {
        built = sealed.to_vec();
        Ok(new_result())
    };

    let f = begin_deck();
    f.change();
    let res = f.tx.finish_sealed(
        &Options {
            dry_run: true,
            ..Options::default()
        },
        &mut |sealed| {
            assert!(
                f.tx.run("test.late", &mut || Ok(()))
                    .unwrap_err()
                    .is(&err_tx_sealed())
            );
            assert!(**sealed != f.bytes);
            build(sealed)
        },
    );
    let res = res.unwrap();
    assert!(res.dry_run && res.saved.is_empty(), "{res:?}");
    f.tx.rollback();
    f.assert_untouched();

    let f = begin_deck();
    f.change();
    let out = f.out();
    let res =
        f.tx.finish_sealed(
            &Options {
                out: out.clone(),
                ..Options::default()
            },
            &mut build,
        )
        .unwrap();
    assert!(!res.dry_run && res.saved == out, "{res:?}");
    f.assert_untouched();
    assert!(
        std::fs::read(&out).unwrap() == built,
        "the output is not the sealed bytes"
    );

    let mut build = |sealed: &std::rc::Rc<Vec<u8>>| {
        built = sealed.to_vec();
        Ok(new_result())
    };
    let f = begin_deck();
    f.change();
    let res = f.tx.finish_sealed(&Options::default(), &mut build).unwrap();
    assert_eq!(res.saved, f.path);
    assert!(f.file() == built, "the file is not the sealed bytes");

    let f = begin_deck();
    f.change();
    f.tx.finish_sealed(&Options::default(), &mut |_| {
        Err(gostd::errors::new("no model"))
    })
    .unwrap_err();
    f.assert_untouched();

    // Someone else writes the file after it was opened.
    let f = begin_deck();
    f.change();
    let other = [&f.bytes[..], b"\0"].concat();
    std::fs::write(&f.path, &other).unwrap();
    let e =
        f.tx.finish_sealed(&Options::default(), &mut |_| Ok(new_result()))
            .unwrap_err();
    assert!(e.is(&opc::err_changed_on_disk()), "{e}");
    assert!(f.file() == other, "the changed file was overwritten");
}

#[test]
fn test_result_json() {
    let mut r = new_result();
    let got = r
        .json(&[Field::new("slide", "slide1"), Field::new("units", "pt")])
        .unwrap();
    let want = "{\n \"slide\": \"slide1\",\n \"units\": \"pt\",\n \"dry_run\": false,\n \"aliases\": {},\n \"changed\": [],\n \"deleted\": [],\n \"hazards\": [],\n \"parts\": []\n}\n";
    assert_eq!(String::from_utf8(got).unwrap(), want);
    r.dry_run = true;
    r.saved = "a<b>.pptx".into();
    r.aliases.insert("x".into(), "s7".into());
    r.changed = vec![r#"{"id":"s7"}"#.into(), r#"{"id":"s8"}"#.into()];
    r.hazards = mark_new(
        &[hazard("k", "s1", "")],
        &[hazard("k", "s1", ""), hazard("k", "s2", "d")],
        &BTreeMap::new(),
    );
    r.parts = vec!["/p".into()];
    let want = "{\n \"dry_run\": true,\n \"saved\": \"a<b>.pptx\",\n \"aliases\": {\"x\":\"s7\"},\n \"changed\": [\n  {\"id\":\"s7\"},\n  {\"id\":\"s8\"}\n ],\n \"deleted\": [],\n \"hazards\": [\n  {\"kind\":\"k\",\"at\":\"s1\",\"new\":false},\n  {\"kind\":\"k\",\"at\":\"s2\",\"new\":true,\"detail\":\"d\"}\n ],\n \"parts\": [\"/p\"]\n}\n";
    assert_eq!(String::from_utf8(r.json(&[]).unwrap()).unwrap(), want);
    (r.base, r.new_base) = ("sha256:1".into(), "sha256:2".into());
    let got = String::from_utf8(r.json(&[Field::new("n", 1_i64)]).unwrap()).unwrap();
    assert!(got.starts_with("{\n \"base\": \"sha256:1\",\n \"n\": 1,\n \"new_base\": \"sha256:2\",\n \"dry_run\": true,"), "{got}");
}

fn hazard(kind: &str, at: &str, detail: &str) -> Hazard {
    Hazard {
        kind: kind.into(),
        at: at.into(),
        detail: detail.into(),
        ..Hazard::default()
    }
}

/// A hazard is new when the input lacks its kind and at, or when it is on a
/// unit the plan created, even at an address whose unit in the input (one
/// the plan deleted) had that kind (ruling C21).
#[test]
fn test_mark_new() {
    let before = [hazard("k", "s1", ""), hazard("k", "s2", "")];
    let after = [
        hazard("k", "s1", ""),
        hazard("k", "s2", ""),
        hazard("j", "s1", ""),
        hazard("k", "s3", ""),
    ];
    let got = mark_new(&before, &after, &BTreeMap::from([("s2".to_string(), true)]));
    assert_eq!(
        got.iter().map(|h| h.new).collect::<Vec<_>>(),
        [false, true, true, true]
    );
}

/// A hazard writes kind, at and new, then a reason and a detail it has; the
/// result of a plan on a document ends with what it left unchanged, and that
/// of a new document has no such key.
#[test]
fn test_result_json_reason_and_unchanged() {
    let mut r = new_result();
    r.hazards = vec![Hazard {
        kind: DEFECT.into(),
        at: "/word/document.xml".into(),
        reason: "schema".into(),
        ..Hazard::default()
    }];
    let text = |r: &PlanResult| String::from_utf8(r.json(&[]).unwrap()).unwrap();
    let got = text(&r);
    assert!(
        got.contains(
            r#"{"kind":"defect","at":"/word/document.xml","new":false,"reason":"schema"}"#
        ),
        "{got}"
    );
    assert!(!got.contains("unchanged"), "{got}");
    r.unchanged = Some(Unchanged { parts: 7 });
    let got = text(&r);
    assert!(
        got.ends_with(" \"parts\": [],\n \"unchanged\": {\"parts\":7}\n}\n"),
        "{got}"
    );
}
