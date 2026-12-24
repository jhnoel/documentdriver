use crate::*;
use gostd::bail;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

gostd::sentinel! {
    /// ErrNotFound is returned (wrapped, with what is missing) for a sheet,
    /// table or name the workbook does not have: not_found.
    pub fn err_not_found = "edit: not in the workbook"
}

/// Unreadable is an op's own target that cannot be edited safely
/// (unreadable_target): its part is missing or not well formed, it is not
/// a worksheet, or its rows or cells are out of order or outside the grid
/// (sheet.Scan skipped some, so the index does not say where everything
/// is).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Unreadable {
    /// Target is the address of what is unreadable ("sheet:Budget").
    pub target: String,
    /// Detail says what is wrong (the contract's detail).
    pub detail: String,
}

impl gostd::ErrorValue for Unreadable {
    fn message(&self) -> String {
        format!("{}: {}", self.target, self.detail)
    }
}

/// SheetKind is the kind of a workbook <sheet> entry.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum SheetKind {
    #[default]
    /// KindMissing: the entry's relationship or part is missing.
    KindMissing = 0,
    /// KindWorksheet is a worksheet (cells).
    KindWorksheet = 1,
    /// KindChartsheet is a chartsheet.
    KindChartsheet = 2,
    /// KindOther is a dialog or macro sheet, or an unknown kind.
    KindOther = 3,
}

/// SheetRef is one <sheet> entry of the workbook, in tab order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetRef {
    /// Name is sheet@name as stored; ID sheet@sheetId; RID its r:id;
    /// State "visible", "hidden" or "veryHidden" as stored.
    pub name: String,
    pub id: i64,
    pub rid: String,
    pub state: String,
    /// Part is the target part ("" when the relationship or part is
    /// missing); Kind its relationship's kind.
    pub part: String,
    pub kind: SheetKind,
    /// Index is the entry's 0-based position in tab order.
    pub index: i64,
}

