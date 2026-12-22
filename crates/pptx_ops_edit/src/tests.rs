//! The edit layer's tests on the diagram fixture deck.
use crate::*;
use gostd::Error;
use ooxml_edit::Branched;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::path::{Path as FsPath, PathBuf};
use std::rc::Rc;

mod links;
mod objects;
mod place;
mod refs;
mod schema;
mod table;
mod text;
mod values;
mod verify;

const SLIDE1: &str = "/ppt/slides/slide1.xml";

fn walk(dir: &FsPath, root: &FsPath, out: &mut BTreeMap<String, PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        if path.is_dir() {
            walk(&path, root, out);
        } else {
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            out.insert(name, path);
        }
    }
}

/// deck builds the fixture deck name over the minimal one, with the parts
/// over replaced, and returns a workspace on it.
fn deck(name: &str, over: &[(&str, String)]) -> Rc<Workspace> {
    let decks = FsPath::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/decks");
    let mut files = BTreeMap::new();
    walk(&decks.join("minimal"), &decks.join("minimal"), &mut files);
    walk(&decks.join(name), &decks.join(name), &mut files);
    let mut parts: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .map(|(n, p)| (n, std::fs::read(p).unwrap()))
        .collect();
    parts.push(("ppt/media/image1.png".into(), b"png".to_vec()));
    let mut zip = gostd::zip::Writer::new(Vec::new());
    for (name, mut data) in parts {
        if let Some((_, xml)) = over.iter().find(|(n, _)| n.trim_start_matches('/') == name) {
            data = xml.clone().into_bytes();
        }
        zip.create(&name).unwrap();
        std::io::Write::write_all(&mut zip, &data).unwrap();
    }
    zip.close().unwrap();
    new(&opc::open_bytes(&zip.into_inner(), Default::default()).unwrap())
}

fn workspace() -> Rc<Workspace> {
    deck("diagram", &[])
}

fn path(names: &[Name]) -> Path {
    ooxml_edit::Path(names.to_vec())
}

fn sp_pr() -> Path {
    path(&[p("spPr")])
}

fn path_off() -> Path {
    path(&[p("spPr"), a("xfrm"), a("off")])
}

fn target(w: &Rc<Workspace>, addr: &str) -> Rc<Handle> {
    w.target(&w.resolve(addr).unwrap()).unwrap()
}

/// raw returns the projected element of addr for deliberate, undeclared
/// mutation.
fn raw(w: &Workspace, addr: &str) -> Node {
    let r = w.resolve(addr).unwrap();
    w.find(&r.part, &r.id, r.ord).unwrap()
}

/// at returns the element at path p under e, for deliberate, undeclared
/// mutation.
fn at(e: Node, p: &Path) -> Node {
    p.0.iter().fold(e, |e, n| {
        e.elements().into_iter().find(|&c| n.matches(c)).unwrap()
    })
}

fn text(b: Vec<u8>) -> String {
    String::from_utf8(b).unwrap()
}

fn want_err<T>(r: Result<T, Error>, is: Error, contains: &str) {
    match r {
        Ok(_) => panic!("no error, want {is}"),
        Err(err) => assert!(
            err.is(&is) && err.to_string().contains(contains),
            "error {err}, want {is} with {contains:?}"
        ),
    }
}

fn want_verify(w: &Workspace, want: &str) {
    if want.is_empty() {
        w.verify().unwrap();
    } else {
        want_err(w.verify(), err_undeclared(), want);
    }
}
