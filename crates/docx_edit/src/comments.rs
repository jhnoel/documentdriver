use crate::*;
use docx_model::{attr_or, is_local, is_w};
use gostd::path;
use gostd::strconv::parse_uint;
use gostd::strings::{to_lower, to_upper};
use ooxml_ctypes::{
    CT_WORDPROCESSINGML_COMMENTS, CT_WORDPROCESSINGML_COMMENTS_EXTENDED,
    CT_WORDPROCESSINGML_COMMENTS_EXTENSIBLE, CT_WORDPROCESSINGML_COMMENTS_IDS, REL_COMMENTS,
    REL_COMMENTS_EXTENDED, REL_COMMENTS_EXTENSIBLE, REL_COMMENTS_IDS,
};
use ooxml_edit::NS;
use ooxml_tree::{Kind, Node};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::sync::LazyLock;

// Comment parts. A comment lives in four parts that Word reads together:
// comments (the content), commentsExtended (w15: resolution and reply
// threading), commentsIds (w16cid: durable ids) and commentsExtensible
// (w16cex: durable id and UTC date). Word recovers a package as corrupt
// when commentsIds exists without commentsExtensible, when a durable id
// has its high bit set, or when the extended parts carry the short
// vnd.ms-word content types. CommentParts keeps the four consistent:
// adding a comment writes its record to each, creating missing parts with
// their content type and relationship; removing a thread removes its
// records from each existing part.
//
// The parts are those the main document's relationships name, and the
// default names (word/comments.xml and its siblings) only for parts that
// do not exist yet. Removal touches only existing parts.

/// Comment-part namespace families.
pub fn w15() -> &'static NS {
    static V: LazyLock<NS> = LazyLock::new(|| {
        ns(
            &["http://schemas.microsoft.com/office/word/2012/wordml"],
            "w15",
            "",
        )
    });
    &V
}

pub fn w16_cid() -> &'static NS {
    static V: LazyLock<NS> = LazyLock::new(|| {
        ns(
            &["http://schemas.microsoft.com/office/word/2016/wordml/cid"],
            "w16cid",
            "",
        )
    });
    &V
}

pub fn w16_cex() -> &'static NS {
    static V: LazyLock<NS> = LazyLock::new(|| {
        ns(
            &["http://schemas.microsoft.com/office/word/2018/wordml/cex"],
            "w16cex",
            "",
        )
    });
    &V
}

/// commentKind is one of the four comment parts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct CommentKind {
    pub(crate) rel: &'static str,
    pub(crate) ct: &'static str,
    pub(crate) file: &'static str,
    /// root is the name of the part's root, without its prefix.
    pub(crate) root: &'static str,
    pub(crate) empty: &'static str,
}

/// commentKinds are the comment parts, in the order of CommentParts' names.
pub(crate) static COMMENT_KINDS: [CommentKind; 4] = [
    CommentKind {
        rel: REL_COMMENTS,
        ct: CT_WORDPROCESSINGML_COMMENTS,
        file: "comments.xml",
        root: "comments",
        empty: r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:comments xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml"></w:comments>"#,
    },
    CommentKind {
        rel: REL_COMMENTS_EXTENDED,
        ct: CT_WORDPROCESSINGML_COMMENTS_EXTENDED,
        file: "commentsExtended.xml",
        root: "commentsEx",
        empty: r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w15:commentsEx xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml"></w15:commentsEx>"#,
    },
    CommentKind {
        rel: REL_COMMENTS_IDS,
        ct: CT_WORDPROCESSINGML_COMMENTS_IDS,
        file: "commentsIds.xml",
        root: "commentsIds",
        empty: r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w16cid:commentsIds xmlns:w16cid="http://schemas.microsoft.com/office/word/2016/wordml/cid"></w16cid:commentsIds>"#,
    },
    CommentKind {
        rel: REL_COMMENTS_EXTENSIBLE,
        ct: CT_WORDPROCESSINGML_COMMENTS_EXTENSIBLE,
        file: "commentsExtensible.xml",
        root: "commentsExtensible",
        empty: r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w16cex:commentsExtensible xmlns:w16cex="http://schemas.microsoft.com/office/word/2018/wordml/cex"></w16cex:commentsExtensible>"#,
    },
];

