use crate::*;
use docx_model as model;
use ooxml_ctypes as ctypes;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

/// chrome names one story kind: hdr or ftr.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Chrome {
    /// "hdr" or "ftr"
    pub(crate) scope: &'static str,
    /// headerReference or footerReference
    pub(crate) ref_: &'static str,
    /// header or footer
    pub(crate) word: &'static str,
    pub(crate) rel: &'static str,
    pub(crate) ct: &'static str,
}

/// headerStory is a section's header.
pub(crate) fn header_story() -> Chrome {
    Chrome {
        scope: "hdr",
        ref_: "headerReference",
        word: "header",
        rel: ctypes::REL_HEADER,
        ct: ctypes::CT_WORDPROCESSINGML_HEADER,
    }
}

/// footerStory is a section's footer.
pub(crate) fn footer_story() -> Chrome {
    Chrome {
        scope: "ftr",
        ref_: "footerReference",
        word: "footer",
        rel: ctypes::REL_FOOTER,
        ct: ctypes::CT_WORDPROCESSINGML_FOOTER,
    }
}

/// kindOf is a story kind's w:type value; nil is the default.
pub(crate) fn kind_of(k: Option<&ChromeKind>) -> &str {
    k.map_or("default", |k| &k.0)
}

/// is_on reports whether on/off element e is on: a w:val that is not
/// "0", "false" or "off", or none.
pub(crate) fn is_on(e: Node) -> bool {
    !matches!(
        model::attr(e, "val").as_deref(),
        Some("0" | "false" | "off")
    )
}

/// one_parsed is the one node of parsed, or the error msg, joined with
/// the parser's.
pub(crate) fn one_parsed(parsed: gostd::Result<Vec<Node>>, msg: &str) -> gostd::Result<Node> {
    match parsed {
        Ok(nodes) if nodes.len() == 1 => Ok(nodes[0]),
        Ok(_) => Err(gostd::errors::new(msg)),
        Err(err) => Err(gostd::errorf!(wrap gostd::errors::new(msg), err; "{msg}\n{err}")),
    }
}

impl Env {
    /// storySection resolves a header or footer op's section (the section
    /// ops' resolver, section_target.go) to its w:sectPr, created for the
    /// body's implicit final section, and its 1-based number.
    pub(crate) fn story_section(
        self: &Rc<Self>,
        at: Option<&SectionAddress>,
    ) -> gostd::Result<(Node, i64)> {
        let mut t = self.section(at)?;
        Ok((t.ensure()?, t.n))
    }

    /// sectionHandle opens a region over w:sectPr sect (a unit of the main
    /// document).
    pub(crate) fn section_handle(&self, sect: Node) -> gostd::Result<Rc<ooxml_edit::Handle>> {
        let ws = self.work();
        ws.core().range(ws.document_part(), "section", sect, sect)
    }
}

/// storyRef finds sect's explicit reference of story c and kind.
pub(crate) fn story_ref(sect: Node, c: &Chrome, kind: &str) -> Option<Node> {
    sect.elements_seq().find(|ch| {
        model::is_w(*ch, c.ref_) && model::attr(*ch, "type").as_deref().unwrap_or("default") == kind
    })
}

impl Env {
    /// storyPart resolves reference ref to its part, or None when it names no
    /// part of the package.
    pub(crate) fn story_part(&self, ref_: Node) -> gostd::Result<Option<String>> {
        let ws = self.work();
        let rels = ws.package().rels(ws.document_part())?;
        let Some(rel) = rels
            .get(&model::attr_or(ref_, "id"))
            .filter(|r| !r.external())
        else {
            return Ok(None);
        };
        // A dangling target names no part.
        Ok(rels
            .target_part(&rel)
            .ok()
            .filter(|name| ws.package().has(name)))
    }

    /// storyRoot returns the working tree root of part, a header or a footer.
    pub(crate) fn story_root(&self, part: &str) -> gostd::Result<Node> {
        self.root_of(part, &["hdr", "ftr"], "has no w:hdr or w:ftr root")
    }

    /// Returns the working tree root of part, the settings part.
    pub(crate) fn settings_root(&self, part: &str) -> gostd::Result<Node> {
        self.root_of(part, &["settings"], "has no w:settings root")
    }

    /// Returns the working tree root of part when it is one of the
    /// WordprocessingML elements names, else the part is unreadable for the
    /// reason why.
    fn root_of(&self, part: &str, names: &[&str], why: &str) -> gostd::Result<Node> {
        let root = self.work().tree(part)?.root();
        root.filter(|&r| names.iter().any(|n| model::is_w(r, n)))
            .ok_or_else(|| {
                gostd::Error::of(docx_edit::UnreadablePartError {
                    part: part.into(),
                    why: why.into(),
                })
            })
    }

