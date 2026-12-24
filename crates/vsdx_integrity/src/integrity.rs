use gostd::{bail, errorf};
use ooxml_ctypes::{
    CTMS_VISIO_DRAWING_MACRO_ENABLED_MAIN, CTMS_VISIO_DRAWING_MAIN, CTMS_VISIO_MASTER,
    CTMS_VISIO_MASTERS, CTMS_VISIO_PAGE, CTMS_VISIO_PAGES,
};
use ooxml_tree::{Document, Node};
use std::cmp::Ordering;
use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use vsdx_vsd::{
    ELEM_CONNECT, ELEM_CONNECTS, ELEM_SHAPE, ELEM_SHAPES, master_id, page_id, shape_id,
};

/// Finding is one structural defect: its kind (duplicate-shape-id,
/// dangling-connect, unresolved-master, unresolved-style,
/// duplicate-page-id, unresolved-backpage, duplicate-override,
/// duplicate-rel, missing-part, kind-mismatch), the part and the
/// nearest address, and a sentence.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Finding {
    pub kind: String,
    pub part: String,
    pub at: String,
    pub detail: String,
}

/// reason is the class of a finding's kind as a `defect` hazard names it
/// (plan::DEFECT_REASONS): package for a part, content type or relationship
/// at fault, integrity for an id or reference inside the drawing.
pub fn reason(kind: &str) -> &'static str {
    match kind {
        "duplicate-override" | "duplicate-rel" | "missing-part" | "kind-mismatch" => "package",
        _ => "integrity",
    }
}

/// checker holds the state of one Check run: the package and its
/// document, the masters' shape sets, and the findings so far.
pub(crate) struct Checker {
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) d: Rc<vsdx_doc::Document>,
    pub(crate) doc_part: String,
    pub(crate) pages_part: String,
    pub(crate) masters_part: String,
    pub(crate) master_ids: HashSet<u32>,
    pub(crate) master_shapes: HashMap<u32, HashSet<u32>>,
    pub(crate) visited: HashSet<String>,
    pub(crate) findings: Vec<Finding>,
}

/// Check returns every finding in the package, sorted by part then at.
/// It opens the package with doc.Open, so a package with no Visio
/// document relationship or a malformed document part is an error, as
/// doc.Open reports; a malformed page or master part is skipped (the
/// document reader already notes it, and no finding kind covers it).
/// Chunk G1.
pub fn check(p: Option<&Rc<opc::Package>>) -> std::result::Result<Vec<Finding>, gostd::Error> {
    let Some(p) = p else {
        bail!("vsdx: integrity: no package");
    };
    let d = vsdx_doc::open(p).map_err(|err| errorf!(wrap err; "vsdx: integrity: {err}"))?;
    let doc_part = d.part.borrow().clone();
    let master_ids = d.masters.borrow().iter().map(|m| m.id).collect();
    let mut c = Checker {
        pkg: p.clone(),
        pages_part: part_by_rel_type(p, &doc_part, ooxml_ctypes::REL_PAGES),
        masters_part: part_by_rel_type(p, &doc_part, ooxml_ctypes::REL_MASTERS),
        master_ids,
        doc_part,
        d,
        master_shapes: HashMap::new(),
        visited: HashSet::new(),
        findings: Vec::new(),
    };
    c.check_content_types();
    c.check_rels();
    c.check_kind();
    c.check_lists();
    c.check_masters();
    c.check_pages();
    c.findings.sort_by(compare_findings);
    Ok(c.findings)
}

/// compareFindings orders findings by part, then at, then kind and
/// detail, so findings sharing a part and address are deterministic.
pub(crate) fn compare_findings(a: &Finding, b: &Finding) -> Ordering {
    (&a.part, &a.at, &a.kind, &a.detail).cmp(&(&b.part, &b.at, &b.kind, &b.detail))
}

impl Checker {
    /// add records one finding of kind at at in part.
    pub(crate) fn add(&mut self, kind: &str, part: &str, at: &str, detail: String) {
        self.findings.push(Finding {
            kind: kind.to_string(),
            part: part.to_string(),
            at: at.to_string(),
            detail,
        });
    }

