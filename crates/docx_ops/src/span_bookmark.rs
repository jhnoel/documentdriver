use crate::*;
use gostd::fmt::q;
use gostd::strings;
use ooxml_tree::{Kind, Node};
use ooxml_xmlscan::escape_attr;
use std::rc::Rc;

/// knownBookmark is one w:bookmarkStart of some story.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct KnownBookmark {
    pub(crate) name: String,
    pub(crate) id: String,
    pub(crate) part: String,
    pub(crate) start: Node,
}

impl Env {
    /// bookmarks returns every bookmark start of every story: the main
    /// document first, then the other stories (bookmarks.rs all_known).
    pub(crate) fn bookmarks(&self) -> std::result::Result<Vec<KnownBookmark>, gostd::Error> {
        let mut out = Vec::new();
        for part in self.work().story_parts()? {
            let Some(root) = self.work().tree(&part).ok().and_then(|doc| doc.root()) else {
                continue; // an unreadable story holds no bookmark an op can name
            };
            root.walk(&mut |n| {
                if docx_model::is_w(n, "bookmarkStart") {
                    out.push(KnownBookmark {
                        name: docx_model::attr_or(n, "name").into_owned(),
                        id: docx_model::attr_or(n, "id").into_owned(),
                        part: part.clone(),
                        start: n,
                    });
                }
                true
            });
        }
        Ok(out)
    }
}

/// levenshtein is the edit distance between a and b, in characters.
pub(crate) fn levenshtein(a: &str, b: &str) -> i64 {
    let bs: Vec<char> = b.chars().collect();
    let mut row: Vec<i64> = (0..=bs.len() as i64).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i as i64 + 1;
        for (j, &cb) in bs.iter().enumerate() {
            let sub = prev + i64::from(ca != cb);
            prev = row[j + 1];
            row[j + 1] = sub.min(row[j] + 1).min(row[j + 1] + 1);
        }
    }
    row[bs.len()]
}

/// closeNames are up to five names close to want, closest first; hidden
/// names only for a hidden query (bookmarks.rs close_matches).
pub(crate) fn close_names(known: &[KnownBookmark], want: &str) -> Vec<String> {
    let lw = strings::to_lower(want);
    let limit = (want.chars().count() as i64 / 3).max(2);
    let mut scored: Vec<(i64, &str)> = Vec::new();
    for k in known {
        if k.name.starts_with('_') && !want.starts_with('_') {
            continue;
        }
        let l = strings::to_lower(&k.name);
        let d = levenshtein(&lw, &l);
        let related = l.contains(&lw) || lw.contains(&l);
        if d <= limit || (related && !l.is_empty()) {
            scored.push((d, &k.name));
        }
    }
    scored.sort();
    let mut out: Vec<String> = Vec::new();
    for (_, name) in scored {
        if out.len() == 5 {
            break;
        }
        if out.last().is_none_or(|last| last != name) {
            out.push(name.to_string());
        }
    }
    out
}

impl Env {
    /// findBookmark returns the bookmark named name: an exact match first, then
    /// one matching ignoring case (Word treats names case-insensitively),
    /// the main document before the other stories. No bookmark is not_found
    /// at at, with the close names.
    pub(crate) fn find_bookmark(
        &self,
        name: &str,
    ) -> std::result::Result<(KnownBookmark, Vec<KnownBookmark>), gostd::Error> {
        let known = self.bookmarks()?;
        if let Some(k) = known.iter().find(|k| k.name == name) {
            return Ok((k.clone(), known));
        }
        let lower = strings::to_lower(name);
        if let Some(k) = known.iter().find(|k| strings::to_lower(&k.name) == lower) {
            return Ok((k.clone(), known));
        }
        let close = close_names(&known, name);
        let hint = if !close.is_empty() {
            format!(
                "close matches: {}",
                close.iter().map(|n| q(n)).collect::<Vec<_>>().join(", ")
            )
        } else {
            let visible = known.iter().filter(|k| !k.name.starts_with('_')).count();
            format!(
                "the document has {visible} visible bookmark{}",
                if visible != 1 { "s" } else { "" }
            )
        };
        Err(reject(
            "not_found",
            "at",
            format!(
                "no bookmark named {}; {hint} — read kind=\"bookmarks\" lists every bookmark",
                q(name)
            ),
        ))
    }
}

