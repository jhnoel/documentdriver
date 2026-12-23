use crate::*;
use docx_view::Rendered;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// paragraphs are a document's addressed paragraphs by address, in
/// order, each as the hash of what read shows of it (paragraphRead): what
/// a comparison needs, not a copy of the document's text. stories are,
/// by section number (data-section, read's sections index), the hash of
/// what read shows of the section's headers and footers outside their
/// addressed paragraphs (shownElements).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Paragraphs {
    pub(crate) sums: HashMap<String, Sum>,
    pub(crate) order: Vec<String>,
    pub(crate) stories: BTreeMap<i64, Sum>,
}

impl Paragraphs {
    /// add appends paragraph p with address id, once.
    fn add(&mut self, shown: &HashMap<String, Sum>, id: &str, p: Node) {
        if !self.sums.contains_key(id) {
            self.sums
                .insert(id.to_string(), paragraph_read(shown, id, p));
            self.order.push(id.to_string());
        }
    }
}

/// agent_options are the options read renders a document with, from opt:
/// with the section inventory, and math.OMMLToLaTeX when opt has no
/// equation converter.
pub(crate) fn agent_options(opt: &docx_view::Options) -> docx_view::Options {
    let mut opt = opt.clone();
    if opt.equation.is_none() {
        opt.equation = Some(Rc::new(|n: Node| docx_math::omml_to_la_te_x(n)));
    }
    opt.section_inventory = true; // as read renders it
    opt
}

/// paragraphsByID lists the main document's paragraphs by address, then
/// those of its headers, footers and notes that have one
/// (view.StoryParagraphs; a comment's paragraphs are its thread's, which
/// the result reports as a comment unit), each with the hash of its read
/// (paragraphRead). opt is the render's (its equation converter;
/// math.OMMLToLaTeX when it has none). It returns the whole-document
/// render too, for the changed paragraphs' markup
/// (view.AffectedMarkupOf).
pub(crate) fn paragraphs_by_id(
    d: &Rc<docx_model::Document>,
    opt: &docx_view::Options,
) -> gostd::Result<(Paragraphs, Rc<Rendered>)> {
    let mut opt = agent_options(opt);
    opt.stories_once = true; // shownElements reads the others from it
    let r = docx_view::render_agent(d, docx_view::View::Markup, &opt)?;
    let (shown, stories) = shown_elements(&r.html);
    let index = d.para_ids();
    let mut out = Paragraphs {
        stories,
        ..Default::default()
    };
    for p in d.xml.shown_paragraphs() {
        if let Some(id) = index.ids.get(&p) {
            out.add(&shown, &id.id, p);
        }
    }
    for p in docx_view::story_paragraphs(d) {
        if !p.comment {
            out.add(&shown, &p.id, p.node);
        }
    }
    Ok((out, r))
}

/// paragraphRead is the hash of what read shows of the paragraph p with
/// address id (rulings R1, R3): for a paragraph the markup shows, its
/// hash in shown (shownElements); for one it does not (in a cell another
/// covers), that of its bytes, since nothing else can tell a change of it. The two
/// forms never hash alike.
pub(crate) fn paragraph_read(shown: &HashMap<String, Sum>, id: &str, p: Node) -> Sum {
    if let Some(sum) = shown.get(id) {
        return *sum;
    }
    let mut h = ReadHash::new();
    h.write(b"hidden\0");
    write_paragraph_bytes(&mut h, p);
    h.sum()
}

/// is_tag reports whether n is an element tag.
fn is_tag(n: &htmlx::Node, tag: &str) -> bool {
    n.tag == tag
}

/// elements returns n's child elements, last first: the order to push them
/// on a stack that is read in markup order.
fn elements(n: &htmlx::Node) -> Vec<Rc<htmlx::Node>> {
    n.kids
        .iter()
        .rev()
        .filter(|k| !k.tag.is_empty())
        .cloned()
        .collect()
}

/// cut is the bytes of html from offset start to offset end.
fn cut(html: &str, start: i64, end: i64) -> &[u8] {
    html.as_bytes()
        .get(start as usize..end as usize)
        .unwrap_or_default()
}

