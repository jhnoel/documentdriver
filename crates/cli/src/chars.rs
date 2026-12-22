use crate::*;
use gostd::fmt::U;

/// The struct tag that marks a plan field whose strings reach a document's
/// XML as they are: `chars = "xml"`. The decoder refuses, with
/// invalid_operation at the string's path, any string in the field's value
/// (at any depth: a list of lists, an object's members) that holds a
/// character XML 1.0 cannot store. Fields whose format escapes such
/// characters (xlsx cell text, _xHHHH_) or refuses them on their own terms
/// are not tagged.
pub const CHARS_TAG: &str = "chars";

/// Returns why s cannot be stored in a document's XML, naming it as name:
/// "name holds the character U+000B at byte 4, which a document cannot
/// store (XML has no such character)". It returns "" when every character
/// of s can be stored.
pub fn char_fault(name: &str, s: &str) -> String {
    let i = ooxml_xmlscan::invalid_char_at(s);
    if i < 0 {
        return String::new();
    }
    let r = s[i as usize..]
        .chars()
        .next()
        .unwrap_or(char::REPLACEMENT_CHARACTER);
    format!(
        "{name} holds the character {} at byte {i}, which a document cannot store (XML has no such character)",
        U(r)
    )
}

impl Decoder {
    /// Records an invalid_operation fault, at the string's own path, for
    /// every string in v (v itself, or at any depth inside a list or an
    /// object) that char_fault refuses, naming it as name. It reports
    /// whether v holds none. The walk is bounded by the parser's MAX_DEPTH.
    pub fn xml_text(&mut self, v: &Value, path: &str, name: &str) -> bool {
        let mut ok = true;
        match v.kind {
            Kind::String => {
                let msg = char_fault(name, &v.str);
                if !msg.is_empty() {
                    self.fail(CODE_INVALID_OPERATION, path, v, msg);
                    return false;
                }
            }
            Kind::Array => {
                for (i, it) in v.items.iter().enumerate() {
                    ok = self.xml_text(it, &index(path, i as i64), name) && ok;
                }
            }
            Kind::Object => {
                for m in &v.members {
                    ok = self.xml_text(&m.value, &join(path, &m.key), name) && ok;
                }
            }
            _ => {}
        }
        ok
    }
}
