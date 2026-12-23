use std::borrow::Cow;
use std::rc::Rc;

/// Attr is an attribute.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attr {
    pub name: Cow<'static, str>,
    pub value: String,
}

/// Node is an element (`tag` set) or a text node (`tag` empty).
///
/// Offsets are bytes of the input as the parser reads it, with CR and
/// CRLF read as LF (`normalize_newlines`; the input itself when it has no
/// CR).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub tag: Cow<'static, str>,
    pub attrs: Vec<Attr>,
    pub kids: Vec<Rc<Node>>,
    pub text: String,
    /// The parser's position when the node was added: for an
    /// element its start tag made, the offset just after that tag; for
    /// one the parser implied (a tbody, or a p an unmatched `</p>` makes),
    /// the offset just after the token that implied it; for a text node,
    /// the offset just after the token that ended the text. It places
    /// errors; it is not where the node starts.
    pub off: i64,
    /// The offset of the '<' of the start tag that made the
    /// element, -1 for an element the parser implied.
    pub start: i64,
    /// The offset just after the end tag that closed the element (for a
    /// void or self-closing element, just after its start tag, `off`), and
    /// -1 when no end tag of its own closed it: another tag or the end of
    /// the input did. So `input[start..end]` is the element as written when
    /// both are set. A text node has neither (0).
    pub end: i64,
}

impl Node {
    /// Returns the value of the first attribute named `name`.
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.value.as_str())
    }

    /// Concatenates the text of the node and its descendants. Trees from
    /// this crate are at most `MAX_DEPTH` deep, which bounds the recursion.
    pub fn text_content(&self) -> String {
        let mut b = String::new();
        self.append_text_content(&mut b);
        b
    }

    /// Appends the text of the node and its descendants to `b`.
    fn append_text_content(&self, b: &mut String) {
        if self.tag.is_empty() {
            b.push_str(&self.text);
            return;
        }
        for k in &self.kids {
            k.append_text_content(b);
        }
    }
}

/// The deepest element nesting the parser accepts.
pub const MAX_DEPTH: i64 = 128;