/// shownElements returns, for each paragraph of the agent markup html, by
/// address, the hash of what read shows of it, and for each section (by
/// its data-section number) that shows a header or footer, the hash of
/// what read shows of those stories outside their addressed paragraphs.
/// A paragraph's read is its element as written, after the start tags of
/// the list item it is the first child element of and of that item's
/// list (a list item's label and list are what read shows of its
/// paragraph outside its own element), then the read of each note it
/// references outside the note's addressed paragraphs (noteReads): a
/// change in content with no address of its own is listed under the
/// nearest address read shows it under (ruling B38), so a note paragraph
/// with no stored id is judged with the paragraph holding its reference,
/// and a header or footer paragraph with none with its section; the text
/// boxes that follow a note, header or footer count as part of it. The
/// markup is parsed once by the shared HTML front end (htmlx, Aside for
/// the notes), and each piece is the markup between a node's Start and
/// its End or Off, so the tree needs no text nodes. A repeated address
/// keeps its first element. What read shows of a header or footer is its
/// tag, its data-kind and the hash of what is in it and its text boxes,
/// which an element standing for one already shown (view.SameStory) takes
/// from that one. Markup the front end refuses, or a paragraph no end tag
/// of its own closed, gives no entry, so it is judged by its bytes.
pub(crate) fn shown_elements(html: &str) -> (HashMap<String, Sum>, BTreeMap<i64, Sum>) {
    struct Frame {
        n: Rc<htmlx::Node>,
        parent: Option<Rc<htmlx::Node>>,
        grand: Option<Rc<htmlx::Node>>,
    }
    let mut out = HashMap::new();
    let html = &htmlx::normalize_newlines(html); // the string the offsets index
    let Ok(root) = htmlx::parse_html(
        html,
        &htmlx::Options {
            aside: true,
            skip_text: true,
            ..Default::default()
        },
    ) else {
        return (out, BTreeMap::new());
    };
    let notes = note_reads(html, &root);
    let mut buf = Vec::new(); // reused: one paragraph's read at a time
    // By section, the tag and kind of each header or footer it shows, with
    // its story's index in inside.
    let mut used: BTreeMap<i64, Vec<(String, Option<usize>)>> = BTreeMap::new();
    let mut inside: Vec<Sum> = Vec::new(); // by the header's or footer's number less one
    let mut section = 0;
    let mut stack = vec![Frame {
        n: root,
        parent: None,
        grand: None,
    }];
    while let Some(Frame { n, parent, grand }) = stack.pop() {
        if is_tag(&n, "section") {
            section = n
                .attr("data-section")
                .and_then(|v| gostd::strconv::atoi(v).ok())
                .unwrap_or(0);
        }
        if (is_tag(&n, "header") || is_tag(&n, "footer")) && section > 0 {
            let at = match n.attr(docx_view::SAME_STORY) {
                None => {
                    inside.push(read_sum(&unaddressed_read(html, &n, Some(&notes))));
                    Some(inside.len() - 1)
                }
                Some(same) => gostd::strconv::atoi(same)
                    .ok()
                    .and_then(|i| (i as usize).checked_sub(1)),
            };
            let kind = n.attr("data-kind").unwrap_or_default();
            let head = format!("{}\0{kind}\0", n.tag);
            used.entry(section).or_default().push((head, at));
        }
        if is_tag(&n, "aside")
            && parent.as_ref().is_some_and(|p| is_tag(p, "section"))
            && let Some(last) = inside.last_mut()
        {
            // A text box of the header or footer before it.
            let mut read = Vec::new();
            add_sum(&mut read, *last);
            read.extend(unaddressed_read(html, &n, None));
            *last = read_sum(&read);
        }
        if is_paragraph_tag(&n.tag)
            && let Some(id) = n.attr("id")
        {
            let (start, end) = (n.start, n.end);
            if !out.contains_key(id) && start >= 0 && end >= 0 {
                buf.clear();
                buf.extend_from_slice(b"shown\0");
                if let (Some(li), Some(list)) = (&parent, &grand)
                    && is_tag(li, "li")
                    && first_element(li).is_some_and(|e| Rc::ptr_eq(&e, &n))
                    && list.start >= 0
                    && li.start >= 0
                {
                    buf.extend_from_slice(cut(html, list.start, list.off));
                    buf.extend_from_slice(cut(html, li.start, li.off));
                }
                buf.extend_from_slice(cut(html, start, end));
                append_note_reads(&mut buf, &n, &notes, false);
                out.insert(id.to_string(), read_sum(&buf));
            }
            continue; // a paragraph holds no paragraph
        }
        stack.extend(elements(&n).into_iter().map(|k| Frame {
            n: k,
            parent: Some(n.clone()),
            grand: parent.clone(),
        }));
    }
    (
        out,
        used.into_iter()
            .map(|(n, uses)| {
                let mut read = Vec::new();
                for (head, at) in uses {
                    read.extend_from_slice(head.as_bytes());
                    if let Some(sum) = at.and_then(|at| inside.get(at)) {
                        add_sum(&mut read, *sum);
                    }
                }
                (n, read_sum(&read))
            })
            .collect(),
    )
}

