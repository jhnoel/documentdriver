use crate::*;
use gostd::json::Value;
use std::rc::Rc;

/// listStyles lists the style definitions of the styles part beside the
/// main document part: styleId, type (paragraph when absent), default,
/// name, basedOn, next and resolved CSS for paragraph and character styles.
/// A package without the part lists none; one whose
/// part is not well formed is rejected.
pub(crate) fn list_styles(pkg: &Rc<docx_model::Package>) -> Result<Object, String> {
    let name = pkg.styles_part_name();
    if !pkg.has(&name) {
        return Ok(object! { "styles" => Vec::<Value>::new() });
    }
    let x = pkg
        .xml(&name)
        .map_err(|err| format!("styles.xml parse failed: {err}"))?;
    let catalog = docx_view::load_styles(pkg).catalog();
    let mut styles: Vec<Value> = Vec::new();
    x.doc.node().walk(&mut |n| {
        if !docx_model::is_w(n, "style") {
            return true;
        }
        let Some(id) = docx_model::attr(n, "styleId") else {
            return true;
        };
        let typ = docx_model::attr(n, "type").unwrap_or("paragraph".into());
        let css = catalog
            .get(&*id)
            .filter(|_| typ == "paragraph" || typ == "character");
        let mut e = object! { "id" => id, "type" => typ };
        if let Some(css) = css {
            e.insert("css".into(), css.as_str().into());
        }
        if docx_model::attr(n, "default").is_some_and(|d| d == "1") {
            e.insert("default".into(), true.into());
        }
        for c in n.children_seq() {
            let key = if docx_model::is_w(c, "name") {
                "name"
            } else if docx_model::is_w(c, "basedOn") {
                "based_on"
            } else if docx_model::is_w(c, "next") {
                "next"
            } else {
                continue;
            };
            if let Some(v) = docx_model::attr(c, "val") {
                e.insert(key.into(), v.into());
            }
        }
        styles.push(e.into());
        true
    });
    Ok(object! { "styles" => styles })
}
