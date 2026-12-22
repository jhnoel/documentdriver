use crate::*;
use ooxml_tree::Node;
use std::sync::LazyLock;

/// Placeholder is one piece of a paragraph's current content that the
/// HTML projection cannot express as editable markup (docs/contract.md,
/// section 7, placeholders): a drawing, an object, a symbol, a note
/// reference, a field, a content control, a ruby, alternate content, an
/// element the taxonomy does not know. The projection writes it with its
/// address, <paragraph>/opaque:N (N its 1-based position among the
/// paragraph's placeholders), and HTML input that carries the address
/// stands for these exact nodes, moved where the HTML puts them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Placeholder {
    /// Kind names what it is, as data-kind shows it: drawing, object,
    /// symbol, footnote, endnote, note-mark, comment-mark, separator,
    /// field, content-control, ruby, alternate-content or unknown.
    pub kind: String,
    /// Key is the element the projection meets first: the object itself,
    /// the wrapper, or a complex field's begin w:fldChar.
    pub key: Option<Node>,
    /// Nodes are the placeholder's elements, consecutive siblings: one
    /// run child when InRun, else one or more children of the paragraph
    /// or of a wrapper inside it (a complex field is the runs from its
    /// begin to its end).
    pub nodes: Vec<Node>,
    /// InRun reports that Nodes[0] is a child of a run (an object inside
    /// w:r); the run's properties are its formatting.
    pub in_run: bool,
}

/// objectKinds names the KindObject elements (equations aside) by the
/// placeholder kind they are.
pub(crate) static OBJECT_KINDS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("annotationRef", "comment-mark"),
            ("contentPart", "drawing"),
            ("continuationSeparator", "separator"),
            ("dayLong", "field"),
            ("dayShort", "field"),
            ("drawing", "drawing"),
            ("endnoteRef", "note-mark"),
            ("endnoteReference", "endnote"),
            ("footnoteRef", "note-mark"),
            ("footnoteReference", "footnote"),
            ("monthLong", "field"),
            ("monthShort", "field"),
            ("object", "object"),
            ("pgNum", "field"),
            ("pict", "drawing"),
            ("separator", "separator"),
            ("sym", "symbol"),
            ("yearLong", "field"),
            ("yearShort", "field"),
        ])
    });

/// transparent are the wrappers whose content is walked for placeholders:
/// a hyperlink, smart tag, custom XML and bidi wrappers, and current
/// revision wrappers (insertions and move destinations).
pub(crate) static TRANSPARENT: &[&str] = &[
    "hyperlink",
    "smartTag",
    "customXml",
    "dir",
    "bdo",
    "ins",
    "moveTo",
];

