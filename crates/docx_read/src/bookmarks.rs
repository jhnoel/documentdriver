use crate::*;
use docx_model::{Shown, View};
use gostd::json::Value;
use ooxml_tree::Node;

/// storyRelationships are the relationship types (by their last path
/// segment) of the stories besides the body, in listing order.
pub(crate) static STORY_RELATIONSHIPS: &[&str] =
    &["header", "footer", "footnotes", "endnotes", "comments"];

/// bookmarkTextLimit caps the characters of bookmarked text listed.
pub(crate) const BOOKMARK_TEXT_LIMIT: usize = 200;

/// storyParts returns the other story parts the main document relates to,
/// in relationship-type order, then relationship order: headers, footers,
/// footnotes, endnotes and comments. Targets are joined to the document's
/// directory as written.
pub(crate) fn story_parts(pkg: &docx_model::Package) -> Vec<String> {
    let main = pkg.document_part_name();
    let Some(root) = pkg
        .part(&docx_model::rels_part_for(&main))
        .and_then(|x| x.root())
    else {
        return Vec::new();
    };
    let mut parts: Vec<String> = Vec::new();
    for kind in STORY_RELATIONSHIPS {
        for rel in root.children_seq() {
            if !docx_model::is_local(rel, "Relationship")
                || docx_model::attr_or(rel, "TargetMode") == "External"
            {
                continue;
            }
            let Some(t) = docx_model::attr(rel, "Type") else {
                continue;
            };
            if t.rsplit('/').next() != Some(*kind) {
                continue;
            }
            let Some(target) = docx_model::attr(rel, "Target") else {
                continue;
            };
            // Resolved like every other target ("." and ".." segments);
            // docxdriver joins it to the directory as written, so a target
            // such as "./header1.xml" names no part there.
            let part = docx_model::resolve_rel_target(&main, &target);
            if pkg.has(&part) && !parts.contains(&part) {
                parts.push(part);
            }
        }
    }
    parts
}

/// bookmarkEntry is one listed bookmark: its name, id, part, start and end
/// paragraph ids and text so far.
#[derive(Clone, Debug, Default)]
pub(crate) struct BookmarkEntry {
    pub(crate) name: String,
    pub(crate) id: String,
    pub(crate) part: String,
    pub(crate) start: Option<String>,
    pub(crate) end: Option<String>,
    pub(crate) start_pending: bool,
    pub(crate) text: String,
    pub(crate) chars: usize,
    pub(crate) truncated: bool,
}

impl BookmarkEntry {
    /// push appends s to the entry text until the character limit.
    pub(crate) fn push(&mut self, s: &str) {
        for r in s.chars() {
            if self.chars >= BOOKMARK_TEXT_LIMIT {
                self.truncated = true;
                return;
            }
            self.text.push(r);
            self.chars += 1;
        }
    }
}

/// bookmarkWalk collects one story's bookmarks: its entries, the indexes of
/// the open ones, and the id of the last paragraph walked.
pub(crate) struct BookmarkWalk<'a> {
    pub(crate) part: &'a str,
    pub(crate) para_id: &'a dyn Fn(Node) -> Option<String>,
    pub(crate) entries: Vec<BookmarkEntry>,
    pub(crate) open: Vec<usize>,
    pub(crate) last_para: Option<String>,
}