/// CommentParts names the main document's comment parts; a name is ""
/// for a part the package does not have.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommentParts {
    pub comments: String,
    pub extended: String,
    pub ids: String,
    pub extensible: String,
}

impl CommentParts {
    /// slot returns a pointer to the i-th comment part name.
    pub(crate) fn slot(&mut self, i: usize) -> &mut String {
        match i {
            0 => &mut self.comments,
            1 => &mut self.extended,
            2 => &mut self.ids,
            _ => &mut self.extensible,
        }
    }
}

/// ParaIDs gives a fresh paragraph id at each call (PackageParaIDs).
pub type ParaIDs = Rc<dyn Fn() -> gostd::Result<String>>;

impl Workspace {
    /// CommentParts returns the comment parts the main document's
    /// relationships name.
    pub fn comment_parts(&self) -> gostd::Result<CommentParts> {
        let mut out = CommentParts::default();
        for (i, k) in COMMENT_KINDS.iter().enumerate() {
            if let Some(part) = self.related_parts(k.rel)?.into_iter().next() {
                *out.slot(i) = part;
            }
        }
        Ok(out)
    }

    /// EnsureCommentParts makes sure all four comment parts exist, are related
    /// from the main document and carry the content type Word writes (an
    /// existing Override with another type is corrected), and returns them.
    /// A comments part that is not one, or a relationship to a comment part
    /// the package lacks, is an *UnreadablePartError, before any change. It
    /// declares what it changes.
    pub fn ensure_comment_parts(&self) -> gostd::Result<CommentParts> {
        let mut cp = self.comment_parts()?;
        if cp.comments.is_empty()
            || cp.extended.is_empty()
            || cp.ids.is_empty()
            || cp.extensible.is_empty()
        {
            // Parts must be added: refuse up front, before any change, when
            // the content types stream cannot register them.
            self.pkg.registers_types()?;
        }
        for (i, k) in COMMENT_KINDS.iter().enumerate() {
            if cp.slot(i).is_empty() {
                self.missing_part(k.rel)?;
            } else {
                self.comment_root(cp.slot(i), k)?;
            }
        }
        let dir = path::dir(&self.doc);
        for (i, k) in COMMENT_KINDS.iter().enumerate() {
            let slot = cp.slot(i);
            if slot.is_empty() {
                let name = path::join(&[&dir, k.file]);
                if self.pkg.has(&name) {
                    return Err(unrelated(&name, ooxml_ctypes::last(k.rel)));
                }
                self.add_part(k.rel, k.ct, &name, k.empty)?;
                *slot = name;
                continue;
            }
            let ct = self.pkg.content_types()?;
            if ct.lookup(slot).unwrap_or_default() != k.ct && self.pkg.registers_types().is_ok() {
                // A wrong Override is corrected where the stream can be
                // written; an unwritable stream is left as it is.
                self.core.declare_part(opc::CONTENT_TYPES_NAME);
                ct.set_override(slot, k.ct)?;
            }
        }
        Ok(cp)
    }

    /// comment_root refuses part when its root is not the one parts of kind k
    /// have: no record of that kind can be written in it.
    pub(crate) fn comment_root(&self, part: &str, k: &CommentKind) -> gostd::Result<()> {
        let root = self.tree(part)?.root();
        let word = k.root == "comments";
        if root.is_some_and(|r| is_local(r, k.root) && (!word || is_w(r, k.root))) {
            return Ok(());
        }
        let prefix = if word { "w:" } else { "" };
        Err(gostd::Error::of(UnreadablePartError {
            part: part.into(),
            why: format!("has no {prefix}{} root", k.root),
        }))
    }