/// Placeholders returns paragraph p's placeholders, in document order,
/// over its current content (deleted and moved-away content is not
/// current), and blocked, the label of content that is neither
/// expressible nor one placeholder ("field": a complex field that does
/// not begin and end within one container of the paragraph, or shares a
/// run with other content at its ends); "" when there is none. Nothing
/// inside a placeholder is counted, and equations are not placeholders
/// (CurrentEquations counts them). The walk is depth-limited.
pub fn placeholders(p: Node) -> (Vec<Placeholder>, String) {
    let mut w = PlaceholderWalk::default();
    w.container(p, 0);
    (w.out, w.blocked)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct PlaceholderWalk {
    pub(crate) out: Vec<Placeholder>,
    pub(crate) blocked: String,
}

impl PlaceholderWalk {
    /// add appends a placeholder of kind with key, nodes and inRun to the walk's output.
    pub(crate) fn add(&mut self, kind: &str, key: Node, nodes: Vec<Node>, in_run: bool) {
        self.out.push(Placeholder {
            kind: kind.to_string(),
            key: Some(key),
            nodes,
            in_run,
        });
    }

    /// container walks the children of a paragraph or of a transparent
    /// wrapper.
    pub(crate) fn container(&mut self, c: Node, depth: i64) {
        if depth > ooxml_tree::MAX_DEPTH {
            return;
        }
        let kids = c.children();
        let mut i = 0;
        while i < kids.len() {
            let at = i;
            let ch = kids[at];
            i += 1;
            if !is_element(ch) || is_local(ch, "oMath") || is_local(ch, "oMathPara") {
                continue;
            }
            if is_local(ch, "AlternateContent") {
                self.add("alternate-content", ch, vec![ch], false);
            } else if is_rev_del(ch) {
            } else if is_w(ch, "r") {
                if let Some(begin) = field_start(ch) {
                    let Some((end, clean)) = field_unit(&kids, at) else {
                        self.blocked = "field".to_string();
                        self.run(ch, true);
                        continue;
                    };
                    if !clean || !only_before(ch, begin) {
                        self.blocked = "field".to_string();
                    } else {
                        self.add("field", begin, elements(&kids[at..=end]), false);
                    }
                    i = end + 1;
                    continue;
                }
                if has_field_char(ch) {
                    // A field ends or separates here that began elsewhere.
                    self.blocked = "field".to_string();
                }
                self.run(ch, false);
            } else if is_w(ch, "fldSimple") {
                self.add("field", ch, vec![ch], false);
            } else if is_w(ch, "sdt") {
                self.add("content-control", ch, vec![ch], false);
            } else if is_w(ch, "ruby") {
                self.add("ruby", ch, vec![ch], false);
            } else if is_transparent(ch) {
                self.container(ch, depth + 1);
            } else {
                match classify(ch) {
                    LeafKind::KindUnknown => self.add("unknown", ch, vec![ch], false),
                    // An object outside a run (not valid WML, but kept).
                    LeafKind::KindObject => self.add(
                        OBJECT_KINDS.get(ch.local()).copied().unwrap_or_default(),
                        ch,
                        vec![ch],
                        false,
                    ),
                    _ => {}
                }
            }
        }
    }
}

/// isTransparent reports whether n is a wrapper whose content is walked for placeholders.
pub(crate) fn is_transparent(n: impl Into<Option<Node>>) -> bool {
    let n = n.into();
    TRANSPARENT.iter().any(|l| is_w(n, l))
}

impl PlaceholderWalk {
    /// run adds the objects of run r. inField: r begins a field that does
    /// not close, whose objects are not counted.
    pub(crate) fn run(&mut self, r: Node, in_field: bool) {
        if in_field {
            return;
        }
        for ch in r.children_seq() {
            if !is_element(ch) {
                continue;
            }
            if is_local(ch, "AlternateContent") {
                self.add("drawing", ch, vec![ch], true);
            } else if is_w(ch, "ruby") {
                // Word puts a ruby (its base text and annotation) inside
                // a run.
                self.add("ruby", ch, vec![ch], true);
            } else if !is_local(ch, "oMath") && !is_local(ch, "oMathPara") {
                match classify(ch) {
                    LeafKind::KindObject => self.add(
                        OBJECT_KINDS.get(ch.local()).copied().unwrap_or_default(),
                        ch,
                        vec![ch],
                        true,
                    ),
                    LeafKind::KindUnknown => self.add("unknown", ch, vec![ch], true),
                    _ => {}
                }
            }
        }
    }
}

/// fieldStart returns the first begin w:fldChar directly in run r.
pub(crate) fn field_start(r: Node) -> Option<Node> {
    r.children_seq()
        .find(|&ch| is_w(ch, "fldChar") && attr_or(ch, "fldCharType") == "begin")
}

/// hasFieldChar reports whether run r holds a w:fldChar.
pub(crate) fn has_field_char(r: Node) -> bool {
    child_w(r, "fldChar").is_some()
}

/// onlyBefore reports whether nothing but properties and markers stands
/// before child c of run r.
pub(crate) fn only_before(r: Node, c: Node) -> bool {
    for ch in r.children_seq() {
        if ch == c {
            return true;
        }
        if is_element(ch) && !matches!(classify(ch), LeafKind::KindProps | LeafKind::KindMarker) {
            return false;
        }
    }
    true
}

/// fieldUnit finds the sibling index that closes the complex field begun
/// in kids[i] (a run): the run whose w:fldChar end brings the nesting
/// back to zero, counting the field characters of every sibling and their
/// descendants in order. It returns None when the field does not close among
/// the siblings, and clean (the second value) false when the closing run holds content after
/// its end or a sibling between is not a run, a field-result wrapper or a
/// marker.
pub(crate) fn field_unit(kids: &[Node], i: usize) -> Option<(usize, bool)> {
    let mut depth = 0i64;
    let mut clean = true;
    for (j, &k) in kids.iter().enumerate().skip(i) {
        if !is_element(k) {
            continue;
        }
        if j > i
            && !is_w(k, "r")
            && !is_transparent(k)
            && classify(k) != LeafKind::KindMarker
            && !is_w(k, "fldSimple")
            && !is_local(k, "oMath")
            && !is_local(k, "oMathPara")
            && !is_rev_del(k)
        {
            clean = false;
        }
        let mut closed = false;
        let mut after = false;
        k.walk(&mut |n| {
            if closed {
                if is_element(n)
                    && n.parent() == Some(k)
                    && !matches!(classify(n), LeafKind::KindProps | LeafKind::KindMarker)
                {
                    after = true;
                }
                return false;
            }
            if is_w(n, "fldChar") {
                match &*attr_or(n, "fldCharType") {
                    "begin" => depth += 1,
                    "end" => {
                        depth -= 1;
                        if depth == 0 {
                            closed = true;
                        }
                    }
                    _ => {}
                }
            }
            true
        });
        if closed {
            return Some((j, clean && !after && is_w(k, "r")));
        }
    }
    None
}

/// elements returns the element nodes of nodes.
pub(crate) fn elements(nodes: &[Node]) -> Vec<Node> {
    nodes.iter().copied().filter(|&n| is_element(n)).collect()
}

/// PlaceholderText is the text the projection writes inside placeholder
/// ph (a field's result, a content control's or ruby's text): the
/// characters of its w:t leaves and its tabs, in order. HTML input that
/// sends the placeholder back must carry the same text: its content is
/// not editable there.
pub fn placeholder_text(ph: &Placeholder) -> String {
    let mut b = String::new();
    for n in &ph.nodes {
        n.walk(&mut |c| {
            if is_w(c, "t") {
                b.push_str(&text_content(c));
                return false;
            }
            if is_w(c, "tab") {
                b.push('\t');
                return true;
            }
            !(is_w(c, "instrText")
                || is_w(c, "delText")
                || is_w(c, "delInstrText")
                || is_w(c, "p")
                || is_rev_del(c))
        });
    }
    b
}

/// ObjectKind is the placeholder kind of a KindObject element (equations
/// aside): drawing, object, symbol, footnote, ... ("unknown" for none).
pub fn object_kind(n: Node) -> &'static str {
    OBJECT_KINDS.get(n.local()).copied().unwrap_or("unknown")
}

