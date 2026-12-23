use crate::*;
use gostd::strings;
use ooxml_ctypes as ctypes;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;

/// Check returns the error kinds of a .docx package, reading it within
/// opc.DefaultLimits.
pub fn check(data: &[u8]) -> Rc<Findings> {
    check_with_limits(data, opc::default_limits())
}

/// CheckWithLimits is Check with explicit reading limits; zero fields take
/// their opc.DefaultLimits value. An entry that exceeds a limit is a
/// finding, not an error.
pub fn check_with_limits(data: &[u8], l: opc::Limits) -> Rc<Findings> {
    check_(&unzip(data, with_defaults(l)), None)
}

/// check checks a package read by unzip. A nil scope checks every part, as docxdriver
/// did. Otherwise only the parts in scope and their partners are parsed
/// and checked part by part: the relationships parts (always), the main
/// document (whether it parses decides what runs), the sources of the
/// relationships parts in scope, and, when any WordprocessingML part that
/// refers to another is in scope, all of those (wmlParts), on which the
/// cross-part checks run. The package-level checks (container, content
/// types, relationships) always run. Findings of parts outside the scope
/// are incomplete; Gate compares scoped findings of two packages whose
/// out-of-scope parts are identical.
pub(crate) fn check_(a: &Rc<Archive>, scope: Option<&BTreeSet<String>>) -> Rc<Findings> {
    let findings = Rc::new(Findings::default());
    for f in &a.faults {
        findings.add(&f.part, &f.message, &[]);
    }
    if !a.ok {
        return findings;
    }
    let mut p = Pkg {
        archive: a.clone(),
        names: Vec::with_capacity(a.entries.len()),
        data: HashMap::new(),
        lower: HashMap::new(),
        defaults: HashMap::new(),
        overrides: HashMap::new(),
        rels: RefCell::default(),
        findings: findings.clone(),
        model: new_content_model(),
    };
    for (i, e) in a.entries.iter().enumerate() {
        p.lower
            .entry(strings::to_lower(&e.name))
            .or_insert_with(|| e.name.clone());
        p.names.push(e.name.clone());
        p.data.insert(e.name.clone(), i);
    }
    p.check_container();
    if !p.check_content_types() {
        return findings;
    }
    let expanded = match scope {
        None => {
            p.parse_xml_parts(&|_| true);
            None
        }
        Some(scope) => {
            p.parse_xml_parts(&is_rels_name);
            let (scope, main) = p.expand_scope(scope);
            p.parse_xml_parts(&|name| {
                (scope.contains(name) || name == main) && !is_rels_name(name)
            });
            Some(scope)
        }
    };
    let in_scope = |name: &str| expanded.as_ref().is_none_or(|s| s.contains(name));
    p.check_relationships();

    let Some(main) = p.main_part() else {
        return findings;
    };
    if p.doc(&main).is_none() {
        return findings;
    }
    for name in &p.names {
        if !in_scope(name) {
            continue;
        }
        let Some(d) = p.doc(name) else { continue };
        if !name.ends_with(".rels") {
            p.check_references(name);
        }
        p.check_markup_compatibility(name);
        check_schema(&d, name, &p.model, &findings);
    }
    if in_scope(&main) {
        p.check_wml(&main);
    }
    findings
}

/// isRelsName reports whether name ends in .rels.
pub(crate) fn is_rels_name(name: &str) -> bool {
    ascii::lower(name).ends_with(".rels")
}

impl Pkg {
    /// expandScope adds a scope's partners (see check), and the main document's
    /// parts when the package relationships changed, and returns the main
    /// document, which is parsed even when out of scope. The relationships
    /// parts are parsed.
    pub(crate) fn expand_scope(&self, scope: &BTreeSet<String>) -> (BTreeSet<String>, String) {
        let mut out = BTreeSet::new();
        for name in scope {
            out.insert(name.clone());
            if !is_rels_name(name) {
                continue;
            }
            if let Some(a) = rels_source(name).and_then(|source| self.actual(&source)) {
                out.insert(a);
            }
        }
        let Some(main) = self.main_part() else {
            return (out, String::new());
        };
        // A change to the package relationships can change which part is the
        // main document (main_part), so it brings the main document's parts
        // into scope.
        let package_rels = scope
            .iter()
            .any(|name| ascii::equal_fold(name, &rels_name("")));
        let wml = self.wml_parts(&main);
        if package_rels || wml.iter().any(|n| out.contains(n)) {
            out.extend(wml);
        }
        (out, main)
    }

