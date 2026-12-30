//! Read's markup without its layout: how far apart things stand and what is
//! drawn around them, which rarely says anything about the text.

use crate::compact::{Edit, PARAGRAPH_TAGS, css_pairs, decode_attr, rewrite, scan_tags};
use crate::render::{escape_attr, put};

/// The style properties of a paragraph that are layout. Its indents are not:
/// in many contracts they alone say which clause belongs to which. Nor is
/// its alignment, which marks a title.
pub const PARAGRAPH_LAYOUT: &[&str] =
    &["margin-top", "margin-bottom", "margin-right", "line-height"];

/// table_layout reports whether style property name of a table, row or cell
/// is layout: all are but its colours.
fn table_layout(name: &str) -> bool {
    !matches!(name, "background-color" | "color")
}

/// without_layout is read's markup without the layout of its paragraphs,
/// tables, rows and cells, None when it shows none.
pub fn without_layout(html: &str) -> Option<String> {
    let mut edits = Vec::new();
    for t in scan_tags(html) {
        let layout: &dyn Fn(&str) -> bool = match t.name {
            "table" | "tr" | "td" | "th" => &table_layout,
            name if PARAGRAPH_TAGS.contains(&name) => &|name| PARAGRAPH_LAYOUT.contains(&name),
            _ => continue,
        };
        for a in t.attrs.iter().filter(|a| a.name == "style") {
            let Some(css) = decode_attr(a.value) else {
                continue;
            };
            let all = css_pairs(&css);
            let mut kept = String::new();
            for (name, value) in all.iter().filter(|(name, _)| !layout(name)) {
                put(&mut kept, &[name, ":", value, ";"]);
            }
            let with = match kept.as_str() {
                "" => String::new(),
                kept => format!(" style=\"{}\"", escape_attr(kept)),
            };
            if all.keys().any(|name| layout(name)) {
                edits.push(Edit {
                    start: a.start,
                    end: a.end,
                    with,
                });
            }
        }
    }
    (!edits.is_empty()).then(|| rewrite(html, &edits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_goes_and_meaning_stays() {
        let html = concat!(
            r#"<table id="table:1" style="width:auto;border-top:0.5pt solid #000000;"><tbody>"#,
            r#"<tr style="height:12pt;"><td style="width:72pt;background-color:#FFFF00;">"#,
            r#"<p id="A" style="color:#C00000;font-family:&quot;A;b&quot;;line-height:2;margin-bottom:1pt;margin-left:36pt;margin-right:1pt;margin-top:1pt;text-align:center;text-indent:-18pt;">"#,
            r#"<span style="font-size:9pt;">a</span></p></td></tr></tbody></table>"#
        );
        let want = concat!(
            r#"<table id="table:1"><tbody><tr><td style="background-color:#FFFF00;">"#,
            r#"<p id="A" style="color:#C00000;font-family:&quot;A;b&quot;;margin-left:36pt;text-align:center;text-indent:-18pt;">"#,
            r#"<span style="font-size:9pt;">a</span></p></td></tr></tbody></table>"#
        );
        assert_eq!(without_layout(html).as_deref(), Some(want));
        assert_eq!(without_layout(want), None);
    }
}
