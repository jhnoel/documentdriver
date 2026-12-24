use crate::*;
use gostd::errors::new as new_error;
use gostd::{errorf, strconv};
use ooxml_tree::{ScanNode, ScanStack, ScanVisitor};
use std::cell::Cell;
use std::collections::BTreeMap;

/// Comment is one <comment> of a comments part's commentList.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Comment {
    /// Ref is comment@ref as stored; Row and Col are it parsed as one
    /// cell (1-based), CellOK whether it parsed.
    pub ref_: String,
    pub row: i64,
    pub col: i64,
    pub cell_ok: bool,
    /// AuthorID is comment@authorId; AuthorOK whether it is a decimal
    /// index into the authors list.
    pub author_id: i64,
    pub author_ok: bool,
    /// Text is the plain text of the comment's <text> (CT_Rst): its <t>,
    /// or the <t> of each <r> run joined, with phonetic runs and run
    /// properties left out and _xHHHH_ escapes decoded.
    pub text: String,
    /// Start and End are the element's byte span in the part.
    pub start: i64,
    pub end: i64,
}

/// CommentsPart is a comments part read by ReadComments. Offsets are
/// into the part's text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommentsPart {
    /// Prefix is the main namespace's prefix on the root ("" for the
    /// default namespace), with its colon ("x:").
    pub prefix: String,
    /// Authors are the <author> texts, in order (an authorId indexes
    /// them), and AuthorSpans their elements' byte spans.
    pub authors: Vec<String>,
    pub author_spans: Vec<[i64; 2]>,
    /// AuthorsAt is where a new <author> goes: the start of </authors>,
    /// or, for a self-closing <authors/>, its span (AuthorsEmpty), which
    /// an edit replaces whole.
    pub authors_at: i64,
    pub authors_end: i64,
    pub authors_empty: bool,
    /// ListAt, ListEnd and ListEmpty are commentList's, likewise.
    pub list_at: i64,
    pub list_end: i64,
    pub list_empty: bool,
    /// Comments are the commentList's comments in document order.
    pub comments: Vec<Comment>,
}

impl CommentsPart {
    /// Find returns the index of the comment on cell (row, col), or -1. A
    /// comment whose ref does not parse is never found.
    pub fn find(&self, row: i64, col: i64) -> i64 {
        self.comments
            .iter()
            .position(|c| c.cell_ok && c.row == row && c.col == col)
            .map_or(-1, |i| i as i64)
    }
}

/// ReadComments reads xml, a comments part. Errors: xml that is not
/// well-formed, a root other than a main-namespace comments element, no
/// authors or commentList child, or two of either: the part cannot be
/// edited safely (a reader notes it and leaves its comments out).
pub fn read_comments(xml: &str) -> std::result::Result<CommentsPart, gostd::Error> {
    let mut v = CommentsVisitor {
        authors_at: -1,
        list_at: -1,
        ..Default::default()
    };
    ooxml_tree::scan_borrowed(xml, &mut v)?;
    if let Some(err) = v.err {
        return Err(err);
    }
    if !v.root {
        return Err(new_error("sheet: the comments part has no comments root"));
    }
    if v.authors_at < 0 || v.list_at < 0 {
        return Err(new_error(
            "sheet: the comments part lacks authors or commentList",
        ));
    }
    (v.part.authors_at, v.part.list_at) = (v.authors_at, v.list_at);
    Ok(v.part)
}

/// commentsVisitor is ReadComments' scan: the root at depth 1, authors
/// and commentList at 2, author and comment at 3, text at 4, its t and r
/// at 5 and r's t at 6.
#[derive(Clone, Debug, Default)]
pub(crate) struct CommentsVisitor<'a> {
    pub(crate) ns: ScanStack<'a>,
    pub(crate) stack: Vec<Frame<'a>>,
    pub(crate) root: bool,
    pub(crate) authors_at: i64,
    pub(crate) list_at: i64,
    pub(crate) part: CommentsPart,
    pub(crate) cur: Comment,
    pub(crate) in_text: bool,
    pub(crate) in_t: bool,
    pub(crate) text: String,
    pub(crate) author: bool,
    pub(crate) err: Option<gostd::Error>,
}

impl<'a> ScanVisitor<'a> for CommentsVisitor<'a> {
    fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.end(n)
    }
    fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.leaf(n)
    }
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.start(n)
    }
}

