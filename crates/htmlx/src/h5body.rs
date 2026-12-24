use crate::*;
use std::borrow::Cow;
use std::fmt;

// The "in body" rules of the HTML dialect (see html5.rs), including
// tables. Where the specification would repair the tree in a way that
// moves content, the builder fails with an UnsupportedError instead.

/// Reports whether `name` is an HTML element whose parsing rules are not ported.
/// docxdriver's lowering rejects every one of them wherever it meets one.
fn is_unsupported(name: &str) -> bool {
    matches!(
        name,
        "address"
            | "applet"
            | "area"
            | "aside"
            | "basefont"
            | "bgsound"
            | "big"
            | "button"
            | "caption"
            | "center"
            | "code"
            | "col"
            | "colgroup"
            | "dd"
            | "details"
            | "dialog"
            | "dir"
            | "dl"
            | "dt"
            | "embed"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "font"
            | "form"
            | "frame"
            | "frameset"
            | "hgroup"
            | "hr"
            | "iframe"
            | "input"
            | "keygen"
            | "listing"
            | "marquee"
            | "math"
            | "menu"
            | "nav"
            | "nobr"
            | "noembed"
            | "noframes"
            | "noscript"
            | "object"
            | "optgroup"
            | "option"
            | "param"
            | "plaintext"
            | "pre"
            | "rb"
            | "rp"
            | "rt"
            | "rtc"
            | "script"
            | "search"
            | "select"
            | "small"
            | "source"
            | "summary"
            | "svg"
            | "template"
            | "textarea"
            | "track"
            | "tt"
            | "wbr"
            | "xmp"
    )
}

/// The WHATWG "special" category restricted to the elements this
/// builder creates; it decides where stray end tags stop.
fn is_special(tag: &str) -> bool {
    matches!(
        tag,
        "article"
            | "aside"
            | "base"
            | "blockquote"
            | "body"
            | "br"
            | "div"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "head"
            | "header"
            | "html"
            | "img"
            | "li"
            | "link"
            | "main"
            | "meta"
            | "ol"
            | "p"
            | "section"
            | "style"
            | "table"
            | "tbody"
            | "td"
            | "tfoot"
            | "th"
            | "thead"
            | "title"
            | "tr"
            | "ul"
    )
}

/// Reports whether `tag` is html, table, td, or th, a scope-stopping element.
fn is_scope_boundary(tag: &str) -> bool {
    matches!(tag, "html" | "table" | "td" | "th")
}

/// Reports whether `name` is h1 through h6.
fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// Reports whether `name` is table or one of its section and row elements.
pub(crate) fn is_table_section(name: &str) -> bool {
    matches!(name, "table" | "tbody" | "thead" | "tfoot" | "tr")
}

/// Reports whether `name` is tbody, thead, tfoot, tr, td, or th.
fn is_table_structure(name: &str) -> bool {
    matches!(name, "tbody" | "thead" | "tfoot" | "tr" | "td" | "th")
}

/// Reports whether `name` is a, b, i, u, s, strike, strong, or em.
fn is_formatting(name: &str) -> bool {
    matches!(
        name,
        "a" | "b" | "i" | "u" | "s" | "strike" | "strong" | "em"
    )
}

/// Reports whether `name` is a block container: an element that closes an
/// open p and that its own end tag closes.
fn is_container(name: &str) -> bool {
    matches!(
        name,
        "div"
            | "ul"
            | "ol"
            | "blockquote"
            | "section"
            | "header"
            | "footer"
            | "main"
            | "article"
            | "aside"
    )
}

/// Reports whether the specification closes `tag` implicitly before
/// most end tags; of those elements the builder only ever opens p and li.
fn implied_end(tag: &str) -> bool {
    matches!(tag, "p" | "li")
}

/// The tag that closes open elements (`H5::close_to`): an end tag
/// </tag> when `closes` is empty, else a start tag <tag> that closes what
/// `closes` names. It is spelled out only in the message of a failure.
#[derive(Copy, Clone)]
struct Reason<'n> {
    tag: &'n str,
    closes: &'static str,
}

