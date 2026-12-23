use crate::*;
use gostd::{Error, Result};
use ooxml_tree::{Document, Node};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Options are what read takes from outside the package.
#[derive(Clone, Default)]
pub struct Options {
    /// Limits are the package's safety limits; the zero Limits means
    /// opc.DefaultLimits (decision 15). Tests lower them.
    pub limits: opc::Limits,
    /// Checkpoint, when set, is called where reading holds the most (a
    /// sheet scanned with its output beside it), for the memory test
    /// (laws.MeasureMemory).
    pub checkpoint: Option<Rc<dyn Fn(&str)>>,
    /// MaxOutput bounds the encoded cells of a read and the matches of a
    /// find, in bytes; 0 means DefaultMaxOutput. Tests lower it.
    pub max_output: i64,
    /// skip_base leaves the results' base empty, for a caller that does not
    /// use it: the hash reads the whole package once more.
    pub skip_base: bool,
}

/// DefaultMaxOutput is the output budget of one read or find: 64 MiB. A
/// read past it stops at a row boundary with truncated.next, as --limit
/// does; a find stops with truncated.after. A single row whose cells
/// alone pass it is refused (operation_failed: read fewer columns).
/// --limit counts cells, and a cell can hold up to 32,767 characters, so
/// the cell limit alone does not bound memory.
pub const DEFAULT_MAX_OUTPUT: i64 = 67108864;

impl Options {
    /// maxOutput is opt.MaxOutput or the default.
    pub(crate) fn max_output(&self) -> i64 {
        if self.max_output > 0 {
            self.max_output
        } else {
            DEFAULT_MAX_OUTPUT
        }
    }

    /// mark calls the checkpoint, if any.
    pub(crate) fn mark(&self, name: &str) {
        if let Some(checkpoint) = &self.checkpoint {
            checkpoint(name);
        }
    }
}

/// DefaultLimit is read's and find's --limit when the flag is absent:
/// 10,000 non-empty cells for read (decision 6) and 10,000 matches for
/// find (approved).
pub const DEFAULT_LIMIT: i64 = 10000;

/// SheetKind is what a <sheet> entry's relationship points at.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum SheetKind {
    #[default]
    Worksheet = 0,
    Chartsheet = 1,
    Dialogsheet = 2,
    Macrosheet = 3,
    MissingSheet = 4,
}

/// SheetInfo is one <sheet> of workbook.xml, in tab order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetInfo {
    /// Name is the stored name (sheet@name).
    pub name: String,
    /// State is sheet@state as stored: "visible" (also when absent),
    /// "hidden" or "veryHidden". The summary prints it through
    /// stateName.
    pub state: String,
    /// Kind is from the relationship type (ctypes.RelWorksheet and the
    /// others; compared with ctypes.Is, so Strict types match).
    pub kind: SheetKind,
    /// Part is the target part name ("" for MissingSheet).
    pub part: String,
    /// Pos is the 0-based position in <sheets>, which a defined name's
    /// localSheetId refers to.
    pub pos: i64,
}

/// DefinedName is one <definedName> of workbook.xml.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefinedName {
    /// Name is definedName@name as stored ("_xlnm.Print_Area" keeps its
    /// prefix).
    pub name: String,
    /// Local is the sheet position of localSheetId, or -1 for workbook
    /// scope. A localSheetId that is not a valid position is -2 (the
    /// summary leaves scope out and adds a NoteName note).
    pub local: i64,
    /// Text is the stored formula (the element's text, not trimmed).
    pub text: String,
    /// Hidden is definedName@hidden.
    pub hidden: bool,
}