    /// stories returns the parts holding the main document's stories.
    pub(crate) fn stories(&self, main: &str) -> Vec<Story> {
        let mut stories = vec![Story {
            part: main.to_string(),
            kind: "document".to_string(),
        }];
        for (rel, kind) in [
            (ctypes::REL_HEADER, "header"),
            (ctypes::REL_FOOTER, "footer"),
            (ctypes::REL_FOOTNOTES, "footnotes"),
            (ctypes::REL_ENDNOTES, "endnotes"),
        ] {
            for t in self.targets(main, &type_is(rel)) {
                if let Some(part) = self.actual(&t) {
                    stories.push(Story {
                        part,
                        kind: kind.to_string(),
                    });
                }
            }
        }
        if let Some(part) = self.adopted_part(main, &type_is(ctypes::REL_COMMENTS), "comments.xml")
        {
            stories.push(Story {
                part,
                kind: "comments".to_string(),
            });
        }
        stories
    }

    /// wmlParts returns every part the cross-part checks read: the stories, the
    /// styles, numbering and settings parts and the comment extension parts.
    pub(crate) fn wml_parts(&self, main: &str) -> Vec<String> {
        let mut out: Vec<String> = self.stories(main).into_iter().map(|s| s.part).collect();
        out.extend(
            self.targets(main, &type_is(ctypes::REL_STYLES))
                .iter()
                .filter_map(|t| self.actual(t)),
        );
        for (rel, file) in [
            (ctypes::REL_NUMBERING, "numbering.xml"),
            (ctypes::REL_SETTINGS, "settings.xml"),
            (ctypes::REL_COMMENTS_EXTENDED, "commentsExtended.xml"),
            (ctypes::REL_COMMENTS_IDS, "commentsIds.xml"),
            (ctypes::REL_COMMENTS_EXTENSIBLE, "commentsExtensible.xml"),
        ] {
            out.extend(self.adopted_part(main, &type_is(rel), file));
        }
        out
    }

    /// checkWML runs the WordprocessingML checks across the main document's
    /// stories and the parts they refer to.
    pub(crate) fn check_wml(&self, main: &str) {
        let stories = self.stories(main);
        let comment_ids = self.check_comments(main, &stories);
        self.check_styles(main);
        for s in &stories {
            let Some(d) = self.doc(&s.part) else { continue };
            let Some(root) = d.at(0) else { continue };
            if matches!(s.kind.as_str(), "footnotes" | "endnotes" | "comments") {
                for c in children_of(&root) {
                    if c.is(W_NS, "footnote") || c.is(W_NS, "endnote") || c.is(W_NS, "comment") {
                        self.check_story(&s.part, &c, &comment_ids);
                    }
                }
            } else {
                self.check_story(&s.part, &root, &comment_ids);
            }
            self.check_story_content(&s.part, &s.kind, &d);
            self.check_tables(&s.part, &d);
            self.check_ids(&s.part, &d);
        }
        self.check_paragraph_ids_across_parts(&stories);
        self.check_sections(main);
        let mut numbered: Vec<String> = stories.iter().map(|s| s.part.clone()).collect();
        numbered.extend(
            self.targets(main, &type_is(ctypes::REL_STYLES))
                .iter()
                .filter_map(|t| self.actual(t)),
        );
        self.check_numbering(main, &numbered);
        self.check_notes(main, &stories);
    }
}

/// story is a part holding WordprocessingML stories, and its kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Story {
    pub(crate) part: String,
    pub(crate) kind: String,
}