    /// newStory adds an empty story of c for sect's kind: a new part, its
    /// relationship, and the reference placed after sect's last reference
    /// (references lead CT_SectPr). It returns the part.
    pub(crate) fn new_story(
        &self,
        h: &ooxml_edit::Handle,
        sect: Node,
        c: &Chrome,
        kind: &str,
    ) -> gostd::Result<String> {
        let ws = self.work();
        let name = ws.part_name("word", c.word, ".xml");
        let rel_ns = &ooxml_edit::REL.uris[0];
        let empty = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:{} xmlns:w=\"{}\" xmlns:r=\"{rel_ns}\"/>",
            c.scope,
            model::NSW
        );
        let rid = ws.add_part(c.rel, c.ct, &name, &empty)?;
        self.declare_rel_prefix(ws.document_part())?;
        let ns = BTreeMap::from([
            ("w".to_string(), model::NSW.to_string()),
            ("r".to_string(), rel_ns.to_string()),
        ]);
        let markup = format!(r#"<w:{} w:type="{kind}" r:id="{rid}"/>"#, c.ref_);
        let node = one_parsed(
            h.workspace().parse(sect, markup.as_bytes(), &ns),
            "ops: a story reference did not parse",
        )?;
        let after = sect.elements_seq().find(|ch| {
            !model::is_w(*ch, "headerReference") && !model::is_w(*ch, "footerReference")
        });
        h.place_at(sect, node, after)?;
        Ok(name)
    }
}

/// storyContentRefs are the equations and placeholders of story root by
/// the address read gives them, those read shows alone: shown maps each
/// one's story-wide address (equation:N and opaque:N, counted across the
/// story's paragraphs in document order, as view.StoryRefs keys them) to
/// the address read shows (<paragraph>/opaque:N in a paragraph read
/// addresses), and one it lacks (in a text box's paragraph) is left out:
/// it stays with the placeholder that holds it. order lists the
/// addresses in document order.
pub(crate) fn story_content_refs(
    root: Node,
    shown: &BTreeMap<String, String>,
) -> (
    BTreeMap<String, Node>,
    BTreeMap<String, docx_model::Placeholder>,
    Vec<String>,
) {
    let (mut eqs, mut phs, mut order) = (BTreeMap::new(), BTreeMap::new(), Vec::new());
    let (mut ne, mut np) = (0, 0);
    for p in model::descendants(root, &mut |n| model::is_w(n, "p")) {
        for e in model::current_equations(p) {
            ne += 1;
            if let Some(ref_) = shown.get(&format!("equation:{ne}")) {
                eqs.insert(ref_.clone(), e);
                order.push(ref_.clone());
            }
        }
        for ph in model::placeholders(p).0 {
            np += 1;
            if let Some(ref_) = shown.get(&format!("opaque:{np}")) {
                phs.insert(ref_.clone(), ph);
                order.push(ref_.clone());
            }
        }
    }
    (eqs, phs, order)
}

impl Env {
    /// readStory is what read shows of story part over the working copy
    /// (view.ReadStory): its markup and the addresses of its equations and
    /// placeholders by their story-wide ones, the one source of what
    /// header.set and footer.set take back.
    pub(crate) fn read_story(&self, part: &str) -> gostd::Result<docx_view::Story> {
        let d = model::new_document(&self.read_model(), self.source)?;
        let opt = docx_view::Options {
            equation: Some(Rc::new(docx_math::omml_to_la_te_x)),
            ..Default::default()
        };
        docx_view::read_story(&d, part.strip_prefix('/').unwrap_or(part), &opt)
    }

    /// settingsOn reports whether the settings part turns w:local on.
    pub(crate) fn settings_on(&self, local: &str) -> bool {
        let Some(root) = self
            .settings_part()
            .and_then(|part| self.settings_root(&part).ok())
        else {
            return false;
        };
        model::child_w(root, local).is_some_and(is_on)
    }

    /// settingsPart is the main document's settings part.
    pub(crate) fn settings_part(&self) -> Option<String> {
        let ws = self.work();
        let rels = ws.package().rels(ws.document_part()).ok()?;
        rels.all()
            .iter()
            .filter(|r| !r.external() && ctypes::is(&r.type_, ctypes::REL_SETTINGS))
            .filter_map(|r| rels.target_part(r).ok())
            .find(|name| ws.package().has(name))
    }
}

/// The track-mode refusals of the header and footer operations: Word
/// tracks a story's paragraphs, never its reference, a setting or other
/// blocks.
pub(crate) static STORY_SET_GUARDS: &[&str] = &[
    "refused_in_mode: kind even while even and odd headers are off",
    "a story holding a table or content control",
    "keeping a placeholder in a story it cannot edit paragraph by paragraph",
];

pub(crate) static STORY_DELETE_GUARDS: &[&str] = &[
    "refused_in_mode: a section after the first",
    "a story holding a table or content control",
];
