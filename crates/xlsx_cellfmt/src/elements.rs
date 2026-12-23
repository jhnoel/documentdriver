use crate::*;
use ooxml_tree::Node;
use ooxml_xmlscan as xmlscan;
use std::borrow::Cow;

gostd::sentinel! {
    /// ErrSyntax is returned when a style element's bytes are not a run of
    /// whole elements.
    pub fn err_syntax = "cellfmt: the style element does not lex"
}

/// Children splits s, an element's inner bytes, into its direct child
/// nodes (elements whole, text and comments as they are), without
/// interpreting them.
pub fn children(s: &str) -> std::result::Result<Vec<String>, gostd::Error> {
    Ok(child_nodes(s)?.into_iter().map(str::to_string).collect())
}

/// child_nodes is children without copying the nodes.
fn child_nodes(s: &str) -> std::result::Result<Vec<&str>, gostd::Error> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < s.len() as i64 {
        let t = xmlscan::next(s, i).map_err(|_| err_syntax())?;
        let mut end = t.end;
        if t.is_element() {
            (_, end) = xmlscan::element_end(s, t).map_err(|_| err_syntax())?;
        } else if t.kind == xmlscan::Kind::EndTag {
            return Err(err_syntax());
        }
        out.push(&s[i as usize..end as usize]);
        i = end;
    }
    Ok(out)
}

/// ChildName returns the local name of the element that begins s ("" when
/// it does not).
pub fn child_name(s: &str) -> String {
    match xmlscan::next(s, 0) {
        Ok(t) if t.is_element() => t.local(s).to_string(),
        _ => String::new(),
    }
}

/// element is one whole style element: its local name, its start tag and
/// its inner bytes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Element<'a> {
    pub(crate) src: &'a str,
    pub(crate) tok: xmlscan::Token,
    pub(crate) local: &'a str,
    pub(crate) inner: &'a str,
}

/// parse reads s as one whole element.
pub(crate) fn parse(s: &str) -> std::result::Result<Element<'_>, gostd::Error> {
    let tok = xmlscan::next(s, 0).map_err(|_| err_syntax())?;
    if !tok.is_element() {
        return Err(err_syntax());
    }
    let (content_end, end) = xmlscan::element_end(s, tok).map_err(|_| err_syntax())?;
    if end != s.len() as i64 {
        return Err(err_syntax());
    }
    let inner = if tok.kind == xmlscan::Kind::StartTag {
        &s[tok.end as usize..content_end as usize]
    } else {
        ""
    };
    Ok(Element {
        src: s,
        tok,
        local: tok.local(s),
        inner,
    })
}

impl<'a> Element<'a> {
    /// attr returns the decoded value of the element's attribute name.
    pub(crate) fn attr(&self, name: &str) -> Option<Cow<'a, str>> {
        xmlscan::find_attr(self.src, self.tok, name).map(|a| a.value(self.src))
    }

    /// children returns the element's direct child elements, parsed; text
    /// and comments between them are skipped.
    pub(crate) fn children(&self) -> std::result::Result<Vec<Element<'a>>, gostd::Error> {
        let mut out = Vec::new();
        for n in child_nodes(self.inner)? {
            if xmlscan::next(n, 0).is_ok_and(|t| t.is_element()) {
                out.push(parse(n)?);
            }
        }
        Ok(out)
    }
}

/// ReadLists returns the lists of a parsed styles part's root
/// (<styleSheet>): numFmts/numFmt by numFmtId (one that does not parse as
/// an unsigned 32-bit id is left out; a later one with the same id wins,
/// as Excel reads it) and the stored bytes of each fonts/font,
/// fills/fill, borders/border, cellXfs/xf (each entry of sml.Entries,
/// an mc:AlternateContent its Fallback's members; Ambiguous names a list
/// whose entries cannot be indexed) and dxfs/dxf (the same entries;
/// DxfsAmbiguous instead of Ambiguous), in order. Elements in other
/// namespaces are ignored; both main namespaces are read, and Strict
/// says which.
pub fn read_lists(root: Node) -> Lists {
    let mut l = Lists {
        strict: root.space() == xlsx_sml::NS_STRICT,
        ..Default::default()
    };
    if let Some(c) = xlsx_sml::main_child(root, "numFmts") {
        for n in c.elements_seq() {
            if !xlsx_sml::is_main(n.space()) || n.local() != "numFmt" {
                continue;
            }
            let Ok(id) =
                gostd::strconv::parse_uint(&n.attr("numFmtId").unwrap_or_default(), 10, 32)
            else {
                continue;
            };
            l.num_fmts.insert(
                id as i64,
                n.attr("formatCode").unwrap_or_default().into_owned(),
            );
        }
    }
    l.fonts = l.member_bytes(root, "fonts", "font");
    l.fills = l.member_bytes(root, "fills", "fill");
    l.borders = l.member_bytes(root, "borders", "border");
    l.xfs = l.member_bytes(root, "cellXfs", "xf");
    if let Some(c) = xlsx_sml::main_child(root, "dxfs") {
        let (nodes, ok) = xlsx_sml::entries(c, "dxf");
        (l.dxfs, l.dxfs_ambiguous) = (node_bytes(&nodes), !ok);
    }
    l
}

impl Lists {
    /// memberBytes returns the stored bytes of each entry of root's
    /// container child, in index order (sml.Entries: an mc:AlternateContent
    /// is its Fallback's members). When the entries cannot be indexed it
    /// names the container in l.Ambiguous (the first such) and returns the
    /// entries before the AlternateContent.
    pub(crate) fn member_bytes(
        &mut self,
        root: Node,
        container: &str,
        member: &str,
    ) -> Vec<String> {
        let Some(c) = xlsx_sml::main_child(root, container) else {
            return Vec::new();
        };
        let (nodes, ok) = xlsx_sml::entries(c, member);
        if !ok && self.ambiguous.is_empty() {
            self.ambiguous = container.to_string();
        }
        node_bytes(&nodes)
    }
}

/// nodeBytes returns the stored bytes of each of nodes, in order.
pub(crate) fn node_bytes(nodes: &[Node]) -> Vec<String> {
    nodes
        .iter()
        .map(|n| gostd::fmt::s_bytes(&n.bytes()))
        .collect()
}