    /// commentRecords returns the elements of part named local, in order: the
    /// comments part's w:comment records when local is "comment", the
    /// commentsExtended part's w15:commentEx records when local is "commentEx".
    pub(crate) fn comment_records(&self, part: &str, local: &str) -> gostd::Result<Vec<Node>> {
        if part.is_empty() {
            return Ok(Vec::new());
        }
        let root = self.tree(part)?.root();
        Ok(root.map_or_else(Vec::new, |r| {
            r.elements_seq().filter(|&c| is_local(c, local)).collect()
        }))
    }
}

/// recordParaID is the w14:paraId of a comment's first paragraph, or "".
pub(crate) fn record_para_id(c: Node) -> String {
    let mut id = String::new();
    c.walk(&mut |n| {
        if !id.is_empty() {
            return false;
        }
        if is_local(n, "p") {
            id = attr_or(n, "paraId").into_owned();
            return false;
        }
        true
    });
    id
}

impl Workspace {
    /// CommentID returns a fresh comment id: one more than the largest decimal
    /// w:id of the comments part's comments, or 0 (docxdriver's
    /// next_comment_id), passing over the ids a story names without a comment.
    pub fn comment_id(&self) -> gostd::Result<String> {
        let cp = self.comment_parts()?;
        Ok(self.comment_ids(&cp.comments)?.next_id().to_string())
    }

    /// CommentParaID returns a fresh paragraph id for a comment's paragraph,
    /// unique across the whole package (docxdriver's next_para_id): past
    /// every paraId and paraIdParent attribute of every XML part, every main
    /// document paragraph's id (repairs not yet written included) and every
    /// comment record's: one more than the largest, wrapping to 1 at
    /// 80000000, probing forward. The package is scanned at the first call
    /// and again after DropParaIDs.
    pub fn comment_para_id(&self) -> gostd::Result<String> {
        let mut ids = self.comment_para_ids.borrow_mut();
        ids.get_or_insert_with(|| self.package_para_ids())()
    }

    /// DropParaIDs makes the next CommentParaID scan the package again. It is
    /// called before an operation that may add or remove paragraphs with ids
    /// CommentParaID did not give: all but comment.add, comment.reply and
    /// comment.set_status.
    pub fn drop_para_ids(&self) {
        self.comment_para_ids.take();
    }

    /// PackageParaIDs returns an allocator of fresh paragraph ids unique
    /// across the whole package, as CommentParaID gives them: the package is
    /// scanned once, when PackageParaIDs is called, and each id handed out is
    /// taken, so the next call gives the next free one. A lowering that adds
    /// many paragraphs to a story other than the main document (a note per
    /// footnote) pays for one scan.
    pub fn package_para_ids(&self) -> ParaIDs {
        let mut occupied: HashSet<u64> = self
            .ids
            .borrow()
            .values()
            .filter_map(|id| parse_uint(&id.id, 16, 64).ok())
            .collect();
        for name in self.pkg.names() {
            if !to_lower(&name).ends_with(".xml") || !self.pkg.is_xml(&name) {
                continue;
            }
            // a part that does not parse holds no ids we could clash with
            let Ok(doc) = self.tree(&name) else { continue };
            doc.node().walk(&mut |n| {
                if n.kind() != Kind::ElementNode {
                    return true;
                }
                for (name, value) in n.attrs_seq() {
                    let local = name.rsplit(':').next().unwrap_or(name);
                    if (local == "paraId" || local == "paraIdParent") && value.len() == 8 {
                        occupied.extend(parse_uint(&value, 16, 64).ok());
                    }
                }
                true
            });
        }
        let first = occupied
            .iter()
            .fold(1u64, |cand, v| cand.max(v.wrapping_add(1)));
        let state = RefCell::new((first, occupied));
        Rc::new(move || {
            let mut state = state.borrow_mut();
            let (cand, occupied) = &mut *state;
            for _ in 0..0x8000_0000u32 {
                if *cand == 0 || *cand >= 0x8000_0000 {
                    *cand = 1;
                }
                if occupied.insert(*cand) {
                    return Ok(format!("{cand:08X}"));
                }
                *cand += 1;
            }
            gostd::bail!("edit: every paragraph id is taken")
        })
    }

