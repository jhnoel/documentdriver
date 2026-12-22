use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;

/// fieldNoInstruction is the note a field with no instruction text gives
/// at its paragraph: read leaves its data-field out rather than show it
/// empty.
pub(crate) const FIELD_NO_INSTRUCTION: &str = "a field has no instruction text (neither w:instrText nor w:delInstrText), so its data-field is left out";

/// fieldInstructions maps each complex field's begin fldChar in the group to
/// its trimmed instruction: the concatenation, in document order, of the
/// instruction texts view v shows before the field's separate or end.
/// Those are its w:instrText (in the final view, only those not inside a
/// deletion) and, for a field whose begin is tracked-deleted, its
/// w:delInstrText: the markup and original views show such a field, the
/// final view never opens it. Nested fields attach text to the innermost
/// open field.
pub(crate) fn field_instructions(group: &[Node], v: View) -> HashMap<Node, String> {
    struct Open {
        begin: Node,
        instr: String,
        code: bool,
        deleted: bool,
    }
    let mut out = HashMap::new();
    let mut stack: Vec<Open> = Vec::new();
    for &p in group {
        p.walk(&mut |n| {
            if n == p {
                return true;
            }
            if docx_model::is_w(n, "fldChar") {
                match &*docx_model::attr_or(n, "fldCharType") {
                    "begin" => stack.push(Open {
                        begin: n,
                        instr: String::new(),
                        code: true,
                        deleted: in_deletion(n, p),
                    }),
                    "separate" => {
                        if let Some(top) = stack.last_mut() {
                            top.code = false;
                        }
                    }
                    "end" => {
                        if let Some(top) = stack.pop() {
                            out.insert(top.begin, rust_trim(&top.instr).to_string());
                        }
                    }
                    _ => {}
                }
            } else if docx_model::is_w(n, "instrText") {
                if let Some(top) = stack.last_mut().filter(|top| top.code)
                    && (v != View::Final || !in_deletion(n, p))
                {
                    top.instr.push_str(&docx_model::text_content(n));
                }
            } else if docx_model::is_w(n, "delInstrText")
                && let Some(top) = stack.last_mut().filter(|top| top.code && top.deleted)
            {
                top.instr.push_str(&docx_model::text_content(n));
            }
            true
        });
    }
    for s in stack {
        out.insert(s.begin, rust_trim(&s.instr).to_string());
    }
    out
}

/// inDeletion reports whether n is inside a deletion wrapper (w:del or
/// w:moveFrom) of paragraph p. The walk goes up at most to p.
pub(crate) fn in_deletion(n: Node, p: Node) -> bool {
    let mut a = n.parent();
    while let Some(x) = a.filter(|x| *x != p) {
        if docx_model::is_rev_del(x) {
            return true;
        }
        a = x.parent();
    }
    false
}

impl PartCtx {
    /// fieldAttr is the data-field attribute of a field span whose instruction
    /// is instr, in paragraph p. A field with no instruction text has none:
    /// read leaves the fact out with a note at the paragraph rather than show
    /// an empty instruction.
    pub(crate) fn field_attr(&self, instr: &str, p: Option<Node>) -> String {
        if !instr.is_empty() {
            return format!(" data-field=\"{}\"", escape_attr(instr));
        }
        let at = p
            .and_then(|p| self.para_ids.get(&p))
            .map_or("document", |id| id.id.as_str());
        self.r.pkg.note(at, FIELD_NO_INSTRUCTION);
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// A live field's instruction is its w:instrText, without the text a
    /// deletion holds in the final view; a deleted field's is its
    /// w:delInstrText.
    #[test]
    fn instructions() {
        let live = concat!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:del><w:r><w:instrText>X </w:instrText></w:r></w:del>"#,
            r#"<w:r><w:instrText> PAGE </w:instrText><w:delInstrText>old</w:delInstrText><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:instrText>no</w:instrText><w:fldChar w:fldCharType="end"/></w:r>"#
        );
        let deleted = concat!(
            r#"<w:del><w:r><w:fldChar w:fldCharType="begin"/><w:delInstrText> PAGEREF </w:delInstrText>"#,
            r#"<w:delInstrText>_Toc1 \h </w:delInstrText></w:r></w:del>"#
        );
        for (body, v, want) in [
            (live, View::Markup, "X  PAGE"),
            (live, View::Final, "PAGE"),
            (deleted, View::Markup, "PAGEREF _Toc1 \\h"),
            (deleted, View::Original, "PAGEREF _Toc1 \\h"),
        ] {
            let xml = format!(r#"<w:p xmlns:w="{}">{body}</w:p>"#, docx_model::NSW);
            let d = ooxml_tree::parse(xml.as_bytes()).unwrap();
            let got: Vec<String> = field_instructions(&[d.root().unwrap()], v)
                .into_values()
                .collect();
            assert_eq!(got, [want], "{v:?}");
        }
    }
}
