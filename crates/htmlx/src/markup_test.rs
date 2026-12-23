use crate::*;
use std::fmt::Write;

/// Options with the elements of `names` self-closing.
pub(crate) fn self_closing(names: &[&str]) -> Options {
    Options {
        self_closing: names.iter().map(|n| (n.to_string(), true)).collect(),
        ..Options::default()
    }
}

/// The options docx parses its html with (strict, aside
/// as a block, its empty markers), which read's markup is sent back under.
pub(crate) fn markup_options() -> Options {
    let names = [
        "image",
        "comment-start",
        "comment-end",
        "header",
        "footer",
        "section",
        "page-number",
        "page-count",
    ];
    Options {
        strict: true,
        aside: true,
        ..self_closing(&names)
    }
}

/// Returns markup in the shape docx read writes for a document of
/// `n` paragraphs: a section with a header and footer, paragraphs carrying an
/// id, a style and paragraph CSS, styled spans, bold and italic runs,
/// fields, comment markers and links, and a table every 50 paragraphs.
/// It is about 230 bytes per paragraph.
pub(crate) fn markup(n: usize) -> String {
    let mut b = String::new();
    b.push_str("<section data-section=\"1\">\n<header>\n<p id=\"36A81745\" data-style=\"Header\" style=\"text-align:right;\"><opaque data-ref=\"36A81745/opaque:1\" data-kind=\"drawing\"></opaque></p>\n</header>\n");
    b.push_str("<footer>\n<p id=\"40E3C0A8\" data-style=\"Footer\">Page <span data-field=\"PAGE\" data-ref=\"40E3C0A8/opaque:1\">1</span> of <span data-field=\"NUMPAGES\" data-ref=\"40E3C0A8/opaque:2\">9</span></p>\n</footer>\n");
    for i in 1..=n {
        if i % 50 == 0 {
            let t = i / 50;
            writeln!(b, "<table data-table=\"{t}\" id=\"table:{t}\" style=\"width:100%;border-top:0.5pt solid currentColor;table-layout:fixed;\"><tbody>").unwrap();
            for r in 1..=2 {
                writeln!(b, "<tr id=\"table:{t}/row:{r}\">").unwrap();
                for c in 1..=2 {
                    let id = 0x10000000 + i * 4 + r * 2 + c;
                    writeln!(b, "<td id=\"table:{t}/row:{r}/cell:{c}\" style=\"width:50%;\">\n<p id=\"{id:08X}\" style=\"margin-bottom:2pt;margin-top:2pt;\">Cell text</p>\n</td>").unwrap();
                }
                b.push_str("</tr>\n");
            }
            b.push_str("</tbody></table>\n");
        } else if i % 7 == 0 {
            writeln!(b, "<h2 id=\"{i:08X}\">Heading {i}</h2>").unwrap();
        } else if i % 5 == 0 {
            writeln!(b, "<p id=\"{i:08X}\" style=\"line-height:2;\"><span data-comment-start=\"{i}\" hidden></span><span style=\"font-size:18pt;\"><b>Bold opening<span data-comment-end=\"{i}\" hidden></span></b></span> and <a href=\"https://example.com/a?b=1&amp;c=2\">a link</a>.</p>").unwrap();
        } else {
            writeln!(b, "<p id=\"{i:08X}\" data-style=\"Body\" style=\"margin-bottom:6pt;text-align:justify;\">Paragraph {i} opens <i>with some</i> ordinary text that runs on, &amp; on, <span style=\"color:#FF0000;\">for a while</span>.</p>").unwrap();
        }
    }
    b.push_str("</section>\n");
    b
}

/// The shared names are found by binary search.
#[test]
fn known_names_are_sorted() {
    assert!(KNOWN_NAMES.is_sorted());
}
