use crate::*;
use gostd::json::Value;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

/// commentPartName finds a comment part the OPC way: the target of the main
/// document part's internal relationship of type relType, when that part
/// exists; "" when there is none. A renamed part is found,
/// and an orphaned one no relationship names is not read.
pub(crate) fn comment_part_name(pkg: &docx_model::Package, rel_type: &str) -> String {
    let main = pkg.document_part_name();
    pkg.rels(&main)
        .iter()
        .filter(|r| r.has_type && r.type_ == rel_type && !r.external() && r.has_target)
        .map(|r| docx_model::resolve_rel_target(&main, &r.target))
        .find(|part| pkg.has(part))
        .unwrap_or_default()
}

/// commentRecord is one stored comment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CommentRecord {
    pub(crate) id: String,
    pub(crate) author: String,
    pub(crate) date: String,
    pub(crate) text: String,
    pub(crate) para_id: String,
}

/// extendedRecord is one stored commentEx element: the paragraph id of its
/// comment, whether it is resolved, and the parent's paragraph id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ExtendedRecord {
    pub(crate) para_id: String,
    pub(crate) done: bool,
    pub(crate) parent: Option<String>,
}

/// parseCommentPart parses a comment part; an absent part reads as empty.
/// A part that is not well formed is an error worded as docxdriver's.
pub(crate) fn parse_comment_part(
    pkg: &docx_model::Package,
    name: &str,
) -> Result<Option<Rc<docx_model::XML>>, String> {
    if name.is_empty() || !pkg.has(name) {
        return Ok(None);
    }
    pkg.xml(name).map(Some).map_err(|err| {
        let text = err.to_string();
        let detail = text
            .strip_prefix("document.xml parse failed: ")
            .unwrap_or(&text);
        pkg.note(name, &format!("the part is not well formed: {detail}"));
        format!("/{name}: XML parse failed: {detail}")
    })
}

/// rootChildren returns the root's child elements named local, or nil.
pub(crate) fn root_children(x: Option<&docx_model::XML>, local: &str) -> Vec<Node> {
    let Some(root) = x.and_then(|x| x.root()) else {
        return Vec::new();
    };
    root.children_seq()
        .filter(|&c| docx_model::is_local(c, local))
        .collect()
}

/// commentRecords returns one record per stored comment in x.
pub(crate) fn comment_records(x: Option<&docx_model::XML>) -> Vec<CommentRecord> {
    let comments = root_children(x, "comment");
    if comments.is_empty() {
        return Vec::new();
    }
    // A text box stored twice counts once.
    let boxes = docx_model::find_text_boxes(x.and_then(|x| x.root()));
    let record = |n: Node| {
        let mut text = String::new();
        let mut para = None;
        n.walk(&mut |d| {
            if d == n {
                return true;
            }
            if boxes.is_copy(d) {
                return false;
            }
            if para.is_none() && docx_model::is_local(d, "p") {
                para = Some(d);
            }
            if docx_model::is_local(d, "t") {
                text.push_str(&docx_model::text_content(d));
            }
            true
        });
        CommentRecord {
            id: docx_model::attr_or(n, "id").into_owned(),
            author: docx_model::attr_or(n, "author").into_owned(),
            date: docx_model::attr_or(n, "date").into_owned(),
            text,
            para_id: para
                .map(|p| docx_model::attr_or(p, "paraId").into_owned())
                .unwrap_or_default(),
        }
    };
    comments.into_iter().map(record).collect()
}

/// extendedRecords returns one record per stored commentEx element in x.
pub(crate) fn extended_records(x: Option<&docx_model::XML>) -> Vec<ExtendedRecord> {
    let record = |n: Node| ExtendedRecord {
        para_id: docx_model::attr_or(n, "paraId").into_owned(),
        done: docx_model::attr(n, "done").is_some_and(|d| d == "1"),
        parent: docx_model::attr(n, "paraIdParent").map(|p| p.into_owned()),
    };
    root_children(x, "commentEx")
        .into_iter()
        .map(record)
        .collect()
}

/// durableIDs returns each commentId element's paragraph and durable ids.
pub(crate) fn durable_ids(x: Option<&docx_model::XML>) -> Vec<[String; 2]> {
    let ids = |n: Node| ["paraId", "durableId"].map(|k| docx_model::attr_or(n, k).into_owned());
    root_children(x, "commentId").into_iter().map(ids).collect()
}