/// Book is an open workbook: the package, the workbook part's facts, and
/// the auxiliary parts loaded on first use. A Book is used by one command
/// and is not safe for concurrent use.
#[derive(Clone)]
pub struct Book {
    /// Base is cli.Hash(input), or "" with Options.skip_base.
    pub base: String,
    /// Sheets are the <sheet> entries in tab order; Names the
    /// <definedName> entries in document order.
    pub sheets: Vec<SheetInfo>,
    pub names: Vec<DefinedName>,
    /// Date1904 is workbookPr@date1904 ("1" or "true").
    pub date1904: bool,
    /// FullCalcOnLoad is calcPr@fullCalcOnLoad ("1" or "true"): read's
    /// the stale_values hazard (decision 7).
    pub full_calc_on_load: bool,
    /// Notes collect the notes of the command using the Book, starting
    /// with opc's leniency notes (NotePackage, at "document").
    pub notes: Rc<xlsx_model::Notes>,
    pub(crate) pkg: Rc<opc::Package>,
    /// The workbook part's relationships.
    pub(crate) rels: Rc<opc::Rels>,
    /// Lazily loaded parts; done says the load was tried (a failed load
    /// is noted once and stays nil).
    pub(crate) styles: RefCell<Option<Rc<Styles>>>,
    pub(crate) styles_done: Cell<bool>,
    pub(crate) styles_note: PartNote,
    pub(crate) sst: RefCell<Option<Rc<xlsx_sheet::SST>>>,
    pub(crate) sst_done: Cell<bool>,
    pub(crate) sst_note: PartNote,
    pub(crate) meta: RefCell<Option<Rc<Metadata>>>,
    pub(crate) meta_done: Cell<bool>,
    pub(crate) meta_note: PartNote,
    /// by sheet part
    pub(crate) tables: RefCell<BTreeMap<String, Vec<Table>>>,
    /// last is the sheet part read last: the next one's read forgets it.
    pub(crate) last: RefCell<Option<Rc<opc::Part>>>,
    /// fatal is the first opc.ErrLimit trip of a lazy load (Err).
    pub(crate) fatal: RefCell<Option<gostd::Error>>,
}

/// openBook opens input as a workbook: opc.OpenBytes with opt.Limits, the
/// workbook part sml.WorkbookPart resolves (its *opc.MainPartError is
/// invalid_document, in opc's words), its content type (one of the SpreadsheetML or macro-enabled workbook
/// and template main types: ctypes.CTSpreadsheetmlSheetMain,
/// CTSpreadsheetmlTemplateMain, CTMsExcelSheetMacroEnabledMain,
/// CTMsExcelTemplateMacroEnabledMain; anything else, such as a binary
/// workbook, is invalid_document), its tree (the <workbook> root in
/// either main namespace), and from it: sheets (with their relationship
/// kinds and parts), defined names, workbookPr@date1904 and
/// calcPr@fullCalcOnLoad.
///
/// Namespaces: elements in either main namespace (Transitional or
/// Strict) are read; a sheet's r:id is the attribute in the
/// relationships namespace of either flavour
/// (http://schemas.openxmlformats.org/officeDocument/2006/relationships
/// or http://purl.oclc.org/ooxml/officeDocument/relationships), found by
/// namespace, not by the prefix "r". Relationship types are compared with
/// ctypes.Is, so Strict types match.
///
/// Errors are the invalid_document cases of doc.go. A sheet entry with a
/// missing relationship or part is not an error: it is a MissingSheet
/// with a NoteSheet note (contract §10). The workbook relationships
/// failing to parse is invalid_document (no sheet can be found).
pub(crate) fn open_book(input: &Rc<Vec<u8>>, opt: &Options) -> Result<Rc<Book>> {
    let pkg = opc::open_shared(input, opt.limits).map_err(|err| cannot_open(&err))?;
    match read_book(input, &pkg, opt) {
        Ok(b) => Ok(Rc::new(b)),
        Err(err) => {
            // An in-memory package holds nothing to release.
            drop(pkg.close());
            Err(err)
        }
    }
}

/// check_type refuses a package whose workbook part is of another content type
/// than a workbook's, in the words of a read (invalid_document).
pub fn check_type(pkg: &Rc<opc::Package>) -> Result<()> {
    let wb = xlsx_sml::workbook_part(pkg).map_err(|err| cannot_open(&err))?;
    type_note(pkg, &wb).map(drop)
}

