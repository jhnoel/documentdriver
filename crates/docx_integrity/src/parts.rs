use crate::*;
use gostd::strings::to_upper;
use ooxml_ctypes as ctypes;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// partFault is a fault found in a part other than the one being checked.
#[derive(Clone, Default)]
pub(crate) struct PartFault {
    pub(crate) part: String,
    pub(crate) message: String,
    pub(crate) els: Vec<Rc<Element>>,
}

/// part_fault returns a fault of part, located at elements els.
fn part_fault(part: &str, message: impl Into<String>, els: &[Rc<Element>]) -> PartFault {
    PartFault {
        part: part.to_string(),
        message: message.into(),
        els: els.to_vec(),
    }
}

/// ById are the elements that have each id.
type ById = BTreeMap<String, Vec<Rc<Element>>>;

impl Pkg {
    /// doc_root returns the root element of a parsed part.
    pub(crate) fn doc_root(&self, part: &str) -> Option<Rc<Element>> {
        self.doc(part)?.at(0)
    }

    /// addAll appends part faults faults to the package findings.
    pub(crate) fn add_all(&self, faults: &[PartFault]) {
        for f in faults {
            self.add(&f.part, &f.message, &f.els);
        }
    }

    /// checkComments checks comments, their anchors and the comment extension
    /// parts, and returns the comment ids.
    pub(crate) fn check_comments(&self, main: &str, stories: &[Story]) -> BTreeMap<String, bool> {
        let mut comment_ids = BTreeMap::new();
        let mut order: Vec<String> = Vec::new(); // the comment ids in document order
        let mut comments = ById::new();
        let mut last_para = HashSet::new(); // the paraId of each comment's last paragraph
        let comments_part = self.adopted_part(main, &type_is(ctypes::REL_COMMENTS), "comments.xml");
        let mut faults = Vec::new();
        if let Some(part) = &comments_part
            && let Some(root) = self.doc_root(part)
        {
            for c in children_of(&root) {
                if !c.is(W_NS, "comment") {
                    continue;
                }
                let id = c.attr_or(W_NS, "id").to_string();
                if comment_ids.insert(id.clone(), true).is_none() {
                    order.push(id.clone());
                }
                if let Some(last) = visible(&c).filter(|q| q.is(W_NS, "p")).last()
                    && let Some(para) = last.attr(W14_NS, "paraId")
                {
                    last_para.insert(to_upper(para));
                }
                comments.entry(id).or_default().push(c);
            }
            let dup = repeated(&comments);
            if !dup.is_empty() {
                faults.push(part_fault(part, "duplicate w:comment id", &dup));
            }
        }
        let mut referenced = HashSet::new();
        for s in stories {
            let Some(root) = self.doc_root(&s.part) else {
                continue;
            };
            for n in visible(&root) {
                if n.is(W_NS, "commentReference") {
                    let id = n.attr_or(W_NS, "id").to_string();
                    if !comment_ids.contains_key(&id) {
                        faults.push(part_fault(
                            &s.part,
                            "commentReference names no w:comment",
                            &[n],
                        ));
                    }
                    referenced.insert(id);
                }
            }
        }
        if let Some(part) = &comments_part {
            // In document order: findings reach the gate's refusals in the
            // order found.
            for id in &order {
                if !referenced.contains(id) {
                    faults.push(part_fault(
                        part,
                        "w:comment has no commentReference",
                        &comments[id],
                    ));
                }
            }
        }

        if let Some(part) = self.adopted_part(
            main,
            &type_is(ctypes::REL_COMMENTS_EXTENDED),
            "commentsExtended.xml",
        ) && let Some(root) = self.doc_root(&part)
        {
            let mut entries = Vec::new();
            let mut own = ById::new();
            for c in children_of(&root) {
                if c.is(W15_NS, "commentEx") {
                    own.entry(to_upper(c.attr_or(W15_NS, "paraId")))
                        .or_default()
                        .push(c.clone());
                    entries.push(c);
                }
            }
            for e in entries {
                if !last_para.contains(&to_upper(e.attr_or(W15_NS, "paraId"))) {
                    faults.push(part_fault(
                        &part,
                        "commentEx paraId is not the last paragraph of a comment",
                        std::slice::from_ref(&e),
                    ));
                }
                if let Some(parent) = e.attr(W15_NS, "paraIdParent")
                    && !own.contains_key(&to_upper(parent))
                {
                    faults.push(part_fault(
                        &part,
                        "commentEx paraIdParent names no commentEx",
                        std::slice::from_ref(&e),
                    ));
                }
            }
            let dup = repeated(&own);
            if !dup.is_empty() {
                faults.push(part_fault(&part, "duplicate commentEx paraId", &dup));
            }
        }

        let mut durable = ById::new();
        if let Some(part) =
            self.adopted_part(main, &type_is(ctypes::REL_COMMENTS_IDS), "commentsIds.xml")
            && let Some(root) = self.doc_root(&part)
        {
            for e in children_of(&root) {
                if !e.is(W16CID_NS, "commentId") {
                    continue;
                }
                if !last_para.contains(&to_upper(e.attr_or(W16CID_NS, "paraId"))) {
                    faults.push(part_fault(
                        &part,
                        "commentId paraId is not the last paragraph of a comment",
                        std::slice::from_ref(&e),
                    ));
                }
                let v = e.attr_or(W16CID_NS, "durableId").to_string();
                if !is_hex8_below(&v, 0x7FFF_FFFF) || hex_value(&v) == 0 {
                    faults.push(part_fault(
                        &part,
                        "durableId is not eight hex digits in (0, 7FFFFFFF)",
                        std::slice::from_ref(&e),
                    ));
                }
                durable.entry(to_upper(&v)).or_default().push(e);
            }
            let dup = repeated(&durable);
            if !dup.is_empty() {
                faults.push(part_fault(&part, "duplicate durableId", &dup));
            }
        }
        if let Some(part) = self.adopted_part(
            main,
            &type_is(ctypes::REL_COMMENTS_EXTENSIBLE),
            "commentsExtensible.xml",
        ) && let Some(root) = self.doc_root(&part)
        {
            for e in children_of(&root) {
                if e.is(W16CEX_NS, "commentExtensible")
                    && !durable.contains_key(&to_upper(e.attr_or(W16CEX_NS, "durableId")))
                {
                    faults.push(part_fault(
                        &part,
                        "commentExtensible durableId is not in commentsIds",
                        &[e],
                    ));
                }
            }
        }
        self.add_all(&faults);
        comment_ids
    }
}

