use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeSet;

/// indentSide is the side of data-indent-chars indent property name is,
/// None for a property that is no indent.
pub(crate) fn indent_side(name: &str, c: &docx_html::IndentChars) -> Option<docx_html::Opt<i64>> {
    match name {
        "margin-left" => Some(c.left),
        "margin-right" => Some(c.right),
        "text-indent" => Some(c.first_line),
        _ => None,
    }
}

/// declaredParagraphCSS is the set of paragraph properties the block
/// element a states: its style's declarations, and an indent its
/// data-indent-chars gives.
pub(crate) fn declared_paragraph_css(a: &docx_html::ParaAttrs) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if a.css.ok
        && let Ok(decls) = docx_html::declarations(&a.css.v)
    {
        out.extend(decls.into_iter().map(|d| d.name));
    }
    if a.indent_chars.ok {
        for name in ["margin-left", "margin-right", "text-indent"] {
            if indent_side(name, &a.indent_chars.v).is_some_and(|side| side.ok) {
                out.insert(name.into());
            }
        }
    }
    out
}

/// omittedProperties returns the paragraph CSS properties, in sorted
/// order, that paragraph p sets directly, that read shows on it under
/// style (has false: the paragraph names none), and that the block
/// element a leaves out: their values (and, for an indent, its character
/// units) differ from what the paragraph inherits. Its layout is never one:
/// read leaves it out, so html without it does not ask for it to go
/// (paragraph.format's clear does).
pub(crate) fn omitted_properties(
    a: &docx_html::ParaAttrs,
    p: Node,
    styles: &docx_view::Styles,
    style: &str,
    has: bool,
) -> Vec<String> {
    let Some(ppr) = docx_model::child_w(p, "pPr") else {
        return Vec::new();
    };
    let declared = declared_paragraph_css(a);
    let shown = styles.resolved_paragraph(style, has, ppr);
    let inherited = styles.inherited_paragraph(style, has);
    let chars_shown = indent_chars(&styles.resolved_indent_chars(style, has, ppr));
    let chars_inherited = indent_chars(&styles.resolved_indent_chars(style, has, None));
    let mut out = Vec::new();
    for &name in DIRECT_PARAGRAPH_ATTRS.keys() {
        if docx_view::PARAGRAPH_LAYOUT.contains(&name) {
            continue;
        }
        if declared.contains(name) || !sets_directly(ppr, name) {
            continue;
        }
        let differs = match (shown.get(name), inherited.get(name)) {
            (Some(v), Some(w)) => !same_paragraph_css(name, v, w),
            (None, None) => false,
            _ => true,
        };
        if differs || indent_side(name, &chars_shown) != indent_side(name, &chars_inherited) {
            out.push(name.to_string());
        }
    }
    out
}

/// indentChars parses a data-indent-chars value read shows ("" for
/// none); a value that does not parse counts as none.
pub(crate) fn indent_chars(s: &str) -> docx_html::IndentChars {
    if s.is_empty() {
        return docx_html::IndentChars::default();
    }
    docx_html::parse_indent_chars(s).unwrap_or_default()
}

/// removeProperties removes from paragraph properties ppr, through h, the
/// attributes that set each of names directly (directParagraphAttrs; a
/// line height's w:lineRule goes with its w:line), and an element left
/// with no attribute and no content.
pub(crate) fn remove_properties(
    h: &ooxml_edit::Handle,
    ppr: Node,
    names: &[String],
) -> std::result::Result<(), gostd::Error> {
    for name in names {
        let Some((local, attrs)) = DIRECT_PARAGRAPH_ATTRS.get(name.as_str()) else {
            continue;
        };
        let Some(el) = docx_model::child_w(ppr, local) else {
            continue;
        };
        let line_rule: &[&str] = if name == "line-height" {
            &["lineRule"]
        } else {
            &[]
        };
        for local in attrs.iter().chain(line_rule) {
            if docx_model::attr(el, local).is_some() {
                h.remove_node_attr(el, &qname(el, local))?;
            }
        }
        if el.attrs().is_empty() && el.first_child().is_none() {
            h.remove_node(el)?;
        }
    }
    Ok(())
}