/// withDefaults fills unset OPC limits with the defaults.
pub(crate) fn with_defaults(l: opc::Limits) -> opc::Limits {
    let d = opc::default_limits();
    let or = |v: i64, d: i64| if v <= 0 { d } else { v };
    opc::Limits {
        max_part_size: or(l.max_part_size, d.max_part_size),
        max_total_size: or(l.max_total_size, d.max_total_size),
        max_ratio: or(l.max_ratio, d.max_ratio),
        ratio_min_size: or(l.ratio_min_size, d.ratio_min_size),
        max_entries: or(l.max_entries, d.max_entries),
    }
}

impl Pkg {
    /// checkContainer reports invalid part names and case-duplicate names.
    pub(crate) fn check_container(&self) {
        let mut seen: BTreeMap<String, i64> = BTreeMap::new();
        for name in &self.names {
            *seen.entry(strings::to_lower(name)).or_default() += 1;
            if part_name_fault(name) {
                self.findings.add(name, "package: invalid part name", &[]);
            }
        }
        for (n, _) in seen.iter().filter(|(_, c)| **c > 1) {
            self.add(
                n,
                "duplicate part name (part names are case-insensitive)",
                &[],
            );
        }
    }

    /// checkContentTypes validates the content types part and reports whether it parsed.
    pub(crate) fn check_content_types(&mut self) -> bool {
        let missing = "missing or malformed content types part";
        let Some(&raw) = self.data.get(CONTENT_TYPES_NAME) else {
            self.add(CONTENT_TYPES_NAME, missing, &[]);
            return false;
        };
        let (d, msg) = parse_part(self.archive.entries[raw].kept());
        let Some(d) = d.filter(|_| msg.is_empty()) else {
            self.findings
                .add(CONTENT_TYPES_NAME, &format!("xml: {msg}"), &[]);
            self.add(CONTENT_TYPES_NAME, missing, &[]);
            return false;
        };
        for n in d.elements() {
            if n.is(PKG_TYPES_NS, "Default") {
                let ext = strings::to_lower(n.attr_or("", "Extension"));
                let ct = n.attr_or("", "ContentType").to_string();
                if self.defaults.insert(ext, ct).is_some() {
                    self.add(
                        CONTENT_TYPES_NAME,
                        "duplicate content type Default extension",
                        &[n],
                    );
                }
            } else if n.is(PKG_TYPES_NS, "Override") {
                let part = strings::to_lower(n.attr_or("", "PartName"));
                let known = self.lower.contains_key(part.trim_start_matches('/'));
                let ct = n.attr_or("", "ContentType").to_string();
                if self.overrides.insert(part, ct).is_some() {
                    self.add(
                        CONTENT_TYPES_NAME,
                        "duplicate content type Override part name",
                        std::slice::from_ref(&n),
                    );
                }
                if !known {
                    self.add(
                        CONTENT_TYPES_NAME,
                        "content type Override names a missing part",
                        &[n],
                    );
                }
            }
        }
        self.findings
            .docs
            .borrow_mut()
            .insert(CONTENT_TYPES_NAME.to_string(), d);
        for name in &self.names {
            // Word parks deleted parts under [trash]/ without registering them.
            if name.ends_with('/') || name == CONTENT_TYPES_NAME || name.starts_with(TRASH_PREFIX) {
                continue;
            }
            if self.content_type(name).is_none() {
                self.add(name, "part has no content type", &[]);
            }
        }
        true
    }
}

/// isXMLContentType reports whether content type ct denotes XML.
pub(crate) fn is_xml_content_type(ct: &str) -> bool {
    let base = ascii::lower(strings::trim_space(ct.split(';').next().unwrap_or("")));
    base.ends_with("+xml") || base == ctypes::CT_APPLICATION_XML || base == "text/xml"
}

