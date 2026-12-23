use crate::*;
use ooxml_tree::{ScanNode, ScanStack, ScanVisitor};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use vsdx_formula::Named;

/// cellRef is a cell that refers to shapes or pages by name: a formula
/// with such references, or the SubAddress of a hyperlink into this
/// drawing (link).
#[derive(Clone, Debug)]
pub(crate) struct CellRef {
    pub(crate) part: Rc<str>,
    /// at is the address of the sheet that holds the cell: a shape
    /// ("page0/s5", "master2/s5"), a page, a master, or "document".
    pub(crate) at: Rc<str>,
    /// page is the page the cell is on, by its part ("" in a master or
    /// the document part): what a reference without a page is to.
    pub(crate) page: Rc<str>,
    pub(crate) page_id: u32,
    pub(crate) key: vsdx_sheet::Key,
    /// ord is the cell's place among the Cell elements of the part.
    pub(crate) ord: i64,
    /// text is the formula, or the SubAddress.
    pub(crate) text: String,
    pub(crate) link: bool,
    pub(crate) refs: Vec<Named>,
}

/// One part scanCells reads: its address, the ID of its page, and the page
/// entries when it is pages.xml.
struct ScanOf<'a> {
    part: &'a str,
    at: String,
    page: Option<u32>,
    list: &'a [vsdx_doc::PageEntry],
    res: &'a Rc<vsdx_inherit::Resolver>,
}

impl Workspace {
    /// scanCells calls visit for every cell of the drawing that refers to a
    /// shape or a page by name, in the working copy: the page parts, then
    /// pages.xml, the masters and the document part. Each part is read as a
    /// stream and none is kept, and a part that cannot be read ends at its
    /// fault: what it names further on is unknown.
    pub(crate) fn scan_cells(&self, visit: &mut dyn FnMut(CellRef)) {
        self.each_scan(&mut |of| self.scan_part(of, visit));
    }

    /// scanPageNames is scanCells for the cells that name a page. It keeps
    /// what it found in a part the plan has not changed, so a plan that
    /// renames many pages reads each such part once.
    pub(crate) fn scan_page_names(&self, visit: &mut dyn FnMut(CellRef)) {
        self.each_scan(&mut |of| {
            let Ok(modified) = self.pkg.part(of.part).and_then(|pt| pt.modified()) else {
                return;
            };
            let key = format!("{}{}", of.at, of.part);
            if !modified && let Some(refs) = self.page_refs.borrow().get(&key) {
                return refs.iter().for_each(|r| visit(r.clone()));
            }
            let mut refs = Vec::new();
            self.scan_part(of, &mut |r| {
                if r.link || r.refs.iter().any(|n| !n.page.is_empty()) {
                    refs.push(r);
                }
            });
            refs.iter().for_each(|r| visit(r.clone()));
            if !modified {
                self.page_refs.borrow_mut().insert(key, refs);
            }
        });
    }

    /// eachScan calls scan with each part scanCells reads, in its order.
    fn each_scan(&self, scan: &mut dyn FnMut(&ScanOf)) {
        let res = vsdx_inherit::new(&self.doc);
        let pages = self.doc.pages.borrow().clone();
        let mut scan = |part: &str, at: String, page: Option<u32>, list: &[vsdx_doc::PageEntry]| {
            if !part.is_empty() {
                scan(&ScanOf {
                    part,
                    at,
                    page,
                    list,
                    res: &res,
                });
            }
        };
        let mut counts: HashMap<u32, i64> = HashMap::new();
        for p in &pages {
            let dup = counts.entry(p.id).or_default();
            *dup += 1;
            scan(&p.part, vsdx_vsd::page_id(p.id, *dup), Some(p.id), &[]);
        }
        scan(&self.pages_part, "document".into(), None, &pages);
        for m in self.doc.masters.borrow().iter() {
            scan(&m.part, vsdx_vsd::master_id(m.id), None, &[]);
        }
        let masters = self.related_part(ooxml_ctypes::REL_MASTERS);
        scan(&masters, "document".into(), None, &[]);
        let part = self.doc.part.borrow().clone();
        scan(&part, "document".into(), None, &[]);
    }

