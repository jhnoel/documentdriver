use ooxml_tree::Node;
use std::collections::BTreeMap;

/// expandSimpleFields rewrites each w:fldSimple in container c (a
/// paragraph or a wrapper in it, held by h) as the equivalent complex
/// field runs (headers.rs expand_simple_fields): a tracked deletion holds
/// runs, so a deleted field is those runs, and accepting leaves no empty
/// w:fldSimple behind for Word to recompute. The result runs are moved,
/// not copied; the field's first run's properties are copied to the new
/// runs.
pub(crate) fn expand_simple_fields(
    h: &ooxml_edit::Handle,
    c: Node,
) -> std::result::Result<(), gostd::Error> {
    for n in c.elements() {
        if docx_model::is_w(n, "fldSimple") {
            expand_simple_field(h, n)?;
        } else if ["hyperlink", "smartTag", "customXml", "dir", "bdo"]
            .iter()
            .any(|local| docx_model::is_w(n, local))
        {
            expand_simple_fields(h, n)?;
        }
    }
    Ok(())
}

/// expandSimpleField rewrites one w:fldSimple as complex field runs.
pub(crate) fn expand_simple_field(
    h: &ooxml_edit::Handle,
    fs: Node,
) -> std::result::Result<(), gostd::Error> {
    let failed = || gostd::errors::new("ops: a field run did not parse");
    let Some(parent) = fs.parent() else {
        return Err(failed());
    };
    let rpr = docx_model::child_w(fs, "r").and_then(|r| docx_model::child_w(r, "rPr"));
    let rpr = rpr.map_or(String::new(), |p| {
        String::from_utf8_lossy(&p.bytes()).into_owned()
    });
    let dirty = docx_model::attr(fs, "dirty").map_or(String::new(), |v| {
        format!(r#" w:dirty="{}""#, docx_html::escape_attr(&v))
    });
    let run = |inner: &str| -> std::result::Result<(), gostd::Error> {
        let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
        let nodes =
            match h
                .workspace()
                .parse(parent, format!("<w:r>{rpr}{inner}</w:r>").as_bytes(), &ns)
            {
                Ok(nodes) => nodes,
                Err(err) => {
                    return Err(gostd::errors::join(vec![failed(), err]).unwrap_or_else(failed));
                }
            };
        let [node] = nodes[..] else {
            return Err(failed());
        };
        h.place_at(parent, node, fs)
    };
    run(&format!(r#"<w:fldChar w:fldCharType="begin"{dirty}/>"#))?;
    let instr = ooxml_tree::escape_text(&docx_model::attr_or(fs, "instr"));
    run(&format!(
        r#"<w:instrText xml:space="preserve"> {} </w:instrText>"#,
        String::from_utf8_lossy(&instr)
    ))?;
    run(r#"<w:fldChar w:fldCharType="separate"/>"#)?;
    for ch in fs.elements() {
        h.put_before(ch, fs)?;
    }
    run(r#"<w:fldChar w:fldCharType="end"/>"#)?;
    h.remove_node(fs)
}
