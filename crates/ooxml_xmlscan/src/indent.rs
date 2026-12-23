use crate::*;

/// The last level that is indented further: deeply nested source must not
/// become mostly blanks.
const INDENT_DEEPEST: usize = 32;

/// Returns src with every element, comment and processing instruction on
/// a line of its own, two blanks further in for each level. An element
/// that holds no element, or holds character data of its own, or says
/// xml:space="preserve", is copied as it is: a blank in it may count.
/// Source that next cannot read is returned as it is.
pub fn indent(src: &str) -> String {
    indented(src).unwrap_or_else(|| src.to_string())
}

/// indent, or None when src is not well formed.
fn indented(src: &str) -> Option<String> {
    let mut whole = as_written(src)?.into_iter();
    let mut b = String::with_capacity(src.len() + src.len() / 4);
    let line = |b: &mut String, level: usize, text: &str| {
        if !b.is_empty() && b != BOM {
            b.push('\n');
        }
        b.push_str(&"  ".repeat(level.min(INDENT_DEEPEST)));
        b.push_str(text);
    };
    let (mut depth, mut inside, mut i) = (0, 0, 0);
    while i < src.len() as i64 {
        let t = next(src, i).ok()?;
        i = t.end;
        let text = &src[t.start as usize..t.end as usize];
        let copied = inside > 0;
        if copied {
            b.push_str(text);
        }
        match t.kind {
            Kind::StartTag => {
                if whole.next()? || copied {
                    inside += 1;
                }
                if !copied {
                    line(&mut b, depth, text);
                }
                depth += 1;
            }
            Kind::EndTag => {
                depth -= 1;
                if copied {
                    inside -= 1;
                } else {
                    line(&mut b, depth, text);
                }
            }
            Kind::Text if !copied && !blank(text) => b.push_str(text),
            Kind::Text => {}
            _ if !copied => line(&mut b, depth, text),
            _ => {}
        }
    }
    Some(b)
}

/// Says of each start tag of src, in order, whether indent copies its
/// element as it is; None when src is not well formed.
fn as_written(src: &str) -> Option<Vec<bool>> {
    // Of each element: whether it holds one, and whether it holds character
    // data or keeps its blanks.
    let mut elements: Vec<(bool, bool)> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < src.len() as i64 {
        let t = next(src, i).ok()?;
        i = t.end;
        if let Some(&around) = open.last() {
            let (holds, keeps) = &mut elements[around];
            *holds |= t.is_element();
            *keeps |= match t.kind {
                Kind::CData => true,
                Kind::Text => !blank(&src[t.start as usize..t.end as usize]),
                _ => false,
            };
        }
        match t.kind {
            Kind::StartTag => {
                open.push(elements.len());
                let space = find_attr(src, t, "xml:space");
                elements.push((false, space.is_some_and(|a| a.value(src) == "preserve")));
            }
            Kind::EndTag => {
                open.pop()?;
            }
            _ => {}
        }
    }
    let whole = elements.iter().map(|&(holds, keeps)| keeps || !holds);
    open.is_empty().then(|| whole.collect())
}

/// Reports whether s is XML whitespace only.
fn blank(s: &str) -> bool {
    s.bytes().all(is_space)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a blank may count in stays as written, the rest gets a line of
    /// its own; source that is not well formed is left alone.
    #[test]
    fn indents() {
        for (src, want) in [
            ("<a/>", "<a/>"),
            (
                "\u{feff}<?xml version=\"1.0\"?>\n<a><b/> <c x='1'></c></a>\n",
                "\u{feff}<?xml version=\"1.0\"?>\n<a>\n  <b/>\n  <c x='1'></c>\n</a>",
            ),
            (
                "<p><r><t xml:space=\"preserve\"> </t><t> </t></r></p>",
                "<p>\n  <r>\n    <t xml:space=\"preserve\"> </t>\n    <t> </t>\n  </r>\n</p>",
            ),
            (
                "<a><b>x<i>y</i> <i/></b><b><![CDATA[ ]]><i/></b><!-- c --></a>",
                "<a>\n  <b>x<i>y</i> <i/></b>\n  <b><![CDATA[ ]]><i/></b>\n  <!-- c -->\n</a>",
            ),
            (
                "<a xml:space=\"preserve\"> <b> <c/></b></a>",
                "<a xml:space=\"preserve\"> <b> <c/></b></a>",
            ),
            ("<a/><b/>", "<a/>\n<b/>"),
            ("<a><b></a>", "<a><b></a>"),
            ("</a>", "</a>"),
            ("<a><", "<a><"),
            ("", ""),
        ] {
            assert_eq!(indent(src), want);
        }
        let deep = indent(&format!("{}<b/>{}", "<a>".repeat(500), "</a>".repeat(500)));
        assert!(deep.contains(&format!("\n{}<b/>\n", "  ".repeat(32))));
    }
}