impl fmt::Display for Reason<'_> {
    /// Spells the reason out: "</tag>" or "<tag> closes " and `closes`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.closes.is_empty() {
            return write!(f, "</{}>", self.tag);
        }
        write!(f, "<{}> closes {}", self.tag, self.closes)
    }
}

/// The reason of the end tag </tag>.
fn end_of(tag: &str) -> Reason<'_> {
    Reason { tag, closes: "" }
}

impl<'a> H5<'a> {
    /// Finds the nearest open element whose tag `matches` holds for, stopping at
    /// a scope boundary (and at ul/ol for list-item scope); it returns None when
    /// none is in scope.
    fn in_scope(&self, matches: impl Fn(&str) -> bool, list_item: bool) -> Option<usize> {
        for i in (0..self.stack.len()).rev() {
            let tag = self.tag_at(i);
            if matches(tag) {
                return Some(i);
            }
            if is_scope_boundary(tag) || (list_item && (tag == "ul" || tag == "ol")) {
                return None;
            }
        }
        None
    }

    /// Pops the stack down to and including index `i`. Implied-end
    /// elements (p, li) may always sit above `i`. For an end tag (`why.closes` is
    /// empty) so may other inline elements that the specification closes without
    /// reopening (span, sup, ins and the like), as an unclosed inline at
    /// the end of its block loses nothing. Anything else fails: formatting
    /// elements the specification would reopen in the following content, and
    /// any element a start tag would close, which would move that tag's
    /// content out of an element the author left open around it.
    fn close_to(&mut self, i: usize, why: Reason<'_>) {
        // Strict input closes only what HTML lets an author leave open.
        let lenient = why.closes.is_empty() && !self.opts.strict;
        for j in (i + 1..self.stack.len()).rev() {
            let tag = self.tag_at(j);
            if !implied_end(tag) && !(lenient && !is_formatting(tag) && !is_special(tag)) {
                let e = unsupported_structure(format_args!("{why} while <{tag}> is still open"));
                return self.fail(e);
            }
        }
        for j in i..self.stack.len() {
            self.closed(self.stack[j]);
        }
        self.stack.truncate(i);
    }

    /// Closes the open p element, if any, for the given reason.
    fn close_p(&mut self, why: Reason<'_>) {
        if let Some(i) = self.in_scope(|t| t == "p", false) {
            self.close_to(i, why);
        }
    }

    /// Handles body tokens, delegating start and end tags and rejecting strict stray end tags.
    pub(crate) fn in_body(&mut self, t: &mut Token<'a>) {
        match t.kind {
            TokenKind::Char => self.insert_body_char(t.r),
            TokenKind::StartTag => {
                self.start_tag(t);
                if t.self_closing
                    && self.current_tag() == t.name
                    && self
                        .opts
                        .self_closing
                        .get(&*t.name)
                        .copied()
                        .unwrap_or(false)
                {
                    self.pop();
                }
            }
            TokenKind::EndTag => {
                let open = self.stack.len();
                self.end_tag(t);
                // An end tag that closed nothing was ignored, or turned into an
                // element (</p>, </br>): strict input refuses both.
                let name = &t.name;
                if self.opts.strict
                    && !self.failed()
                    && self.stack.len() >= open
                    && name != "body"
                    && name != "html"
                {
                    self.fail(unsupported_structure(format_args!(
                        "</{name}> has no open <{name}> to close"
                    )));
                }
            }
            _ => {}
        }
    }

