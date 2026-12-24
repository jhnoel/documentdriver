use crate::*;
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};

/// StoryKind is what a part with one of the other stories holds.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StoryKind {
    /// a header or a footer
    Chrome,
    /// the footnotes or the endnotes
    Notes,
    Comments,
}

/// order_stories puts parts, those of the other stories of main document x,
/// in the order their paragraphs are counted: the headers and footers the
/// sections name, by section, each section's headers (default, first, even)
/// before its footers; then the notes, the headers and footers no section
/// names and the comments, each as they are listed. part_of gives the part
/// of a relationship id of the main document.
pub fn order_stories(
    x: &XML,
    parts: &mut [(String, StoryKind)],
    part_of: &dyn Fn(&str) -> Option<String>,
) {
    let mut named: HashMap<String, usize> = HashMap::new();
    for sect in sect_pr_nodes(x) {
        for reference in ["headerReference", "footerReference"] {
            for slot in ["default", "first", "even"] {
                let is_slot = |&r: &Node| {
                    is_w(r, reference) && attr(r, "type").map_or(slot == "default", |t| t == slot)
                };
                let own = sect.children_seq().find(is_slot);
                if let Some(part) = own.and_then(|r| part_of(&attr(r, "id")?)) {
                    let next = named.len();
                    named.entry(part).or_insert(next);
                }
            }
        }
    }
    parts.sort_by_key(|(name, kind)| match (kind, named.get(name)) {
        (StoryKind::Chrome, Some(&i)) => (0, i),
        (StoryKind::Notes, _) => (1, 0),
        (StoryKind::Chrome, None) => (2, 0),
        (StoryKind::Comments, _) => (3, 0),
    });
}

/// is_separator_note reports whether n is a note of the footnotes or the
/// endnotes that holds no content: the separator Word draws above the notes,
/// the one above notes continued from another page, and the notice that they
/// continue.
pub fn is_separator_note(n: Node) -> bool {
    const SEPARATORS: [&str; 3] = ["separator", "continuationSeparator", "continuationNotice"];
    is_any_w(n, &["footnote", "endnote"])
        && attr(n, "type").is_some_and(|t| SEPARATORS.contains(&&*t))
}

/// StoryPart is a part holding one of the main document's other stories: a
/// header, a footer, the footnotes, the endnotes or the comments.
#[derive(Copy, Clone, Debug)]
pub struct StoryPart<'a> {
    pub name: &'a str,
    pub root: Node,
    pub kind: StoryKind,
}

/// StoryParaID is the resolved identity of a paragraph of another story.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoryParaID {
    pub node: Node,
    /// the paragraph's part, as an index of the parts resolved
    pub part: usize,
    /// ID is the address: the stored w14:paraId in upper case, with "~n" for
    /// the n-th paragraph sharing it, those of the main document counted
    /// first, or a derived id.
    pub id: String,
    /// Repaired: the paragraph stores no w14:paraId; a save writes id.
    pub repaired: bool,
    /// Unstable: its stored w14:paraId is not eight hexadecimal digits, so
    /// id is derived and never written.
    pub unstable: bool,
}

