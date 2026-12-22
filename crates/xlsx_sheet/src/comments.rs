use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
        todo!()
    }
}

/// ReadComments reads xml, a comments part. Errors: xml that is not
/// well-formed, a root other than a main-namespace comments element, no
/// authors or commentList child, or two of either: the part cannot be
/// edited safely (a reader notes it and leaves its comments out).
pub fn read_comments(xml: &str) -> std::result::Result<CommentsPart, gostd::Error> {
    todo!()
}

/// commentsVisitor is ReadComments' scan: the root at depth 1, authors
/// and commentList at 2, author and comment at 3, text at 4, its t and r
/// at 5 and r's t at 6.
#[derive(Clone, Debug, Default)]
pub(crate) struct CommentsVisitor {
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) stack: Vec<Frame>,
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

impl ooxml_tree::Visitor for CommentsVisitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl CommentsVisitor {
    /// Start records the root, the two lists and each author and comment.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End closes an author or a comment and records its span.
    pub fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf appends the text of a t (or of an author).
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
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
}

/// ReadThreaded reads xml, a threaded comments part: its
/// threadedComment elements (any namespace: the part's own) in document
/// order. Errors: xml that is not well-formed or whose root is not
/// ThreadedComments.
pub fn read_threaded(xml: &str) -> std::result::Result<Vec<ThreadedComment>, gostd::Error> {
    todo!()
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

impl ooxml_tree::Visitor for ThreadedVisitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl ThreadedVisitor {
    /// Start reads a threadedComment's attributes.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End closes a threadedComment.
    pub fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf appends a threaded comment's text.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// ReadPersons reads xml, a persons part (personList of person
/// elements): each person's id and displayName. Errors: xml that is not
/// well-formed or whose root is not personList.
pub fn read_persons(xml: &str) -> std::result::Result<std::collections::BTreeMap<String, String>, gostd::Error> {
    todo!()
}

/// visitFuncs is a tree.Visitor of two functions, for scans that need
/// only start tags and depth.
#[derive(Clone)]
pub(crate) struct VisitFuncs {
    pub(crate) start: Rc<dyn Fn(Node)>,
    pub(crate) end: Rc<dyn Fn()>,
}

impl ooxml_tree::Visitor for VisitFuncs {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl VisitFuncs {
    /// Start calls start.
    pub fn start(&self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End calls end.
    pub fn end(&self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf ignores text.
    pub fn leaf(&self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
