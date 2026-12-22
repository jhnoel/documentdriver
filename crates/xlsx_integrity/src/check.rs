use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Check checks the workbook in data and returns what it found. It never
/// fails: a package, part or sheet that cannot be read is a finding, and
/// the rest is checked as far as it can be. It reads the package with
/// opc.DefaultLimits.
pub fn check(data: &[u8]) -> Rc<Findings> {
    todo!()
}

/// CheckWithLimits is Check with explicit reading limits.
pub fn check_with_limits(data: &[u8], l: opc::Limits) -> Rc<Findings> {
    todo!()
}

/// CheckPackage checks an open package.
pub fn check_package(pkg: &Rc<opc::Package>) -> Rc<Findings> {
    todo!()
}

/// CheckPackageInto adds the findings of pkg to f.
pub fn check_package_into(f: &Rc<Findings>, pkg: &Rc<opc::Package>) {
    todo!()
}

/// openChecked opens data with the default reading limits, returning its
/// findings and a package the caller closes: ok is false when the package
/// cannot be opened, and the findings hold the PackageUnreadable finding.
pub(crate) fn open_checked(data: &[u8]) -> (Rc<opc::Package>, Rc<Findings>, bool) {
    todo!()
}

/// checkMarked is CheckWithLimits with a checkpoint (see checker.mark).
pub(crate) fn check_marked(data: &[u8], mark: Rc<dyn Fn(&str)>) -> Rc<Findings> {
    todo!()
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
    pub(crate) scope: std::collections::BTreeMap<String, bool>,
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
    pub(crate) hdr: std::collections::BTreeMap<[i64; 2], HeaderCell>,
}

impl Checker {
    /// run checks the package and records its findings in c.f.
    pub(crate) fn run(&mut self) {
        todo!()
    }

    /// resolveHeaders reads the shared strings of the header cells that name
    /// one, and compares the headers with their tables.
    pub(crate) fn resolve_headers(&self, rels: Option<&opc::Rels>, wb: &str, pending: &[PendingHeaders]) {
        todo!()
    }

    /// target returns the part the first relationship of type rel of source
    /// names, "" when there is none or the part is missing (a finding).
    pub(crate) fn target(&self, rels: &opc::Rels, rel: &str, source: &str) -> String {
        todo!()
    }

    /// present reports whether part p exists, adding a finding when not.
    pub(crate) fn present(&self, p: &str, source: &str) -> bool {
        todo!()
    }

    /// expectType checks that part has a content type and one of want.
    pub(crate) fn expect_type(&self, part: &str, want: &[&str]) {
        todo!()
    }

    /// text returns a part's text, adding a finding when it cannot be read.
    pub(crate) fn text(&self, name: &str) -> Option<String> {
        todo!()
    }

    /// tree parses a small part, adding a finding when it cannot be read or is
    /// not well formed. Worksheets and shared strings never come here.
    pub(crate) fn tree(&self, name: &str) -> Option<Document> {
        todo!()
    }

    /// checkCalcChain checks that the calcChain part and its relationship go
    /// together: a chain whose relationship was removed, or the reverse, is
    /// what an edit that drops the chain half-way leaves.
    pub(crate) fn check_calc_chain(&self, rels: &opc::Rels, wb: &str) {
        todo!()
    }

    /// tableInScope reports whether a table part of the sheet part is in the
    /// scope: a changed table is checked against its sheet's header cells,
    /// so its sheet is read too.
    pub(crate) fn table_in_scope(&self, part: &str) -> bool {
        todo!()
    }
}