/// Workspace is a plan's editing view of an xlsx package: the edit
/// core's workspace over the package, the workbook's sheets, the sheets
/// opened so far and the recalculation state. It implements
/// plan.Workspace. It never saves: plan transactions do.
pub struct Workspace {
    pub(crate) pkg: Rc<opc::Package>,
    pub(crate) core: Rc<ooxml_edit::Workspace>,
    /// wb is the workbook part, sst the shared strings part ("" for none).
    pub(crate) wb: String,
    pub(crate) sst: RefCell<String>,
    /// big holds the part keys never parsed into a tree.
    pub(crate) big: RefCell<std::collections::BTreeMap<String, bool>>,
    pub(crate) sheets: RefCell<Vec<SheetRef>>,
    pub(crate) date1904: Cell<bool>,
    /// fullCalc is calcPr@fullCalcOnLoad as the input stored it.
    pub(crate) full_calc: Cell<bool>,
    /// open are the sheets opened so far, by part key.
    pub(crate) open: RefCell<std::collections::BTreeMap<String, Rc<Sheet>>>,
    /// strings is the shared strings index, opened on first use.
    pub(crate) strings: RefCell<Option<Rc<xlsx_sheet::SST>>>,
    pub(crate) strings_done: Cell<bool>,
    pub(crate) strings_err: RefCell<Option<gostd::Error>>,
    pub(crate) styles: RefCell<Option<Rc<Styles>>>,
    /// danglingFn gives the input's dangling cellXfs indices (SetDangling)
    /// and dangling holds what it gave, once asked, or what the last scan
    /// of the plan's state found (xfNamedAt); xfsIn is the cellXfs
    /// length at the first ask, the input's.
    pub(crate) dangling_fn: RefCell<Option<Rc<dyn Fn() -> Dangling>>>,
    pub(crate) dangling: RefCell<Option<Rc<Dangling>>>,
    pub(crate) xfs_in: Cell<i64>,
    /// values is set when a cell value, formula or structure changed (the
    /// save must ask for recalculation); formulas when a formula cell was
    /// added, removed or moved (the calcChain goes).
    pub(crate) values: Cell<bool>,
    pub(crate) formulas: Cell<bool>,
    pub(crate) finished: Cell<bool>,
    /// op is the plan's operation that runs (set_op), and at_fault the one
    /// whose edit of a row could not be written.
    pub(crate) op: Cell<i64>,
    pub(crate) at_fault: Cell<Option<i64>>,
    /// room is the most bytes the running operation may make a sheet
    /// (set_room), 0 for no bound.
    pub(crate) room: Cell<i64>,
    /// newRels are the relationships parts this plan created (addRel),
    /// by part name, each with its source part: Finish drops those left
    /// empty (dropEmptyNewRels).
    pub(crate) new_rels: RefCell<std::collections::BTreeMap<String, String>>,
    /// part_refs counts the relationships that target each part, by key
    /// (part_shared): None until asked for, and after a sheet is deleted.
    pub(crate) part_refs: RefCell<Option<std::collections::HashMap<String, i64>>>,
    /// dropped are the table parts the plan removed and made the table
    /// parts it added, in op order: Finish puts back a removed table the
    /// plan made again as read shows it (reviveTables).
    pub(crate) dropped: RefCell<Vec<TableDrop>>,
    pub(crate) made: RefCell<Vec<TableMade>>,
    /// table_names are the workbook's table names by their simple case
    /// fold, None until table_named reads them.
    pub(crate) table_names: RefCell<Option<std::collections::HashMap<String, String>>>,
    /// refs_in are the input's sheets in tab order, each with id -1 once
    /// the plan deleted it (its id may be a new sheet's then).
    pub(crate) refs_in: RefCell<Vec<SheetRef>>,
    /// namesIn and sheetsIn are the input's definedNames and sheets
    /// elements (nil for none), and sheetParts the keys of every sheet
    /// part the input or the plan has: the parts whose change is a change
    /// of values (Finish).
    pub(crate) names_in: Option<Node>,
    pub(crate) sheets_in: Option<Node>,
    /// namesInCount is how many definedName elements namesIn held.
    pub(crate) names_in_count: i64,
    pub(crate) sheet_parts: RefCell<std::collections::BTreeMap<String, bool>>,
    /// recalc is what Finish decided: the save asks for recalculation.
    pub(crate) recalc: Cell<bool>,
}

impl plan::Workspace for Workspace {
    fn verify(&self) -> gostd::Result<()> {
        self.verify()
    }

    fn release(&self) {
        self.release_views();
    }
}

/// New returns a workspace over pkg: the workbook part is the one
/// sml.WorkbookPart resolves, as read takes it, and its sheets are read
/// from its tree. Errors (invalid_document): sml.WorkbookPart's (an
/// *opc.MainPartError, or opc's error for unreadable package
/// relationships), an *opc.MainPartError for a workbook
/// part that is not well formed or under another root, or the workbook's
/// relationships failing to parse.
pub fn new(pkg: &Rc<opc::Package>) -> gostd::Result<Rc<Workspace>> {
    let mut w = Workspace {
        pkg: pkg.clone(),
        core: ooxml_edit::new(pkg, &core_format()),
        wb: xlsx_sml::workbook_part(pkg)?,
        sst: Default::default(),
        big: Default::default(),
        sheets: Default::default(),
        date1904: Default::default(),
        full_calc: Default::default(),
        open: Default::default(),
        strings: Default::default(),
        strings_done: Default::default(),
        strings_err: Default::default(),
        op: Cell::new(0),
        at_fault: Cell::new(None),
        room: Cell::new(0),
        styles: Default::default(),
        dangling_fn: Default::default(),
        dangling: Default::default(),
        xfs_in: Default::default(),
        values: Default::default(),
        formulas: Default::default(),
        finished: Default::default(),
        new_rels: Default::default(),
        part_refs: Default::default(),
        dropped: Default::default(),
        made: Default::default(),
        table_names: Default::default(),
        refs_in: Default::default(),
        names_in: None,
        sheets_in: None,
        names_in_count: 0,
        sheet_parts: Default::default(),
        recalc: Default::default(),
    };
    w.read_book()?;
    w.refs_in = w.sheets.clone();
    w.note_sheet_parts();
    if let Some(root) = w.workbook_tree().ok().and_then(|doc| doc.root()) {
        w.names_in = xlsx_sml::main_child(root, "definedNames");
        w.names_in_count = defined_name_els(w.names_in).len() as i64;
        w.sheets_in = xlsx_sml::main_child(root, "sheets");
    }
    Ok(Rc::new(w))
}