    /// checkContentTypes reports a duplicate Override for one part in
    /// [Content_Types].xml.
    pub(crate) fn check_content_types(&mut self) {
        let types = self
            .pkg
            .part(opc::CONTENT_TYPES_NAME)
            .and_then(|pt| pt.tree());
        let Some(root) = types
            .ok()
            .and_then(|doc| doc.root())
            .filter(|root| root.local() == "Types")
        else {
            return;
        };
        // The first spelling of each part, and whether it is reported.
        let mut seen: HashMap<String, (String, bool)> = HashMap::new();
        for elem in root.elements_seq() {
            if !elem.is(root.space(), "Override") {
                continue;
            }
            let Some(part_name) = elem.attr("PartName").filter(|v| !v.is_empty()) else {
                continue;
            };
            match seen.entry(opc::part_key(&part_name)) {
                Entry::Vacant(e) => {
                    e.insert((part_name.into_owned(), false));
                }
                Entry::Occupied(mut e) => {
                    let (first, emitted) = e.get_mut();
                    if !std::mem::replace(emitted, true) {
                        let detail = format!(
                            "part {first} has more than one Override in /[Content_Types].xml"
                        );
                        self.add("duplicate-override", opc::CONTENT_TYPES_NAME, first, detail);
                    }
                }
            }
        }
    }

    /// checkRels reports a relationship whose target part is missing and a
    /// second relationship of one source to the same target with the same
    /// type.
    pub(crate) fn check_rels(&mut self) {
        let mut sources = vec!["/".to_string()];
        sources.extend(self.pkg.names());
        for source in &sources {
            let Ok(rels) = self.pkg.rels(source) else {
                continue;
            };
            // The first id of each target and type, and whether it is reported.
            let mut seen: HashMap<(String, String), (String, bool)> = HashMap::new();
            for rel in rels.all() {
                if rel.external() {
                    continue;
                }
                let Ok(target) = rels.target_part(&rel) else {
                    continue;
                };
                if !self.pkg.has(&target) {
                    let detail = format!(
                        "relationship {} of {source} targets missing part {target}",
                        rel.id
                    );
                    self.add("missing-part", &rels.name(), &target, detail);
                }
                match seen.entry((
                    opc::part_key(&target),
                    ooxml_ctypes::last(&rel.type_).to_string(),
                )) {
                    Entry::Vacant(e) => {
                        e.insert((rel.id, false));
                    }
                    Entry::Occupied(mut e) => {
                        let (first, emitted) = e.get_mut();
                        if !std::mem::replace(emitted, true) {
                            let detail = format!(
                                "source {source} has relationships {first} and {} of one type to {target}",
                                rel.id
                            );
                            self.add("duplicate-rel", &rels.name(), &target, detail);
                        }
                    }
                }
            }
        }
    }

    /// checkKind reports a document, pages, page, masters or master part
    /// whose Override content type does not match the Visio kind it is.
    ///
    /// Only an Override is judged: a part that relies on the xml Default
    /// (application/xml) is not a mismatch, and the document check runs
    /// only for a drawing, whose two content types are the S0 constants.
    pub(crate) fn check_kind(&mut self) {
        let Ok(ct) = self.pkg.content_types() else {
            return;
        };
        let override_ = |part: &str| {
            if part.is_empty() {
                None
            } else {
                ct.override_(part)
            }
        };
        if self.d.kind.get() == vsdx_doc::DRAWING {
            let part = self.doc_part.clone();
            if let Ok(got) = self.pkg.part(&part).and_then(|pt| pt.content_type())
                && !matches!(
                    got.as_str(),
                    "" | CTMS_VISIO_DRAWING_MAIN | CTMS_VISIO_DRAWING_MACRO_ENABLED_MAIN
                )
            {
                let detail =
                    format!("document part content type {got} does not match the drawing kind");
                self.add("kind-mismatch", &part, &part, detail);
            }
        }
        let part = self.pages_part.clone();
        if let Some(got) = override_(&part).filter(|got| got != CTMS_VISIO_PAGES) {
            self.add(
                "kind-mismatch",
                &part,
                &part,
                format!("pages part content type {got} is not the Visio pages type"),
            );
        }
        let part = self.masters_part.clone();
        if let Some(got) = override_(&part).filter(|got| got != CTMS_VISIO_MASTERS) {
            self.add(
                "kind-mismatch",
                &part,
                &part,
                format!("masters part content type {got} is not the Visio masters type"),
            );
        }
        let d = self.d.clone();
        for e in d.pages.borrow().iter() {
            if let Some(got) = override_(&e.part).filter(|got| got != CTMS_VISIO_PAGE) {
                let detail = format!("page part content type {got} is not the Visio page type");
                self.add("kind-mismatch", &e.part, &page_id(e.id, 1), detail);
            }
        }
        for e in d.masters.borrow().iter() {
            if let Some(got) = override_(&e.part).filter(|got| got != CTMS_VISIO_MASTER) {
                let detail = format!("master part content type {got} is not the Visio master type");
                self.add("kind-mismatch", &e.part, &master_id(e.id), detail);
            }
        }
    }

