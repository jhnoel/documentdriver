use crate::*;
use docx_edit::w;

/// AddStyle places a custom Word style, sharing the paragraph and
/// run property writers with HTML input. The style has no implicit base.
pub fn add_style(
    h: &ooxml_edit::Handle,
    id: &str,
    kind: &str,
    base: Option<&str>,
    css: &str,
) -> std::result::Result<(), gostd::Error> {
    let f = docx_html::style_format(css, kind == "character")?;
    let root = h.elem(0);
    let s = one_node(
        Ok(h.workspace()
            .parse(root, br#"<w:style w:customStyle="1"/>"#, ns_w())?),
        "build: a new style did not parse",
    )?;
    h.place_at(root, s, None)?;
    h.set_node_attr(s, &wq(s, "styleId"), id)?;
    h.set_node_attr(s, &wq(s, "type"), kind)?;
    let name = h.ensure_in(s, &w("name"))?;
    h.set_node_attr(name, &wq(name, "val"), id)?;
    if let Some(base) = base {
        let based = h.ensure_in(s, &w("basedOn"))?;
        h.set_node_attr(based, &wq(based, "val"), base)?;
    }
    if kind == "paragraph" {
        let a = docx_html::ParaAttrs {
            tag: "p".into(),
            css: docx_html::Opt {
                v: css.into(),
                ok: true,
            },
            ..Default::default()
        };
        properties(h, s, &a)?;
    }
    run_properties(h, s, &f)
}