/// resolve_story_ids resolves the address of every paragraph of parts, the
/// main document's other stories in the order their paragraphs are counted
/// (order_stories), without changing them; body holds the main document's addresses and source
/// is the hash of the input package.
///
/// As in the main document (resolve_paragraph_ids), a stored w14:paraId of
/// eight hexadecimal digits is the address, with "~n" for the n-th paragraph
/// of the document that stores it, and another paragraph gets an id
/// derived from the input hash, its part's name and its place among all the
/// paragraphs of the part, never one a stored id or a body address holds.
///
/// These have no address, and a save leaves them as they are:
/// - one in the stored copy of a text box (TextBoxes), whose stored id
///   counts all the same;
/// - one of a separator note (is_separator_note), which is not content;
/// - one of the comments part without a stored id: a comment is addressed
///   as a whole.
pub fn resolve_story_ids(
    parts: &[StoryPart<'_>],
    body: &HashMap<Node, ParaID>,
    source: [u8; 32],
) -> Vec<StoryParaID> {
    let mut ids = new_para_id_allocator();
    // How many paragraphs share each id so far.
    let mut seen: HashMap<String, i64> = HashMap::with_capacity(body.len());
    for ParaID { id, .. } in body.values() {
        ids.occupied.extend(para_id_value(id));
        let (base, n) = id.split_once('~').unwrap_or((id, "1"));
        let last = seen.entry(base.to_string()).or_default();
        *last = parse_i64(n).unwrap_or(1).max(*last);
    }
    let mut out = Vec::new();
    let mut derived = Vec::new(); // the entry and the place of each
    for (part, p) in parts.iter().enumerate() {
        let boxes = find_text_boxes(p.root);
        let mut copied = HashSet::new(); // what the stored copies hold
        let comments = p.kind == StoryKind::Comments;
        let mut place = 0;
        p.root.walk(&mut |node| {
            if is_separator_note(node) {
                node.walk(&mut |n| {
                    let stored = is_w(n, "p").then(|| attr(n, "paraId")).flatten();
                    ids.occupied.extend(stored.and_then(|v| para_id_value(&v)));
                    true
                });
                return false;
            }
            if boxes.is_copy(node) || node.parent().is_some_and(|p| copied.contains(&p)) {
                copied.insert(node);
            }
            if !is_w(node, "p") {
                return true;
            }
            place += 1;
            let shown = !copied.contains(&node);
            let v = attr(node, "paraId");
            let mut entry = StoryParaID {
                node,
                part,
                id: String::new(),
                repaired: v.is_none(),
                unstable: false,
            };
            match v.filter(|v| comments || is_stored_para_id(v)) {
                Some(v) => {
                    entry.id = gostd::strings::to_upper(&v);
                    if let Some(v) = para_id_value(&entry.id) {
                        ids.reserve(v);
                    }
                    let k = seen.entry(entry.id.clone()).or_default();
                    *k += 1;
                    if *k > 1 {
                        entry.id += &format!("~{k}");
                    }
                    if shown {
                        out.push(entry);
                    }
                }
                None if shown && !comments => {
                    entry.unstable = !entry.repaired;
                    derived.push((out.len(), place));
                    out.push(entry);
                }
                None => {}
            }
            true
        });
    }
    for (i, place) in derived {
        let name = parts[out[i].part].name;
        let name = name.strip_prefix('/').unwrap_or(name);
        let seed = paragraph_id_seed(source, name, &format!("story/{place}"));
        // Only a document of 2^31 paragraphs leaves no id.
        out[i].id = ids.allocate(&seed).map(format_para_id).unwrap_or_default();
    }
    out.retain(|p| !p.id.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// part parses a story part with content.
    fn part(content: &str) -> std::rc::Rc<XML> {
        let ns = format!(r#"xmlns:w="{NSW}" xmlns:w14="{NSW14}" xmlns:mc="{NSMC}""#);
        parse_xml(format!("<w:hdr {ns}>{content}</w:hdr>").as_bytes()).unwrap()
    }

    /// resolved resolves the parts "word/0.xml", "word/1.xml" and so on, the
    /// last of them the comments.
    fn resolved(parts: &[std::rc::Rc<XML>], body: &[(&str, Node)]) -> Vec<StoryParaID> {
        let names: Vec<String> = (0..parts.len()).map(|i| format!("word/{i}.xml")).collect();
        let list: Vec<StoryPart<'_>> = parts
            .iter()
            .zip(&names)
            .enumerate()
            .map(|(i, (x, name))| StoryPart {
                name,
                root: x.root().unwrap(),
                kind: if i + 1 == parts.len() {
                    StoryKind::Comments
                } else {
                    StoryKind::Notes
                },
            })
            .collect();
        let id = |id: &str| ParaID {
            id: id.into(),
            ord: 1,
        };
        let body = body.iter().map(|&(v, n)| (n, id(v))).collect();
        resolve_story_ids(&list, &body, [0; 32])
    }

    /// derived is the id of paragraph place of part i at probe.
    fn derived(i: usize, place: i64, probe: u64) -> String {
        let seed = paragraph_id_seed([0; 32], &format!("word/{i}.xml"), &format!("story/{place}"));
        format_para_id(para_id_candidate(&seed, probe))
    }

    #[test]
    fn stored_and_derived() {
        let parts = [
            part(r#"<w:p w14:paraId="0000000a"/><w:p/><w:p w14:paraId="xyz"/>"#),
            part(r#"<w:p/><w:p w14:paraId="0000000A"/><w:p w14:paraId="0000000B"/>"#),
            part(r#"<w:p/><w:p w14:paraId="0000000A"/>"#),
        ];
        // Two body paragraphs share an id the second part has too.
        let nodes = parts[0].all_paragraphs();
        let got = resolved(&parts, &[("0000000B~2", nodes[1]), ("0000000B", nodes[0])]);
        let got: Vec<_> = got
            .iter()
            .map(|p| (p.part, p.id.clone(), p.repaired, p.unstable))
            .collect();
        assert_eq!(
            got,
            [
                (0, "0000000A".to_string(), false, false),
                (0, derived(0, 2, 0), true, false),
                (0, derived(0, 3, 0), false, true),
                (1, derived(1, 1, 0), true, false),
                (1, "0000000A~2".to_string(), false, false),
                (1, "0000000B~3".to_string(), false, false),
                (2, "0000000A~3".to_string(), false, false),
            ]
        );
    }

    /// A derived id gives way to one stored anywhere, also later, and to
    /// one a body paragraph has.
    #[test]
    fn a_derived_id_is_free() {
        let (a, b) = (derived(0, 1, 0), derived(0, 2, 0));
        let parts = [
            part("<w:p/><w:p/>"),
            part(&format!(r#"<w:p w14:paraId="{a}"/>"#)),
            part(""),
        ];
        let got = resolved(&parts, &[(&b, parts[0].root().unwrap())]);
        assert_eq!(got[0].id, derived(0, 1, 1));
        assert_eq!(got[1].id, derived(0, 2, 1));
        assert_eq!(got[2].id, a);
    }

    /// The stored copy of a text box counts and has no address.
    #[test]
    fn box_copies() {
        let boxed = |p: &str| format!("<w:pict><w:txbxContent>{p}</w:txbxContent></w:pict>");
        let parts = [
            part(&format!(
                "<w:p><w:r><mc:AlternateContent><mc:Choice Requires=\"wps\">{0}</mc:Choice><mc:Fallback>{0}</mc:Fallback></mc:AlternateContent></w:r></w:p><w:p/>",
                boxed("<w:p/>")
            )),
            part(""),
        ];
        let ids: Vec<String> = resolved(&parts, &[]).into_iter().map(|p| p.id).collect();
        assert_eq!(ids, [derived(0, 1, 0), derived(0, 2, 0), derived(0, 4, 0)]);
    }

    /// A separator note's paragraphs have no address, and count for none.
    #[test]
    fn separator_notes() {
        let note = |kind: &str| {
            format!(
                r#"<w:footnote w:type="{kind}"><w:p w14:paraId="0000000A"/><w:p/></w:footnote>"#
            )
        };
        let content = ["separator", "continuationSeparator", "continuationNotice"].map(note);
        let own = r#"<w:footnote><w:p w14:paraId="0000000A"/><w:p/></w:footnote>"#;
        let parts = [part(&(content.concat() + own)), part("")];
        let ids: Vec<String> = resolved(&parts, &[]).into_iter().map(|p| p.id).collect();
        assert_eq!(ids, ["0000000A".to_string(), derived(0, 2, 0)]);
    }

    /// The headers and footers come as the sections name them.
    #[test]
    fn order() {
        let r = |tag: &str, type_: &str, id: &str| {
            format!(r#"<w:{tag}Reference w:type="{type_}" r:id="{id}"/>"#)
        };
        let x = parse_xml(
            format!(
                r#"<w:document xmlns:w="{NSW}" xmlns:r="r"><w:body><w:p><w:pPr><w:sectPr>{}{}{}</w:sectPr></w:pPr></w:p><w:sectPr>{}{}</w:sectPr></w:body></w:document>"#,
                r("footer", "default", "f"),
                r("header", "first", "h2"),
                r("header", "default", "h3"),
                r("header", "default", "h1"),
                r("header", "first", "h3"),
            )
            .as_bytes(),
        )
        .unwrap();
        let mut parts: Vec<(String, StoryKind)> = ["h0", "h1", "h2", "h3", "f"]
            .map(|n| (n.to_string(), StoryKind::Chrome))
            .to_vec();
        parts.push(("n".into(), StoryKind::Notes));
        parts.push(("c".into(), StoryKind::Comments));
        order_stories(&x, &mut parts, &|id| Some(id.to_string()));
        let names: Vec<&str> = parts.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(names, ["h3", "h2", "f", "h1", "n", "h0", "c"]);
    }
}