    /// checkLists reports duplicate page IDs, pages with no part, a
    /// BackPage naming no page, and style IDs of page sheets and style
    /// sheets that resolve to no style sheet.
    pub(crate) fn check_lists(&mut self) {
        let d = self.d.clone();
        let pages_part = self.pages_part.clone();
        let page_ids: HashSet<u32> = d.pages.borrow().iter().map(|e| e.id).collect();
        let mut counts: HashMap<u32, i64> = HashMap::new();
        for e in d.pages.borrow().iter() {
            let dup = counts.entry(e.id).or_default();
            *dup += 1;
            let at = page_id(e.id, *dup);
            if *dup == 2 {
                let detail = format!("page ID {} is used by more than one page", e.id);
                self.add("duplicate-page-id", &pages_part, &page_id(e.id, 1), detail);
            }
            if e.part.is_empty() {
                self.add(
                    "missing-part",
                    &pages_part,
                    &at,
                    format!("{at} has no part: its Rel does not resolve"),
                );
            }
            if e.has_back && !page_ids.contains(&e.back_page) {
                let detail = format!("{at} has BackPage {}, which names no page", e.back_page);
                self.add("unresolved-backpage", &pages_part, &at, detail);
            }
            if let Some(sheet) = e.page_sheet {
                self.check_styles(sheet, &pages_part, &at);
            }
        }
        let masters_part = self.masters_part.clone();
        for e in d.masters.borrow().iter() {
            if e.part.is_empty() {
                let at = master_id(e.id);
                self.add(
                    "missing-part",
                    &masters_part,
                    &at,
                    format!("{at} has no part: its Rel does not resolve"),
                );
            }
        }
        let part = self.doc_part.clone();
        let styles = d.styles.borrow();
        for ss in styles.values() {
            for (name, id, present) in [
                ("LineStyle", ss.line_style, ss.has_line),
                ("FillStyle", ss.fill_style, ss.has_fill),
                ("TextStyle", ss.text_style, ss.has_text),
            ] {
                if present && !styles.contains_key(&id) {
                    let detail = format!(
                        "style sheet {} has {name} {id}, which names no style sheet",
                        ss.id
                    );
                    self.add("unresolved-style", &part, &part, detail);
                }
            }
        }
    }

    /// checkStyles reports a LineStyle, FillStyle or TextStyle attribute
    /// of elem that names no style sheet of the document.
    pub(crate) fn check_styles(&mut self, elem: Node, part: &str, at: &str) {
        for name in ["LineStyle", "FillStyle", "TextStyle"] {
            if let Some(id) = attr_uint(elem, name)
                && !self.d.styles.borrow().contains_key(&id)
            {
                self.add(
                    "unresolved-style",
                    part,
                    at,
                    format!("{at} has {name} {id}, which names no style sheet"),
                );
            }
        }
    }

    /// checkMasters walks every master's contents once, recording its
    /// shape IDs for the pages' MasterShape checks.
    pub(crate) fn check_masters(&mut self) {
        let masters = self.d.masters.borrow().clone();
        for e in &masters {
            if e.part.is_empty() || !self.visited.insert(opc::part_key(&e.part)) {
                continue;
            }
            let Ok(tree_doc) = self.d.master_contents(e.id) else {
                continue;
            };
            let mut st = ShapeState::default();
            self.walk_contents(tree_doc, &e.part, &master_id(e.id), false, &mut st);
            self.master_shapes.entry(e.id).or_insert(st.ids);
        }
    }

    /// checkPages walks every page's contents once.
    pub(crate) fn check_pages(&mut self) {
        let pages = self.d.pages.borrow().clone();
        let mut counts: HashMap<u32, i64> = HashMap::new();
        for e in &pages {
            let dup = counts.entry(e.id).or_default();
            *dup += 1;
            if e.part.is_empty() || !self.visited.insert(opc::part_key(&e.part)) {
                continue;
            }
            let Ok(tree_doc) = self.d.page_contents(Some(e)) else {
                continue;
            };
            self.walk_contents(
                tree_doc,
                &e.part,
                &page_id(e.id, *dup),
                true,
                &mut ShapeState::default(),
            );
        }
    }

    /// walkContents walks the shapes of one page or master contents tree
    /// and then its connects, in stored order.
    pub(crate) fn walk_contents(
        &mut self,
        tree_doc: Document,
        part: &str,
        container: &str,
        is_page: bool,
        st: &mut ShapeState,
    ) {
        let Some(root) = tree_doc.root() else {
            return;
        };
        let (mut shapes, mut connects) = (None, None);
        for child in root.elements_seq() {
            if is_main(child, ELEM_SHAPES) {
                shapes = Some(child);
            } else if is_main(child, ELEM_CONNECTS) {
                connects = Some(child);
            }
        }
        if let Some(shapes) = shapes {
            self.walk_shapes(shapes, part, container, None, is_page, st);
        }
        if let Some(connects) = connects {
            self.check_connects(connects, part, container, st);
        }
    }

