use ooxml_tree::Node;

gostd::sentinel! {
    /// ErrContent is wrapped by every refusal of the content itself (what the
    /// HTML asks for cannot be built here): the operation reports it as
    /// invalid_operation on its html field. Other errors are failures of the
    /// engine.
    pub fn err_content = "html"
}

/// contentErr returns a refusal of the content with a formatted message.
/// The message is the reader's alone: the field the refusal names is the
/// path's, so no "html:" prefix (contract §2).
pub(crate) fn content_err(msg: impl Into<String>) -> gostd::Error {
    gostd::Error::of(ContentError(msg.into()))
}

/// contentError is a refusal of the content: its message, errors.Is
/// ErrContent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ContentError(pub String);

impl gostd::ErrorValue for ContentError {
    fn message(&self) -> String {
        self.0.clone()
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        target.same(&err_content())
    }
}

/// ElementError is content the lowering does not build yet, named by its
/// HTML element ("table", "ol", "img", "footnote"). It is a refusal of the
/// content (errors.Is ErrContent).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementError {
    pub element: String,
    pub msg: String,
}

impl gostd::ErrorValue for ElementError {
    fn message(&self) -> String {
        format!("<{}>: {}", self.element, self.msg)
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        target.same(&err_content())
    }
}

impl From<ElementError> for gostd::Error {
    /// The refusal as an error, so that `?` and `.into()` return it.
    fn from(e: ElementError) -> gostd::Error {
        gostd::Error::of(e)
    }
}

/// element_err is an ElementError of element with a message, as the error
/// to return.
pub(crate) fn element_err(element: &str, msg: impl Into<String>) -> gostd::Error {
    ElementError {
        element: element.into(),
        msg: msg.into(),
    }
    .into()
}

/// unsupported returns an ElementError saying the element is not supported here yet.
pub(crate) fn unsupported(element: &str) -> gostd::Error {
    element_err(element, "not supported here yet")
}

/// RefError is an item whose data-ref names nothing in the content being
/// replaced (contract.md section 7: not_found).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RefError {
    /// Ref is the address the item carried.
    pub ref_: String,
}

impl gostd::ErrorValue for RefError {
    fn message(&self) -> String {
        format!(
            "data-ref {} names nothing in the content being replaced",
            self.ref_
        )
    }
}

impl From<RefError> for gostd::Error {
    /// The refusal as an error, so that `?` and `.into()` return it.
    fn from(e: RefError) -> gostd::Error {
        gostd::Error::of(e)
    }
}

gostd::sentinel! {
    /// ErrStrict is returned for an equation in a Strict document: the
    /// converter writes transitional Office Math only.
    pub fn err_strict = "new equations cannot be written into a Strict document"
}

/// AttributeError is a refusal of an attribute's value, named by the
/// attribute ("style"). It is a refusal of the content (errors.Is
/// ErrContent). Source, when set, is the input attribute that holds the
/// value when it is not Attr (a character style: Attr "style", Source
/// "data-style").
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AttributeError {
    pub attr: String,
    pub msg: String,
    pub source: String,
}

impl gostd::ErrorValue for AttributeError {
    fn message(&self) -> String {
        format!("{}: {}", self.attr, self.msg)
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        target.same(&err_content())
    }
}

impl From<AttributeError> for gostd::Error {
    /// The refusal as an error, so that `?` and `.into()` return it.
    fn from(e: AttributeError) -> gostd::Error {
        gostd::Error::of(e)
    }
}

impl AttributeError {
    /// Path is the attribute a refusal's path names: Source when set, else
    /// Attr.
    pub fn path(&self) -> &str {
        if !self.source.is_empty() {
            return &self.source;
        }
        &self.attr
    }
}

/// styleErr refuses a table, row or cell style.
pub(crate) fn style_err(msg: impl Into<String>) -> gostd::Error {
    AttributeError {
        attr: "style".into(),
        msg: msg.into(),
        source: String::new(),
    }
    .into()
}

/// characterStyleErr refuses a character style (a span's data-style)
/// that names no style of the document.
pub(crate) fn character_style_err(id: &str) -> gostd::Error {
    AttributeError {
        attr: "style".into(),
        msg: format!("unknown character style {}", gostd::fmt::q(id)),
        source: "data-style".into(),
    }
    .into()
}

/// comment_mark_err refuses a comment's marker, atom a, in new content.
pub(crate) fn comment_mark_err(a: &docx_html::Atom) -> gostd::Error {
    let start = a.atom_object.as_ref().is_some_and(|o| o.start);
    AttributeError {
        attr: format!("data-comment-{}", if start { "start" } else { "end" }),
        msg: "a comment is not content: leave its marker out, and add a comment with comment.add"
            .into(),
        source: String::new(),
    }
    .into()
}

/// one_node is the only node of a parsed fragment; a failed parse, or any
/// other number of nodes, is an error saying what (Go joins a plain error
/// with the parse's).
pub(crate) fn one_node(
    parsed: std::result::Result<Vec<Node>, gostd::Error>,
    what: impl Into<String>,
) -> std::result::Result<Node, gostd::Error> {
    match parsed {
        Ok(nodes) => match nodes[..] {
            [n] => Ok(n),
            _ => Err(gostd::errors::new(what)),
        },
        Err(err) => {
            let what = gostd::errors::new(what);
            Err(gostd::errors::join(vec![what.clone(), err]).unwrap_or(what))
        }
    }
}