#[cfg(test)]
mod tests {
    use crate::*;

    fn first_paragraph(content: &str) -> ooxml_tree::Node {
        let src = format!(
            r#"<w:document xmlns:w="{NSW}" xmlns:mc="{NSMC}" xmlns:x="urn:x"><w:body><w:p>{content}</w:p></w:body></w:document>"#
        );
        parse_xml(src.as_bytes()).unwrap().paragraphs()[0].node
    }

    /// What counts as a placeholder, in document order, and what blocks.
    #[test]
    fn kinds_and_blocks() {
        const BEGIN: &str = r#"<w:fldChar w:fldCharType="begin"/>"#;
        const END: &str = r#"<w:fldChar w:fldCharType="end"/>"#;
        for (xml, kinds, blocked) in [
            (r#"<w:r><w:t>a</w:t><w:drawing/><w:sym/></w:r><w:r><w:footnoteReference w:id="1"/></w:r>"#.to_string(), "drawing symbol footnote", ""),
            (
                r#"<w:sdt><w:sdtContent><w:r><w:t>x</w:t></w:r></w:sdtContent></w:sdt><w:fldSimple w:instr="PAGE"/><w:ruby/><mc:AlternateContent/><x:y/>"#.to_string(),
                "content-control field ruby alternate-content unknown",
                "",
            ),
            (r#"<w:r><w:t>a</w:t><w:ruby><w:rt><w:r><w:t>b</w:t></w:r></w:rt></w:ruby></w:r>"#.to_string(), "ruby", ""),
            (
                format!(r#"<w:r>{BEGIN}</w:r><w:r><w:instrText>REF a</w:instrText></w:r><w:r><w:t>res</w:t><w:drawing/></w:r><w:r>{END}</w:r><w:r><w:sym/></w:r>"#),
                "field symbol",
                "",
            ),
            (r#"<w:hyperlink><w:r><w:drawing/></w:r></w:hyperlink><w:ins><w:r><w:object/></w:r></w:ins>"#.to_string(), "drawing object", ""),
            (r#"<w:del><w:r><w:drawing/></w:r></w:del><w:r><w:t>a</w:t></w:r>"#.to_string(), "", ""),
            (format!(r#"<w:r>{BEGIN}</w:r><w:r><w:t>x</w:t></w:r>"#), "", "field"),
            (format!(r#"<w:r><w:t>x</w:t></w:r><w:r>{END}</w:r>"#), "", "field"),
            (format!(r#"<w:r><w:t>x</w:t>{BEGIN}</w:r><w:r>{END}</w:r>"#), "", "field"),
        ] {
            let (list, got) = placeholders(first_paragraph(&xml));
            let got_kinds: Vec<_> = list.iter().map(|p| p.kind.as_str()).collect();
            assert_eq!((got_kinds.join(" ").as_str(), got.as_str()), (kinds, blocked), "{xml}");
        }
        let (list, _) = placeholders(first_paragraph(&format!(
            "<w:r>{BEGIN}</w:r><w:r><w:t>re</w:t><w:tab/></w:r><w:r><w:t>s</w:t>{END}</w:r>"
        )));
        assert_eq!((list.len(), list[0].nodes.len()), (1, 3));
        assert_eq!(placeholder_text(&list[0]), "re\ts");
    }
}