impl Pkg {
    /// parseXMLParts parses the XML parts filter admits, in zip order.
    pub(crate) fn parse_xml_parts(&self, filter: &dyn Fn(&str) -> bool) {
        for name in &self.names {
            if !filter(name)
                || name.ends_with('/')
                || name == CONTENT_TYPES_NAME
                || name.starts_with(TRASH_PREFIX)
            {
                continue;
            }
            if !is_xml_name(name)
                && !self
                    .content_type(name)
                    .is_some_and(|ct| is_xml_content_type(&ct))
            {
                continue;
            }
            let (d, msg) = parse_part(self.archive.entries[self.data[name]].kept());
            if !msg.is_empty() {
                self.findings.add(name, &format!("xml: {msg}"), &[]);
            }
            if let Some(d) = d {
                self.findings.docs.borrow_mut().insert(name.clone(), d);
            }
        }
    }

    /// checkRelationships validates every .rels part's targets and sources.
    pub(crate) fn check_relationships(&self) {
        for rels_part in &self.names {
            if !is_rels_name(rels_part) {
                continue;
            }
            let Some(source) = rels_source(rels_part) else {
                self.add(rels_part, "relationships part name has no source part", &[]);
                continue;
            };
            if !source.is_empty() && self.actual(&source).is_none() {
                self.add(rels_part, "relationships part has no source part", &[]);
            }
            let Some(d) = self.doc(rels_part) else {
                continue;
            };
            let mut ids: HashMap<String, Vec<Rc<Element>>> = HashMap::new();
            let mut faults = Vec::new();
            let mut order = Vec::new();
            for n in d.elements() {
                if !n.is(PKG_RELS_NS, "Relationship") {
                    continue;
                }
                let id = n.attr_or("", "Id").to_string();
                if !is_nc_name(&id) {
                    faults.push(at(
                        "relationship Id is not a valid xsd:ID",
                        std::slice::from_ref(&n),
                    ));
                }
                if n.attr("", "Type").is_none_or(|t| t.is_empty()) {
                    faults.push(at("relationship has no Type", std::slice::from_ref(&n)));
                }
                if n.attr("", "Target").is_none() {
                    faults.push(at("relationship has no Target", std::slice::from_ref(&n)));
                }
                if n.attr("", "TargetMode")
                    .is_some_and(|mode| mode != "External" && mode != "Internal")
                {
                    faults.push(at(
                        "relationship TargetMode is neither External nor Internal",
                        std::slice::from_ref(&n),
                    ));
                }
                let same = ids.entry(id.clone()).or_default();
                if same.is_empty() {
                    order.push(id);
                }
                same.push(n);
            }
            self.add_faults(rels_part, &faults);
            let dup: Vec<_> = order
                .iter()
                .map(|id| &ids[id])
                .filter(|els| els.len() > 1)
                .flatten()
                .cloned()
                .collect();
            if !dup.is_empty() {
                self.add(rels_part, "duplicate relationship Id", &dup);
            }
            let rels = self.relationships(&source);
            let mut single: BTreeMap<String, Vec<Rc<Element>>> = BTreeMap::new();
            for r in rels.iter() {
                if let Some(short) = single_instance(&r.rel_type) {
                    single
                        .entry(short.to_string())
                        .or_default()
                        .push(r.el.clone());
                }
            }
            for (k, els) in single.iter().filter(|(_, els)| els.len() > 1) {
                self.add(rels_part, &format!("more than one {k} relationship"), els);
            }
            for r in rels.iter() {
                let short = ctypes::last(&r.rel_type);
                let expected = expected_content_types(&r.rel_type);
                if r.external {
                    if expected.is_some() {
                        self.add(
                            rels_part,
                            &format!("relationship {short} must target a package part"),
                            std::slice::from_ref(&r.el),
                        );
                    }
                    continue;
                }
                let Some(actual) = self.actual(&r.target) else {
                    self.add(
                        rels_part,
                        &format!("relationship {short} targets a missing part"),
                        std::slice::from_ref(&r.el),
                    );
                    continue;
                };
                let ct = self.content_type(&actual);
                if let Some(expected) = expected
                    && !ct
                        .as_ref()
                        .is_some_and(|ct| expected.iter().any(|e| e == ct))
                {
                    let mut sorted = expected.to_vec();
                    sorted.sort_unstable();
                    let shown = ct.as_deref().unwrap_or("None");
                    let what = sorted.join(" or ");
                    self.add(&actual, &format!("content type {shown} is not what Word writes for {short} parts ({what})"), &[]);
                }
                if let Some(ct) =
                    ct.filter(|ct| r.rel_type == ctypes::REL_IMAGE && !is_image_type(ct))
                {
                    self.add(
                        &actual,
                        &format!("image relationship targets content type {ct}"),
                        &[],
                    );
                }
            }
        }
        if !self.names_main() {
            self.add("_rels/.rels", "no officeDocument relationship", &[]);
        }
    }
}

