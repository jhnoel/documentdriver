use crate::*;
use gostd::ErrorValue;
use ooxml_tree::Document;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// Check checks the workbook in data and returns what it found. It never
/// fails: a package, part or sheet that cannot be read is a finding, and
/// the rest is checked as far as it can be. It reads the package with
/// opc.DefaultLimits.
pub fn check(data: &(impl opc::Input + ?Sized)) -> Rc<Findings> {
    check_with_limits(data, opc::default_limits())
}

/// CheckWithLimits is Check with explicit reading limits.
pub fn check_with_limits(data: &(impl opc::Input + ?Sized), l: opc::Limits) -> Rc<Findings> {
    let f = Rc::new(Findings::default());
    match opc::open_shared(&data.shared(), l) {
        Ok(pkg) => check_package_into(&f, &pkg),
        Err(err) => f.add(PACKAGE_UNREADABLE, "", "", &err.to_string()),
    }
    f
}

/// CheckPackage checks an open package.
pub fn check_package(pkg: &Rc<opc::Package>) -> Rc<Findings> {
    let f = Rc::new(Findings::default());
    check_package_into(&f, pkg);
    f
}

/// CheckPackageInto adds the findings of pkg to f.
pub fn check_package_into(f: &Rc<Findings>, pkg: &Rc<opc::Package>) {
    Checker {
        f: f.clone(),
        pkg: pkg.clone(),
        ct: None,
        mark: None,
        scope: None,
    }
    .run();
}

/// openChecked opens data with the default reading limits, returning the
/// package and its findings: an Err when the package cannot be opened, and
/// the findings hold the PackageUnreadable finding.
pub(crate) fn open_checked(
    data: &(impl opc::Input + ?Sized),
) -> std::result::Result<(Rc<opc::Package>, Rc<Findings>), Rc<Findings>> {
    let f = Rc::new(Findings::default());
    match opc::open_shared(&data.shared(), opc::default_limits()) {
        Ok(pkg) => Ok((pkg, f)),
        Err(err) => {
            f.add(PACKAGE_UNREADABLE, "", "", &err.to_string());
            Err(f)
        }
    }
}

#[derive(Clone)]
pub(crate) struct Checker {
    pub(crate) f: Rc<Findings>,
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) ct: Option<Rc<opc::ContentTypes>>,
    /// mark, when not nil, is called where the working set is largest (a
    /// worksheet scanned, its state still held): the memory test's checkpoint.
    pub(crate) mark: Option<Rc<dyn Fn(&str)>>,
    /// scope, when not nil, holds the part keys of the worksheets (and
    /// their tables) checked; the rest are skipped (CheckScoped).
    pub(crate) scope: Option<BTreeSet<String>>,
}

/// sheetInfo is a sheet of the workbook.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct SheetInfo {
    pub(crate) name: String,
    pub(crate) part: String,
    /// a worksheet, not a chart or dialog sheet
    pub(crate) is_cell: bool,
}

/// pendingHeaders holds a sheet's header cells until the shared strings
/// they name are read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PendingHeaders {
    pub(crate) sheet: String,
    pub(crate) tables: Vec<TableInfo>,
    pub(crate) hdr: BTreeMap<[i64; 2], HeaderCell>,
}