impl<'a> CommentsVisitor<'a> {
    /// Start records the root, the two lists and each author and comment.
    pub fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.ns.push(n);
        let local = n.local();
        let main = xlsx_sml::is_main(self.ns.space(n));
        self.stack.push(Frame {
            local,
            main,
            ..Default::default()
        });
        if !main {
            // Another namespace (extLst content, markup compatibility): not a
            // comment.
            return Ok(());
        }
        let d = self.stack.len();
        let parent = if d >= 2 { self.stack[d - 2].local } else { "" };
        match (d, local) {
            (1, _) => {
                if local != "comments" {
                    self.err = Some(errorf!("sheet: {local} is not a comments root"));
                }
                self.root = true;
                if !n.prefix().is_empty() {
                    self.part.prefix = format!("{}:", n.prefix());
                }
            }
            (2, "authors") => {
                if self.authors_at >= 0 {
                    self.err = Some(new_error("sheet: two authors elements"));
                }
                self.authors_at = 0;
            }
            (2, "commentList") => {
                if self.list_at >= 0 {
                    self.err = Some(new_error("sheet: two commentList elements"));
                }
                self.list_at = 0;
            }
            (3, "author") if parent == "authors" => {
                (self.author, self.in_t) = (true, true);
                self.text.clear();
            }
            (3, "comment") if parent == "commentList" => {
                self.cur = Comment {
                    ref_: attr(n, "ref").into_owned(),
                    ..Default::default()
                };
                if let Some(c) = xlsx_formula::parse_cell(&self.cur.ref_) {
                    (self.cur.row, self.cur.col, self.cur.cell_ok) = (c.row, c.col, true);
                }
                if let Some(s) = n.attr("authorId") {
                    match strconv::atoi(&s) {
                        Ok(id) if id >= 0 && strconv::itoa(id) == s => {
                            (self.cur.author_id, self.cur.author_ok) = (id, true);
                        }
                        _ => {}
                    }
                }
                self.text.clear();
            }
            (4, "text") if parent == "comment" => self.in_text = true,
            (5, "t") if self.in_text => self.in_t = true,
            (6, "t") if self.in_text && parent == "r" => self.in_t = true,
            _ => {}
        }
        Ok(())
    }

    /// End closes an author or a comment and records its span.
    pub fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        let d = self.stack.len();
        let Some(f) = self.stack.pop() else {
            return Ok(());
        };
        self.ns.pop();
        if !f.main {
            return Ok(());
        }
        let (start, end) = n.span();
        if d == 2 && (f.local == "authors" || f.local == "commentList") {
            let et = n.end_tag();
            let empty = et.is_empty();
            let at = if empty { start } else { end - et.len() as i64 };
            if f.local == "authors" {
                (
                    self.authors_at,
                    self.part.authors_end,
                    self.part.authors_empty,
                ) = (at, end, empty);
            } else {
                (self.list_at, self.part.list_end, self.part.list_empty) = (at, end, empty);
            }
        } else if d == 3 && self.author {
            (self.author, self.in_t) = (false, false);
            self.part
                .authors
                .push(xlsx_sml::unescape_x(&self.text).into_owned());
            self.part.author_spans.push([start, end]);
        } else if d == 3 && f.local == "comment" {
            (self.cur.start, self.cur.end) = (start, end);
            self.cur.text = xlsx_sml::unescape_x(&self.text).into_owned();
            self.part.comments.push(self.cur.clone());
        } else if d == 4 && f.local == "text" {
            self.in_text = false;
        } else if f.local == "t" && self.in_text {
            self.in_t = false;
        }
        Ok(())
    }

    /// Leaf appends the text of a t (or of an author).
    pub fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        if self.in_t && is_text(n) {
            self.text.push_str(&n.data());
        }
        Ok(())
    }
}

/// ThreadedComment is one <threadedComment> of a threaded comments part
/// (the 2018 threadedcomments namespace; corpus: apache-poi 64759.xlsx,
/// libreoffice-core threadedComment.xlsx).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThreadedComment {
    /// Ref is threadedComment@ref; Row, Col and CellOK as Comment's.
    pub ref_: String,
    pub row: i64,
    pub col: i64,
    pub cell_ok: bool,
    /// ID, ParentID and PersonID are the attributes ("" when absent):
    /// a reply has a parentId.
    pub id: String,
    pub parent_id: String,
    pub person_id: String,
    /// Text is the text element's character data.
    pub text: String,
    /// Start and End are the element's byte span in the part.
    pub start: i64,
    pub end: i64,
}

