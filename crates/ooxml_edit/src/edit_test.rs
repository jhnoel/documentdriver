//! The core's tests run on WordprocessingML, a vocabulary the pptx layer
//! never uses, to show that nothing in the core is PresentationML.
use crate::*;
use ooxml_tree::{Document, Node};
use std::borrow::Cow;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

pub(crate) const W_URI: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

pub(crate) const W_NS: NS = NS {
    uris: &[W_URI, "http://purl.oclc.org/ooxml/wordprocessingml/main"],
    prefix: "w",
    table: "w",
};

pub(crate) fn w(local: &'static str) -> Name {
    W_NS.name(local)
}

/// path is the path of WordprocessingML names.
pub(crate) fn path(names: &[&'static str]) -> Path {
    Path(names.iter().map(|n| w(n)).collect())
}

pub(crate) const DOC_PART: &str = "/word/document.xml";

pub(crate) const DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>
  <w:p><w:r><w:t>one</w:t></w:r></w:p>
  <w:p><w:pPr><w:jc w:val="left"/></w:pPr><w:r><w:t>two</w:t></w:r></w:p>
  <w:sectPr/>
</w:body></w:document>"#;

/// Blocks are the units of a document for these tests: the body (the
/// container) and its paragraphs and tables.
struct Blocks;

impl plan::Units for Blocks {
    fn has_units(&self, doc: Document) -> bool {
        W_NS.is(doc.root(), "document")
    }
    fn is_unit(&self, e: Node) -> bool {
        W_NS.is(e, "body") || (W_NS.is(e, "p") || W_NS.is(e, "tbl")) && W_NS.is(e.parent(), "body")
    }
    fn describe(&self, e: Node) -> String {
        e.name().to_string()
    }
}

pub(crate) fn wml() -> Format {
    Format {
        vocab: Vocab(vec![W_NS, REL]),
        units: Rc::new(Blocks),
        type_: Some(Rc::new(|e| {
            if W_NS.is(e, "p") {
                Some(Cow::Borrowed("w:CT_P"))
            } else if W_NS.is(e, "body") {
                Some(Cow::Borrowed("w:CT_Body"))
            } else {
                None
            }
        })),
        bound: Some(Rc::new(|e| W_NS.is(e, "p") || W_NS.is(e, "tbl"))),
        property_choices: BTreeMap::new(),
    }
}

/// docx returns a workspace over a minimal WordprocessingML package whose
/// main document part is document, and the document's body.
pub(crate) fn open_with(document: &str) -> (Rc<Workspace>, Node) {
    let member = |name: &str, body: String| opc::ZipMember {
        name: name.to_string(),
        body,
    };
    let zip = opc::build_zip(&[
        member(
            "[Content_Types].xml",
            format!(
                concat!(
                    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
                    r#"<Default Extension="rels" ContentType="{}"/>"#,
                    r#"<Default Extension="xml" ContentType="application/xml"/>"#,
                    r#"<Override PartName="/word/document.xml" ContentType="{}"/></Types>"#
                ),
                ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS,
                ooxml_ctypes::CT_WORDPROCESSINGML_DOCUMENT_MAIN
            ),
        ),
        member(
            "_rels/.rels",
            format!(
                concat!(
                    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
                    r#"<Relationship Id="rId1" Type="{}" Target="word/document.xml"/></Relationships>"#
                ),
                ooxml_ctypes::REL_OFFICE_DOCUMENT
            ),
        ),
        member("word/document.xml", document.to_string()),
    ])
    .unwrap();
    let pkg = opc::open_bytes(&zip, opc::default_limits()).unwrap();
    let w = new(&pkg, &wml());
    let body = w.tree(DOC_PART).unwrap().root().unwrap().elements()[0];
    (w, body)
}

/// open returns a workspace over the test document and its body.
pub(crate) fn open() -> (Rc<Workspace>, Node) {
    open_with(DOCUMENT)
}

pub(crate) fn paras(body: Node) -> Vec<Node> {
    body.elements()
        .into_iter()
        .filter(|&e| W_NS.is(e, "p"))
        .collect()
}

/// text returns the content of e's w:t elements.
pub(crate) fn text(e: Node) -> String {
    let mut b = String::new();
    e.walk(&mut |n| {
        if W_NS.is(n, "t") {
            b.push_str(&n.text());
        }
        true
    });
    b
}

pub(crate) fn names(e: Node) -> String {
    e.elements()
        .into_iter()
        .map(Node::name)
        .collect::<Vec<_>>()
        .join(" ")
}

/// xml returns e's bytes as text.
pub(crate) fn xml(e: Node) -> String {
    String::from_utf8(e.bytes().to_vec()).unwrap()
}

/// parse_at parses frag at element at and returns its first node.
pub(crate) fn parse_at(w: &Workspace, at: Node, frag: &str) -> Node {
    w.parse(at, frag.as_bytes(), &BTreeMap::new()).unwrap()[0]
}

/// fails asserts that r failed with target in its chain.
#[track_caller]
pub(crate) fn fails<T>(r: gostd::Result<T>, target: gostd::Error) {
    let err = r.err().expect("no error");
    assert!(err.is(&target), "{err}, want {target}");
}

#[test]
fn ensure_by_wml_order() {
    let (ws, body) = open();
    let p = paras(body)[0];
    let h = ws.target(DOC_PART, "p1", &[p]);
    h.ensure(&path(&[]), &w("pPr")).unwrap();
    h.ensure(&path(&["pPr"]), &w("jc")).unwrap();
    h.ensure(&path(&["pPr"]), &w("keepNext")).unwrap(); // before jc in CT_PPrBase
    assert_eq!(names(p), "w:pPr w:r");
    assert_eq!(names(h.find(&path(&["pPr"])).unwrap()), "w:keepNext w:jc");
    fails(h.ensure(&path(&[]), &w("r")), err_repeated());
    fails(h.ensure(&path(&[]), &w("tbl")), err_not_a_child());
    ws.verify().unwrap();
}

/// A child the schema puts before every other goes before an element the
/// table does not know too.
#[test]
fn ensure_first_child_before_unknown() {
    let (ws, body) = open_with(&format!(
        r#"<w:document xmlns:w="{W_URI}"><w:body><w:p><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006"/><w:r/></w:p></w:body></w:document>"#
    ));
    let p = paras(body)[0];
    let h = ws.target(DOC_PART, "p1", &[p]);
    h.ensure(&path(&[]), &w("pPr")).unwrap();
    assert_eq!(names(p), "w:pPr mc:AlternateContent w:r");
}

#[test]
fn set_checked() {
    let (ws, body) = open();
    let h = ws.target(DOC_PART, "p2", &[paras(body)[1]]);
    let jc = path(&["pPr", "jc"]);
    let val = Attr {
        ns: W_NS,
        local: "val".to_string(),
    };
    fails(
        h.set_checked(&jc, &val, "bogus"),
        ooxml_schema::err_schema(),
    );
    h.set_checked(&jc, &val, "center").unwrap();
    assert_eq!(xml(h.find(&jc).unwrap()), r#"<w:jc w:val="center"/>"#);
    ws.verify().unwrap();
}

#[test]
fn units_in_body() {
    let (ws, body) = open();
    // The front of the body's block slot is before w:sectPr.
    let at = ws
        .slot_end(body, "w:CT_Body", &w("p"), true, None, None)
        .unwrap();
    let ns = BTreeMap::from([("w".to_string(), W_URI.to_string())]);
    let nodes = ws
        .parse(body, b"<w:p><w:r><w:t>three</w:t></w:r></w:p>", &ns)
        .unwrap();
    assert_eq!(nodes.len(), 1);
    ws.insert(
        DOC_PART,
        at,
        nodes[0],
        &[NodeAttr {
            node: nodes[0],
            name: "w:rsidR".to_string(),
            value: "00AB12CD".to_string(),
        }],
    )
    .unwrap();
    assert_eq!(names(body), "w:p w:p w:p w:sectPr");
    // Move the new paragraph to the back, then delete the first.
    let ps = paras(body);
    let back = ws
        .slot_end(body, "w:CT_Body", &w("p"), false, ps[2], None)
        .unwrap();
    ws.move_(DOC_PART, ps[2], back).unwrap();
    ws.delete(DOC_PART, ps[0]).unwrap();
    let texts: Vec<String> = paras(body).into_iter().map(text).collect();
    assert_eq!(texts.join(","), "three,two");
    ws.verify().unwrap();
}

#[test]
fn insert_refuses_foreign_attribute() {
    let (ws, body) = open();
    let n = parse_at(&ws, body, "<w:p/>");
    let at = ws
        .slot_end(body, "w:CT_Body", &w("p"), true, None, None)
        .unwrap();
    let before = xml(body);
    let foreign = NodeAttr {
        node: paras(body)[0],
        name: "x".to_string(),
        value: "1".to_string(),
    };
    assert!(
        ws.insert(DOC_PART, at, n, &[foreign]).is_err(),
        "an attribute outside the unit was set"
    );
    assert_eq!(xml(body), before);
}

#[test]
fn replace_run() {
    let (ws, body) = open();
    let p = paras(body)[1];
    let h = ws.target(DOC_PART, "p2", &[p]);
    h.replace_run(
        &path(&[]),
        &w("r"),
        &[Some(
            b"<w:r><w:t>2</w:t></w:r> <w:r><w:t>!</w:t></w:r>".to_vec(),
        )],
    )
    .unwrap();
    assert_eq!(names(p), "w:pPr w:r w:r");
    assert_eq!(text(p), "2!");
    for bad in ["<w:p/>", "", "text"] {
        assert!(
            h.replace_run(&path(&[]), &w("r"), &[Some(bad.as_bytes().to_vec())])
                .is_err(),
            "fragment {bad:?} accepted"
        );
    }
    ws.verify().unwrap();
}

#[test]
fn verify_holds_handles_to_their_unit() {
    let (ws, body) = open();
    let ps = paras(body);
    ws.target(DOC_PART, "p1", &[ps[0]]);
    let peek = ws.peek(DOC_PART, "p2", &[ps[1]]);
    peek.set_attr(&path(&["pPr", "jc"]), "w:val", "right")
        .unwrap();
    fails(ws.verify(), plan::err_undeclared());
}

#[test]
fn path_bound() {
    let (ws, body) = open();
    let h = ws.target(DOC_PART, "body", &[body]);
    let err = h.set_attr(&path(&["p"]), "x", "1").unwrap_err();
    assert_eq!(err.to_string(), "edit: path w:p steps into another object");
}

/// Read is a test Reading.
struct Read(Option<String>);

impl Reading<String> for Read {
    fn get(&self) -> Option<String> {
        self.0.clone()
    }
    fn reason(&self) -> String {
        "absent".to_string()
    }
}

#[test]
fn codec_set() {
    let err_test = gostd::errors::new("test: inexpressible");
    let (ws, body) = open();
    let h = ws.target(DOC_PART, "p2", &[paras(body)[1]]);
    let val = Attr {
        ns: W_NS,
        local: "val".to_string(),
    };
    let writes = Rc::new(Cell::new(0));
    let mut c: Codec<Rc<Handle>, String, Read> = Codec {
        name: "align".to_string(),
        read: Rc::new(|h, i| {
            Read(
                h.find_in(i, &path(&["pPr", "jc"]))
                    .and_then(|e| e.attr_ns(W_URI, "val"))
                    .map(Cow::into_owned),
            )
        }),
        write: Rc::new({
            let (writes, val) = (writes.clone(), val.clone());
            move |h, v| {
                writes.set(writes.get() + 1);
                h.set_checked(&path(&["pPr", "jc"]), &val, v)
            }
        }),
        show: Rc::new(|v| v.to_lowercase()),
    };
    set(&h, &c, &"LEFT".to_string(), &err_test).unwrap();
    assert_eq!(writes.get(), 0);
    set(&h, &c, &"center".to_string(), &err_test).unwrap();
    assert_eq!(writes.get(), 1);
    c.write = Rc::new(move |h, _| h.set_checked(&path(&["pPr", "jc"]), &val, "both"));
    let err = set(&h, &c, &"right".to_string(), &err_test).unwrap_err();
    assert!(err.is(&err_test));
    assert_eq!(
        err.to_string(),
        "align: test: inexpressible: branch 0 reads back as both, want right"
    );
}
