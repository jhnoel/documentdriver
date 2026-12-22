use crate::*;
use ooxml_tree::Node;
use std::sync::LazyLock;

/// LeafKind is what a paragraph-content element is to the text model: the
/// one taxonomy that read text, find, the segment offsets, comment anchors
/// and the edit side's span engine (internal/docx/span) all use. It is
/// decided once, here; docs/design.md ("docx read side", B8) has the table.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum LeafKind {
    #[default]
    KindUnknown = 0,
    KindWrapper = 1,
    KindText = 2,
    KindChar = 3,
    KindObject = 4,
    KindMarker = 5,
    KindProps = 6,
    KindStory = 7,
}

/// ObjectChar is the one character an object (KindObject) occupies in
/// paragraph text and offsets.
pub const OBJECT_CHAR: &str = "￼";

/// EquationChar is ObjectChar: an equation is an object.
pub const EQUATION_CHAR: &str = "￼";

pub(crate) static W_KINDS: LazyLock<std::collections::BTreeMap<&'static str, LeafKind>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("annotationRef", LeafKind::KindObject),
            ("bdo", LeafKind::KindWrapper),
            ("bookmarkEnd", LeafKind::KindMarker),
            ("bookmarkStart", LeafKind::KindMarker),
            ("br", LeafKind::KindChar),
            ("commentRangeEnd", LeafKind::KindMarker),
            ("commentRangeStart", LeafKind::KindMarker),
            ("commentReference", LeafKind::KindMarker),
            ("contentPart", LeafKind::KindObject),
            ("continuationSeparator", LeafKind::KindObject),
            ("cr", LeafKind::KindChar),
            ("customXml", LeafKind::KindWrapper),
            ("customXmlDelRangeEnd", LeafKind::KindMarker),
            ("customXmlDelRangeStart", LeafKind::KindMarker),
            ("customXmlInsRangeEnd", LeafKind::KindMarker),
            ("customXmlInsRangeStart", LeafKind::KindMarker),
            ("customXmlMoveFromRangeEnd", LeafKind::KindMarker),
            ("customXmlMoveFromRangeStart", LeafKind::KindMarker),
            ("customXmlMoveToRangeEnd", LeafKind::KindMarker),
            ("customXmlMoveToRangeStart", LeafKind::KindMarker),
            ("customXmlPr", LeafKind::KindProps),
            ("dayLong", LeafKind::KindObject),
            ("dayShort", LeafKind::KindObject),
            ("del", LeafKind::KindWrapper),
            ("delInstrText", LeafKind::KindMarker),
            ("delText", LeafKind::KindText),
            ("dir", LeafKind::KindWrapper),
            ("drawing", LeafKind::KindObject),
            ("endnoteRef", LeafKind::KindObject),
            ("endnoteReference", LeafKind::KindObject),
            ("fldChar", LeafKind::KindMarker),
            ("fldSimple", LeafKind::KindWrapper),
            ("footnoteRef", LeafKind::KindObject),
            ("footnoteReference", LeafKind::KindObject),
            ("hyperlink", LeafKind::KindWrapper),
            ("ins", LeafKind::KindWrapper),
            ("instrText", LeafKind::KindMarker),
            ("lastRenderedPageBreak", LeafKind::KindMarker),
            ("monthLong", LeafKind::KindObject),
            ("monthShort", LeafKind::KindObject),
            ("moveFrom", LeafKind::KindWrapper),
            ("moveFromRangeEnd", LeafKind::KindMarker),
            ("moveFromRangeStart", LeafKind::KindMarker),
            ("moveTo", LeafKind::KindWrapper),
            ("moveToRangeEnd", LeafKind::KindMarker),
            ("moveToRangeStart", LeafKind::KindMarker),
            ("noBreakHyphen", LeafKind::KindChar),
            ("object", LeafKind::KindObject),
            ("p", LeafKind::KindStory),
            ("pPr", LeafKind::KindProps),
            ("permEnd", LeafKind::KindMarker),
            ("permStart", LeafKind::KindMarker),
            ("pgNum", LeafKind::KindObject),
            ("pict", LeafKind::KindObject),
            ("proofErr", LeafKind::KindMarker),
            ("ptab", LeafKind::KindChar),
            ("r", LeafKind::KindWrapper),
            ("rPr", LeafKind::KindProps),
            ("rt", LeafKind::KindWrapper),
            ("ruby", LeafKind::KindWrapper),
            ("rubyBase", LeafKind::KindWrapper),
            ("rubyPr", LeafKind::KindProps),
            ("sdt", LeafKind::KindWrapper),
            ("sdtContent", LeafKind::KindWrapper),
            ("sdtEndPr", LeafKind::KindProps),
            ("sdtPr", LeafKind::KindProps),
            ("separator", LeafKind::KindObject),
            ("smartTag", LeafKind::KindWrapper),
            ("smartTagPr", LeafKind::KindProps),
            ("softHyphen", LeafKind::KindChar),
            ("sym", LeafKind::KindObject),
            ("t", LeafKind::KindText),
            ("tab", LeafKind::KindChar),
            ("yearLong", LeafKind::KindObject),
            ("yearShort", LeafKind::KindObject),
        ])
    });