    /// Handles a body start tag, applying its element-specific insertion rules.
    fn start_tag(&mut self, t: &mut Token<'a>) {
        let name = if t.name == "image" {
            Cow::Borrowed("img")
        } else {
            t.name.clone()
        };
        if is_unsupported(&name) && (name != "aside" || !self.opts.aside) {
            return self.fail(unsupported_element(&name));
        }
        let cur = self.current_tag();
        if is_table_section(cur)
            && !is_table_structure(&name)
            && !matches!(&*name, "html" | "body" | "head")
        {
            let e = unsupported_structure(format_args!(
                "<{name}> directly inside <{cur}> (docxdriver moves it before the table)"
            ));
            return self.fail(e);
        }
        match &*name {
            "title" => return self.raw_text(t, State::RcData),
            "style" => return self.raw_text(t, State::RawText),
            _ => {}
        }
        let attrs = std::mem::take(&mut t.attrs);
        match &*name {
            "html" => self.merge_root_attrs(attrs),
            "body" if self.stack.len() >= 2 && self.tag_at(1) == "body" => {
                self.merge_attrs(self.stack[1], attrs);
            }
            // No element holds what these tags carry.
            "head" | "body" => {
                if let Some(a) = attrs.first().filter(|_| self.opts.strict) {
                    let e = unknown_attribute(&a.name, &name);
                    self.fail(e);
                }
            }
            "meta" | "link" | "base" | "br" | "img" => self.insert_void(name, attrs),
            tag if tag == "p" || is_container(tag) => {
                self.close_p(Reason {
                    tag,
                    closes: "the open <p>",
                });
                self.insert(name, attrs);
            }
            tag if is_heading(tag) => {
                self.close_p(Reason {
                    tag,
                    closes: "the open <p>",
                });
                if is_heading(self.current_tag()) {
                    self.pop();
                }
                self.insert(name, attrs);
            }
            "li" => {
                self.close_list_item();
                self.close_p(Reason {
                    tag: "li",
                    closes: "the open <p>",
                });
                self.insert(name, attrs);
            }
            "table" => {
                if !self.quirks {
                    self.close_p(Reason {
                        tag: "table",
                        closes: "the open <p>",
                    });
                }
                self.insert(name, attrs);
            }
            tag if is_table_structure(tag) => self.table_start(name, attrs),
            "a" if self.open_formatting("a") => {
                self.fail(unsupported_structure("<a> inside an open <a>"));
            }
            // Formatting and generic elements; a self-closing flag on a
            // non-void HTML element is ignored, as HTML does.
            _ => {
                self.insert(name, attrs);
            }
        }
    }

    /// Reports whether an element named `name` is open above the nearest table
    /// cell (the specification's active formatting elements since the last
    /// marker).
    fn open_formatting(&self, name: &str) -> bool {
        for i in (0..self.stack.len()).rev() {
            match self.tag_at(i) {
                "td" | "th" => return false,
                tag if tag == name => return true,
                _ => {}
            }
        }
        false
    }

    /// Closes an open <li> before a new one, as the specification
    /// does, stopping at special elements other than div and p.
    fn close_list_item(&mut self) {
        for i in (0..self.stack.len()).rev() {
            let tag = self.tag_at(i);
            if tag == "li" {
                return self.close_to(
                    i,
                    Reason {
                        tag: "li",
                        closes: "the open <li>",
                    },
                );
            }
            if is_special(tag) && tag != "div" && tag != "p" {
                return;
            }
        }
    }

