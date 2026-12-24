//! The first paragraphs of a document's markup.

use crate::compact::{PARAGRAPH_TAGS, scan_tags};
use std::collections::BTreeSet;

/// Cut is markup cut after a number of paragraphs.
pub struct Cut {
    /// The markup up to the end of the last paragraph kept, with the end
    /// tags of the elements it was in.
    pub html: String,
    /// The addresses (id) of the elements kept.
    pub ids: BTreeSet<String>,
    /// The src of the images kept.
    pub sources: BTreeSet<String>,
    /// The address of the last paragraph kept that has one.
    pub after: Option<String>,
}

/// cut_markup keeps the first n paragraphs of read's markup, or is None
/// when it has no more than n.
pub fn cut_markup(html: &str, n: usize) -> Option<Cut> {
    let tags = scan_tags(html);
    let mut paragraphs = tags.iter().filter(|t| PARAGRAPH_TAGS.contains(&t.name));
    let last = paragraphs.by_ref().take(n).last()?;
    paragraphs.next()?;
    let end = if html[..last.end].ends_with("/>") {
        last.end
    } else {
        let close = format!("</{}>", last.name);
        last.end + html[last.end..].find(&close)? + close.len()
    };
    let mut cut = Cut {
        html: html[..end].to_string(),
        ids: BTreeSet::new(),
        sources: BTreeSet::new(),
        after: None,
    };
    let mut open: Vec<&str> = Vec::new();
    let mut from = 0;
    for t in tags.iter().take_while(|t| t.start < end) {
        close_tags(&html[from..t.start], &mut open);
        from = t.end;
        if !matches!(t.name, "br" | "img") && !html[..t.end].ends_with("/>") {
            open.push(t.name);
        }
        if let Some(id) = t.get("id") {
            cut.ids.insert(id.to_string());
            if PARAGRAPH_TAGS.contains(&t.name) {
                cut.after = Some(id.to_string());
            }
        }
        if t.name == "img" {
            cut.sources.extend(t.get("src").map(str::to_string));
        }
    }
    close_tags(&html[from..end], &mut open);
    for name in open.iter().rev() {
        cut.html.push_str(&format!("\n</{name}>"));
    }
    Some(cut)
}

/// close_tags takes an element off open for each end tag in text, which
/// holds no start tag.
fn close_tags(text: &str, open: &mut Vec<&str>) {
    let closed = text.matches("</").count();
    open.truncate(open.len().saturating_sub(closed));
}

#[cfg(test)]
mod tests {
    use super::*;

    const HTML: &str = concat!(
        r#"<section data-section="1">"#,
        "\n",
        r#"<p id="A">a &lt;/p&gt;<br>b</p>"#,
        "\n",
        r#"<table id="table:1"><tbody><tr><td><p id="B">x<img src="i>1"></p><p>y</p></td></tr></tbody></table>"#,
        r#"</section><p id="C">z</p>"#
    );

    #[test]
    fn whole_paragraphs_in_closed_elements() {
        let one = cut_markup(HTML, 1).unwrap();
        assert_eq!(
            one.html,
            "<section data-section=\"1\">\n<p id=\"A\">a &lt;/p&gt;<br>b</p>\n</section>"
        );
        assert_eq!(one.after.as_deref(), Some("A"));
        let three = cut_markup(HTML, 3).unwrap();
        assert!(
            three
                .html
                .ends_with("<p>y</p>\n</td>\n</tr>\n</tbody>\n</table>\n</section>"),
            "{}",
            three.html
        );
        assert_eq!(three.after.as_deref(), Some("B"));
        assert_eq!(three.sources.iter().collect::<Vec<_>>(), ["i>1"]);
        assert!(three.ids.contains("table:1"));
    }

    #[test]
    fn all_of_it_is_no_cut() {
        assert!(cut_markup(HTML, 4).is_none() && cut_markup(HTML, 9).is_none());
        assert!(cut_markup("", 1).is_none());
    }
}