impl Checker {
    /// run checks the package and records its findings in c.f.
    pub(crate) fn run(&mut self) {
        match self.pkg.content_types() {
            Ok(ct) => self.ct = Some(ct),
            Err(err) => self.f.add(PACKAGE_CONTENT_TYPES, "", "", &err.to_string()),
        }
        if let Err(err) = self.pkg.rels("/") {
            self.f
                .add(PACKAGE_RELS, opc::PACKAGE_RELS_NAME, "", &err.to_string());
            return;
        }
        let wb = match xlsx_sml::workbook_part(&self.pkg) {
            Ok(wb) => wb,
            Err(err) => {
                let mp = err.with_as::<opc::MainPartError, _>(|mp| {
                    (mp.name.clone(), mp.explain().unwrap_or_default())
                });
                match mp {
                    Some((name, why)) if err.is(&opc::err_no_part()) => {
                        self.f.add(PACKAGE_PART_MISSING, "", &name, &why)
                    }
                    Some((_, why)) => self.f.add(PACKAGE_NO_WORKBOOK, "", "", &why),
                    None => self.f.add(PACKAGE_NO_WORKBOOK, "", "", &err.to_string()),
                }
                return;
            }
        };
        self.expect_type(
            &wb,
            &[
                ooxml_ctypes::CT_SPREADSHEETML_SHEET_MAIN,
                ooxml_ctypes::CT_SPREADSHEETML_TEMPLATE_MAIN,
                ooxml_ctypes::CTMS_EXCEL_SHEET_MACRO_ENABLED_MAIN,
                ooxml_ctypes::CTMS_EXCEL_TEMPLATE_MACRO_ENABLED_MAIN,
            ],
        );
        let rels = match self.pkg.rels(&wb) {
            Ok(rels) => Some(rels),
            Err(err) => {
                self.f
                    .add(PACKAGE_RELS, &opc::rels_name(&wb), "", &err.to_string());
                None
            }
        };
        let rels = rels.as_deref();
        let sheets = self.check_workbook(&wb, rels);
        for sh in &sheets {
            if sh.is_cell && !sh.part.is_empty() {
                self.f.sheet(&sh.part, &sh.name);
            }
        }

        // Shared strings and styles, by the workbook's relationships.
        let (mut nsst, mut nxf, mut ndxf) = (0, -1, -1);
        if let Some(rels) = rels {
            let p = self.target(rels, ooxml_ctypes::REL_SHARED_STRINGS, &wb);
            if !p.is_empty() {
                self.expect_type(&p, &[ooxml_ctypes::CT_SPREADSHEETML_SHARED_STRINGS]);
                nsst = match self.text(&p) {
                    Some(src) => scan_sst(&self.f, &p, &src, BTreeSet::new()).0,
                    None => -1,
                };
            }
            ndxf = 0; // no styles part: no dxfs entry
            let p = self.target(rels, ooxml_ctypes::REL_STYLES, &wb);
            if !p.is_empty() {
                self.expect_type(&p, &[ooxml_ctypes::CT_SPREADSHEETML_STYLES]);
                let sc = self.check_styles(&p);
                (nxf, ndxf) = (sc.cell_xfs, sc.dxfs);
            }
        }

        let (mut ids, mut names) = (BTreeSet::new(), BTreeSet::new());
        let mut pending: Vec<PendingHeaders> = Vec::new();
        let mut done = BTreeSet::new();
        for sh in &sheets {
            if !sh.is_cell || sh.part.is_empty() || !done.insert(sh.part.as_str()) {
                continue;
            }
            if let Some(scope) = &self.scope
                && !scope.contains(&opc::part_key(&sh.part))
                && !self.table_in_scope(&sh.part)
            {
                continue;
            }
            self.expect_type(&sh.part, &[ooxml_ctypes::CT_SPREADSHEETML_WORKSHEET]);
            let mut tables: Vec<TableInfo> = Vec::new();
            let mut wants: BTreeMap<i64, Vec<[i64; 2]>> = BTreeMap::new();
            match self.pkg.rels(&sh.part) {
                Err(err) => self.f.add(
                    PACKAGE_RELS,
                    &opc::rels_name(&sh.part),
                    "",
                    &err.to_string(),
                ),
                Ok(srels) => {
                    for r in srels.all() {
                        if !ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_TABLE) || r.external() {
                            continue;
                        }
                        let Ok(tp) = srels.target_part(&r) else {
                            continue;
                        };
                        if !self.present(&tp, &sh.part) {
                            continue;
                        }
                        self.expect_type(&tp, &[ooxml_ctypes::CT_SPREADSHEETML_TABLE]);
                        if let Some(t) = self.read_table(&tp, &mut ids, &mut names) {
                            if t.headers == 1 {
                                wants
                                    .entry(t.ref_.r1)
                                    .or_default()
                                    .push([t.ref_.c1, t.ref_.c2]);
                            }
                            tables.push(t);
                        }
                    }
                }
            }
            let Some(src) = self.text(&sh.part) else {
                continue;
            };
            let mut s = new_sheet_scan(&self.f, &sh.part, &sh.name, nxf, ndxf, nsst, wants);
            if let Err(err) = src
                .text()
                .and_then(|src| ooxml_tree::scan_borrowed(src, &mut s))
            {
                self.f.add(XML_MALFORMED, &sh.part, "", &err.to_string());
            }
            if let Some(mark) = &self.mark {
                mark("sheet scanned");
            }
            if !tables.is_empty() {
                pending.push(PendingHeaders {
                    sheet: sh.name.clone(),
                    tables,
                    hdr: s.hdr,
                });
            }
        }
        self.resolve_headers(rels, &wb, &pending);
        if let Some(rels) = rels {
            self.check_calc_chain(rels, &wb);
        }
        self.f
            .note("defined-name and cell formulas are not lexed (pending: the formula package)");
    }

    /// resolveHeaders reads the shared strings of the header cells that name
    /// one, and compares the headers with their tables.
    pub(crate) fn resolve_headers(
        &self,
        rels: Option<&opc::Rels>,
        wb: &str,
        pending: &[PendingHeaders],
    ) {
        if pending.is_empty() {
            return;
        }
        let want: BTreeSet<i64> = pending
            .iter()
            .flat_map(|p| p.hdr.values())
            .filter(|h| h.t == "s")
            .filter_map(|h| xlsx_sml::parse_index(&h.text))
            .collect();
        let mut text = BTreeMap::new();
        if let (false, Some(rels)) = (want.is_empty(), rels) {
            let p = self.target(rels, ooxml_ctypes::REL_SHARED_STRINGS, wb);
            if !p.is_empty()
                && let Some(src) = self.text(&p)
            {
                // The findings of this second read were made by the first.
                text = scan_sst(&Rc::new(Findings::default()), &p, &src, want).1;
            }
        }
        for p in pending {
            self.check_headers(&p.sheet, &p.tables, &p.hdr, &text);
        }
    }

    /// target returns the part the first relationship of type rel of source
    /// names, "" when there is none or the part is missing (a finding).
    pub(crate) fn target(&self, rels: &opc::Rels, rel: &str, source: &str) -> String {
        for r in rels.all() {
            if !ooxml_ctypes::is(&r.type_, rel) || r.external() {
                continue;
            }
            let Ok(p) = rels.target_part(&r) else {
                continue;
            };
            return if self.present(&p, source) {
                p
            } else {
                String::new()
            };
        }
        String::new()
    }

    /// present reports whether part p exists, adding a finding when not.
    pub(crate) fn present(&self, p: &str, source: &str) -> bool {
        if self.pkg.has(p) {
            return true;
        }
        self.f.add(
            PACKAGE_PART_MISSING,
            source,
            p,
            &format!("relationship from {source} targets the missing part {p}"),
        );
        false
    }

    /// expectType checks that part has a content type and one of want.
    pub(crate) fn expect_type(&self, part: &str, want: &[&str]) {
        let Some(ct) = &self.ct else {
            return;
        };
        match ct.lookup(part) {
            None => self.f.add(
                PACKAGE_NO_TYPE,
                part,
                "",
                &format!("{part} has no content type"),
            ),
            Some(got) if !want.contains(&&*got) => {
                self.f.add(
                    PACKAGE_TYPE_MISMATCH,
                    part,
                    &got,
                    &format!("{part} has content type {got}"),
                );
            }
            Some(_) => {}
        }
    }

    /// text returns a part's content, adding a finding when it cannot be read.
    pub(crate) fn text(&self, name: &str) -> Option<opc::PartText> {
        let pt = match self.pkg.part(name) {
            Ok(pt) => pt,
            Err(err) => {
                self.f.add(PACKAGE_PART_MISSING, name, "", &err.to_string());
                return None;
            }
        };
        let msg = match pt.original_shared() {
            Ok(Some(s)) => return Some(s),
            Ok(None) => "part has no stored bytes".to_string(),
            Err(err) => err.to_string(),
        };
        self.f.add(PACKAGE_PART_READ, name, "", &msg);
        None
    }

    /// tree parses a small part, adding a finding when it cannot be read or is
    /// not well formed. Worksheets and shared strings never come here.
    pub(crate) fn tree(&self, name: &str) -> Option<Document> {
        self.text(name)?;
        let pt = self.pkg.part(name).ok()?;
        match pt.tree() {
            Ok(doc) => Some(doc),
            Err(err) => {
                let msg = err
                    .with_as::<ooxml_tree::SyntaxError, _>(|se| se.msg.clone())
                    .unwrap_or_else(|| err.to_string());
                self.f.add(XML_MALFORMED, name, "", &msg);
                None
            }
        }
    }

    /// checkCalcChain checks that the calcChain part and its relationship go
    /// together: a chain whose relationship was removed, or the reverse, is
    /// what an edit that drops the chain half-way leaves.
    pub(crate) fn check_calc_chain(&self, rels: &opc::Rels, wb: &str) {
        const CHAIN: &str = "/xl/calcChain.xml";
        let mut rel = false;
        for r in rels.all() {
            if !ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_CALC_CHAIN) {
                continue;
            }
            rel = true;
            if let Ok(p) = rels.target_part(&r)
                && !self.pkg.has(&p)
            {
                let detail = format!("calcChain relationship targets the missing part {p}");
                self.f
                    .add(PACKAGE_CALC_CHAIN, &p, "rel-without-part", &detail);
            }
        }
        if !rel && self.pkg.has(CHAIN) {
            self.f.add(
                PACKAGE_CALC_CHAIN,
                CHAIN,
                "part-without-rel",
                &format!("calcChain part has no relationship from {wb}"),
            );
        }
        if let Some(ct) = &self.ct
            && self.pkg.has(CHAIN)
            && ct.lookup(CHAIN).is_none()
        {
            self.f.add(
                PACKAGE_NO_TYPE,
                CHAIN,
                "",
                &format!("{CHAIN} has no content type"),
            );
        }
    }

    /// tableInScope reports whether a table part of the sheet part is in the
    /// scope: a changed table is checked against its sheet's header cells,
    /// so its sheet is read too.
    pub(crate) fn table_in_scope(&self, part: &str) -> bool {
        let (Some(scope), Ok(srels)) = (&self.scope, self.pkg.rels(part)) else {
            return false;
        };
        srels.all().iter().any(|r| {
            ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_TABLE)
                && !r.external()
                && srels
                    .target_part(r)
                    .is_ok_and(|tp| scope.contains(&opc::part_key(&tp)))
        })
    }
}