impl KnownBookmark {
    /// starts returns the bookmark's start and its copies: a text box is
    /// stored twice, in the mc:Choice and the mc:Fallback of an
    /// mc:AlternateContent, with its bookmarks, so the starts with this id
    /// and name in the other branches of each mc:AlternateContent around the
    /// start are the same bookmark.
    pub(crate) fn starts(&self) -> Vec<Node> {
        let mut out = vec![self.start];
        let mut branch = self.start;
        while let Some(a) = branch.parent() {
            if docx_model::is_local(a, "AlternateContent") {
                for other in a.elements_seq().filter(|n| *n != branch) {
                    out.extend(docx_model::descendants(other, &mut |n| {
                        docx_model::is_w(n, "bookmarkStart")
                            && docx_model::attr_or(n, "id") == *self.id
                            && docx_model::attr_or(n, "name") == *self.name
                    }));
                }
            }
            branch = a;
        }
        out
    }
}

/// unusedName refuses name when another bookmark than the one whose starts
/// except lists (none: any) uses it, ignoring case (bookmarks.rs
/// ensure_unused).
pub(crate) fn unused_name(
    known: &[KnownBookmark],
    name: &str,
    field: &str,
    except: &[Node],
) -> std::result::Result<(), gostd::Error> {
    let lower = strings::to_lower(name);
    for k in known {
        if strings::to_lower(&k.name) != lower || except.contains(&k.start) {
            continue;
        }
        let part = docx_model::rooted(&k.part);
        let in_part = if part != "/word/document.xml" {
            format!(" in {part}")
        } else {
            String::new()
        };
        return Err(reject(
            "operation_failed",
            field,
            format!(
                "bookmark name {} is already used by bookmark {}{in_part} — names are unique in the document, ignoring case; choose another name, or bookmark.move / bookmark.rename / bookmark.delete the existing one",
                q(name),
                q(&k.name)
            ),
        ));
    }
    Ok(())
}

impl Env {
    /// storyHandle opens a region over the story of part that holds n (the
    /// body, or the part's root).
    pub(crate) fn story_handle(
        &self,
        part: &str,
    ) -> std::result::Result<Rc<ooxml_edit::Handle>, gostd::Error> {
        let x = docx_model::XML {
            doc: self.work().tree(part)?,
        };
        let Some(root) = x.body().or_else(|| x.root()) else {
            return Err(gostd::errors::new("bookmark: the part has no root"));
        };
        Ok(self.story(part, root))
    }
}

/// removeBookmark removes the bookmark's start with its copies (starts) and
/// every end with its id in its part. It refuses at field at
/// a bookmark with a marker outside the content h covers (beside the body,
/// where the format has none).
pub(crate) fn remove_bookmark(
    h: &ooxml_edit::Handle,
    b: &KnownBookmark,
) -> std::result::Result<(), gostd::Error> {
    let mut root = b.start;
    while let Some(parent) = root.parent().filter(|p| p.kind() != Kind::DocumentNode) {
        root = parent;
    }
    let mut marks = docx_model::descendants(root, &mut |n| {
        docx_model::is_w(n, "bookmarkEnd") && docx_model::attr_or(n, "id").into_owned() == b.id
    });
    marks.extend(b.starts());
    for n in marks {
        h.remove_node(n).map_err(|err| {
            if !err.is(&ooxml_edit::err_outside()) {
                return err;
            }
            unreadable(
                "at",
                format!("bookmark {:?} is damaged and cannot be changed", b.name),
                format!("its {} stands outside the document's body", n.name()),
            )
        })?;
    }
    Ok(())
}

/// zeroWidth are the markers a bookmark marker may climb past without
/// changing the text it bookmarks.
pub(crate) static ZERO_WIDTH: &[&str] = &[
    "bookmarkStart",
    "bookmarkEnd",
    "commentRangeStart",
    "commentRangeEnd",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
    "permStart",
    "permEnd",
    "proofErr",
];

/// textlessSibling is a sibling that occupies no text: properties and the
/// zero-width markers (bookmarks.rs is_textless).
pub(crate) fn textless_sibling(n: Node) -> bool {
    if !docx_model::is_element(n) {
        return true;
    }
    let l = n.local();
    l.ends_with("Pr") || l == "fldData" || ZERO_WIDTH.iter().any(|m| docx_model::is_w(n, m))
}

