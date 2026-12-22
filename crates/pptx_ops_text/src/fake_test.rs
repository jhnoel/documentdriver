//! An Object over documents in memory, and fixtures, for the tests.
use crate::*;
use gostd::{Result, bail};
use ooxml_edit::{Name, Path};
use ooxml_tree::{Document, Node};
use pptx_derive::{DML, PML, child, is};
use std::cell::{Cell, RefCell};

const NS_DECL: &str = "xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" \
    xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
    xmlns:mc=\"http://schemas.openxmlformats.org/markup-compatibility/2006\" \
    xmlns:a14=\"http://schemas.microsoft.com/office/drawing/2010/main\"";

/// sp returns a shape element holding body (a p:txBody, or "" for none).
pub(crate) fn sp(body: &str) -> String {
    format!(
        "<p:sp {NS_DECL}><p:nvSpPr><p:cNvPr id=\"2\" name=\"Box\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/>{body}</p:sp>"
    )
}

/// Fake implements Object over one document per branch, editing by
/// splicing bytes and re-parsing, so that tests need no tree mutators.
pub(crate) struct Fake {
    docs: RefCell<Vec<Document>>,
    pub(crate) replaces: Cell<i64>,
}

impl Fake {
    pub(crate) fn new(branches: &[&str]) -> Fake {
        let docs = branches
            .iter()
            .map(|b| ooxml_tree::parse(b.as_bytes()).expect("fixture"));
        Fake {
            docs: RefCell::new(docs.collect()),
            replaces: Cell::new(0),
        }
    }
    fn doc(&self, i: i64) -> Document {
        self.docs.borrow()[i as usize]
    }
    pub(crate) fn xml(&self, i: i64) -> String {
        String::from_utf8(self.doc(i).bytes()).unwrap()
    }
    pub(crate) fn body(&self, i: i64) -> Node {
        self.text_body(i).expect("a text body")
    }
    pub(crate) fn html(&self, i: i64) -> String {
        render(&read_body(self.body(i)))
    }
    fn splice(&self, i: i64, s: usize, e: usize, ins: &[u8]) -> Result<()> {
        let src = self.doc(i).bytes();
        let d = ooxml_tree::parse(&[&src[..s], ins, &src[e..]].concat())?;
        self.docs.borrow_mut()[i as usize] = d;
        Ok(())
    }
}

/// span is where n stands in the bytes it was parsed from.
fn span(n: Node) -> (usize, usize) {
    let (s, e) = n.span().expect("a parsed node");
    (s as usize, e as usize)
}

impl Object for Fake {
    fn branches(&self) -> i64 {
        self.docs.borrow().len() as i64
    }
    fn elem(&self, i: i64) -> Node {
        self.doc(i).root().expect("a root")
    }
    /// Supports what set asks for: p:txBody on a p:sp and a:bodyPr in it.
    fn ensure(&self, parent: &Path, c: &Name) -> Result<()> {
        for i in 0..self.branches() {
            match (parent.0.len(), c.local()) {
                (0, "txBody") => {
                    if self.text_body(i).is_none() {
                        let end = self.xml(i).rfind("</p:sp>").unwrap();
                        self.splice(i, end, end, b"<p:txBody/>")?;
                    }
                }
                (1, "bodyPr") => {
                    let b = self.body(i);
                    if child(b, DML, "bodyPr").is_none() {
                        let (s, e) = span(b);
                        self.splice(i, s, e, b"<p:txBody><a:bodyPr/></p:txBody>")?;
                    }
                }
                (_, l) => bail!("fake: ensure {l} not supported"),
            }
        }
        Ok(())
    }
    /// The fake keeps no input form, so every body is written as the plan
    /// gives it.
    fn original_text_body(&self, _: i64) -> Result<Option<Node>> {
        Ok(None)
    }
    /// Swaps the range from the body's first a:p to its last for the
    /// fragment, or, with none, puts it after a:lstStyle, else a:bodyPr.
    fn replace_paragraphs(&self, frags: &[Option<Vec<u8>>]) -> Result<()> {
        self.replaces.set(self.replaces.get() + 1);
        assert_eq!(frags.len() as i64, self.branches());
        for (i, frag) in (0..).zip(frags) {
            let Some(frag) = frag else { continue };
            let body = self.body(i);
            let paras: Vec<Node> = body.elements_seq().filter(|&c| is(c, DML, "p")).collect();
            let (s, e) = match paras.as_slice() {
                [] => {
                    let anchor =
                        child(body, DML, "lstStyle").or_else(|| child(body, DML, "bodyPr"));
                    let e = span(anchor.unwrap()).1;
                    (e, e)
                }
                [first, .., last] => (span(*first).0, span(*last).1),
                [one] => span(*one),
            };
            self.splice(i, s, e, frag)?;
        }
        Ok(())
    }
    fn text_body(&self, i: i64) -> Option<Node> {
        child(self.elem(i), PML, "txBody")
    }
}