/// type_note checks the content type of the workbook part wb. It returns the
/// note to give when no content type can be read, "" when the type is right.
fn type_note(pkg: &Rc<opc::Package>, wb: &str) -> Result<String> {
    // A content types stream that is missing, not well formed or under
    // another root is a defect apply copies through (contract section
    // 10): the workbook is read with a note, its part's type unchecked.
    if let Err(err) = pkg.registers_types() {
        let detail = err.with_as::<opc::ContentTypesError, _>(|cte| cte.detail());
        match detail {
            Some(detail) if !err.is(&opc::err_limit()) => {
                return Ok(format!(
                    "{detail}: no content type is read from it, and the workbook part's is not checked"
                ));
            }
            _ => {
                return Err(invalid_document(
                    "the package has no readable content types",
                    Some(&err),
                ));
            }
        }
    } else {
        let ct = pkg.content_types().map_err(|err| {
            invalid_document("the package has no readable content types", Some(&err))
        })?;
        let Some(got) = ct.lookup(wb) else {
            return Err(invalid_document(
                "the workbook part has no content type",
                None,
            ));
        };
        if ![
            ooxml_ctypes::CT_SPREADSHEETML_SHEET_MAIN,
            ooxml_ctypes::CT_SPREADSHEETML_TEMPLATE_MAIN,
            ooxml_ctypes::CTMS_EXCEL_SHEET_MACRO_ENABLED_MAIN,
            ooxml_ctypes::CTMS_EXCEL_TEMPLATE_MACRO_ENABLED_MAIN,
        ]
        .contains(&&*got)
        {
            let detail = pkg.states_other(xlsx_sml::MAIN_KIND);
            return Err(cli::Error::new(
                cli::CODE_INVALID_DOCUMENT,
                "",
                "the workbook part is not a SpreadsheetML workbook",
            )
            .with_detail(detail)
            .into());
        }
    }
    Ok(String::new())
}

/// read_book is open_book on the opened package, which the caller closes
/// when this fails.
fn read_book(input: &[u8], pkg: &Rc<opc::Package>, opt: &Options) -> Result<Book> {
    let fail = |msg: &str, cause: Option<&Error>| invalid_document(msg, cause);

    // A package the workbook cannot be found in is worded by opc, as in
    // the other tools (rule R7).
    let wb = xlsx_sml::workbook_part(pkg).map_err(|err| cannot_open(&err))?;

    let ct_note = type_note(pkg, &wb)?;

    let doc = pkg
        .main_tree(&wb, xlsx_sml::MAIN_KIND, "workbook", &mut is_workbook_root)
        .map_err(|err| cannot_open(&err))?;
    let rels = pkg
        .rels(&wb)
        .map_err(|err| fail("the workbook relationships cannot be read", Some(&err)))?;

    let notes = Rc::new(xlsx_model::Notes::default());
    for n in pkg.notes() {
        notes.add(xlsx_model::NOTE_PACKAGE, "document", &n);
    }
    if !ct_note.is_empty() {
        notes.add(xlsx_model::NOTE_PACKAGE, opc::CONTENT_TYPES_NAME, &ct_note);
    }

    let wroot = doc.root();
    let child = |local: &str| wroot.and_then(|r| r.child(r.space(), local));
    let flag = |el: &str, attr: &str| {
        child(el)
            .and_then(|n| n.attr(attr))
            .is_some_and(|v| xlsx_sml::is_true(&v))
    };
    let sheets = read_sheets(child("sheets"), &rels, pkg, &notes);
    let names = xlsx_sml::defined_names(child("definedNames"), sheets.len() as i64)
        .into_iter()
        .map(|n| DefinedName {
            name: n.name,
            local: n.local,
            text: n.text,
            hidden: n.hidden,
        })
        .collect();
    Ok(Book {
        base: if opt.skip_base {
            String::new()
        } else {
            cli::hash(input)
        },
        sheets,
        names,
        date1904: flag("workbookPr", "date1904"),
        full_calc_on_load: flag("calcPr", "fullCalcOnLoad"),
        notes,
        pkg: pkg.clone(),
        rels,
        styles: RefCell::default(),
        styles_done: Cell::default(),
        styles_note: PartNote::default(),
        sst: RefCell::default(),
        sst_done: Cell::default(),
        sst_note: PartNote::default(),
        last: RefCell::default(),
        meta: RefCell::default(),
        meta_done: Cell::default(),
        meta_note: PartNote::default(),
        tables: RefCell::default(),
        fatal: RefCell::default(),
    })
}

/// isWorkbookRoot reports whether n is a <workbook> root in a main
/// namespace.
pub(crate) fn is_workbook_root(n: Node) -> bool {
    xlsx_sml::is_main(n.space()) && n.local() == "workbook"
}