/// commentThreads lists the comment threads: the root comments (those
/// without a paraIdParent) with their replies, anchors and resolution
/// state. One shape serves every read kind that shows comments: the
/// thread's id is its address (comment:3), its anchor ranges are the
/// selections a plan can use ({at, select, occurrence} with start and end
/// for orientation), and root and replies carry author, date, text and
/// the ids the file stores (para_id, durable_id) where it stores them. A
/// comments part that is not well formed is the rejection message; the
/// other comment parts then count as empty.
pub(crate) fn comment_threads(st: &docx_model::Document) -> Result<Vec<Value>, String> {
    let pkg = &*st.pkg;
    let part = |rel_type: &str| parse_comment_part(pkg, &comment_part_name(pkg, rel_type));
    let Some(comments) = part(ooxml_ctypes::REL_COMMENTS)? else {
        return Ok(Vec::new());
    };
    let extended = part(ooxml_ctypes::REL_COMMENTS_EXTENDED).unwrap_or_default();
    let ids = part(ooxml_ctypes::REL_COMMENTS_IDS).unwrap_or_default();
    let anchors = document_comment_anchors(st);
    let records = comment_records(Some(&comments));
    let ext = extended_records(extended.as_deref());
    let durable = durable_ids(ids.as_deref());

    // Of several entries for one paragraph the first counts.
    let mut ext_of: HashMap<&str, &ExtendedRecord> = HashMap::new();
    for e in &ext {
        ext_of.entry(&e.para_id).or_insert(e);
    }
    let mut durable_of: HashMap<&str, &str> = HashMap::new();
    for [para_id, id] in &durable {
        durable_of.entry(para_id).or_insert(id);
    }
    let parent_of = |r: &CommentRecord| {
        ext_of
            .get(r.para_id.as_str())
            .and_then(|e| e.parent.as_deref())
    };
    let mut replies_to: HashMap<&str, Vec<&CommentRecord>> = HashMap::new();
    for r in &records {
        if let Some(parent) = parent_of(r) {
            replies_to.entry(parent).or_default().push(r);
        }
    }
    let comment_json = |r: &CommentRecord| {
        let mut o = object! { "author" => r.author.as_str(), "date" => r.date.as_str(), "text" => r.text.as_str() };
        if !r.para_id.is_empty() {
            o.insert("para_id".into(), r.para_id.as_str().into());
        }
        if let Some(&d) = durable_of.get(r.para_id.as_str()).filter(|d| !d.is_empty()) {
            o.insert("durable_id".into(), d.into());
        }
        o
    };
    let mut threads = Vec::new();
    for root in &records {
        if parent_of(root).is_some() {
            continue;
        }
        let replies: Vec<Value> = replies_to
            .get(root.para_id.as_str())
            .into_iter()
            .flatten()
            .map(|r| {
                let mut reply = comment_json(r);
                reply.insert("id".into(), comment_address(&r.id).into());
                reply.into()
            })
            .collect();
        let ranges = anchors.get(&root.id).cloned().unwrap_or_default();
        let done = ext_of.get(root.para_id.as_str()).is_some_and(|e| e.done);
        threads.push(Value::Object(object! {
            "id" => comment_address(&root.id), "status" => if done { "resolved" } else { "open" },
            "anchor" => object! { "ranges" => ranges },
            "root" => comment_json(root), "replies" => replies,
        }));
    }
    Ok(threads)
}

/// CommentAddress is the address of the comment with the file's id.
pub fn comment_address(id: &str) -> String {
    format!("comment:{id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Comment parts are found through the document's relationships, under
    /// whatever names they have.
    #[test]
    fn parts_by_relationship() {
        let body = r#"<w:p><w:commentRangeStart w:id="7"/><w:r><w:t>anchored</w:t></w:r><w:commentRangeEnd w:id="7"/></w:p>"#;
        let comments = |text: &str| {
            format!(
                r#"<w:comments xmlns:w="{}" xmlns:w14="{}"><w:comment w:id="7" w:author="A"><w:p w14:paraId="20000000"><w:r><w:t>{text}</w:t></w:r></w:p></w:comment></w:comments>"#,
                docx_model::NSW,
                docx_model::NSW14
            )
        };
        let rels = |targets: &[&str]| {
            let types = [
                ooxml_ctypes::REL_COMMENTS,
                ooxml_ctypes::REL_COMMENTS_EXTENDED,
                ooxml_ctypes::REL_COMMENTS_IDS,
            ];
            let list: String = targets
                .iter()
                .zip(types)
                .enumerate()
                .map(|(i, (t, ty))| {
                    format!(r#"<Relationship Id="rId{i}" Type="{ty}" Target="{t}"/>"#)
                })
                .collect();
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{list}</Relationships>"#
            )
        };
        let get = |b: &[u8]| {
            read(b, "comments", "", &Options::default()).and_then(|r| encode_result(r, false))
        };

        let renamed = testdoc::doc(
            body,
            &[
                (
                    "word/_rels/document.xml.rels",
                    &rels(&[
                        "notes/remarks.xml",
                        "../word/notes/remarksEx.xml",
                        "/word/notes/remarksIds.xml",
                    ]),
                ),
                ("word/notes/remarks.xml", &comments("renamed")),
                (
                    "word/notes/remarksEx.xml",
                    r#"<x:commentsEx xmlns:x="urn:x"><x:commentEx x:paraId="20000000" x:done="1"/></x:commentsEx>"#,
                ),
                (
                    "word/notes/remarksIds.xml",
                    r#"<x:commentsIds xmlns:x="urn:x"><x:commentId x:paraId="20000000" x:durableId="1234ABCD"/></x:commentsIds>"#,
                ),
                ("word/comments.xml", &comments("orphan")),
            ],
        );
        let got = get(&renamed).unwrap();
        for w in [
            r#""text":"renamed""#,
            r#""status":"resolved""#,
            r#""durable_id":"1234ABCD""#,
            r#""id":"comment:7""#,
            r#""select":"anchored""#,
        ] {
            assert!(got.contains(w), "{w} in {got}");
        }
        assert!(!got.contains("orphan"), "{got}");

        let orphan = testdoc::doc(body, &[("word/comments.xml", &comments("orphan"))]);
        assert!(get(&orphan).unwrap().contains(r#""comments":[]"#));

        // The comments listing targets the damaged part: it alone fails.
        let malformed = testdoc::doc(
            body,
            &[
                ("word/_rels/document.xml.rels", &rels(&["c.xml"])),
                ("word/c.xml", "<w:comments>"),
            ],
        );
        let err = get(&malformed).unwrap_err();
        let detail = err
            .with_as(|e: &cli::Error| (e.code.clone(), e.detail.clone()))
            .unwrap();
        assert_eq!(detail.0, cli::CODE_UNREADABLE_TARGET);
        assert!(
            detail
                .1
                .starts_with("/word/c.xml: XML parse failed: parse error at"),
            "{}",
            detail.1
        );
    }
}