/// coreFormat is the edit core's view of SpreadsheetML: the main namespaces
/// (new elements unprefixed, as Excel writes them) and no units.
pub(crate) fn core_format() -> ooxml_edit::Format {
    ooxml_edit::Format {
        vocab: ooxml_edit::Vocab(vec![*sml(), ooxml_edit::REL]),
        units: Rc::new(Units),
        type_: Some(Rc::new(sml_type)),
        bound: Some(Rc::new(|_| false)),
        property_choices: Default::default(),
    }
}

/// SML is the SpreadsheetML namespace family (Transitional, Strict), the
/// schema table "x".
pub fn sml() -> &'static ooxml_edit::NS {
    static NS: ooxml_edit::NS = ooxml_edit::NS {
        uris: &[xlsx_sml::NS_MAIN, xlsx_sml::NS_STRICT],
        prefix: "x",
        table: "x",
    };
    &NS
}

/// smlType is the schema type of a handle's element: a part's root
/// (x:CT_Workbook, x:CT_Stylesheet, x:CT_Table) or, below it, the type
/// its parent's table gives it.
pub(crate) fn sml_type(e: impl Into<Option<Node>>) -> Option<Cow<'static, str>> {
    // From e up to the root, then its type down again.
    let mut chain = Vec::new();
    let mut next = e.into();
    loop {
        let n = next.filter(|n| sml().has(*n))?;
        chain.push(n);
        match n
            .parent()
            .filter(|p| p.kind() == ooxml_tree::Kind::ElementNode)
        {
            Some(p) => next = Some(p),
            None => break,
        }
    }
    let mut t = ooxml_schema::root_type("x", chain.pop()?.local())?;
    for n in chain.iter().rev() {
        t = ooxml_schema::child_type(t, &format!("x:{}", n.local()))?;
    }
    Some(t.into())
}

impl Workspace {
    /// Package returns the working copy.
    pub fn package(&self) -> Rc<opc::Package> {
        self.pkg.clone()
    }

    /// Core returns the edit core's workspace, through which the small parts
    /// are changed (core.Workspace.Part declares the part as a whole).
    pub fn core(&self) -> Rc<ooxml_edit::Workspace> {
        self.core.clone()
    }

    /// WorkbookPart returns the workbook part's name.
    pub fn workbook_part(&self) -> String {
        self.wb.clone()
    }

    /// WorkbookHandle opens the workbook part for editing: the core's
    /// whole-part region, which declares the part.
    pub fn workbook_handle(&self) -> gostd::Result<Rc<ooxml_edit::Handle>> {
        self.core.part(&self.wb)
    }

    /// Date1904 reports workbookPr@date1904.
    pub fn date1904(&self) -> bool {
        self.date1904.get()
    }

    /// InputFullCalc reports whether the input already asked for
    /// recalculation on open (calcPr@fullCalcOnLoad), so that the
    /// stale_values hazard is new only when this plan set it.
    pub fn input_full_calc(&self) -> bool {
        self.full_calc.get()
    }

    /// Sheets returns the sheet entries in tab order. The slice is the
    /// workspace's; callers do not change it.
    pub fn sheets(&self) -> Vec<SheetRef> {
        self.sheets.borrow().clone()
    }

    /// Order returns the sheet names in tab order (formula.Sheets.Order).
    pub fn order(&self) -> Vec<String> {
        self.sheets
            .borrow()
            .iter()
            .map(|s| s.name.clone())
            .collect()
    }

    /// SheetRef returns the entry of the sheet named name, ignoring case
    /// (Excel's rule).
    pub fn sheet_ref(&self, name: &str) -> Option<SheetRef> {
        self.sheets
            .borrow()
            .iter()
            .find(|s| gostd::strings::equal_fold(&s.name, name))
            .cloned()
    }

