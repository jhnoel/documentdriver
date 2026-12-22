use crate::*;
use docx_edit::w;
use ooxml_tree::Node;

/// Para is one paragraph of block HTML: its open-tag data and its atoms.
#[derive(Clone, Default)]
pub struct Para {
    pub attrs: docx_html::ParaAttrs,
    pub atoms: Vec<docx_html::Atom>,
}

/// Paragraphs splits items into paragraphs. Table structure is refused
/// (create builds tables through Blocks; the operations have their own
/// table lowering), as are revision markup and list markers a new
/// paragraph cannot carry. List membership rides in Attrs.List
/// (Lists.Apply writes it); a list item of several paragraphs and a level
/// past the ninth are refused.
pub fn paragraphs(items: &[docx_html::Item]) -> std::result::Result<Vec<Para>, gostd::Error> {
    Ok(collect(items, false)?
        .into_iter()
        .filter_map(|b| b.para)
        .collect())
}

/// StyleOf is the paragraph style a paragraph's open tag names: Heading1
/// to Heading6 for h1 to h6, a <p>'s class, or "" for none.
pub fn style_of(a: &docx_html::ParaAttrs) -> String {
    if let Some(level) = a.tag.strip_prefix('h').filter(|l| l.len() == 1) {
        return format!("Heading{level}");
    }
    if a.class.ok {
        return a.class.v.clone();
    }
    String::new()
}

/// Properties gives paragraph p (placed, held by h) the properties its
/// open tag asks for: the style (StyleOf), the paragraph CSS
/// (alignment, spacing, indentation) and the character-unit indents
/// (data-indent-chars, in the part's names: w:startChars in Strict).
/// Each property goes where the schema puts it in w:pPr (docxdriver
/// wrote w:jc before w:spacing and w:ind, against CT_PPrBase's order),
/// its lengths in the form of the part's
/// conformance class (ClassLengths). Nothing is written for a plain <p>.
pub fn properties(
    h: &ooxml_edit::Handle,
    p: Node,
    a: &docx_html::ParaAttrs,
) -> std::result::Result<(), gostd::Error> {
    let style = style_of(a);
    let mut css = String::new();
    if a.css.ok || a.indent_chars.ok {
        css = docx_html::paragraph_properties_with(
            &a.css.v,
            a.indent_chars.v,
            Some(&|n: &str| docx_model::side(p, n).to_string()),
        )
        .map_err(|err| content_err(err.to_string()))?;
    }
    if style.is_empty() && css.is_empty() {
        return Ok(());
    }
    let ppr = h.ensure_in(p, &w("pPr"))?;
    if !style.is_empty() {
        let ps = h.ensure_in(ppr, &w("pStyle"))?;
        h.set_node_attr(ps, &wq(ps, "val"), &style)?;
    }
    if css.is_empty() {
        return Ok(());
    }
    for n in h.workspace().parse(ppr, css.as_bytes(), ns_w())? {
        h.place_new(ppr, n)?;
        class_lengths(h, n)?;
    }
    Ok(())
}