/// Appends the hash sum to read.
fn add_sum(read: &mut Vec<u8>, sum: Sum) {
    for half in sum {
        read.extend_from_slice(&half.to_ne_bytes());
    }
}

/// noteReads returns, by note (noteKey), what read shows of each note
/// body of the markup html (a div with data-note-body and data-note-id
/// in an aside) and of the text boxes after it (asides with data-box)
/// outside their addressed paragraphs (unaddressedRead, without the
/// notes' own references). A body no end tag of its own
/// closed is read as unknown, so any change of it is one.
pub(crate) fn note_reads(html: &str, root: &Rc<htmlx::Node>) -> HashMap<String, Vec<u8>> {
    let mut out: HashMap<String, Vec<u8>> = HashMap::new();
    let mut last = None; // the note whose text boxes may follow
    let mut stack = vec![root.clone()];
    while let Some(n) = stack.pop() {
        if is_tag(&n, "div")
            && let (Some(kind), Some(id)) = (n.attr("data-note-body"), n.attr("data-note-id"))
        {
            let key = note_key(kind, id);
            out.entry(key.clone())
                .or_insert_with(|| unaddressed_read(html, &n, None));
            last = Some(key);
            continue;
        }
        if is_tag(&n, "aside")
            && n.attr("data-box").is_some()
            && let Some(note) = last.as_ref().and_then(|key| out.get_mut(key))
        {
            note.extend(unaddressed_read(html, &n, None));
            continue;
        }
        stack.extend(elements(&n));
    }
    out
}

/// noteKey is a note's key in noteReads: its kind and id.
pub(crate) fn note_key(kind: &str, id: &str) -> String {
    format!("{kind}\0{id}")
}

/// unaddressedRead is what read shows of element n of html outside its
/// addressed paragraphs: its markup, a header's or footer's without its
/// start tag, with each paragraph that has an id
/// replaced by that id (the paragraph is judged under its own address),
/// then the reads in notes of the notes referenced outside those
/// paragraphs (appendNoteReads; none when notes is nil). An element
/// without both offsets is read as unknown.
pub(crate) fn unaddressed_read(
    html: &str,
    n: &Rc<htmlx::Node>,
    notes: Option<&HashMap<String, Vec<u8>>>,
) -> Vec<u8> {
    if n.start < 0 || n.end < 0 {
        return b"unknown\0".to_vec();
    }
    let mut buf = b"story\0".to_vec();
    let mut from = if is_tag(n, "header") || is_tag(n, "footer") {
        n.off
    } else {
        n.start
    };
    let mut stack = vec![n.clone()];
    while let Some(e) = stack.pop() {
        if !Rc::ptr_eq(&e, n)
            && is_paragraph_tag(&e.tag)
            && let Some(id) = e.attr("id")
            && e.start >= from
            && e.end >= e.start
        {
            buf.extend_from_slice(cut(html, from, e.start));
            buf.extend_from_slice(format!("\0p {id}\0").as_bytes());
            from = e.end;
            continue;
        }
        stack.extend(elements(&e));
    }
    buf.extend_from_slice(cut(html, from, n.end));
    if let Some(notes) = notes {
        append_note_reads(&mut buf, n, notes, true);
    }
    buf
}

