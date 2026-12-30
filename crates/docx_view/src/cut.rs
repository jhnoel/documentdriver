//! Some of the paragraphs of a document's markup.

use crate::compact::{Edit, PARAGRAPH_TAGS, StartTag, rewrite, scan_tags};
use std::collections::BTreeSet;

/// Cut is markup cut to some of its paragraphs.
pub struct Cut {
    /// The markup of the paragraphs kept, with the tags of the elements they
    /// are in.
    pub html: String,
    /// The addresses (id) of the elements kept, those around them included.
    pub ids: BTreeSet<String>,
    /// The src of the images kept.
    pub sources: BTreeSet<String>,
    /// The address of the last paragraph kept that has one.
    pub after: Option<String>,
    /// Which paragraphs are kept, from 0, of how many.
    pub shown: std::ops::Range<usize>,
    pub total: usize,
}

/// Window is which of a list's entries a read shows.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Window {
    /// How many entries come before the first one shown.
    pub offset: usize,
    /// The most entries shown.
    pub count: usize,
}

impl Window {
    /// range is the part of a list of total entries the window shows, None
    /// when that is all of it.
    pub fn range(self, total: usize) -> Option<std::ops::Range<usize>> {
        let from = self.offset.min(total);
        let to = from.saturating_add(self.count).min(total);
        (from > 0 || to < total).then_some(from..to)
    }
}

/// paragraph_place finds the element of read's markup whose address is id
/// and returns how many paragraphs come before it: None when no element has the address.
pub fn paragraph_place(html: &str, id: &str) -> Option<usize> {
    let mut before = 0;
    for t in scan_tags(html) {
        if t.get("id") == Some(id) {
            return Some(before);
        }
        before += usize::from(PARAGRAPH_TAGS.contains(&t.name));
    }
    None
}

/// cut_markup keeps the paragraphs of read's markup window shows, in the
/// elements they are in, or is None when they are all of them. A cut in a
/// table row leaves out the cells before the first paragraph kept.
pub fn cut_markup(html: &str, window: Window) -> Option<Cut> {
    let tags = scan_tags(html);
    let paragraphs: Vec<&StartTag> = tags
        .iter()
        .filter(|t| PARAGRAPH_TAGS.contains(&t.name))
        .collect();
    let shown = window.range(paragraphs.len())?;
    let mut cut = Cut {
        html: String::new(),
        ids: BTreeSet::new(),
        sources: BTreeSet::new(),
        after: None,
        shown: shown.clone(),
        total: paragraphs.len(),
    };
    let Some(last) = paragraphs[shown.clone()].last() else {
        return Some(cut);
    };
    // The first page starts where the markup does.
    let start = match shown.start {
        0 => 0,
        n => paragraphs[n].start,
    };
    let end = if html[..last.end].ends_with("/>") {
        last.end
    } else {
        let close = format!("</{}>", last.name);
        last.end + html[last.end..].find(&close)? + close.len()
    };
    let mut open: Vec<&StartTag> = Vec::new();
    let mut from = 0;
    let mut begun = false;
    for t in tags.iter().take_while(|t| t.start < end) {
        close_tags(&html[from..t.start], &mut open);
        if !begun && t.start >= start {
            begun = true;
            for o in &open {
                cut.html.push_str(&html[o.start..o.end]);
                cut.html.push('\n');
                cut.ids.extend(o.get("id").map(str::to_string));
            }
            cut.html.push_str(&html[start..end]);
        }
        from = t.end;
        if !matches!(t.name, "br" | "img") && !html[..t.end].ends_with("/>") {
            open.push(t);
        }
        if !begun {
            continue;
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
    for t in open.iter().rev() {
        cut.html.push_str(&format!("\n</{}>", t.name));
    }
    Some(cut)
}

/// without_ids is read's markup without the addresses of its paragraphs,
/// tables, rows and cells. The data-ref of a placeholder stays: it is what
/// the placeholder is sent back by.
pub fn without_ids(html: &str) -> String {
    let mut edits = Vec::new();
    for t in scan_tags(html) {
        if !PARAGRAPH_TAGS.contains(&t.name) && !matches!(t.name, "table" | "tr" | "td") {
            continue;
        }
        edits.extend(t.attrs.iter().filter(|a| a.name == "id").map(|a| Edit {
            start: a.start,
            end: a.end,
            with: String::new(),
        }));
    }
    rewrite(html, &edits)
}

/// close_tags takes an element off open for each end tag in text, which
/// holds no start tag.
fn close_tags(text: &str, open: &mut Vec<&StartTag>) {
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

    /// first is the window of the first count paragraphs.
    fn first(count: usize) -> Window {
        Window { offset: 0, count }
    }

    #[test]
    fn a_later_page_opens_its_elements() {
        let page = |offset, count| cut_markup(HTML, Window { offset, count }).unwrap();
        let b = page(1, 1);
        assert_eq!(
            b.html,
            "<section data-section=\"1\">\n<table id=\"table:1\">\n<tbody>\n<tr>\n<td>\n<p id=\"B\">x<img src=\"i>1\"></p>\n</td>\n</tr>\n</tbody>\n</table>\n</section>"
        );
        assert_eq!((b.shown, b.total, b.after.as_deref()), (1..2, 4, Some("B")));
        assert_eq!(b.ids.iter().collect::<Vec<_>>(), ["B", "table:1"]);
        assert_eq!(page(3, 9).html, "<p id=\"C\">z</p>");
        let past = page(7, 2);
        assert_eq!((past.html.as_str(), past.shown), ("", 4..4));
    }

    #[test]
    fn places() {
        let place = |id| paragraph_place(HTML, id);
        assert_eq!(
            [place("A"), place("table:1"), place("C"), place("D")],
            [Some(0), Some(1), Some(3), None]
        );
    }

    #[test]
    fn markup_without_addresses() {
        let html = r#"<p id="A">id="A" <span data-ref="A/opaque:1" id="x"></span></p><tr id="table:1/row:1">"#;
        assert_eq!(
            without_ids(html),
            r#"<p>id="A" <span data-ref="A/opaque:1" id="x"></span></p><tr>"#
        );
    }

    #[test]
    fn whole_paragraphs_in_closed_elements() {
        let one = cut_markup(HTML, first(1)).unwrap();
        assert_eq!(
            one.html,
            "<section data-section=\"1\">\n<p id=\"A\">a &lt;/p&gt;<br>b</p>\n</section>"
        );
        assert_eq!(one.after.as_deref(), Some("A"));
        let three = cut_markup(HTML, first(3)).unwrap();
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
        assert!(cut_markup(HTML, first(4)).is_none() && cut_markup(HTML, first(9)).is_none());
        assert!(cut_markup("", first(1)).is_none());
    }
}
