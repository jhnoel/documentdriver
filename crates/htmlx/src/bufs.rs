use std::borrow::Cow;

/// The tag and attribute names the callers' markup uses most, sorted: a
/// name found here costs no allocation.
pub(crate) static KNOWN_NAMES: &[&str] = &[
    "a",
    "align",
    "alt",
    "article",
    "aside",
    "b",
    "base",
    "big",
    "blockquote",
    "body",
    "br",
    "caption",
    "cite",
    "class",
    "code",
    "col",
    "colgroup",
    "colspan",
    "comment-end",
    "comment-start",
    "data-author",
    "data-comment-end",
    "data-comment-start",
    "data-date",
    "data-field",
    "data-id",
    "data-kind",
    "data-level",
    "data-list",
    "data-notes",
    "data-num",
    "data-ref",
    "data-section",
    "data-style",
    "data-table",
    "dd",
    "del",
    "dir",
    "display",
    "div",
    "dl",
    "dt",
    "em",
    "endnote",
    "equation",
    "figure",
    "font",
    "footer",
    "footnote",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "height",
    "hidden",
    "hr",
    "href",
    "html",
    "i",
    "id",
    "image",
    "img",
    "ins",
    "lang",
    "li",
    "link",
    "main",
    "mark",
    "meta",
    "name",
    "nav",
    "ol",
    "opaque",
    "p",
    "page-count",
    "page-number",
    "pre",
    "q",
    "rowspan",
    "rp",
    "rt",
    "ruby",
    "s",
    "section",
    "small",
    "span",
    "src",
    "start",
    "strike",
    "strong",
    "style",
    "sub",
    "sup",
    "tab",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "type",
    "u",
    "ul",
    "valign",
    "value",
    "width",
];

/// Returns a tag or attribute name: the shared string of a known name,
/// else a new one.
pub(crate) fn shared_name(name: &str) -> Cow<'static, str> {
    match KNOWN_NAMES.binary_search(&name) {
        Ok(i) => Cow::Borrowed(KNOWN_NAMES[i]),
        Err(_) => Cow::Owned(name.to_string()),
    }
}

/// Collects text, typically one slice of the input: while it holds only
/// the first string written to it, it borrows that string, and only a
/// second write copies (into storage reused from one text to the next).
#[derive(Default)]
pub(crate) struct TextBuf<'a> {
    /// The text while it is one written string.
    s: &'a str,
    /// The text once copied.
    b: String,
    copied: bool,
}

impl<'a> TextBuf<'a> {
    /// Copies the text into `b`, where further writes append.
    fn spill(&mut self) {
        if !self.copied {
            self.b.clear();
            self.b.push_str(self.s);
            self.s = "";
            self.copied = true;
        }
    }

    /// Appends `s`, borrowing it when it is the first.
    pub(crate) fn append_string(&mut self, s: &'a str) {
        if !self.copied && self.s.is_empty() {
            self.s = s;
            return;
        }
        self.append_copy(s);
    }

    /// Appends a copy of `s`.
    pub(crate) fn append_copy(&mut self, s: &str) {
        self.spill();
        self.b.push_str(s);
    }

    /// Appends `r`.
    pub(crate) fn append_rune(&mut self, r: char) {
        self.spill();
        self.b.push(r);
    }

    /// Returns the text.
    pub(crate) fn as_str(&self) -> &str {
        if self.copied { &self.b } else { self.s }
    }

    /// Empties the buffer, keeping its storage.
    pub(crate) fn reset(&mut self) {
        self.s = "";
        self.b.clear();
        self.copied = false;
    }
}