/// ReadThreaded reads xml, a threaded comments part: its
/// threadedComment elements (any namespace: the part's own) in document
/// order. Errors: xml that is not well-formed or whose root is not
/// ThreadedComments.
pub fn read_threaded(xml: &str) -> std::result::Result<Vec<ThreadedComment>, gostd::Error> {
    let mut v = ThreadedVisitor::default();
    ooxml_tree::scan_borrowed(xml, &mut v)?;
    match v.err {
        Some(err) => Err(err),
        None => Ok(v.list),
    }
}

/// threadedVisitor is ReadThreaded's scan: the root at depth 1, each
/// threadedComment at 2 and its text at 3.
#[derive(Clone, Debug, Default)]
pub(crate) struct ThreadedVisitor {
    pub(crate) depth: i64,
    pub(crate) cur: ThreadedComment,
    pub(crate) in_t: bool,
    pub(crate) text: String,
    pub(crate) list: Vec<ThreadedComment>,
    pub(crate) err: Option<gostd::Error>,
}

impl<'a> ScanVisitor<'a> for ThreadedVisitor {
    fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.end(n)
    }
    fn leaf(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.leaf(n)
    }
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.start(n)
    }
}

impl ThreadedVisitor {
    /// Start reads a threadedComment's attributes.
    pub fn start(&mut self, n: ScanNode) -> std::result::Result<(), gostd::Error> {
        self.depth += 1;
        let local = n.local();
        match self.depth {
            1 if local != "ThreadedComments" => {
                self.err = Some(errorf!("sheet: {local} is not a threaded comments root"));
            }
            2 if local == "threadedComment" => {
                self.cur = ThreadedComment {
                    ref_: attr(n, "ref").into_owned(),
                    id: attr(n, "id").into_owned(),
                    parent_id: attr(n, "parentId").into_owned(),
                    person_id: attr(n, "personId").into_owned(),
                    ..Default::default()
                };
                if let Some(c) = xlsx_formula::parse_cell(&self.cur.ref_) {
                    (self.cur.row, self.cur.col, self.cur.cell_ok) = (c.row, c.col, true);
                }
                self.text.clear();
            }
            3 if local == "text" => self.in_t = true,
            _ => {}
        }
        Ok(())
    }

    /// End closes a threadedComment.
    pub fn end(&mut self, n: ScanNode) -> std::result::Result<(), gostd::Error> {
        match self.depth {
            2 if n.local() == "threadedComment" => {
                self.cur.text = self.text.clone();
                (self.cur.start, self.cur.end) = n.span();
                self.list.push(self.cur.clone());
            }
            3 => self.in_t = false,
            _ => {}
        }
        self.depth -= 1;
        Ok(())
    }

    /// Leaf appends a threaded comment's text.
    pub fn leaf(&mut self, n: ScanNode) -> std::result::Result<(), gostd::Error> {
        if self.in_t && is_text(n) {
            self.text.push_str(&n.data());
        }
        Ok(())
    }
}

/// ReadPersons reads xml, a persons part (personList of person
/// elements): each person's id and displayName. Errors: xml that is not
/// well-formed or whose root is not personList.
pub fn read_persons(xml: &str) -> std::result::Result<BTreeMap<String, String>, gostd::Error> {
    let mut out = BTreeMap::new();
    let depth = Cell::new(0);
    let mut err = None;
    ooxml_tree::scan_borrowed(
        xml,
        &mut VisitFuncs {
            start: &mut |n| {
                depth.set(depth.get() + 1);
                if depth.get() == 1 && n.local() != "personList" {
                    err = Some(errorf!("sheet: {} is not a personList root", n.local()));
                } else if depth.get() == 2
                    && n.local() == "person"
                    && let (Some(id), Some(name)) = (n.attr("id"), n.attr("displayName"))
                {
                    out.insert(id.into_owned(), name.into_owned());
                }
            },
            end: &mut || depth.set(depth.get() - 1),
        },
    )?;
    match err {
        Some(err) => Err(err),
        None => Ok(out),
    }
}