/// charText is the character of each KindChar leaf.
pub(crate) static CHAR_TEXT: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("br", "\n"),
            ("cr", "\n"),
            ("noBreakHyphen", "‑"),
            ("ptab", "\t"),
            ("softHyphen", "\u{ad}"),
            ("tab", "\t"),
        ])
    });

/// Classify returns n's kind. WordprocessingML names are matched as IsW
/// does (the WordML family, Strict included, or no namespace); equations by local name in any
/// namespace; mc:AlternateContent is a wrapper whose effective branch
/// (AlternateContentBranch) counts.
pub fn classify(n: impl Into<Option<Node>>) -> LeafKind {
    let Some(n) = n.into() else {
        return LeafKind::KindUnknown;
    };
    if !is_element(n) {
        return LeafKind::KindUnknown;
    }
    let local = n.local();
    match local {
        "oMath" | "oMathPara" => return LeafKind::KindObject,
        "AlternateContent" => return LeafKind::KindWrapper,
        _ => {}
    }
    // The WordML family (word_ml), or no namespace.
    if !matches!(n.space(), "" | NSW | NS_STRICT_W) {
        return LeafKind::KindUnknown;
    }
    W_KINDS.get(local).copied().unwrap_or_default()
}

/// LeafText returns the text a paragraph-content element contributes as one
/// unit, and whether it does (KindText, KindChar and KindObject):
/// w:t and w:delText their character data (deleted reports w:delText, which
/// only views showing deletions show), a KindChar leaf its character, and
/// an object one U+FFFC; nothing inside such an element counts. It judges
/// the element alone; whether and how a paragraph's text counts it, by
/// where it stands, is ShownAs (B89).
pub fn leaf_text(n: impl Into<Option<Node>>) -> Option<(String, bool)> {
    let n = n.into()?;
    match classify(n) {
        LeafKind::KindText => Some((text_content(n).into_owned(), n.local() == "delText")),
        LeafKind::KindChar => Some((
            CHAR_TEXT
                .get(n.local())
                .copied()
                .unwrap_or_default()
                .to_string(),
            false,
        )),
        LeafKind::KindObject => Some((OBJECT_CHAR.to_string(), false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    /// An equation counts as one U+FFFC and a break as "\n", in text and
    /// in segment offsets alike; nothing inside an equation counts.
    #[test]
    fn leaf_text_in_paragraphs() {
        const M: &str = r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;
        for (body, want) in [
            (format!(r#"<w:r><w:t>before</w:t></w:r><m:oMathPara {M}><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></m:oMathPara><w:r><w:t>after</w:t></w:r>"#), "before\u{fffc}after"),
            (format!(r#"<w:r><w:t>one</w:t></w:r><w:r><w:br/></w:r><w:r><w:t>two</w:t><w:cr/></w:r><m:oMath {M}><m:r><m:t>y</m:t></m:r></m:oMath>"#), "one\ntwo\n\u{fffc}"),
            (r#"<w:del w:id="1"><w:r><w:br/><w:delText>d</w:delText></w:r></w:del><w:r><w:t>k</w:t></w:r>"#.into(), "k"),
            (r#"<w:r><w:t>a</w:t><w:tab/><w:ptab w:alignment="right"/><w:noBreakHyphen/><w:softHyphen/><w:sym w:font="Symbol" w:char="F0B7"/></w:r>"#.into(), "a\t\t\u{2011}\u{ad}\u{fffc}"),
            (r#"<w:r><w:drawing><w:txbxContent><w:p><w:r><w:t>in</w:t></w:r></w:p></w:txbxContent></w:drawing><w:pict/></w:r>"#.into(), "\u{fffc}\u{fffc}"),
            (r#"<w:proofErr/><w:r><w:rPr><w:b/></w:rPr><w:fldChar w:fldCharType="begin"/><w:instrText>PAGE</w:instrText><w:fldChar w:fldCharType="separate"/><w:t>7</w:t><w:fldChar w:fldCharType="end"/></w:r>"#.into(), "7"),
            ("<w:r><w:t><![CDATA[c\r\nd]]></w:t></w:r>".into(), "c\nd"),
        ] {
            let x = parse_xml(format!(r#"<w:document xmlns:w="{NSW}"><w:body><w:p>{body}</w:p></w:body></w:document>"#).as_bytes()).unwrap();
            let p = x.paragraphs()[0].node;
            assert_eq!(paragraph_text(p, View::Current), want);
            let segs = build_segments(p);
            let cur: String = segs.iter().filter(|s| s.wrap != RevWrap::WrapDel).map(|s| &*s.text).collect();
            assert_eq!(cur, want);
            assert_eq!(all_text(&segs), paragraph_text(p, View::All));
        }
    }
}