    /// walkShapes walks the Shape elements of shapes, recursing into a
    /// shape's nested Shapes. master is the master of the enclosing
    /// instance (a shape's own Master overrides it for its children).
    pub(crate) fn walk_shapes(
        &mut self,
        shapes: Node,
        part: &str,
        container: &str,
        master: Option<u32>,
        is_page: bool,
        st: &mut ShapeState,
    ) {
        for child in shapes.elements_seq() {
            if !is_main(child, ELEM_SHAPE) {
                continue;
            }
            let id = attr_uint(child, "ID");
            let at = id.map_or_else(|| container.to_string(), |id| shape_id(container, id, 1));
            // A deleted shape (vsd.Deleted) is a marker, not a shape: Visio
            // gives every one the same ID (4294967295, several on one page
            // in the corpus's 60973.vsdx), so its ID neither repeats a
            // shape's nor names one.
            if let Some(id) = id.filter(|_| !vsdx_vsd::deleted(child)) {
                st.ids.insert(id);
                let count = st.counts.entry(id).or_default();
                *count += 1;
                if *count == 2 {
                    let detail =
                        format!("shape ID {id} is used by more than one shape on {container}");
                    self.add("duplicate-shape-id", part, &at, detail);
                }
            }
            let own = attr_uint(child, "Master");
            let eff_master = own.or(master);
            if let Some(own) = own.filter(|own| !self.master_ids.contains(own)) {
                self.add(
                    "unresolved-master",
                    part,
                    &at,
                    format!("{at} has Master {own}, which names no master"),
                );
            }
            if let Some(ms) = attr_uint(child, "MasterShape").filter(|_| is_page) {
                match eff_master {
                    None => self.add(
                        "unresolved-master",
                        part,
                        &at,
                        format!("{at} has MasterShape {ms} with no master"),
                    ),
                    Some(m)
                        if self
                            .master_shapes
                            .get(&m)
                            .is_some_and(|ids| !ids.contains(&ms)) =>
                    {
                        let detail = format!(
                            "{at} has MasterShape {ms}, which names no shape of master {m}"
                        );
                        self.add("unresolved-master", part, &at, detail);
                    }
                    Some(_) => {}
                }
            }
            self.check_styles(child, part, &at);
            for nested in child.elements_seq() {
                if is_main(nested, ELEM_SHAPES) {
                    self.walk_shapes(nested, part, container, eff_master, is_page, st);
                }
            }
        }
    }

    /// checkConnects reports a Connect whose FromSheet names no shape of
    /// the page. A Connect whose ToSheet names no shape is not a finding
    /// here: it is the read model's dangling_glue hazard (fixture V5's
    /// s4, whose end is glued to the absent s9), not a structural defect
    /// of the row itself.
    pub(crate) fn check_connects(
        &mut self,
        connects: Node,
        part: &str,
        container: &str,
        st: &ShapeState,
    ) {
        for child in connects.elements_seq() {
            if !is_main(child, ELEM_CONNECT) {
                continue;
            }
            if let Some(from) = attr_uint(child, "FromSheet").filter(|from| !st.ids.contains(from))
            {
                let detail = format!("Connect FromSheet {from} names no shape on {container}");
                self.add(
                    "dangling-connect",
                    part,
                    &shape_id(container, from, 1),
                    detail,
                );
            }
        }
    }
}

/// shapeState is the per-container shape ID state: ids holds every
/// shape ID seen, counts how often each was seen.
#[derive(Default)]
pub(crate) struct ShapeState {
    pub(crate) ids: HashSet<u32>,
    pub(crate) counts: HashMap<u32, i64>,
}

/// partByRelType returns the part that source's relationship of type
/// want targets, or "" when source has none that resolves.
pub(crate) fn part_by_rel_type(p: &Rc<opc::Package>, source: &str, want: &str) -> String {
    let Ok(rels) = p.rels(source) else {
        return String::new();
    };
    let found = rels
        .all()
        .into_iter()
        .filter(|rel| !rel.external() && ooxml_ctypes::is(&rel.type_, want));
    found
        .filter_map(|rel| rels.target_part(&rel).ok())
        .next()
        .unwrap_or_default()
}

/// isMain reports whether n is an element of local name in a Visio
/// main namespace (either spelling).
pub(crate) fn is_main(n: Node, local: &str) -> bool {
    vsdx_vsd::is_main(n.space()) && n.local() == local
}

/// attrUint parses element n's attribute name as a uint32, reporting
/// false when the attribute is absent or does not parse.
pub(crate) fn attr_uint(n: Node, name: &str) -> Option<u32> {
    let val = gostd::strconv::parse_uint(&n.attr(name)?, 10, 32).ok()?;
    u32::try_from(val).ok()
}
