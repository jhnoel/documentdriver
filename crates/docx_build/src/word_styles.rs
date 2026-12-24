//! Word's own definitions of its built-in styles, for a document that uses
//! one it does not define.
use crate::*;
use docx_edit::w;
use docx_model::{attr_or, child_w, is_w, new_twips};
use ooxml_tree::Node;

/// WordStyle is Word's definition of one of its built-in styles, and where it
/// was taken from.
pub struct WordStyle {
    pub id: &'static str,
    pub name: &'static str,
    /// paragraph or character.
    pub kind: &'static str,
    /// next is whether the paragraph after one in the style is a plain one.
    pub next: bool,
    /// body is what follows the name, the base and the next style.
    pub body: &'static str,
    /// files is how many Word-written documents have this definition; source
    /// is one of them in the test corpora, with its sha256.
    pub files: u32,
    pub source: &'static str,
    pub sha256: &'static str,
}

/// word_style is Word's built-in style with id, of kind paragraph or
/// character.
pub fn word_style(id: &str, kind: &str) -> Option<&'static WordStyle> {
    WORD_STYLES.iter().find(|s| s.id == id && s.kind == kind)
}

/// add_word_style adds style to the styles part h holds, based on the
/// document's default style of its kind. themed is whether the document has
/// a theme: without one the theme's fonts name nothing and are left out.
pub fn add_word_style(
    h: &ooxml_edit::Handle,
    style: &WordStyle,
    themed: bool,
) -> std::result::Result<(), gostd::Error> {
    let root = h.elem(0);
    let normal = default_style(root, "paragraph");
    let base = match style.kind {
        "paragraph" => normal.clone(),
        kind => default_style(root, kind),
    };
    let s = one_node(
        Ok(h.workspace().parse(
            root,
            format!(
                r#"<w:style w:type="{}" w:styleId="{}"><w:name w:val="{}"/>{}</w:style>"#,
                style.kind, style.id, style.name, style.body
            )
            .as_bytes(),
            ns_w(),
        )?),
        "build: a built-in style did not parse",
    )?;
    h.place_at(root, s, None)?;
    for (element, id) in [("basedOn", base), ("next", normal.filter(|_| style.next))] {
        if let Some(id) = id {
            let n = h.ensure_in(s, &w(element))?;
            h.set_node_attr(n, &wq(n, "val"), &id)?;
        }
    }
    if !themed && let Some(fonts) = child_w(s, "rPr").and_then(|r_pr| child_w(r_pr, "rFonts")) {
        h.remove_node(fonts)?;
    }
    if docx_model::is_strict(root) {
        strict_lengths(h, s)?;
    }
    Ok(())
}

/// default_style is the id of the default style of kind in the styles root.
fn default_style(root: Node, kind: &str) -> Option<String> {
    let is = |s: &Node| {
        is_w(*s, "style")
            && attr_or(*s, "type") == kind
            && matches!(&*attr_or(*s, "default"), "1" | "true" | "on")
    };
    let s = root.elements_seq().find(is)?;
    Some(attr_or(s, "styleId").into_owned()).filter(|id| !id.is_empty())
}

/// strict_lengths writes the lengths of style s as a Strict part has them.
fn strict_lengths(h: &ooxml_edit::Handle, s: Node) -> std::result::Result<(), gostd::Error> {
    let lengths = docx_model::descendants(s, &mut |n| is_w(n, "spacing") || is_w(n, "ind"));
    for n in lengths {
        for name in ["before", "after", "left", "right", "val"] {
            let Some(v) = docx_model::attr(n, name).and_then(|v| v.parse::<i64>().ok()) else {
                continue;
            };
            h.remove_node_attr(n, &wq(n, name))?;
            let to = wq(n, docx_model::side(n, name));
            h.set_node_attr(n, &to, &new_twips(n, v))?;
        }
    }
    Ok(())
}

