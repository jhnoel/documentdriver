//! Run CSS on an empty paragraph (ruling B12). A paragraph's run
//! declarations (font-size, font-weight, ...) are formatting of its text:
//! the lowering wraps its content in a span that carries them. A
//! paragraph with no content has no text to carry them, and writing them
//! to the paragraph mark would store what read does not show, so they
//! are refused at the style attribute. "unset", which read wrote on empty
//! paragraphs before projection version 5, is no declaration at all
//! (declarations drops it), so it is accepted and writes nothing.

use crate::*;

/// emptyWrappers are the lowered inline elements that hold content but
/// are none themselves: formatting and link wrappers.
pub(crate) const EMPTY_WRAPPERS: &[&str] = &["span", "b", "i", "u", "s", "sup", "sub", "a"];

/// checkEmptyRunCSS refuses a run declaration in decls, a paragraph's
/// style, when body, its lowered content, has no content.
pub(crate) fn check_empty_run_css(decls: &[Decl], body: &[Ev]) -> gostd::Result<()> {
    if has_content(body) {
        return Ok(());
    }
    match decls.iter().find(|d| one_of(&d.name, RUN_CSS_PROPERTIES)) {
        Some(d) => Err(attr_err(
            "style",
            format!(
                "{} is run formatting, and an empty paragraph has no text to carry it: put it on the paragraph's text, or leave it out",
                d.name
            ),
        )),
        None => Ok(()),
    }
}

/// hasContent reports whether body, lowered inline events, holds content:
/// text, or any element other than an empty formatting or link wrapper.
pub(crate) fn has_content(body: &[Ev]) -> bool {
    body.iter().any(|e| match e.kind {
        EvKind::Text => !e.text.is_empty(),
        _ => !one_of(&e.name, EMPTY_WRAPPERS),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_paragraph_run_css() {
        for (input, prop) in [
            (r#"<p style="font-size:14pt"></p>"#, "font-size"),
            (
                r#"<h1 style="text-decoration:underline"></h1>"#,
                "text-decoration",
            ),
            (
                r#"<p style="vertical-align:super"><b><a href="https://e.com/"></a></b></p>"#,
                "vertical-align",
            ),
        ] {
            let err = parse_fragment(input, None).err().expect(input);
            let at = err.downcast_ref::<AttrError>().expect(input);
            assert_eq!(at.attr, "style");
            assert!(
                at.msg.starts_with(prop) && at.msg.contains("empty paragraph"),
                "{input}: {err}"
            );
        }
        for input in [
            r#"<p style="font-size:unset"></p>"#,
            r#"<p style="text-align:center;margin-left:12pt"></p>"#,
            r#"<p style="font-weight:bold"><br></p>"#,
            r#"<p style="font-weight:bold"> </p>"#,
            r#"<p style="font-weight:bold"><page-number></page-number></p>"#,
        ] {
            assert!(parse_fragment(input, None).is_ok(), "{input}");
        }
    }
}