    /// ReloadBook reads the sheet entries again from the workbook tree, after
    /// an op changed them (sheet.add, sheet.rename). Sheets already open keep
    /// their overlays (they are keyed by part).
    pub fn reload_book(&self) -> gostd::Result<()> {
        self.read_book()?;
        let refs = self.sheets();
        for s in self.open_sheets() {
            let part = opc::part_key(&s.part_name());
            if let Some(r) = refs.iter().rfind(|r| opc::part_key(&r.part) == part) {
                s.ref_.replace(r.clone());
            }
        }
        Ok(())
    }

    /// Sheet opens the worksheet named name (ignoring case) for editing, or
    /// returns the one already open. Errors: ErrNotFound (no such sheet);
    /// *Unreadable when its part is missing, is not a worksheet, is not well
    /// formed, or has rows or cells sheet.Scan skipped (out of order or
    /// outside the grid). Opening costs one sheet.Scan of the part and holds
    /// its original string.
    pub fn sheet(self: &Rc<Self>, name: &str) -> gostd::Result<Rc<Sheet>> {
        let Some(ref_) = self.sheet_ref(name) else {
            bail!(wrap err_not_found(); "{}: sheet {name}", err_not_found());
        };
        let unreadable = |detail: &str| {
            gostd::Error::of(Unreadable {
                target: xlsx_model::sheet_id(&ref_.name),
                detail: detail.to_string(),
            })
        };
        if ref_.part.is_empty() {
            return Err(unreadable("its part is missing"));
        }
        let key = opc::part_key(&ref_.part);
        if let Some(s) = self.open.borrow().get(&key) {
            return Ok(s.clone());
        }
        if ref_.kind != SheetKind::KindWorksheet {
            return Err(unreadable("it is not a worksheet"));
        }
        let s = open_sheet(self, &ref_)?;
        self.open.borrow_mut().insert(key, s.clone());
        Ok(s)
    }

    /// Release drops an open sheet that has no edits, so that a pass over
    /// many sheets (a structural op's other sheets, sheet.rename) holds one
    /// at a time. It does nothing for a sheet with edits or with formatting
    /// held past its grid (Held).
    pub fn release(&self, name: &str) {
        let Some(ref_) = self.sheet_ref(name) else {
            return;
        };
        let key = opc::part_key(&ref_.part);
        let Some(s) = self.open.borrow().get(&key).cloned() else {
            return;
        };
        if s.dirty() || s.held.borrow().is_some() {
            return;
        }
        self.open.borrow_mut().remove(&key);
        s.part.forget();
    }

    /// SST returns the shared strings index, opened on first use; nil when
    /// the workbook has none. The shared strings are only read: new text is
    /// written inline (decision 11). An unreadable part is *Unreadable.
    pub fn sst(&self) -> gostd::Result<Option<Rc<xlsx_sheet::SST>>> {
        if !self.strings_done.replace(true) {
            let part = self.sst.borrow().clone();
            if part.is_empty() || !self.pkg.has(&part) {
                return Ok(None);
            }
            match self.pkg.part(&part) {
                Err(e) => {
                    self.strings_err.replace(Some(e));
                }
                Ok(pt) => match pt
                    .original_string()
                    .and_then(|src| xlsx_sheet::open_sst(src.unwrap_or_default()))
                {
                    Ok(sst) => {
                        self.strings.replace(Some(sst));
                    }
                    Err(e) => {
                        let detail = format!("the shared strings cannot be read: {e}");
                        self.strings_err.replace(Some(gostd::Error::of(Unreadable {
                            target: part,
                            detail,
                        })));
                    }
                },
            }
        }
        match self.strings_err.borrow().clone() {
            Some(e) => Err(e),
            None => Ok(self.strings.borrow().clone()),
        }
    }