/// isImageType reports whether a content type's top-level media type is
/// image.
pub(crate) fn is_image_type(ct: &str) -> bool {
    ct.split_once('/').is_some_and(|(top, _)| top == "image")
}

/// referenceType returns the relationship type an r: attribute of e must
/// name, if any.
pub(crate) fn reference_type(e: &Element, attr: &str) -> Option<&'static str> {
    if e.is(W_NS, "headerReference") {
        Some(ctypes::REL_HEADER)
    } else if e.is(W_NS, "footerReference") {
        Some(ctypes::REL_FOOTER)
    } else if e.is(W_NS, "hyperlink") {
        Some(ctypes::REL_HYPERLINK)
    } else if e.is(W_NS, "altChunk") {
        Some(A_F_CHUNK_REL)
    } else if e.is(A_NS, "blip") && attr == "embed" {
        Some(ctypes::REL_IMAGE)
    } else {
        None
    }
}

impl Pkg {
    /// checkReferences reports dangling relationship references in part.
    pub(crate) fn check_references(&self, part: &str) {
        let Some(root) = self.doc_root(part) else {
            return;
        };
        let rels = self.relationships(part); // ids are distinct: the first wins
        let by_id: HashMap<&str, &Relationship> = rels.iter().map(|r| (r.id.as_str(), r)).collect();
        let mut faults = Vec::new();
        for n in visible(&root) {
            for a in n.attrs() {
                if a.ns != R_NS || a.value.is_empty() {
                    continue;
                }
                let (name, attr) = (&n.local, &a.local);
                let Some(r) = by_id.get(&*a.value) else {
                    faults.push(at(
                        format!("{name}/@r:{attr} names no relationship of this part"),
                        std::slice::from_ref(&n),
                    ));
                    continue;
                };
                if let Some(want) = reference_type(&n, attr).filter(|want| r.rel_type != *want) {
                    let (got, want) = (ctypes::last(&r.rel_type), ctypes::last(want));
                    faults.push(at(
                        format!("{name} r:id names a {got} relationship, not {want}"),
                        std::slice::from_ref(&n),
                    ));
                }
                if n.is(W_NS, "hyperlink") && !r.external {
                    faults.push(at(
                        "hyperlink relationship is not TargetMode=\"External\"",
                        std::slice::from_ref(&n),
                    ));
                }
            }
        }
        self.add_faults(part, &faults);
    }
}

/// visible yields e and its descendants in document order, without
/// mc:Fallback subtrees: Word reads one branch of mc:AlternateContent, and
/// textbox content repeated in the Fallback legitimately duplicates ids.
pub(crate) fn visible(e: &Element) -> impl Iterator<Item = Rc<Element>> {
    // A subtree is a run of the document's elements: skip each Fallback's.
    let (doc, mut i, end) = (e.doc.clone(), e.index, e.end.get());
    std::iter::from_fn(move || {
        while i < end {
            let n = doc.el(i)?;
            if !n.is(MC_NS, "Fallback") {
                i += 1;
                return Some(n);
            }
            i = n.end.get();
        }
        None
    })
}

