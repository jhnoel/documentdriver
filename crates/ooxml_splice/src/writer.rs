use gostd::fmt::Q;
use gostd::{errorf, errors};
use ooxml_xmlscan::{escape_attr, escape_text, valid_chars, valid_q_name};

/// Writer builds replacement content for a Patch: elements, attributes
/// and text, escaped as it goes, so new bytes come from one escaper.
/// Names are checked as XML qualified names and values as XML
/// characters; the first fault is kept and returned by String. Whether
/// each prefix is bound where the content lands is for Check, which
/// knows the scope.
#[derive(Clone, Debug, Default)]
pub struct Writer {
    pub(crate) b: String,
    /// names of the open elements
    pub(crate) open: Vec<String>,
    /// inTag is set while the newest element's start tag is unclosed
    /// (attributes may follow).
    pub(crate) in_tag: bool,
    pub(crate) err: Option<gostd::Error>,
}

impl Writer {
    /// Start opens element qname.
    pub fn start(&mut self, qname: &str) {
        if self.err.is_some() {
            return;
        }
        if !valid_q_name(qname) {
            self.err = Some(errorf!("splice: invalid element name {}", Q(qname)));
            return;
        }
        self.close_tag();
        self.b.push('<');
        self.b.push_str(qname);
        self.open.push(qname.to_string());
        self.in_tag = true;
    }

    /// Attr adds attribute qname="value" to the element just opened; it must
    /// come before the element's content.
    pub fn attr(&mut self, qname: &str, value: &str) {
        if self.err.is_some() {
            return;
        }
        if !self.in_tag {
            self.err = Some(errorf!("splice: attribute {qname} outside a start tag"));
        } else if !valid_q_name(qname) {
            self.err = Some(errorf!("splice: invalid attribute name {}", Q(qname)));
        } else if !valid_chars(value) {
            self.err = Some(errorf!(
                "splice: attribute {qname}: value is not XML characters"
            ));
        } else {
            self.b.push(' ');
            self.b.push_str(qname);
            self.b.push_str("=\"");
            self.b.push_str(&escape_attr(value, b'"'));
            self.b.push('"');
        }
    }

    /// Text adds character data.
    pub fn text(&mut self, s: &str) {
        if self.err.is_some() || s.is_empty() {
            return;
        }
        if !valid_chars(s) {
            self.err = Some(errors::new("splice: text is not XML characters"));
            return;
        }
        self.close_tag();
        self.b.push_str(&escape_text(s));
    }

    /// End closes the innermost open element: as an empty-element tag when it
    /// has no content.
    pub fn end(&mut self) {
        if self.err.is_some() {
            return;
        }
        let Some(name) = self.open.pop() else {
            self.err = Some(errors::new("splice: End with no open element"));
            return;
        };
        if self.in_tag {
            self.b.push_str("/>");
            self.in_tag = false;
            return;
        }
        self.b.push_str("</");
        self.b.push_str(&name);
        self.b.push('>');
    }

    /// closeTag ends the pending start tag if attributes may still follow.
    pub(crate) fn close_tag(&mut self) {
        if self.in_tag {
            self.b.push('>');
            self.in_tag = false;
        }
    }

    /// String returns the content written, or the first fault: a bad name or
    /// character, or an element left open.
    pub fn string(&self) -> std::result::Result<String, gostd::Error> {
        if let Some(err) = &self.err {
            return Err(err.clone());
        }
        if let Some(name) = self.open.last() {
            return Err(errorf!("splice: element {name} not closed"));
        }
        Ok(self.b.clone())
    }

    /// Reset empties the writer for reuse.
    pub fn reset(&mut self) {
        *self = Writer::default();
    }
}