/// visitFuncs is a tree.Visitor of two functions, for scans that need
/// only start tags and depth.
pub(crate) struct VisitFuncs<'a> {
    pub(crate) start: &'a mut dyn FnMut(ScanNode),
    pub(crate) end: &'a mut dyn FnMut(),
}

impl<'a> ScanVisitor<'a> for VisitFuncs<'_> {
    /// End calls end.
    fn end(&mut self, _: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        (self.end)();
        Ok(())
    }
    /// Leaf ignores text.
    fn leaf(&mut self, _: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        Ok(())
    }
    /// Start calls start.
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        (self.start)(n);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_sml::NS_MAIN;

    /// A comments part as Excel writes one, with a plain-text comment and a
    /// phonetic run beside.
    const COMMENTS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<comments xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><authors><author>Ada</author><author>Bob_x000D_</author></authors><commentList><comment ref="A2" authorId="0"><text><r><rPr><b/><sz val="8"/></rPr><t>Ada:</t></r><r><rPr><sz val="8"/></rPr><t xml:space="preserve">
note &amp; more</t></r><rPh sb="0" eb="1"><t>phonetic</t></rPh></text></comment><comment ref="C3" authorId="1"><text><t>plain</t></text><commentPr/></comment><comment ref="A1:B2" authorId="x"><text><t>area</t></text></comment></commentList></comments>"#;

    #[test]
    fn read() {
        let p = read_comments(COMMENTS).unwrap();
        assert_eq!(p.authors, ["Ada", "Bob\r"]);
        let [a, b, c] = &p.comments[..] else {
            panic!("{} comments", p.comments.len())
        };
        assert!(a.cell_ok && a.author_ok);
        assert_eq!(
            (a.row, a.col, a.author_id, a.text.as_str()),
            (2, 1, 0, "Ada:\nnote & more")
        );
        let span = &COMMENTS[a.start as usize..a.end as usize];
        assert!(span.starts_with(r#"<comment ref="A2""#) && span.ends_with("</comment>"));
        assert_eq!(
            (b.row, b.col, b.author_id, b.text.as_str()),
            (3, 3, 1, "plain")
        );
        assert!(!c.cell_ok && !c.author_ok);
        assert!(COMMENTS[p.authors_at as usize..].starts_with("</authors>"));
        assert!(COMMENTS[p.list_at as usize..].starts_with("</commentList>"));
        assert_eq!((p.find(3, 3), p.find(9, 9)), (1, -1));
    }

    #[test]
    fn refused() {
        for (root, inner) in [
            ("comments", "<authors/></comments>"),
            ("comments", "<commentList/></comments>"),
            ("other", "<authors/><commentList/></other>"),
            ("comments", "<authors/><authors/><commentList/></comments>"),
            ("comments", "<authors/><commentList>"),
        ] {
            let x = format!(r#"<{root} xmlns="{NS_MAIN}">{inner}"#);
            assert!(read_comments(&x).is_err(), "read {x}");
        }
        let x =
            format!(r#"<x:comments xmlns:x="{NS_MAIN}"><x:authors/><x:commentList/></x:comments>"#);
        let p = read_comments(&x).unwrap();
        assert!(p.prefix == "x:" && p.authors_empty && p.list_empty);
    }

    #[test]
    fn threaded() {
        const NS: &str = "http://schemas.microsoft.com/office/spreadsheetml/2018/threadedcomments";
        let list = read_threaded(&format!(
            r#"<ThreadedComments xmlns="{NS}"><threadedComment ref="A2" personId="{{P}}" id="{{1}}"><text>a comment</text></threadedComment><threadedComment ref="A2" personId="{{P}}" id="{{2}}" parentId="{{1}}"><text>A reply</text></threadedComment></ThreadedComments>"#
        ))
        .unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(
            (list[0].text.as_str(), list[0].row, list[0].col),
            ("a comment", 2, 1)
        );
        assert!(list[1].parent_id == "{1}" && list[1].cell_ok);
        assert!(read_threaded("<comments/>").is_err());
        let persons = read_persons(&format!(
            r#"<personList xmlns="{NS}"><person displayName="Ada" id="{{P}}"/></personList>"#
        ));
        assert_eq!(persons.unwrap()["{P}"], "Ada");
    }
}