/// readSheets reads the <sheet> entries of sheetsEl (which may be nil),
/// resolving each through sml.SheetEntries and sml.ResolveSheet and
/// recording a NoteSheet note for each entry that resolves to a missing
/// or non-worksheet part, and for each that an address cannot reach
/// because an earlier sheet has its name (as Sheet compares names).
pub(crate) fn read_sheets(
    sheets_el: Option<Node>,
    rels: &Rc<opc::Rels>,
    pkg: &Rc<opc::Package>,
    notes: &xlsx_model::Notes,
) -> Vec<SheetInfo> {
    let Some(sheets_el) = sheets_el else {
        return Vec::new();
    };
    // One pass over the relationships into a map: opc.Rels.Get walks
    // them all on every call, which made a workbook of n sheets cost
    // O(n^2) to open (AGENTS.md: never scan every relationship in a
    // per-element loop). The first relationship with an id wins, as Get
    // answers.
    let by_id = xlsx_sml::rels_by_id(Some(rels));
    let mut out = Vec::new();
    let mut named = std::collections::HashSet::new();
    for e in xlsx_sml::sheet_entries(sheets_el) {
        let (part, kind, problem) = xlsx_sml::resolve_sheet(&e, Some(rels), &by_id, pkg);
        let kind = match kind {
            xlsx_sml::SheetKind::KindWorksheet => SheetKind::Worksheet,
            xlsx_sml::SheetKind::KindChartsheet => SheetKind::Chartsheet,
            xlsx_sml::SheetKind::KindDialogsheet => SheetKind::Dialogsheet,
            xlsx_sml::SheetKind::KindMacrosheet => SheetKind::Macrosheet,
            _ => SheetKind::MissingSheet,
        };
        if !problem.is_empty() {
            notes.add(
                xlsx_model::NOTE_SHEET,
                &xlsx_model::sheet_id(&e.name),
                &problem,
            );
        }
        if !named.insert(casefold::simple(&e.name)) {
            notes.add(
                xlsx_model::NOTE_SHEET,
                &xlsx_model::sheet_id(&e.name),
                "an earlier sheet has the same name: addresses with it mean the first one",
            );
        }
        out.push(SheetInfo {
            name: e.name,
            state: e.state,
            kind,
            part,
            pos: e.pos,
        });
    }
    out
}

/// partNote is the NotePart note of a lazy load that failed: the part,
/// why, and whether Notes has it. A Book that serves several reads
/// (BookReader) gives it in each read that asks for the part.
#[derive(Clone, Debug, Default)]
pub(crate) struct PartNote {
    note: RefCell<Option<(String, &'static str)>>,
    pub(crate) told: Cell<bool>,
}

impl PartNote {
    /// fail records that part could not be read and why, and adds the note
    /// to notes.
    pub(crate) fn fail(&self, notes: &xlsx_model::Notes, part: &str, why: &'static str) {
        self.note.replace(Some((part.to_string(), why)));
        self.tell(notes);
    }

    /// tell adds the note to notes, once until told is cleared; it does
    /// nothing for a load that did not fail.
    pub(crate) fn tell(&self, notes: &xlsx_model::Notes) {
        if let Some((part, why)) = &*self.note.borrow()
            && !self.told.replace(true)
        {
            notes.add(xlsx_model::NOTE_PART, part, why);
        }
    }
}

impl Book {
    /// hazards are the hazards a read lists: stale_values when the workbook
    /// asks Excel to recalculate on open.
    pub(crate) fn hazards(&self) -> Vec<Hazard> {
        let stale = self.full_calc_on_load.then_some(Hazard {
            kind: xlsx_model::STALE_VALUES,
            at: "document",
            detail: xlsx_model::STALE_VALUES_DETAIL,
        });
        stale.into_iter().collect()
    }

    /// recordLimit records the first opc.ErrLimit trip of a lazy load, for
    /// Err.
    pub(crate) fn record_limit(&self, err: &Error) {
        let first = self.fatal.borrow().is_none();
        if first && err.is(&opc::err_limit()) {
            self.fatal.replace(Some(err.clone()));
        }
    }

    /// target is the target part name of the first internal relationship of
    /// the given type from the workbook's relationships, or "" when there is
    /// none or its part is missing.
    pub(crate) fn target(&self, rel: &str) -> String {
        for r in self.rels.all() {
            if !ooxml_ctypes::is(&r.type_, rel) || r.external() {
                continue;
            }
            match self.rels.target_part(&r) {
                Ok(p) if self.pkg.has(&p) => return p,
                _ => continue,
            }
        }
        String::new()
    }

    /// part_tree parses the small part named part.
    pub(crate) fn part_tree(&self, part: &str) -> Result<Document> {
        self.pkg.part(part)?.tree()
    }