    /// DurableID returns a durable comment id for a new comment (docxdriver's
    /// durable_id): FNV-1a over its paragraph id, author and text, mapped into
    /// 00000001..7FFFFFFE, probing forward past the durable ids the commentsIds
    /// part holds.
    pub fn durable_id(&self, para_id: &str, author: &str, text: &str) -> gostd::Result<String> {
        let cp = self.comment_parts()?;
        let mut occupied = HashSet::new();
        for c in self.comment_records(&cp.ids, "commentId")? {
            occupied.extend(parse_uint(&attr_or(c, "durableId"), 16, 32).ok());
        }
        let mut h: u32 = 0x811c_9dc5;
        for b in [para_id, author, text].iter().flat_map(|s| s.bytes()) {
            h ^= u32::from(b);
            h = h.wrapping_mul(0x0100_0193);
        }
        let mut c = h % 0x7FFF_FFFE + 1;
        for _ in 0..0x7FFF_FFFEu32 {
            if !occupied.contains(&u64::from(c)) {
                break;
            }
            c += 1;
            if c >= 0x7FFF_FFFF {
                c = 1;
            }
        }
        Ok(format!("{c:08X}"))
    }
}

/// NewComment is one comment's records.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NewComment {
    /// ParentParaID "" for a thread's root
    pub id: String,
    pub para_id: String,
    pub parent_para_id: String,
    pub author: String,
    pub initials: String,
    pub date: String,
    pub text: String,
    pub durable_id: String,
}

impl Workspace {
    /// AddCommentRecords appends a comment's records to all four parts
    /// (creating and registering missing ones), as docxdriver's
    /// append_comment_record writes them: the w:comment with one CommentText
    /// paragraph (an annotation-reference run, then the text run), its
    /// w15:commentEx (done 0, threaded under ParentParaID), its
    /// w16cid:commentId and its w16cex:commentExtensible. Each part's root
    /// declares the prefix it uses. Anchoring the comment in a story is the
    /// operation's.
    pub fn add_comment_records(&self, c: &NewComment) -> gostd::Result<()> {
        let mut cp = self.ensure_comment_parts()?;
        let space = if c.text.starts_with(' ') || c.text.ends_with(' ') {
            " xml:space=\"preserve\""
        } else {
            ""
        };
        let (id, para, durable, date) = (
            esc(&c.id),
            esc(&c.para_id),
            esc(&c.durable_id),
            esc(&c.date),
        );
        let mut comment = format!(
            "<w:comment w:id=\"{id}\" w:author=\"{}\" w:date=\"{date}\" w:initials=\"{}\">\
             <w:p w14:paraId=\"{para}\"><w:pPr><w:pStyle w:val=\"CommentText\"/></w:pPr>\
             <w:r><w:rPr><w:rStyle w:val=\"CommentReference\"/></w:rPr><w:annotationRef/></w:r>\
             <w:r><w:t{space}>",
            esc(&c.author),
            esc(&c.initials),
        )
        .into_bytes();
        comment.extend(ooxml_tree::escape_text(&c.text));
        comment.extend(b"</w:t></w:r></w:p></w:comment>");
        let frags = [
            comment,
            format!("<w15:commentEx w15:paraId=\"{para}\"{} w15:done=\"0\"/>", parent_attr(&c.parent_para_id)).into_bytes(),
            format!("<w16cid:commentId w16cid:paraId=\"{para}\" w16cid:durableId=\"{durable}\"/>").into_bytes(),
            format!("<w16cex:commentExtensible w16cex:durableId=\"{durable}\" w16cex:dateUtc=\"{date}\"/>").into_bytes(),
        ];
        let families = [w14(), w15(), w16_cid(), w16_cex()];
        let bindings: BTreeMap<String, String> = families
            .iter()
            .chain([&wml()])
            .map(|ns| (ns.prefix.to_string(), ns.uris[0].to_string()))
            .collect();
        for (i, (frag, ns)) in frags.iter().zip(families).enumerate() {
            let part = &*cp.slot(i);
            // The comments part needs w14 for the paragraph id; the others'
            // roots are in their own namespace, never ignorable.
            self.core
                .ensure_root_namespace(part, ns.prefix, ns.uris[0], true)?;
            self.append_record(part, frag, &bindings)?;
        }
        Ok(())
    }

