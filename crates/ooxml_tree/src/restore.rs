use crate::*;
use ooxml_xmlscan::decode_attr;
use std::borrow::Cow;

impl Node {
    /// OriginalAttr returns the decoded value of attribute qname as element
    /// n's start tag held it when n was parsed, and false when n was built in
    /// code or its parsed start tag had no such attribute. Later changes to
    /// n's attributes do not affect it.
    pub fn original_attr(self, qname: &str) -> Option<Cow<'static, str>> {
        self.original_attr_(qname).map(|(a, _)| decode_attr(a.raw))
    }

    /// originalAttr returns attribute qname of parsed element n's start tag as
    /// parsed, and the names of the attributes before it there; ok is false
    /// when n was built in code or the tag had no such attribute.
    pub(crate) fn original_attr_(self, qname: &str) -> Option<(Attr, Vec<&'static str>)> {
        if self.0.kind.get() != Kind::ElementNode || self.0.src.get().is_none() {
            return None;
        }
        let mut before = Vec::new();
        // The parsed tag, whatever attributes n owns since.
        for a in (AttrIter {
            n: Some(self),
            own: false,
            pos: self.name_end(),
        }) {
            if a.name == qname {
                return Some((a, before));
            }
            before.push(a.name);
        }
        None
    }

    /// RestoreAttr puts attribute qname of parsed element n back as its start
    /// tag held it when parsed: the raw value with its references, the quote,
    /// the whitespace before the name and around "=", and its place after the
    /// attributes that preceded it then and are still there. It removes the
    /// attribute when the parsed tag had none. Once every attribute is back,
    /// the start tag is written byte for byte as parsed. It reports false,
    /// changing nothing, for an element built in code, which has no parsed
    /// tag to restore from.
    pub fn restore_attr(self, qname: &str) -> bool {
        if self.0.kind.get() != Kind::ElementNode || self.0.src.get().is_none() {
            return false;
        }
        let Some((orig, before)) = self.original_attr_(qname) else {
            self.remove_attr(qname);
            return true;
        };
        let cur = self.find_attr(qname);
        if cur.is_some_and(|(a, _)| a == orig) {
            return true;
        }
        let mut attrs = self.own_attr_list().borrow_mut();
        if let Some((_, i)) = cur {
            attrs[i] = orig;
        } else {
            let at = attrs
                .iter()
                .rposition(|a| before.contains(&a.name))
                .map_or(0, |j| j + 1);
            attrs.insert(at, orig);
        }
        drop(attrs);
        self.attrs_changed();
        true
    }
}
