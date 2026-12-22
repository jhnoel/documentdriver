use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// directParagraphAttrs names, for each paragraph CSS property read
/// shows, the w:pPr child and the attributes of it that set the property
/// directly (an indent in any of its forms: strict names and character
/// units included).
pub(crate) static DIRECT_PARAGRAPH_ATTRS: LazyLock<std::collections::BTreeMap<&'static str, (&'static str, &'static [&'static str],)>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("line-height", ("spacing", &["line"][..],)),
    ("margin-bottom", ("spacing", &["after"][..],)),
    ("margin-left", ("ind", &["left", "start", "leftChars", "startChars"][..],)),
    ("margin-right", ("ind", &["right", "end", "rightChars", "endChars"][..],)),
    ("margin-top", ("spacing", &["before"][..],)),
    ("text-align", ("jc", &["val"][..],)),
    ("text-indent", ("ind", &["firstLine", "hanging", "firstLineChars", "hangingChars"][..],)),
]));

/// withoutInherited drops from css, a paragraph's inline style the html
/// gives, each paragraph property that paragraph p does not set directly
/// and whose value is the one it inherits (inherited: the document
/// defaults and its style's chain, as read resolves them), so that
/// sending back what read shows writes nothing for it, as for a run's
/// inherited formatting (reuseContent). Values are the same when they
/// write the same w:pPr XML. A property p sets directly stays: its
/// value is compared with the direct one when it is written (mergeAttrs).
/// css has been checked (html.ParagraphProperties).
pub(crate) fn without_inherited(css: &str, p: Node, inherited: &std::collections::BTreeMap<String, String>) -> String {
    todo!()
}

/// setsDirectly reports whether paragraph properties ppr (nil for none)
/// set paragraph CSS property name directly.
pub(crate) fn sets_directly(ppr: impl Into<Option<Node>>, name: &str) -> bool {
    todo!()
}

/// sameParagraphCSS reports whether values a and b of paragraph CSS
/// property name write the same paragraph properties.
pub(crate) fn same_paragraph_css(name: &str, a: &str, b: &str) -> bool {
    todo!()
}

/// withoutShownIndent drops from css, a paragraph's inline style the html
/// gives (checked by html.ParagraphProperties), each indent (margin-left,
/// margin-right, text-indent) whose value is the one read shows for the
/// paragraph with its own properties under its new style (shown,
/// view.Styles.ResolvedParagraph): that indent is unchanged whatever
/// form the paragraph states it in (w:start, a zero character unit,
/// one inherited), so read's markup sent back writes nothing for it.
pub(crate) fn without_shown_indent(css: &str, shown: &std::collections::BTreeMap<String, String>) -> String {
    todo!()
}

/// withoutShownChars drops from sent, a paragraph's data-indent-chars
/// (html.ParaAttrs.IndentChars), each indent whose value is the one read
/// shows for the paragraph with its own properties under its new style
/// (shown, view.Styles.ResolvedIndentChars): that indent is unchanged
/// whatever form or layer states it, so read's markup sent back writes
/// nothing for it.
pub(crate) fn without_shown_chars(sent: docx_html::IndentChars, shown: &str) -> docx_html::IndentChars {
    todo!()
}
