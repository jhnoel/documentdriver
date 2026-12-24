use ooxml_tree::Node;
use std::sync::LazyLock;

/// directParagraphAttrs names, for each paragraph CSS property read
/// shows, the w:pPr child and the attributes of it that set the property
/// directly (an indent in any of its forms: strict names and character
/// units included).
pub(crate) static DIRECT_PARAGRAPH_ATTRS: LazyLock<
    std::collections::BTreeMap<&'static str, (&'static str, &'static [&'static str])>,
> = LazyLock::new(|| {
    std::collections::BTreeMap::from([
        // Without w:val it is on.
        ("break-before", ("pageBreakBefore", &["val"][..])),
        ("line-height", ("spacing", &["line"][..])),
        ("margin-bottom", ("spacing", &["after"][..])),
        (
            "margin-left",
            ("ind", &["left", "start", "leftChars", "startChars"][..]),
        ),
        (
            "margin-right",
            ("ind", &["right", "end", "rightChars", "endChars"][..]),
        ),
        ("margin-top", ("spacing", &["before"][..])),
        ("text-align", ("jc", &["val"][..])),
        (
            "text-indent",
            (
                "ind",
                &["firstLine", "hanging", "firstLineChars", "hangingChars"][..],
            ),
        ),
    ])
});

/// withoutInherited drops from css, a paragraph's inline style the html
/// gives, each paragraph property that paragraph p does not set directly
/// and whose value is the one it inherits (inherited: the document
/// defaults and its style's chain, as read resolves them), so that
/// sending back what read shows writes nothing for it, as for a run's
/// inherited formatting (reuseContent). Values are the same when they
/// write the same w:pPr XML. A property p sets directly stays: its
/// value is compared with the direct one when it is written (mergeAttrs).
/// css has been checked (html.ParagraphProperties).
pub(crate) fn without_inherited(
    css: &str,
    p: Node,
    inherited: &std::collections::BTreeMap<String, String>,
) -> String {
    let Ok(decls) = docx_html::declarations(css) else {
        return css.into();
    };
    let ppr = docx_model::child_w(p, "pPr");
    let mut out = String::new();
    for d in decls {
        if inherited.get(&d.name).is_some_and(|v| {
            !sets_directly(ppr, &d.name) && same_paragraph_css(&d.name, &d.value, v)
        }) {
            continue;
        }
        out.push_str(&format!("{}:{};", d.name, d.value));
    }
    out
}

/// setsDirectly reports whether paragraph properties ppr (nil for none)
/// set paragraph CSS property name directly.
pub(crate) fn sets_directly(ppr: impl Into<Option<Node>>, name: &str) -> bool {
    let el = DIRECT_PARAGRAPH_ATTRS
        .get(name)
        .zip(ppr.into())
        .and_then(|((el, attrs), ppr)| Some((docx_model::child_w(ppr, el)?, attrs)));
    el.is_some_and(|(el, attrs)| {
        name == "break-before" || attrs.iter().any(|a| docx_model::attr(el, a).is_some())
    })
}

/// sameParagraphCSS reports whether values a and b of paragraph CSS
/// property name write the same paragraph properties.
pub(crate) fn same_paragraph_css(name: &str, a: &str, b: &str) -> bool {
    if !DIRECT_PARAGRAPH_ATTRS.contains_key(name) {
        return false;
    }
    let properties = |v: &str| docx_html::paragraph_properties(&format!("{name}:{v}")).ok();
    properties(a).is_some_and(|x| properties(b).is_some_and(|y| x == y))
}

/// withoutShownIndent drops from css, a paragraph's inline style the html
/// gives (checked by html.ParagraphProperties), each indent (margin-left,
/// margin-right, text-indent) whose value is the one read shows for the
/// paragraph with its own properties under its new style (shown,
/// view.Styles.ResolvedParagraph): that indent is unchanged whatever
/// form the paragraph states it in (w:start, a zero character unit,
/// one inherited), so read's markup sent back writes nothing for it.
pub(crate) fn without_shown_indent(
    css: &str,
    shown: &std::collections::BTreeMap<String, String>,
) -> String {
    let Ok(decls) = docx_html::declarations(css) else {
        return css.into();
    };
    let mut out = String::new();
    for d in decls {
        let indent = DIRECT_PARAGRAPH_ATTRS
            .get(d.name.as_str())
            .is_some_and(|(el, _)| *el == "ind");
        if indent
            && shown
                .get(&d.name)
                .is_some_and(|v| same_paragraph_css(&d.name, &d.value, v))
        {
            continue;
        }
        out.push_str(&format!("{}:{};", d.name, d.value));
    }
    out
}

/// withoutShownChars drops from sent, a paragraph's data-indent-chars
/// (html.ParaAttrs.IndentChars), each indent whose value is the one read
/// shows for the paragraph with its own properties under its new style
/// (shown, view.Styles.ResolvedIndentChars): that indent is unchanged
/// whatever form or layer states it, so read's markup sent back writes
/// nothing for it.
pub(crate) fn without_shown_chars(
    mut sent: docx_html::IndentChars,
    shown: &str,
) -> docx_html::IndentChars {
    if shown.is_empty() {
        return sent;
    }
    let Ok(was) = docx_html::parse_indent_chars(shown) else {
        return sent;
    };
    for (sent, was) in [
        (&mut sent.left, was.left),
        (&mut sent.right, was.right),
        (&mut sent.first_line, was.first_line),
    ] {
        if *sent == was {
            *sent = docx_html::Opt::default();
        }
    }
    sent
}