    /// Streams one part to a cellScan that calls visit.
    fn scan_part(&self, of: &ScanOf, visit: &mut dyn FnMut(CellRef)) {
        let Some(text) = self.part_text(of.part) else {
            return;
        };
        let part: Rc<str> = of.part.into();
        let mut v = CellScan {
            pages: of.list,
            next: 0,
            dups: HashMap::new(),
            at: of.at.as_str().into(),
            page: of.page.map_or_else(|| "".into(), |_| part.clone()),
            page_id: of.page.unwrap_or(0),
            part,
            res: of.res.clone(),
            visit,
            ns: ScanStack::default(),
            open: Vec::new(),
            links: Vec::new(),
            ord: 0,
            shapes: HashMap::new(),
        };
        // What a part names past a fault is unknown: a defect the
        // drawing already has never blocks an edit elsewhere.
        ooxml_tree::scan_borrowed(&text, &mut v).ok();
    }

    /// relatedPart returns the first part the document part relates by
    /// relType, or "".
    fn related_part(&self, rel_type: &str) -> String {
        let Ok(rels) = self.pkg.rels(&self.doc.part.borrow()) else {
            return String::new();
        };
        rels.all()
            .iter()
            .filter(|rel| !rel.external() && ooxml_ctypes::is(&rel.type_, rel_type))
            .find_map(|rel| rels.target_part(rel).ok())
            .unwrap_or_default()
    }

    /// part_text returns the current content of part to stream, None when
    /// it cannot be read.
    pub(crate) fn part_text(&self, part: &str) -> Option<String> {
        let pt = self.pkg.part(part).ok()?;
        let bytes = pt.bytes();
        pt.forget();
        Some(String::from_utf8(bytes.ok()?).unwrap_or_else(|e| {
            // U+0001, which XML does not allow either, stops the scan
            // where the byte that is not UTF-8 would.
            let good = e.utf8_error().valid_up_to();
            String::from_utf8_lossy(&e.as_bytes()[..good]).into_owned() + "\u{1}"
        }))
    }
}

/// openElem is an open element of a cellScan: what it adds to the
/// address and the key of the cells in it.
#[derive(Clone)]
struct OpenElem {
    at: Rc<str>,
    page: Rc<str>,
    page_id: u32,
    key: vsdx_sheet::Key,
    /// master is the Master of the instance the open shape is in, and
    /// inherit whether the shape itself inherits from a shape of it:
    /// m_shape, or its top shape.
    master: Option<u32>,
    m_shape: Option<u32>,
    inherit: bool,
    deleted: bool,
    /// row is set for a Hyperlink row, whose cells are the last of links.
    row: bool,
}

/// linkRow is a Hyperlink row being read.
#[derive(Default)]
struct LinkRow {
    address: Option<String>,
    sub: Option<CellRef>,
}

/// cellScan is the visitor of scanCells over one part.
struct CellScan<'t, 's> {
    /// pages are the page entries for pages.xml, whose Page elements are
    /// they, and next is the next one's index.
    pages: &'s [vsdx_doc::PageEntry],
    next: usize,
    dups: HashMap<u32, i64>,
    part: Rc<str>,
    at: Rc<str>,
    page: Rc<str>,
    page_id: u32,
    res: Rc<vsdx_inherit::Resolver>,
    visit: &'s mut dyn FnMut(CellRef),
    ns: ScanStack<'t>,
    open: Vec<OpenElem>,
    links: Vec<LinkRow>,
    ord: i64,
    shapes: HashMap<u32, i64>,
}

impl<'t> ScanVisitor<'t> for CellScan<'t, '_> {
    /// Start opens element n: a page, a master or a shape sets the address,
    /// a section and a row the key, and a cell is reported.
    fn start(&mut self, n: ScanNode<'t>) -> gostd::Result<()> {
        self.ns.push(n);
        let mut e = match self.open.last() {
            Some(e) => OpenElem {
                row: false,
                ..e.clone()
            },
            None => OpenElem {
                at: self.at.clone(),
                page: self.page.clone(),
                page_id: self.page_id,
                key: no_row(""),
                master: None,
                m_shape: None,
                inherit: false,
                deleted: false,
                row: false,
            },
        };
        if vsdx_vsd::is_main(self.ns.space(n)) {
            self.enter(n, &mut e);
        }
        self.open.push(e);
        Ok(())
    }