    /// MarkValues records that a cell value, formula or the structure of a
    /// sheet changed: Finish asks Excel to recalculate (fullCalcOnLoad).
    /// Sheet's edits call it; an op calls it only for a change made another
    /// way (a defined name's formula).
    pub fn mark_values(&self) {
        self.values.set(true);
    }

    /// MarkFormulas records that a formula cell was added, removed or moved:
    /// Finish removes the calculation chain. It implies MarkValues.
    pub fn mark_formulas(&self) {
        self.values.set(true);
        self.formulas.set(true);
    }

    /// DropCalcChain records that formula cells went without any other
    /// value changing (sheet.delete of a sheet nothing else reads): Finish
    /// removes the calculation chain, whose entries would name a sheet that
    /// is gone, and asks for no recalculation.
    pub fn drop_calc_chain(&self) {
        self.formulas.set(true);
    }

    /// RecalcRequested reports whether the save asks for recalculation (the
    /// stale_values hazard): before Finish, whether an op marked a value,
    /// formula or structure change; after it, what Finish decided from the
    /// parts the plan leaves (a marked change that left every value as it
    /// was asks for none).
    pub fn recalc_requested(&self) -> bool {
        if self.finished.get() {
            self.recalc.get()
        } else {
            self.values.get()
        }
    }

    /// AddPart adds a part of the given content type, declared as a whole
    /// (sheet.add's worksheet). The content type must be a ctypes constant.
    pub fn add_part(&self, name: &str, data: &[u8], content_type: &str) -> gostd::Result<()> {
        self.core.declare_part(name);
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        self.table_names.replace(None);
        self.pkg.add_part(name, data, content_type)?;
        Ok(())
    }

    /// add_parts adds parts of one content type, as add_part adds each.
    pub(crate) fn add_parts(&self, parts: &[(String, &[u8])], ct: &str) -> gostd::Result<()> {
        for (name, _) in parts {
            self.core.declare_part(name);
        }
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        self.table_names.replace(None);
        self.pkg.add_parts(parts, ct)
    }

    /// DeletePart deletes a part, declared as a whole (the calcChain).
    pub fn delete_part(&self, name: &str) -> gostd::Result<()> {
        self.core.declare_part(name);
        self.core.declare_part(opc::CONTENT_TYPES_NAME);
        self.table_names.replace(None);
        self.pkg.delete_part(name)
    }

    /// set_op says that the plan's operation op runs from now on.
    pub fn set_op(&self, op: i64) {
        self.op.set(op);
    }

    /// SetRoom says that no worksheet the running operation writes may take
    /// more than room bytes, for no later operation makes one smaller; 0
    /// says that one may.
    pub fn set_room(&self, room: i64) {
        self.room.set(room);
    }

    /// Room is set_room's bound, 0 when there is none.
    pub fn room(&self) -> i64 {
        self.room.get()
    }

    /// at_fault is the operation whose edit of a damaged row made finish
    /// fail, or None when it failed for another reason.
    pub fn at_fault(&self) -> Option<i64> {
        self.at_fault.get()
    }

    /// Touched returns the keys of the parts the plan has changed or
    /// declared so far: the edit core's declared parts and every sheet with
    /// edits. The runner reads it after each op to name the first op that
    /// touched each part.
    pub fn touched(&self) -> Vec<String> {
        let mut out = self.core.declared().parts();
        for (k, s) in self.open.borrow().clone() {
            if s.dirty() && !out.contains(&k) {
                out.push(k);
            }
        }
        out.sort();
        out
    }

    /// Flush writes every open sheet's edits into its part (SetPatch,
    /// DeclareSpliced), in part order. Finish calls it; the op tests call it
    /// to see what ops wrote without the recalculation policy. A sheet
    /// flushed once is written again by a later Flush only when it changed
    /// since (its patch is rebuilt over the original).
    pub fn flush(&self) -> gostd::Result<()> {
        self.flush_(false)
    }

    /// flush is Flush; final (Finish) takes the overlays' cell edits out as
    /// they are written (Sheet.buildPatch) and drops the overlays' maps.
    pub(crate) fn flush_(&self, final_: bool) -> gostd::Result<()> {
        for s in self.open_sheets() {
            s.write(final_)?;
            if final_ {
                s.cells.take();
                s.current.take();
            }
        }
        Ok(())
    }