impl BookmarkWalk<'_> {
    /// node walks children of n; para is the enclosing paragraph's id when
    /// inside one (inPara). Inside a paragraph the text of each element is
    /// the one the paragraph's final view shows (model.ShownAs, as
    /// model.ParagraphText counts it: B89), inRun saying whether n is a run
    /// and inDel whether it is inside a deletion. It recurses only over a tree
    /// the tokenizer built.
    pub(crate) fn node(
        &mut self,
        n: Node,
        para: Option<&str>,
        in_para: bool,
        in_run: bool,
        in_del: bool,
    ) {
        for c in n.children_seq() {
            if !docx_model::is_element(c) {
                continue;
            }
            if docx_model::is_w(c, "p") {
                let id = (self.para_id)(c);
                for &i in &self.open {
                    let e = &mut self.entries[i];
                    if e.start_pending {
                        e.start = id.clone();
                        e.start_pending = false;
                    } else if !e.text.is_empty() && !e.text.ends_with('\n') {
                        e.push("\n");
                    }
                }
                self.node(c, id.as_deref(), true, false, false);
                self.last_para = id;
                continue;
            }
            if docx_model::is_w(c, "bookmarkStart") {
                self.open.push(self.entries.len());
                self.entries.push(BookmarkEntry {
                    name: docx_model::attr_or(c, "name").into_owned(),
                    id: docx_model::attr_or(c, "id").into_owned(),
                    part: self.part.to_string(),
                    start_pending: !in_para,
                    start: if in_para {
                        para.map(str::to_string)
                    } else {
                        None
                    },
                    ..Default::default()
                });
                continue;
            }
            if docx_model::is_w(c, "bookmarkEnd") {
                let id = docx_model::attr_or(c, "id");
                if let Some(pos) = self.open.iter().position(|&i| self.entries[i].id == id) {
                    let i = self.open.remove(pos);
                    let e = &mut self.entries[i];
                    e.end = if in_para {
                        para.map(str::to_string)
                    } else {
                        self.last_para.clone()
                    };
                    if e.start_pending {
                        e.start = e.end.clone();
                        e.start_pending = false;
                    }
                }
                continue;
            }
            let alternate = docx_model::is_local(c, "AlternateContent");
            if !in_para {
                if alternate {
                    if let Some(b) = docx_model::alternate_content_branch(c) {
                        self.node(b, para, false, false, false);
                    }
                    continue;
                }
                self.node(c, para, false, false, false);
                continue;
            }
            match docx_model::shown_as(c, in_run) {
                s @ (Shown::ShownText | Shown::ShownChar | Shown::ShownObject) => {
                    if !self.open.is_empty() && s.in_view(View::Current, false, in_del) {
                        let text = s.text(c);
                        for &i in &self.open {
                            self.entries[i].push(&text);
                        }
                    }
                }
                Shown::ShownRun => {
                    self.node(c, para, true, true, in_del);
                    continue;
                }
                Shown::ShownContent => {
                    self.node(c, para, true, false, in_del || docx_model::is_rev_del(c));
                    continue;
                }
                Shown::ShownBranch => {
                    if let Some(b) = docx_model::alternate_content_branch(c) {
                        self.node(b, para, true, false, in_del);
                    }
                    continue;
                }
                Shown::ShownNot | Shown::ShownStray | Shown::ShownDeleted => {}
            }
            // An object, stray content or a marker shows no text of its own
            // here, but a story nested in it (a text box) has paragraphs
            // and bookmarks of its own.
            if alternate {
                // Of alternate content, only the branch read shows.
                if let Some(b) = docx_model::nested_branch(c) {
                    self.node(b, para, true, false, false);
                }
                continue;
            }
            self.node(c, para, true, false, false);
        }
    }
}

/// walkStory returns one story's bookmark entries in document order.
pub(crate) fn walk_story(
    x: &docx_model::XML,
    part: &str,
    para_id: &dyn Fn(Node) -> Option<String>,
) -> Vec<BookmarkEntry> {
    let Some(r) = x.root() else { return Vec::new() };
    let mut w = BookmarkWalk {
        part,
        para_id,
        entries: Vec::new(),
        open: Vec::new(),
        last_para: None,
    };
    w.node(r, None, false, false, false);
    w.entries
}

/// listBookmarks is the bookmarks read kind: every bookmark of every story
/// with its name, w:id, whether it is hidden, its start and end paragraph
/// ids, its current-view text (at most 200 characters, then "…") and part.
/// Body paragraphs have their resolved addresses; other stories' paragraphs
/// their w14:paraId as written, uppercased.
pub(crate) fn list_bookmarks(d: &docx_model::Document) -> Object {
    let main = d.pkg.document_part_name();
    let idx = d.para_ids();
    let mut entries = walk_story(&d.xml, &main, &|n| idx.ids.get(&n).map(|id| id.id.clone()));
    for part in story_parts(&d.pkg) {
        let Some(sx) = d.pkg.part(&part) else {
            continue;
        };
        entries.extend(walk_story(&sx, &part, &|n| {
            docx_model::attr(n, "paraId").map(|v| rust_upper(&v))
        }));
    }
    let entry = |e: BookmarkEntry| {
        let mut text = e.text.trim_end_matches('\n').to_string();
        if e.truncated {
            text.push('…');
        }
        Value::Object(object! {
            "id" => format!("bookmark:{}", e.name), "hidden" => e.name.starts_with('_'), "name" => e.name, "ooxml_id" => e.id,
            "start" => opt_value(e.start), "end" => opt_value(e.end), "text" => text, "part" => docx_model::rooted(&e.part),
        })
    };
    let list: Vec<Value> = entries.into_iter().map(entry).collect();
    object! { "bookmarks" => list }
}