    /// End closes the innermost element. At the end of a Hyperlink row its
    /// SubAddress is reported when the link is into this drawing: its
    /// Address, the shape's own or its master's, is empty.
    fn end(&mut self, _: ScanNode<'t>) -> gostd::Result<()> {
        self.ns.pop();
        let Some(e) = self.open.pop().filter(|e| e.row) else {
            return Ok(());
        };
        let LinkRow { address, sub } = self.links.pop().unwrap_or_default();
        let Some(sub) = sub else { return Ok(()) };
        let inherited = || {
            let own = vsdx_inherit::Shape::default();
            own.has_master.set(e.inherit && e.master.is_some());
            own.master.set(e.master.unwrap_or(0));
            own.has_m_shape.set(e.m_shape.is_some());
            own.master_shape.set(e.m_shape.unwrap_or(0));
            let ms = self.res.master_shape(Some(&own))?;
            let sheet = ms.sheet.borrow().clone()?;
            let cell = sheet.cell(&e.key.with_cell(vsdx_vsd::CELL_LINK_ADDRESS))?;
            Some(cell.v.to_string())
        };
        if address.or_else(inherited).unwrap_or_default().is_empty() {
            (self.visit)(sub);
        }
        Ok(())
    }

    /// Leaf ignores text and markup outside elements.
    fn leaf(&mut self, _: ScanNode<'t>) -> gostd::Result<()> {
        Ok(())
    }
}

/// The key of a section with no row.
fn no_row(section: &str) -> vsdx_sheet::Key {
    vsdx_sheet::Key {
        section: section.to_string().into(),
        section_ix: -1,
        row_ix: -1,
        ..Default::default()
    }
}

impl<'t> CellScan<'t, '_> {
    /// enter applies Visio element n to e, its own copy of its parent's
    /// state.
    fn enter(&mut self, n: ScanNode<'t>, e: &mut OpenElem) {
        match n.local() {
            vsdx_vsd::ELEM_PAGE => {
                // The page list and the part's Page elements are in one
                // order.
                if let Some(p) = self.pages.get(self.next)
                    && scan_id(n, "ID") == Some(p.id)
                {
                    let dup = self.dups.entry(p.id).or_default();
                    *dup += 1;
                    e.page = p.part.as_str().into();
                    e.page_id = p.id;
                    e.at = vsdx_vsd::page_id(p.id, *dup).into();
                    self.next += 1;
                }
            }
            vsdx_vsd::ELEM_MASTER => {
                if let Some(id) = scan_id(n, "ID") {
                    e.at = vsdx_vsd::master_id(id).into();
                }
            }
            vsdx_vsd::ELEM_SHAPE => {
                e.deleted = e.deleted || scan_deleted(n);
                if e.deleted {
                    return;
                }
                let master = scan_id(n, "Master");
                e.m_shape = scan_id(n, "MasterShape");
                e.inherit = master.is_some() || e.m_shape.is_some();
                e.master = master.or(e.master);
                if let Some(id) = scan_id(n, "ID") {
                    let dup = self.shapes.entry(id).or_default();
                    *dup += 1;
                    e.at = vsdx_vsd::shape_id(&self.at, id, *dup).into();
                }
                e.key = no_row("");
            }
            vsdx_vsd::ELEM_SECTION => {
                e.key = no_row(&n.attr("N").unwrap_or_default());
                if e.key.section == vsdx_vsd::SECTION_GEOMETRY {
                    e.key.section_ix = index_of(n, 0);
                }
            }
            vsdx_vsd::ELEM_ROW => {
                e.key.row = n.attr("N").unwrap_or_default().into_owned().into();
                if e.key.row.is_empty() {
                    e.key.row_ix = index_of(n, -1);
                }
                if e.key.section == vsdx_vsd::SECTION_HYPERLINK {
                    e.row = true;
                    self.links.push(LinkRow::default());
                }
            }
            vsdx_vsd::ELEM_CELL => self.cell(n, e),
            _ => {}
        }
    }

    /// cell reports cell n when its formula has references, and keeps the
    /// cells of a hyperlink for the end of its row.
    fn cell(&mut self, n: ScanNode<'t>, e: &OpenElem) {
        self.ord += 1;
        if e.deleted {
            return;
        }
        let name = n.attr("N").unwrap_or_default();
        let refer = |text: String, link: bool, refs: Vec<Named>| CellRef {
            part: self.part.clone(),
            at: e.at.clone(),
            page: e.page.clone(),
            page_id: e.page_id,
            key: vsdx_sheet::Key {
                cell: name.to_string().into(),
                ..e.key.clone()
            },
            ord: self.ord,
            text,
            link,
            refs,
        };
        if let Some(f) = n.attr("F") {
            let refs = vsdx_formula::references(&f);
            if !refs.is_empty() {
                let r = refer(f.into_owned(), false, refs);
                return (self.visit)(r);
            }
        }
        let v = n.attr("V");
        if self.links.is_empty() {
            return;
        }
        if name == vsdx_vsd::CELL_LINK_ADDRESS {
            if let Some(link) = self.links.last_mut() {
                link.address = v.map(|v| v.into_owned());
            }
        } else if name == vsdx_vsd::CELL_LINK_SUB_ADDRESS {
            let sub = v
                .filter(|v| !v.is_empty())
                .map(|v| refer(v.into_owned(), true, Vec::new()));
            if let Some(link) = self.links.last_mut() {
                link.sub = sub;
            }
        }
    }
}