/// WORD_STYLES are Word's definitions of its built-in styles, as the most
/// Word-written documents of the test corpora have them. Left out are the
/// revision ids, the link to a character style of the same look, and
/// semiHidden, which Word takes away from a style in use.
#[rustfmt::skip]
pub static WORD_STYLES: &[WordStyle] = &[
    WordStyle {
        id: "Heading1", name: "heading 1", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="360" w:after="80"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:eastAsiaTheme="majorEastAsia" w:hAnsiTheme="majorHAnsi" w:cstheme="majorBidi"/><w:color w:val="0F4761" w:themeColor="accent1" w:themeShade="BF"/><w:sz w:val="40"/><w:szCs w:val="40"/></w:rPr>"#,
        files: 14, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Heading2", name: "heading 2", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="160" w:after="80"/><w:outlineLvl w:val="1"/></w:pPr><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:eastAsiaTheme="majorEastAsia" w:hAnsiTheme="majorHAnsi" w:cstheme="majorBidi"/><w:color w:val="0F4761" w:themeColor="accent1" w:themeShade="BF"/><w:sz w:val="32"/><w:szCs w:val="32"/></w:rPr>"#,
        files: 14, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Heading3", name: "heading 3", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="160" w:after="80"/><w:outlineLvl w:val="2"/></w:pPr><w:rPr><w:rFonts w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/><w:color w:val="0F4761" w:themeColor="accent1" w:themeShade="BF"/><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr>"#,
        files: 13, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Heading4", name: "heading 4", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="80" w:after="40"/><w:outlineLvl w:val="3"/></w:pPr><w:rPr><w:rFonts w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/><w:i/><w:iCs/><w:color w:val="0F4761" w:themeColor="accent1" w:themeShade="BF"/></w:rPr>"#,
        files: 13, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Heading5", name: "heading 5", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="80" w:after="40"/><w:outlineLvl w:val="4"/></w:pPr><w:rPr><w:rFonts w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/><w:color w:val="0F4761" w:themeColor="accent1" w:themeShade="BF"/></w:rPr>"#,
        files: 13, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Heading6", name: "heading 6", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="40" w:after="0"/><w:outlineLvl w:val="5"/></w:pPr><w:rPr><w:rFonts w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/><w:i/><w:iCs/><w:color w:val="595959" w:themeColor="text1" w:themeTint="A6"/></w:rPr>"#,
        files: 14, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Heading7", name: "heading 7", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="40" w:after="0"/><w:outlineLvl w:val="6"/></w:pPr><w:rPr><w:rFonts w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/><w:color w:val="595959" w:themeColor="text1" w:themeTint="A6"/></w:rPr>"#,
        files: 14, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Heading8", name: "heading 8", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:after="0"/><w:outlineLvl w:val="7"/></w:pPr><w:rPr><w:rFonts w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/><w:i/><w:iCs/><w:color w:val="272727" w:themeColor="text1" w:themeTint="D8"/></w:rPr>"#,
        files: 14, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Heading9", name: "heading 9", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="9"/><w:unhideWhenUsed/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:after="0"/><w:outlineLvl w:val="8"/></w:pPr><w:rPr><w:rFonts w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/><w:color w:val="272727" w:themeColor="text1" w:themeTint="D8"/></w:rPr>"#,
        files: 14, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Title", name: "Title", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="10"/><w:qFormat/><w:pPr><w:spacing w:after="80" w:line="240" w:lineRule="auto"/><w:contextualSpacing/></w:pPr><w:rPr><w:rFonts w:asciiTheme="majorHAnsi" w:eastAsiaTheme="majorEastAsia" w:hAnsiTheme="majorHAnsi" w:cstheme="majorBidi"/><w:spacing w:val="-10"/><w:kern w:val="28"/><w:sz w:val="56"/><w:szCs w:val="56"/></w:rPr>"#,
        files: 13, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Subtitle", name: "Subtitle", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="11"/><w:qFormat/><w:pPr><w:numPr><w:ilvl w:val="1"/></w:numPr></w:pPr><w:rPr><w:rFonts w:eastAsiaTheme="majorEastAsia" w:cstheme="majorBidi"/><w:color w:val="595959" w:themeColor="text1" w:themeTint="A6"/><w:spacing w:val="15"/><w:sz w:val="28"/><w:szCs w:val="28"/></w:rPr>"#,
        files: 12, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "Quote", name: "Quote", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="29"/><w:qFormat/><w:pPr><w:spacing w:before="160"/><w:jc w:val="center"/></w:pPr><w:rPr><w:i/><w:iCs/><w:color w:val="404040" w:themeColor="text1" w:themeTint="BF"/></w:rPr>"#,
        files: 14, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "IntenseQuote", name: "Intense Quote", kind: "paragraph", next: true,
        body: r#"<w:uiPriority w:val="30"/><w:qFormat/><w:pPr><w:pBdr><w:top w:val="single" w:sz="4" w:space="10" w:color="0F4761" w:themeColor="accent1" w:themeShade="BF"/><w:bottom w:val="single" w:sz="4" w:space="10" w:color="0F4761" w:themeColor="accent1" w:themeShade="BF"/></w:pBdr><w:spacing w:before="360" w:after="360"/><w:ind w:left="864" w:right="864"/><w:jc w:val="center"/></w:pPr><w:rPr><w:i/><w:iCs/><w:color w:val="0F4761" w:themeColor="accent1" w:themeShade="BF"/></w:rPr>"#,
        files: 14, source: "docx/ooxmlexport/del-then-format.docx",
        sha256: "7ec9d6428a6b5562aae0fd5c8b4c8f1dd69747c3c601b23a7bc971158a463c1e",
    },
    WordStyle {
        id: "ListParagraph", name: "List Paragraph", kind: "paragraph", next: false,
        body: r#"<w:uiPriority w:val="34"/><w:qFormat/><w:pPr><w:ind w:left="720"/><w:contextualSpacing/></w:pPr>"#,
        files: 119, source: "docx/ooxmlexport/2120112713.docx",
        sha256: "0d6777d1574d198afd8caaa08b02571bc22c622d71628702c35b896f7689518b",
    },
    WordStyle {
        id: "FootnoteText", name: "footnote text", kind: "paragraph", next: false,
        body: r#"<w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr>"#,
        files: 17, source: "docx/ooxmlexport/ShapeOverlappingWithSdt.docx",
        sha256: "69e16a20f4e87f4a7076a56e7d35c2a6822cd3da2a694a8bf7a35b4a56269879",
    },
    WordStyle {
        id: "FootnoteReference", name: "footnote reference", kind: "character", next: false,
        body: r#"<w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr>"#,
        files: 26, source: "docx/ooxmlexport/ShapeOverlappingWithSdt.docx",
        sha256: "69e16a20f4e87f4a7076a56e7d35c2a6822cd3da2a694a8bf7a35b4a56269879",
    },
    WordStyle {
        id: "EndnoteText", name: "endnote text", kind: "paragraph", next: false,
        body: r#"<w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:rPr><w:sz w:val="20"/><w:szCs w:val="20"/></w:rPr>"#,
        files: 8, source: "docx/ooxmlexport/fdo66474.docx",
        sha256: "575230f0c7b08ee7067337b99c0bc3bcb3d9b4bf93917c4b6dcb26900fcefad5",
    },
    WordStyle {
        id: "EndnoteReference", name: "endnote reference", kind: "character", next: false,
        body: r#"<w:uiPriority w:val="99"/><w:unhideWhenUsed/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr>"#,
        files: 13, source: "docx/ooxmlexport/fdo66474.docx",
        sha256: "575230f0c7b08ee7067337b99c0bc3bcb3d9b4bf93917c4b6dcb26900fcefad5",
    },
    WordStyle {
        id: "Strong", name: "Strong", kind: "character", next: false,
        body: r#"<w:uiPriority w:val="22"/><w:qFormat/><w:rPr><w:b/><w:bCs/></w:rPr>"#,
        files: 44, source: "docx/ooxmlexport/2120112713.docx",
        sha256: "0d6777d1574d198afd8caaa08b02571bc22c622d71628702c35b896f7689518b",
    },
    WordStyle {
        id: "Emphasis", name: "Emphasis", kind: "character", next: false,
        body: r#"<w:uiPriority w:val="20"/><w:qFormat/><w:rPr><w:i/><w:iCs/></w:rPr>"#,
        files: 26, source: "docx/ooxmlexport/2120112713.docx",
        sha256: "0d6777d1574d198afd8caaa08b02571bc22c622d71628702c35b896f7689518b",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Every definition is a whole style of its own, with its source named.
    #[test]
    fn the_table() {
        for (i, s) in WORD_STYLES.iter().enumerate() {
            assert!(!WORD_STYLES[..i].iter().any(|o| o.id == s.id), "{}", s.id);
            assert!(s.files > 1 && s.sha256.len() == 64, "{}", s.id);
            assert!(s.source.starts_with("docx/"), "{}", s.id);
            for left_out in ["w:rsid", "w:link", "w:semiHidden", "w:numId"] {
                assert!(!s.body.contains(left_out), "{}: {left_out}", s.id);
            }
            assert!(std::ptr::eq(word_style(s.id, s.kind).unwrap(), s));
        }
        assert!(word_style("Heading1", "character").is_none());
    }
}