impl Pkg {
    /// checkMarkupCompatibility validates markup-compatibility annotations in part.
    pub(crate) fn check_markup_compatibility(&self, part: &str) {
        let Some(d) = self.doc(part) else { return };
        let mut faults = Vec::new();
        // Prefix lists must name declared prefixes, on the raw tree.
        for n in d.elements() {
            if n.w && n.attributes.is_empty() {
                continue;
            }
            for name in ["Ignorable", "MustUnderstand", "ProcessContent"] {
                let Some(list) = n.attr(MC_NS, name) else {
                    continue;
                };
                for entry in strings::fields(list) {
                    let prefix = entry.split(':').next().unwrap_or("");
                    if n.lookup_prefix(prefix).is_none() {
                        faults.push(at(
                            format!("mc:{name} names undeclared prefix {prefix}"),
                            std::slice::from_ref(&n),
                        ));
                    }
                }
            }
            if let Some(list) = n.attr(MC_NS, "MustUnderstand") {
                for prefix in strings::fields(list) {
                    if let Some(uri) = n.lookup_prefix(prefix).filter(|uri| !understood(uri)) {
                        faults.push(at(
                            format!(
                                "mc:MustUnderstand names namespace Word does not understand {uri}"
                            ),
                            std::slice::from_ref(&n),
                        ));
                    }
                }
            }
            if n.is(MC_NS, "AlternateContent") && n.first_child(MC_NS, "Choice").is_none() {
                faults.push(at(
                    "mc:AlternateContent has no mc:Choice",
                    std::slice::from_ref(&n),
                ));
            }
            if n.is(MC_NS, "Choice") {
                for prefix in strings::fields(n.attr_or("", "Requires")) {
                    if n.lookup_prefix(prefix).is_none() {
                        faults.push(at(
                            format!("mc:Choice Requires names undeclared prefix {prefix}"),
                            std::slice::from_ref(&n),
                        ));
                    }
                }
            }
        }
        // Content in a namespace Word does not understand must be ignorable or
        // inside mc:AlternateContent; otherwise Word refuses the part. Custom
        // XML data parts carry arbitrary namespaces and are not MC-processed.
        if let Some(root) = d.at(0).filter(|root| root.ns == W_NS) {
            let mut ignorable = HashSet::new();
            for n in visible(&root) {
                if n.attributes.is_empty() {
                    continue;
                }
                for prefix in strings::fields(n.attr_or(MC_NS, "Ignorable")) {
                    ignorable.extend(n.lookup_prefix(prefix).map(|uri| uri.to_string()));
                }
            }
            let unknown = |ns: &str| {
                !(ns.is_empty()
                    || strings::same(ns, W_NS)
                    || ns == MC_NS
                    || ignorable.contains(ns)
                    || understood(ns))
            };
            for n in visible(&root) {
                if n.w && n.attributes.is_empty() {
                    continue;
                }
                // The names are read first: few elements have one to report.
                let mut foreign = std::iter::once(&n.ns)
                    .chain(n.attrs().iter().map(|a| &a.ns))
                    .filter(|ns| unknown(ns))
                    .peekable();
                if foreign.peek().is_none() || in_choice(&n) {
                    continue;
                }
                for ns in foreign {
                    faults.push(at(
                        format!("non-ignorable unknown namespace {ns}"),
                        std::slice::from_ref(&n),
                    ));
                }
            }
        }
        self.add_faults(part, &faults);
    }
}

/// inChoice reports whether n lies inside an mc:Choice element.
pub(crate) fn in_choice(n: &Element) -> bool {
    std::iter::successors(n.up(), |a| a.up()).any(|a| a.is(MC_NS, "Choice"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_types_are_classified() {
        for ct in [
            "application/xml",
            "Text/XML; charset=utf-8",
            " application/a+XML ;x",
        ] {
            assert!(is_xml_content_type(ct), "{ct}");
        }
        for ct in ["", "text/plain", "application/xml2", "image/svg"] {
            assert!(!is_xml_content_type(ct), "{ct}");
        }
        assert!(is_image_type("image/png"));
        assert!(!is_image_type("image"));
        assert!(!is_image_type("Image/png"));
    }

    #[test]
    fn unset_limits_take_the_defaults() {
        let d = opc::default_limits();
        assert_eq!(
            with_defaults(opc::Limits {
                max_ratio: -1,
                ..Default::default()
            }),
            d
        );
        assert_eq!(
            with_defaults(opc::Limits {
                max_entries: 3,
                ..Default::default()
            }),
            opc::Limits {
                max_entries: 3,
                ..d
            }
        );
    }
}