/// rustUpper uppercases s as Rust's str::to_uppercase does for the
/// characters whose uppercase is longer than one character and that a
/// paragraph id could plausibly hold (ß and the Latin ligatures); every
/// other character takes its simple uppercase mapping.
pub(crate) fn rust_upper(s: &str) -> String {
    let mut b = String::with_capacity(s.len());
    for r in s.chars() {
        match r {
            'ß' => b.push_str("SS"),
            'ﬀ' => b.push_str("FF"),
            'ﬁ' => b.push_str("FI"),
            'ﬂ' => b.push_str("FL"),
            'ﬃ' => b.push_str("FFI"),
            'ﬄ' => b.push_str("FFL"),
            'ﬅ' | 'ﬆ' => b.push_str("ST"),
            '\u{149}' => b.push_str("\u{2bc}N"),
            '\u{1f0}' => b.push_str("J\u{30c}"),
            _ => b.push(gostd::unicode::to_upper(r)),
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upper() {
        assert_eq!(rust_upper("aßﬁ0"), "ASSFI0");
    }

    #[test]
    fn text_limit() {
        let mut e = BookmarkEntry::default();
        e.push(&"é".repeat(BOOKMARK_TEXT_LIMIT));
        assert!(!e.truncated);
        e.push("x");
        assert!(e.truncated);
        assert_eq!(e.text.chars().count(), BOOKMARK_TEXT_LIMIT);
    }

    /// Bookmarks across paragraphs, between them, and at a point; deleted
    /// text is left out.
    #[test]
    fn cross_paragraph() {
        let b = testdoc::doc_only(concat!(
            r#"<w:p w14:paraId="11111111"><w:r><w:t xml:space="preserve">one </w:t></w:r><w:bookmarkStart w:id="1" w:name="Span"/><w:r><w:t>two</w:t></w:r><w:del w:id="9" w:author="a"><w:r><w:delText>gone</w:delText></w:r></w:del></w:p>"#,
            r#"<w:bookmarkStart w:id="2" w:name="_Between"/>"#,
            r#"<w:p w14:paraId="22222222"><w:r><w:t>three</w:t></w:r><w:bookmarkEnd w:id="1"/><w:bookmarkStart w:id="3" w:name="Point"/><w:bookmarkEnd w:id="3"/></w:p>"#,
            r#"<w:bookmarkEnd w:id="2"/>"#
        ));
        let d = docx_model::open_document(&b).unwrap();
        let idx = d.para_ids();
        let got = walk_story(&d.xml, "p", &|n| idx.ids.get(&n).map(|id| id.id.clone()));
        let got: Vec<_> = got
            .iter()
            .map(|e| {
                (
                    e.name.as_str(),
                    e.text.as_str(),
                    e.start.as_deref().unwrap(),
                    e.end.as_deref().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("Span", "two\nthree", "11111111", "22222222"),
                ("_Between", "three", "22222222", "22222222"),
                ("Point", "", "22222222", "22222222")
            ]
        );
    }

    /// A bookmark in a text box both branches of an alternate content hold
    /// is listed once: only the effective branch is walked.
    #[test]
    fn alternate_text_box() {
        let boxed = r#"<w:txbxContent><w:p w14:paraId="00000002"><w:bookmarkStart w:id="0" w:name="bm"/><w:r><w:t>inbox</w:t></w:r></w:p><w:bookmarkEnd w:id="0"/></w:txbxContent>"#;
        let b = testdoc::doc_only(&format!(
            r#"<w:p w14:paraId="00000001"><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>{boxed}</w:drawing></mc:Choice><mc:Fallback><w:pict>{boxed}</w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p>"#
        ));
        let r = read(&b, "bookmarks", "", &Options::default()).unwrap();
        let got = encode_result(r.clone(), false).unwrap();
        assert_eq!(
            (
                got.matches(r#""name":"bm""#).count(),
                got.matches("inbox").count()
            ),
            (1, 1),
            "{got}"
        );
        assert!(got.contains(r#""end":"00000001""#), "{got}");
    }
}