    /// Err is the invalid_document error of the first safety-limit trip
    /// (errors.Is(err, opc.ErrLimit)) of any part the Book read lazily
    /// (SheetText, SST, Styles, Metadata, Tables), or nil. A loader that trips
    /// a limit records it here and returns what it would for an unreadable
    /// part; every command checks Err before returning its result, and
    /// returns Err instead (contract §10: a limit trip is invalid_document).
    pub fn err(&self) -> Result<()> {
        self.fatal.borrow().clone().map_or(Ok(()), Err)
    }

    /// Close releases the package.
    pub fn close(&self) {
        // An in-memory package holds nothing to release.
        drop(self.pkg.close());
    }

    /// Sheet finds a sheet by name, ignoring case as Excel does
    /// (strings.EqualFold); ok is false when there is none.
    pub fn sheet(&self, name: &str) -> Option<&SheetInfo> {
        self.sheets
            .iter()
            .find(|sh| gostd::strings::equal_fold(&sh.name, name))
    }

    /// SheetText returns a worksheet part's text (Part::original_shared, no
    /// copy). The error, for a missing or undecompressable part, makes the
    /// sheet unreadable; a limit trip is also recorded for Err.
    pub fn sheet_text(&self, sh: &SheetInfo) -> Result<opc::PartText> {
        let pt = self.pkg.part(&sh.part)?;
        if let Some(last) = self
            .last
            .replace(Some(pt.clone()))
            .filter(|last| last.name() != pt.name())
        {
            last.forget();
        }
        match pt.original_shared() {
            Err(err) => {
                self.record_limit(&err);
                Err(err)
            }
            Ok(None) => gostd::bail!("sheet: part {} has no stored bytes", sh.part),
            Ok(Some(s)) => Ok(s),
        }
    }

    /// Forget drops a sheet part's cached text after the caller is done with
    /// it (opc.Part.Forget), so the summary and find hold one sheet at a time.
    pub fn forget(&self, sh: &SheetInfo) {
        if sh.part.is_empty() {
            return;
        }
        if let Ok(pt) = self.pkg.part(&sh.part) {
            pt.forget();
        }
    }

    /// SST returns the shared strings, indexed on first use (the workbook's
    /// RelSharedStrings target, sheet.OpenSST of its text). It is nil when
    /// the workbook has none, or when the part is unreadable (a NotePart note
    /// at the part name, once). The part's text is held while the Book is.
    pub fn sst(&self) -> Option<Rc<xlsx_sheet::SST>> {
        if self.sst_done.replace(true) {
            self.sst_note.tell(&self.notes);
            return self.sst.borrow().clone();
        }
        let part = self.target(ooxml_ctypes::REL_SHARED_STRINGS);
        if part.is_empty() {
            return None;
        }
        let sst = self.open_sst(&part);
        if let Err(reason) = &sst {
            self.sst_note.fail(&self.notes, &part, reason);
        }
        *self.sst.borrow_mut() = sst.ok();
        self.sst.borrow().clone()
    }

    /// open_sst indexes the shared strings part named part, or says why it
    /// cannot.
    fn open_sst(&self, part: &str) -> Result<Rc<xlsx_sheet::SST>, &'static str> {
        let pt = self
            .pkg
            .part(part)
            .map_err(|_| "the shared strings part is missing")?;
        let text = pt.original_string().map_err(|err| {
            self.record_limit(&err);
            "the shared strings part cannot be read"
        })?;
        let text = text.ok_or("the shared strings part has no stored bytes")?;
        xlsx_sheet::open_sst(text).map_err(|_| "the shared strings part cannot be read")
    }

    /// sheetOf is the sheet the scope of name n refers to ("" for workbook
    /// scope or an invalid localSheetId).
    pub(crate) fn sheet_of(&self, n: &DefinedName) -> String {
        match usize::try_from(n.local)
            .ok()
            .and_then(|i| self.sheets.get(i))
        {
            Some(sh) => xlsx_model::sheet_id(&sh.name),
            None => String::new(),
        }
    }
}

/// stateName is the summary's state value: cli.Snake of the stored state
/// ("visible", "hidden", "very_hidden"); an unknown stored value is shown
/// through cli.Snake too (approved).
pub(crate) fn state_name(stored: &str) -> String {
    cli::snake(stored)
}