/// appendNoteReads appends to buf, for each note reference (a sup with
/// data-note and data-note-id) inside element n, in markup order, the
/// note's read in notes ("" for a note read shows no body of). With
/// skipAddressed, references inside a paragraph of n that has an id are
/// left out: they are that paragraph's.
pub(crate) fn append_note_reads(
    buf: &mut Vec<u8>,
    n: &Rc<htmlx::Node>,
    notes: &HashMap<String, Vec<u8>>,
    skip_addressed: bool,
) {
    let mut stack = vec![n.clone()];
    while let Some(e) = stack.pop() {
        if skip_addressed
            && !Rc::ptr_eq(&e, n)
            && is_paragraph_tag(&e.tag)
            && e.attr("id").is_some()
        {
            continue;
        }
        if is_tag(&e, "sup")
            && let (Some(kind), Some(id)) = (e.attr("data-note"), e.attr("data-note-id"))
        {
            let key = note_key(kind, id);
            buf.extend_from_slice(format!("\0note {key}\0").as_bytes());
            buf.extend_from_slice(notes.get(&key).map_or(&[], Vec::as_slice));
        }
        stack.extend(elements(&e));
    }
}

/// isParagraphTag reports whether tag is one the renderer writes a
/// paragraph as: p, or h1 to h6.
pub(crate) fn is_paragraph_tag(tag: &str) -> bool {
    matches!(tag.as_bytes(), b"p" | [b'h', b'1'..=b'6'])
}

/// firstElement returns n's first child element, or nil.
pub(crate) fn first_element(n: &htmlx::Node) -> Option<Rc<htmlx::Node>> {
    n.kids.iter().find(|k| !k.tag.is_empty()).cloned()
}

/// writeParagraphBytes writes paragraph p's bytes to h with the stored
/// paraId of every paragraph in them (p's own, and those of a text box
/// inside it) left out: storing an id a paragraph was already addressed
/// by (the repair every save writes, docs/contract.md section 6) does not
/// change it. The address keys the comparison, so a paragraph whose id
/// changed is still another paragraph.
pub(crate) fn write_paragraph_bytes(h: &mut ReadHash, p: Node) {
    write_xml_text(h, &String::from_utf8_lossy(&p.bytes()), &mut |_| {});
}

/// writeXMLText writes the XML text src to h as writeParagraphBytes
/// writes a paragraph (every stored paraId of a paragraph left out), and
/// calls element with the local name of each element tag.
pub(crate) fn write_xml_text(h: &mut ReadHash, src: &str, element: &mut dyn FnMut(&str)) {
    let (mut from, mut i) = (0, 0);
    while i < src.len() as i64 {
        // The tree wrote it, so it lexes; else the rest is written as is.
        let Ok(t) = ooxml_xmlscan::next(src, i) else {
            break;
        };
        if t.is_element() {
            let local = t.local(src);
            element(local);
            if local == "p" {
                for a in ooxml_xmlscan::attrs(src, t) {
                    if a.name(src)
                        .split_once(':')
                        .is_some_and(|(prefix, local)| local == "paraId" && prefix != "xmlns")
                    {
                        h.write(cut(src, from, a.start));
                        from = a.end();
                    }
                }
            }
        }
        i = t.end;
    }
    h.write(cut(src, from, src.len() as i64));
}

/// paragraphChanges compares the paragraphs by address (rulings R1, R3):
/// new ones and those whose read differs, and those that went.
pub(crate) fn paragraph_changes(
    before: &Paragraphs,
    after: &Paragraphs,
) -> (Vec<String>, Vec<String>) {
    let changed = after
        .order
        .iter()
        .filter(|id| before.sums.get(*id) != after.sums.get(*id));
    let deleted = before
        .order
        .iter()
        .filter(|id| !after.sums.contains_key(*id));
    (changed.cloned().collect(), deleted.cloned().collect())
}

/// Compare compares two documents' paragraphs by address, as an edit
/// result's changed and deleted lists do (paragraphsByID with read's
/// default render).
pub fn compare(
    before: &Rc<docx_model::Document>,
    after: &Rc<docx_model::Document>,
) -> gostd::Result<Compared> {
    let (b, _) = paragraphs_by_id(before, &Default::default())?;
    let (a, _) = paragraphs_by_id(after, &Default::default())?;
    let (changed, gone) = paragraph_changes(&b, &a);
    Ok(Compared {
        changed,
        gone,
        stories: [b.stories, a.stories],
    })
}