    /// Finish ends the operations. What the plan made and then made
    /// unneeded goes, and what it left as the input had it gets the input's
    /// bytes back (rulings R2): a table deleted and made again as read shows
    /// it (reviveTables), relationships parts it created and left empty
    /// (dropEmptyNewRels), dxfs entries it made that nothing names
    /// (dropMadeDxfs), defined names as the input had them (restoreNames).
    /// Then Flush, then the recalculation policy (applyRecalcPolicy), which
    /// runs only when a part holding values changed (valuesChanged): a plan
    /// whose marked changes left every value as it was (a value set and set
    /// back, a sheet renamed and renamed back) asks for no recalculation.
    /// It is called once, after the last op and before the transaction
    /// seals; a no-op plan's Finish changes nothing.
    pub fn finish(&self) -> gostd::Result<()> {
        if self.finished.replace(true) {
            bail!("edit: workspace already finished");
        }
        self.revive_tables()?;
        self.drop_empty_new_rels()?;
        self.drop_made_dxfs()?;
        self.restore_names()?;
        // The patches hold what the overlays wrote; the overlays (about 100
        // bytes a cell edited) are not kept beside them.
        self.flush_(true)?;
        if !self.values.get() && !self.formulas.get() {
            return Ok(());
        }
        if !self.values_changed(&self.pkg.changed_parts()?)? {
            return Ok(());
        }
        self.recalc.set(self.values.get());
        self.apply_recalc_policy()
    }

    /// valuesChanged reports whether a part of changed holds values the
    /// recalculation depends on: a sheet part of the input or of the plan
    /// (cells, formulas, a sheet deleted or added), or the workbook when its
    /// defined names or its sheet entries are not the input's bytes. A
    /// workbook changed elsewhere only (a view, a sheet's state) does not
    /// count.
    pub(crate) fn values_changed(&self, changed: &[String]) -> gostd::Result<bool> {
        self.note_sheet_parts();
        let wb = opc::part_key(&self.wb);
        let mut book = false;
        for c in changed {
            let k = opc::part_key(c);
            if self.sheet_parts.borrow().contains_key(&k) {
                return Ok(true);
            }
            book = book || k == wb;
        }
        if !book {
            return Ok(false);
        }
        self.book_values_changed()
    }

    /// Verify implements plan.Workspace: the working copy against the
    /// declared write set.
    pub fn verify(&self) -> gostd::Result<()> {
        self.core.verify()
    }

    /// open_sheets returns the open sheets, in part order.
    pub(crate) fn open_sheets(&self) -> Vec<Rc<Sheet>> {
        self.open.borrow().values().cloned().collect()
    }

    /// note_sheet_parts adds the parts of the current sheet entries to
    /// sheet_parts.
    fn note_sheet_parts(&self) {
        for s in self.sheets.borrow().iter() {
            if !s.part.is_empty() {
                self.sheet_parts
                    .borrow_mut()
                    .insert(opc::part_key(&s.part), true);
            }
        }
    }

    /// declareSpliced declares spans of a sheet part as spliced.
    pub(crate) fn declare_spliced(&self, part: &str, spans: &[ooxml_splice::Span]) {
        self.core.declare_spliced(part, spans);
    }

    /// Drop releases the working copy's contents once it is sealed: the open
    /// sheets (their originals, overlays and indexes), the shared strings and
    /// styles views, and every part's cached bytes (opc.Package.DropContents).
    /// apply calls it in the sealed callback before the gate, so the gate's
    /// scan of the output is not held beside the input sheet (the 1.3 N + T
    /// budget). The workspace must not be used after it.
    pub fn drop(&self) {
        self.release_views();
        self.pkg.drop_contents();
    }

    /// release_views drops the open sheets and the shared strings and
    /// styles views. The sheets and styles hold the workspace, so it is
    /// freed only after this.
    pub(crate) fn release_views(&self) {
        self.open.take();
        self.strings.take();
        self.styles.take();
    }
}