/// The unsigned 32-bit number attribute name of n holds.
pub(crate) fn scan_id(n: ScanNode, name: &str) -> Option<u32> {
    let v = n.attr(name)?;
    gostd::strconv::parse_uint(&v, 10, 32)
        .ok()
        .map(|u| u as u32)
}

/// Whether shape n is a deletion marker (vsdx_vsd::deleted).
fn scan_deleted(n: ScanNode) -> bool {
    n.attr(vsdx_vsd::ATTR_DEL)
        .and_then(|v| vsdx_vsd::bool(&v))
        .unwrap_or(false)
}

/// indexOf returns the IX of n, or none when it has none that parses.
fn index_of(n: ScanNode, none: i64) -> i64 {
    n.attr("IX")
        .and_then(|v| gostd::strconv::parse_int(&v, 10, 32).ok())
        .unwrap_or(none)
}

/// pageNames finds pages by name, ignoring ASCII case.
#[derive(Clone, Default)]
pub(crate) struct PageNames {
    /// byName has the index of each page under its Name and NameU, in
    /// lower case; the first page with a name holds it.
    by_name: HashMap<String, usize>,
    /// lens are the lengths of the names.
    lens: BTreeSet<usize>,
    /// shared is set when two pages have one name.
    pub(crate) shared: bool,
}

impl PageNames {
    /// add gives index i the name.
    pub(crate) fn add(&mut self, name: &str, i: usize) {
        if !name.is_empty() {
            self.lens.insert(name.len());
            let at = *self.by_name.entry(ascii::lower(name)).or_insert(i);
            self.shared |= at != i;
        }
    }

    /// rename gives index i, which had the names was, the name alone.
    pub(crate) fn rename(&mut self, i: usize, was: &[String], name: &str) {
        for n in was {
            self.by_name.remove(&ascii::lower(n));
        }
        self.add(name, i);
    }

    /// match returns the index of the page that name names and the length
    /// of that page's name in it. A subaddress (link) is a page name, or a
    /// page name, "/" and a shape: the longest page name that fits.
    pub(crate) fn match_(&self, name: &str, link: bool) -> Option<(usize, usize)> {
        let name = ascii::lower(name);
        if let Some(&i) = self.by_name.get(&name) {
            return Some((i, name.len()));
        }
        if !link {
            return None;
        }
        self.lens.iter().rev().find_map(|&n| {
            if name.as_bytes().get(n) != Some(&b'/') {
                return None;
            }
            Some((*self.by_name.get(&name[..n])?, n))
        })
    }

    /// find returns the index of the page a reference names and the sheet
    /// it names there.
    pub(crate) fn find(&self, r: &Named) -> Option<(usize, String)> {
        let (i, n) = self.match_(&r.page, r.link)?;
        let sheet = r.page.get(n + 1..).unwrap_or(&r.sheet);
        Some((i, sheet.to_string()))
    }
}

impl Workspace {
    /// pageNamesNow returns the names of the drawing's pages.
    pub(crate) fn page_names_now(&self) -> PageNames {
        let mut names = PageNames::default();
        for (i, p) in self.doc.pages.borrow().iter().enumerate() {
            names.add(&p.name, i);
            names.add(&p.name_u, i);
        }
        names
    }
}

impl CellRef {
    /// named returns the references of the cell, a SubAddress as one.
    pub(crate) fn named(&self) -> Vec<Named> {
        if self.link {
            return vec![Named::link(&self.text)];
        }
        self.refs.clone()
    }
}