    /// append_record parses frag, one element, and inserts it at the end of
    /// part's root.
    pub(crate) fn append_record(
        &self,
        part: &str,
        frag: &[u8],
        ns: &BTreeMap<String, String>,
    ) -> gostd::Result<()> {
        let Some(root) = self.tree(part)?.root() else {
            gostd::bail!("edit: {part} has no root element");
        };
        let nodes = self.core.parse(root, frag, ns)?;
        self.core
            .insert(part, ooxml_edit::into(root), nodes[0], &[])
    }
}

/// parentAttr returns the w15:paraIdParent attribute markup for p, or empty when p is empty.
pub(crate) fn parent_attr(p: &str) -> String {
    if p.is_empty() {
        String::new()
    } else {
        format!(" w15:paraIdParent=\"{}\"", esc(p))
    }
}

/// esc escapes &, < and quote in s for XML attribute values.
pub(crate) fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

impl Workspace {
    /// RemoveCommentRecords removes the records of the comments whose
    /// paragraph ids are listed (a thread: its root and every reply) from
    /// each comment part that exists: the w:comment, its commentEx, its
    /// commentId, and the commentExtensible of its durable id. It declares
    /// what it changes and returns the comment ids removed.
    pub fn remove_comment_records(&self, para_ids: &[String]) -> gostd::Result<Vec<String>> {
        let cp = self.comment_parts()?;
        let listed: HashSet<String> = para_ids.iter().map(|p| to_upper(p)).collect();
        let mut removed = Vec::new();
        let mut durable = HashSet::new();
        self.drop_records(&cp.comments, &mut |c| {
            let pick = is_local(c, "comment") && listed.contains(&to_upper(&record_para_id(c)));
            if pick {
                removed.push(attr_or(c, "id").into_owned());
            }
            pick
        })?;
        self.drop_records(&cp.extended, &mut |c| {
            is_local(c, "commentEx") && listed.contains(&to_upper(&attr_or(c, "paraId")))
        })?;
        self.drop_records(&cp.ids, &mut |c| {
            let pick =
                is_local(c, "commentId") && listed.contains(&to_upper(&attr_or(c, "paraId")));
            if pick {
                durable.insert(attr_or(c, "durableId"));
            }
            pick
        })?;
        self.drop_records(&cp.extensible, &mut |c| {
            is_local(c, "commentExtensible") && durable.contains(&attr_or(c, "durableId"))
        })?;
        Ok(removed)
    }

    /// drop_records deletes the children of part's root that pick reports
    /// true, taking them in order; part "" is one the package does not have.
    pub(crate) fn drop_records(
        &self,
        part: &str,
        pick: &mut dyn FnMut(Node) -> bool,
    ) -> gostd::Result<()> {
        if part.is_empty() {
            return Ok(());
        }
        let Some(root) = self.tree(part)?.root() else {
            return Ok(());
        };
        for c in root.elements() {
            if pick(c) {
                self.core.delete(part, c)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attribute_values_are_escaped_once() {
        assert_eq!(
            esc(r#"a&b<c>"d"&lt;"#),
            "a&amp;b&lt;c>&quot;d&quot;&amp;lt;"
        );
        assert_eq!(parent_attr(""), "");
        assert_eq!(parent_attr("0000000A"), r#" w15:paraIdParent="0000000A""#);
    }

    #[test]
    fn slots_follow_the_comment_kinds() {
        let mut cp = CommentParts::default();
        for (i, k) in COMMENT_KINDS.iter().enumerate() {
            *cp.slot(i) = k.file.into();
        }
        assert_eq!(
            [cp.comments, cp.extended, cp.ids, cp.extensible],
            [
                "comments.xml",
                "commentsExtended.xml",
                "commentsIds.xml",
                "commentsExtensible.xml"
            ]
        );
    }
}