    /// Returns the nearest table-structure element on the stack, the
    /// insertion mode the specification would be in, or "" outside a table.
    fn table_context(&self) -> &'static str {
        for i in (0..self.stack.len()).rev() {
            match self.tag_at(i) {
                "td" => return "td",
                "th" => return "th",
                "tr" => return "tr",
                "tbody" => return "tbody",
                "thead" => return "thead",
                "tfoot" => return "tfoot",
                "table" => return "table",
                "html" => return "",
                _ => {}
            }
        }
        ""
    }

    /// Closes the open cell; only implied-end elements may be open
    /// inside it.
    fn close_cell(&mut self, why: Reason<'_>) -> bool {
        let Some(i) = self.in_scope(|t| t == "td" || t == "th", false) else {
            return false;
        };
        self.close_to(i, why);
        !self.failed()
    }

    /// Handles a table-structure start tag, implying sections and rows as needed.
    fn table_start(&mut self, name: Cow<'static, str>, attrs: Vec<Attr>) {
        let mut ctx = self.table_context();
        if ctx.is_empty() {
            return; // ignored outside a table, as in the specification
        }
        if ctx == "td" || ctx == "th" {
            if !self.close_cell(Reason {
                tag: &name,
                closes: "the open cell",
            }) {
                return;
            }
            ctx = "tr";
        }
        match &*name {
            "td" | "th" => match ctx {
                "table" => {
                    self.insert("tbody".into(), Vec::new());
                    self.insert("tr".into(), Vec::new());
                }
                "tbody" | "thead" | "tfoot" => {
                    self.insert("tr".into(), Vec::new());
                }
                _ => {}
            },
            "tr" => match ctx {
                "tr" => self.pop(),
                "table" => {
                    self.insert("tbody".into(), Vec::new());
                }
                _ => {}
            },
            // tbody, thead, tfoot
            _ => match ctx {
                "tr" => {
                    self.pop();
                    self.pop();
                }
                "tbody" | "thead" | "tfoot" => self.pop(),
                _ => {}
            },
        }
        self.insert(name, attrs);
    }

    /// Handles a body end tag, closing its element and inserting empty p or br where specified.
    fn end_tag(&mut self, t: &mut Token<'a>) {
        let name = t.name.clone();
        match &*name {
            "body" | "html" => {
                if self.in_scope(|t| t == "body", false).is_some() {
                    self.mode = Mode::AfterBody;
                    if name == "html" {
                        self.process(t);
                    }
                }
            }
            "p" => {
                if self.in_scope(|t| t == "p", false).is_some() {
                    return self.close_p(end_of("p"));
                }
                self.insert_for_end_tag("p");
            }
            "li" => {
                if let Some(i) = self.in_scope(|t| t == "li", true) {
                    self.close_to(i, end_of("li"));
                }
            }
            tag if is_heading(tag) => {
                if let Some(i) = self.in_scope(is_heading, false) {
                    self.close_to(i, end_of(tag));
                }
            }
            tag if is_container(tag) => {
                if let Some(i) = self.in_scope(|t| t == tag, false) {
                    self.close_to(i, end_of(tag));
                }
            }
            tag @ ("td" | "th") => {
                if let Some(i) = self.in_table_scope(tag) {
                    self.close_to(i, end_of(tag));
                }
            }
            tag if is_table_section(tag) => self.table_end(tag),
            "br" => self.insert_for_end_tag("br"),
            tag if is_formatting(tag) => {
                let cur = self.current_tag();
                if cur == tag {
                    return self.pop();
                }
                if self.open_formatting(tag) {
                    let e = unsupported_structure(format_args!(
                        "</{tag}> does not close the innermost open element <{cur}>"
                    ));
                    return self.fail(e);
                }
                self.any_other_end(tag);
            }
            tag => self.any_other_end(tag),
        }
    }

    /// Inserts the empty element HTML makes of an end tag </name> that closes
    /// nothing, or fails where a table would move it.
    fn insert_for_end_tag(&mut self, name: &'static str) {
        let cur = self.current_tag();
        if is_table_section(cur) {
            let e = unsupported_structure(format_args!("</{name}> directly inside <{cur}>"));
            return self.fail(e);
        }
        self.insert_void(name.into(), Vec::new());
    }

    /// Finds an open element named `name` before any table or html.
    fn in_table_scope(&self, name: &str) -> Option<usize> {
        for i in (0..self.stack.len()).rev() {
            match self.tag_at(i) {
                tag if tag == name => return Some(i),
                "table" | "html" => return None,
                _ => {}
            }
        }
        None
    }

    /// Closes table-structure elements up to `name`, first closing any open cell.
    fn table_end(&mut self, name: &str) {
        if self.in_table_scope(name).is_none() {
            return;
        }
        if matches!(self.table_context(), "td" | "th") && !self.close_cell(end_of(name)) {
            return;
        }
        while !self.failed() {
            let c = self.current_tag();
            if c == name {
                return self.pop();
            }
            if !matches!(c, "tr" | "tbody" | "thead" | "tfoot") {
                let e = unsupported_structure(format_args!("</{name}> while <{c}> is still open"));
                return self.fail(e);
            }
            self.pop();
        }
    }

    /// Closes the nearest open element named `name` unless a special
    /// element comes first, in which case the end tag is ignored.
    fn any_other_end(&mut self, name: &str) {
        for i in (0..self.stack.len()).rev() {
            let tag = self.tag_at(i);
            if tag == name {
                return self.close_to(i, end_of(name));
            }
            if is_special(tag) {
                return;
            }
        }
    }
}