/// Compared is what compare found: changed are the paragraphs of the second
/// document that are new or whose read differs, gone those of the first that
/// the second lacks.
pub struct Compared {
    pub changed: Vec<String>,
    pub gone: Vec<String>,
    stories: [BTreeMap<i64, Sum>; 2],
}

impl Compared {
    /// same_section reports whether section entry old of the first document
    /// and now of the second show their headers and footers alike outside
    /// their addressed paragraphs, for Changes.
    pub fn same_section(&self, old: &docx_read::Object, now: &docx_read::Object) -> bool {
        let [before, after] = &self.stories;
        same_stories([before, after], old, now)
    }
}

/// ParagraphCount is the number of paragraphs Compare and an edit result
/// compare in d: its addressed paragraphs and those of its headers,
/// footers and notes, each address once, without rendering.
pub fn paragraph_count(d: &Rc<docx_model::Document>) -> i64 {
    let index = d.para_ids();
    let mut seen: HashSet<String> = d
        .xml
        .shown_paragraphs()
        .iter()
        .filter_map(|p| index.ids.get(p))
        .map(|id| id.id.clone())
        .collect();
    seen.extend(
        docx_view::story_paragraphs(d)
            .into_iter()
            .filter(|p| !p.comment)
            .map(|p| p.id),
    );
    seen.len() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// read is the hash of what read shows of paragraph id of html.
    fn read(html: &str, id: &str) -> Option<Sum> {
        shown_elements(html).0.get(id).copied()
    }

    #[test]
    fn paragraph_tags() {
        for (tag, want) in [
            ("p", true),
            ("h1", true),
            ("h6", true),
            ("h0", false),
            ("h7", false),
            ("hr", false),
            ("h10", false),
            ("", false),
            ("pre", false),
        ] {
            assert_eq!(is_paragraph_tag(tag), want, "{tag}");
        }
    }

    #[test]
    fn a_stored_para_id_is_left_out() {
        let sum = |src: &str| {
            let mut h = ReadHash::new();
            write_xml_text(&mut h, src, &mut |_| {});
            h.sum()
        };
        assert_eq!(
            sum(r#"<w:p w14:paraId="0A1B2C3D"><w:r/></w:p>"#),
            sum("<w:p><w:r/></w:p>")
        );
        assert_ne!(sum(r#"<w:p paraId="0A1B2C3D"/>"#), sum("<w:p/>"));
        assert_ne!(sum(r#"<w:tr w14:paraId="0A1B2C3D"/>"#), sum("<w:tr/>"));
        assert_ne!(sum(r#"<w:p xmlns:paraId="x"/>"#), sum("<w:p/>"));
    }

    #[test]
    fn a_list_items_label_is_its_first_paragraphs() {
        let list = |marker: &str| {
            format!(r#"<ol><li data-marker="{marker}"><p id="A">a</p><p id="B">b</p></li></ol>"#)
        };
        assert_ne!(read(&list("1."), "A"), read(&list("2."), "A"));
        assert_eq!(read(&list("1."), "B"), read(&list("2."), "B"));
    }

    #[test]
    fn a_notes_unaddressed_content_is_its_references() {
        let doc = |note: &str| {
            format!(
                r#"<p id="A">a<sup data-note="footnote" data-note-id="1">1</sup></p><aside><div data-note-body="footnote" data-note-id="1"><p id="N">n</p>{note}</div></aside>"#
            )
        };
        assert!(read(&doc(""), "A").is_some());
        assert_ne!(read(&doc("<p>x</p>"), "A"), read(&doc("<p>y</p>"), "A"));
        assert_eq!(read(&doc("<p>x</p>"), "N"), read(&doc("<p>y</p>"), "N"));
    }

    #[test]
    fn a_headers_unaddressed_content_is_its_sections() {
        let doc = |id: &str, text: &str| {
            format!(
                r#"<section data-section="2"><header><p{id}>{text}</p></header><p id="A">a</p></section>"#
            )
        };
        let stories = |html: String| shown_elements(&html).1;
        assert_eq!(stories(doc("", "x")).keys().collect::<Vec<_>>(), [&2]);
        assert_ne!(stories(doc("", "x")), stories(doc("", "y")));
        assert_eq!(
            stories(doc(r#" id="H""#, "x")),
            stories(doc(r#" id="H""#, "y"))
        );
    }
}