/// siblingSide reports whether some sibling of n on one side carries
/// content: the nodes before n when start is set, the nodes after it
/// otherwise. A marker may sit beside n at this level only when the
/// whole side is properties and markers. It follows the tree's sibling
/// links: no slice of the parent's children is built.
pub(crate) fn sibling_side(n: Node, start: bool) -> bool {
    let step = |n: Node| {
        if start {
            n.prev_sibling()
        } else {
            n.next_sibling()
        }
    };
    let mut s = step(n);
    while let Some(sibling) = s {
        if !textless_sibling(sibling) {
            return true;
        }
        s = step(sibling);
    }
    false
}

/// markerAnchor is where a marker goes for unit n at a selection edge
/// (bookmarks.rs marker_anchor): n, or the outermost wrapper n begins
/// (start) or ends, below paragraph p. Markup-compatibility branches are
/// never entered: the marker goes beside the whole mc:AlternateContent.
pub(crate) fn marker_anchor(p: Node, mut n: Node, start: bool) -> Node {
    let path: Vec<Node> = std::iter::successors(Some(n), |a| a.parent())
        .take_while(|a| *a != p)
        .collect();
    if path.iter().any(|a| is_alternate(*a)) {
        return path[path.len() - 1];
    }
    while let Some(parent) = n.parent().filter(|parent| *parent != p) {
        if sibling_side(n, start) {
            break;
        }
        n = parent;
    }
    n
}

impl Env {
    /// placeBookmark puts a bookmark's markers (w:id id, w:name name) in
    /// paragraph p of part, around the whole paragraph or the select span
    /// (bookmarks.rs place).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn place_bookmark(
        &self,
        part: &str,
        p: Node,
        pid: &str,
        id: &str,
        name: &str,
        sel: Option<&String>,
        occurrence: Option<&Whole>,
    ) -> std::result::Result<(), gostd::Error> {
        let h = self
            .work()
            .core()
            .range(part, &format!("paragraph {pid}"), p, p)?;
        let marker = |at: Node, start: bool| {
            let id = escape_attr(id, b'"');
            let s = if start {
                let name = escape_attr(name, b'"');
                format!(r#"<w:bookmarkStart w:id="{id}" w:name="{name}"/>"#)
            } else {
                format!(r#"<w:bookmarkEnd w:id="{id}"/>"#)
            };
            parse_element(&h, at, s.as_bytes(), "bookmark: a marker does not parse")
        };
        let Some(sel) = sel else {
            let first = p.elements_seq().find(|c| !docx_model::is_w(*c, "pPr"));
            h.place_at(p, marker(p, true)?, first)?;
            return h.place_at(p, marker(p, false)?, None);
        };
        let (cs, ce, _) = select_one(p, pid, sel, occurrence)?;
        let para = docx_span::read(p);
        let s = para.select(docx_model::View::Current, cs, ce)?;
        ruby_guard(&para, pid, s, "select")?;
        let iso = match docx_span::isolate_from(&h, para, s, Some(&*self.revision_ids(part))) {
            Ok((iso, _)) => iso,
            Err(err) if err.is(&docx_span::err_range()) => return Err(err),
            Err(err) => {
                let msg = format!("blocked in paragraph {pid}: the selection cannot be isolated");
                return Err(refuse_at(
                    "operation_failed",
                    "select",
                    msg,
                    isolation_fault(&err),
                ));
            }
        };
        let (Some(&head), Some(&tail)) = (iso.units.first(), iso.units.last()) else {
            return Err(reject(
                "operation_failed",
                "select",
                format!("blocked in paragraph {pid}: the selection covers no text"),
            ));
        };
        let first = marker_anchor(p, head, true);
        let last = marker_anchor(p, tail, false);
        let detached = || gostd::errors::new("bookmark: the selection is detached");
        let parent = first.parent().ok_or_else(detached)?;
        h.place_at(parent, marker(parent, true)?, first)?;
        let parent = last.parent().ok_or_else(detached)?;
        h.place_at(
            parent,
            marker(parent, false)?,
            docx_model::next_element(last),
        )
    }
}