/// hexValue parses v as hexadecimal, returning zero on failure.
pub(crate) fn hex_value(v: &str) -> u64 {
    gostd::strconv::parse_uint(v, 16, 64).unwrap_or(0)
}

impl Pkg {
    /// checkStyles checks style definitions. References from stories to
    /// undefined styles are not checked: Word falls back to the default style,
    /// and the engine's comments name CommentText and CommentReference without
    /// defining them.
    pub(crate) fn check_styles(&self, main: &str) {
        let Some(part) = self.first_target(main, &type_is(ctypes::REL_STYLES)) else {
            return;
        };
        let Some(root) = self.doc_root(&part) else {
            return;
        };
        let mut ids = ById::new();
        let mut styles = Vec::new();
        for c in children_of(&root) {
            if c.is(W_NS, "style") {
                ids.entry(c.attr_or(W_NS, "styleId").to_string())
                    .or_default()
                    .push(c.clone());
                styles.push(c);
            }
        }
        let mut faults = Vec::new();
        let dup = repeated(&ids);
        if !dup.is_empty() {
            faults.push(at("duplicate styleId", &dup));
        }
        for s in styles {
            for name in ["basedOn", "next", "link"] {
                let Some(r) = s.first_child(W_NS, name) else {
                    continue;
                };
                if r.attr(W_NS, "val").is_some_and(|v| !ids.contains_key(v)) {
                    faults.push(at(format!("style {name} names no style"), &[r]));
                }
            }
        }
        self.add_faults(&part, &faults);
    }

    /// checkSections validates section header and footer references.
    pub(crate) fn check_sections(&self, main: &str) {
        let Some(root) = self.doc_root(main) else {
            return;
        };
        let mut faults = Vec::new();
        for section in visible(&root) {
            if !section.is(W_NS, "sectPr") {
                continue;
            }
            for name in ["headerReference", "footerReference"] {
                let mut seen = HashSet::new();
                for c in children_of(&section) {
                    if !c.is(W_NS, name) {
                        continue;
                    }
                    let t = c
                        .attr(W_NS, "type")
                        .map_or("default".to_string(), |t| t.to_string());
                    if !seen.insert(t) {
                        faults.push(at(format!("duplicate {name} type in a section"), &[c]));
                    }
                }
            }
        }
        self.add_faults(main, &faults);
    }

    /// checkNumbering validates numbering definitions and references.
    pub(crate) fn check_numbering(&self, main: &str, numbered: &[String]) {
        let mut nums = ById::new();
        let mut faults = Vec::new();
        if let Some(part) =
            self.adopted_part(main, &type_is(ctypes::REL_NUMBERING), "numbering.xml")
            && let Some(root) = self.doc_root(&part)
        {
            let mut abstracts = ById::new();
            for a in children_of(&root) {
                if !a.is(W_NS, "abstractNum") {
                    continue;
                }
                let mut levels = HashSet::new();
                for l in children_of(&a) {
                    if l.is(W_NS, "lvl") && !levels.insert(l.attr_or(W_NS, "ilvl").to_string()) {
                        faults.push(part_fault(
                            &part,
                            "duplicate lvl ilvl in an abstractNum",
                            &[l],
                        ));
                    }
                }
                abstracts
                    .entry(a.attr_or(W_NS, "abstractNumId").to_string())
                    .or_default()
                    .push(a);
            }
            let dup = repeated(&abstracts);
            if !dup.is_empty() {
                faults.push(part_fault(&part, "duplicate abstractNumId", &dup));
            }
            for n in children_of(&root) {
                if !n.is(W_NS, "num") {
                    continue;
                }
                let named = n.first_child(W_NS, "abstractNumId");
                if !named.is_some_and(|r| {
                    r.attr(W_NS, "val")
                        .is_some_and(|v| abstracts.contains_key(v))
                }) {
                    faults.push(part_fault(
                        &part,
                        "w:num names no abstractNum",
                        std::slice::from_ref(&n),
                    ));
                }
                nums.entry(n.attr_or(W_NS, "numId").to_string())
                    .or_default()
                    .push(n);
            }
            let dup = repeated(&nums);
            if !dup.is_empty() {
                faults.push(part_fault(&part, "duplicate w:num numId", &dup));
            }
        }
        for part in numbered {
            let Some(root) = self.doc_root(part) else {
                continue;
            };
            for num_pr in visible(&root) {
                if !num_pr.is(W_NS, "numPr") {
                    continue;
                }
                if let Some(n) = num_pr.first_child(W_NS, "numId")
                    && n.attr(W_NS, "val")
                        .is_some_and(|v| v != "0" && !nums.contains_key(v))
                {
                    faults.push(part_fault(
                        part,
                        "numPr numId names no w:num",
                        std::slice::from_ref(&num_pr),
                    ));
                }
                if let Some(l) = num_pr.first_child(W_NS, "ilvl")
                    && !l
                        .attr(W_NS, "val")
                        .is_some_and(|v| matches!(v.as_bytes(), [b'0'..=b'8']))
                {
                    faults.push(part_fault(part, "numPr ilvl is outside 0-8", &[num_pr]));
                }
            }
        }
        self.add_all(&faults);
    }

    /// checkNotes validates footnote and endnote references and settings.
    pub(crate) fn check_notes(&self, main: &str, stories: &[Story]) {
        let settings = self.adopted_part(main, &type_is(ctypes::REL_SETTINGS), "settings.xml");
        let mut faults = Vec::new();
        for (kind, rel) in [
            ("footnote", ctypes::REL_FOOTNOTES),
            ("endnote", ctypes::REL_ENDNOTES),
        ] {
            let mut ids = HashSet::new();
            if let Some(root) = self
                .first_target(main, &type_is(rel))
                .and_then(|notes| self.doc_root(&notes))
            {
                for c in children_of(&root) {
                    if c.is(W_NS, kind) {
                        ids.insert(c.attr_or(W_NS, "id").to_string());
                    }
                }
            }
            let reference = format!("{kind}Reference");
            for s in stories {
                let Some(root) = self.doc_root(&s.part) else {
                    continue;
                };
                for n in visible(&root) {
                    if n.is(W_NS, &reference) && !ids.contains(n.attr_or(W_NS, "id")) {
                        faults.push(part_fault(
                            &s.part,
                            format!("{kind}Reference names no w:{kind}"),
                            &[n],
                        ));
                    }
                }
            }
            // Separator notes named by the document-wide note properties.
            let Some(settings) = &settings else { continue };
            let Some(root) = self.doc_root(settings) else {
                continue;
            };
            if let Some(props) = root.first_child(W_NS, &format!("{kind}Pr")) {
                for note in children_of(&props) {
                    if note.is(W_NS, kind) && !ids.contains(note.attr_or(W_NS, "id")) {
                        faults.push(part_fault(
                            settings,
                            format!("settings {kind}Pr names no w:{kind}"),
                            &[note],
                        ));
                    }
                }
            }
        }
        self.add_all(&faults);
    }
}
