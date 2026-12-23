use std::cell::RefCell;
use std::rc::Rc;
use xlsx_model::Shows;

/// Env is what an operation runs against: the plan's working copy and
/// what the operation reports back for the result.
#[derive(Clone)]
pub struct Env {
    /// WS is the plan's working copy.
    pub ws: Rc<xlsx_edit::Workspace>,
    /// Index is the operation's position in the plan.
    pub index: i64,
    /// Author is the plan's author, whom new comments are by.
    pub author: Rc<str>,
    /// IDs is the transaction's source of fresh GUIDs (plan.Tx.IDs); nil
    /// means ids.Default(). Operations use nothing else for new ids.
    pub ids: Rc<dyn ids::Source>,
    /// Created is the address of what the operation created that its `as`
    /// names (sheet.add: "sheet:New").
    pub created: RefCell<String>,
    /// Changed are the result's changed units, in the order reported;
    /// Deleted the addresses that no longer exist (rows "Budget!5:7",
    /// columns "Budget!C:E", names "name:Tax"); RefErrors the cells or
    /// names a delete turned into #REF! (the ref_error hazard).
    pub changed: RefCell<Vec<Unit>>,
    pub deleted: RefCell<Vec<String>>,
    pub ref_errors: RefCell<Vec<String>>,
    /// Shifted are the structural edits the op made (row and column
    /// inserts and deletes) and Renamed the sheet renames ([old, new]),
    /// in order: apply rebases the units earlier ops reported, and the
    /// aliases, so that every id in the result is a final address.
    pub shifted: RefCell<Vec<xlsx_formula::Edit>>,
    pub renamed: RefCell<Vec<[String; 2]>>,
    /// Removed are the sheets the op deleted, by name: apply drops the
    /// units earlier ops reported on them.
    pub removed: RefCell<Vec<String>>,
    /// Copied is the part the op added as a copy and the part it copied,
    /// by part name ([copy, source]; sheet.duplicate): the commit gate
    /// lets the copy hold its source's own defects (integrity.Scope.Copies).
    pub copied: RefCell<[String; 2]>,
}

/// UnitKind is the kind of a changed unit.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum UnitKind {
    #[default]
    UnitRange = 0,
    UnitSheet = 1,
    UnitName = 2,
    UnitTable = 3,
    /// UnitDocument is the workbook's properties.
    UnitDocument = 4,
}

/// Lines says whether a UnitRange is a run of whole rows or columns.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Lines {
    #[default]
    No,
    Rows,
    Columns,
}

/// Unit is one changed unit.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Unit {
    pub kind: UnitKind,
    /// ID is its address.
    pub id: String,
    /// Sheet and the bounds are a UnitRange's (to read it back).
    pub sheet: String,
    pub r1: i64,
    pub c1: i64,
    pub r2: i64,
    pub c2: i64,
    pub lines: Lines,
    /// Shows are the facts of a UnitRange the result lists.
    pub shows: Shows,
    /// FormulasAdjusted is a UnitSheet's count of rewritten formulas.
    pub formulas_adjusted: i64,
    /// Link is set on a UnitRange reported only because a hyperlink's
    /// location in it changed (ChangedLink): a later op may change it
    /// back (a sheet renamed there and back), so apply lists it only
    /// when read shows it differently from the input.
    pub link: bool,
}

impl Unit {
    /// range_id is the address of a UnitRange, from its sheet and bounds.
    pub fn range_id(&self) -> String {
        match self.lines {
            Lines::No => xlsx_model::area(&self.sheet, self.r1, self.c1, self.r2, self.c2),
            Lines::Rows => xlsx_model::rows(&self.sheet, self.r1, self.r2),
            Lines::Columns => xlsx_model::cols(&self.sheet, self.c1, self.c2),
        }
    }
}

impl Env {
    /// new is the Env of the plan's operation index on ws, with nothing
    /// reported yet.
    pub fn new(
        ws: Rc<xlsx_edit::Workspace>,
        index: i64,
        author: Rc<str>,
        ids: Rc<dyn ids::Source>,
    ) -> Env {
        Env {
            ws,
            index,
            author,
            ids,
            created: RefCell::default(),
            changed: RefCell::default(),
            deleted: RefCell::default(),
            ref_errors: RefCell::default(),
            shifted: RefCell::default(),
            renamed: RefCell::default(),
            removed: RefCell::default(),
            copied: RefCell::default(),
        }
    }

    /// ChangedRange reports rows r1..r2, columns c1..c2 of sheet as changed.
    pub fn changed_range(&self, sheet: &str, r1: i64, c1: i64, r2: i64, c2: i64) {
        self.changed_facts(sheet, [r1, c1, r2, c2], Shows::default());
    }

    /// changed_facts is changed_range for the area [r1, c1, r2, c2], whose
    /// shows changed beside or instead of its cells.
    pub fn changed_facts(&self, sheet: &str, area: [i64; 4], shows: Shows) {
        self.push_range(sheet, area, Lines::No, Shows::CELLS.or(shows));
    }

    /// changed_lines reports the rows or columns from..=to of sheet, whose
    /// shows changed.
    pub fn changed_lines(&self, sheet: &str, lines: Lines, [from, to]: [i64; 2], shows: Shows) {
        let area = match lines {
            Lines::Columns => [1, from, xlsx_formula::MAX_ROWS, to],
            _ => [from, 1, to, xlsx_formula::MAX_COLS],
        };
        self.push_range(sheet, area, lines, shows);
    }

    /// push_range reports a UnitRange.
    fn push_range(&self, sheet: &str, [r1, c1, r2, c2]: [i64; 4], lines: Lines, shows: Shows) {
        let mut unit = Unit {
            kind: UnitKind::UnitRange,
            sheet: sheet.into(),
            r1,
            c1,
            r2,
            c2,
            lines,
            shows,
            ..Unit::default()
        };
        unit.id = unit.range_id();
        self.changed.borrow_mut().push(unit);
    }

    /// ChangedLink reports rows r1..r2, columns c1..c2 of sheet, the range
    /// of a hyperlink whose location the op rewrote, as changed (Unit.Link).
    pub fn changed_link(&self, sheet: &str, r1: i64, c1: i64, r2: i64, c2: i64) {
        self.changed_facts(sheet, [r1, c1, r2, c2], Shows::HYPERLINKS);
        if let Some(unit) = self.changed.borrow_mut().last_mut() {
            unit.link = true;
        }
    }

    /// ChangedSheet reports sheet as restructured or adjusted.
    pub fn changed_sheet(&self, sheet: &str, adjusted: i64) {
        if let Some(u) = self
            .changed
            .borrow_mut()
            .iter_mut()
            .find(|u| u.kind == UnitKind::UnitSheet && u.sheet == sheet)
        {
            u.formulas_adjusted += adjusted;
            return;
        }
        let id = xlsx_model::sheet_id(sheet);
        self.changed.borrow_mut().push(Unit {
            kind: UnitKind::UnitSheet,
            id,
            sheet: sheet.into(),
            formulas_adjusted: adjusted,
            ..Unit::default()
        });
    }

    /// ChangedName reports a defined name (its address) as changed.
    pub fn changed_name(&self, id: &str) {
        self.changed.borrow_mut().push(Unit {
            kind: UnitKind::UnitName,
            id: id.into(),
            ..Unit::default()
        });
    }

    /// changed_document reports the workbook's properties as changed.
    pub fn changed_document(&self) {
        self.changed.borrow_mut().push(Unit {
            kind: UnitKind::UnitDocument,
            id: "document".into(),
            ..Unit::default()
        });
    }

    /// ChangedTable reports table name on sheet as changed (added).
    pub fn changed_table(&self, sheet: &str, name: &str) {
        let id = xlsx_model::table_id(name);
        self.changed.borrow_mut().push(Unit {
            kind: UnitKind::UnitTable,
            id,
            sheet: sheet.into(),
            ..Unit::default()
        });
    }

    /// Sheet opens the sheet named name for the operation, mapping the edit
    /// layer's errors onto the contract's: not_found and unreadable_target
    /// at field.
    pub fn sheet(
        &self,
        name: &str,
        field: &str,
    ) -> std::result::Result<Rc<xlsx_edit::Sheet>, gostd::Error> {
        self.ws.sheet(name).map_err(|e| from_edit(e, field))
    }
}

/// Rejection is an operation refusing the document: a contract error
/// code (not_found, ambiguous, unreadable_target, operation_failed), the
/// field at fault ("" for the operation), the message, and the detail
/// the contract asks for (unreadable_target: what is wrong;
/// operation_failed for a refused construct: the construct).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rejection {
    pub code: String,
    pub field: String,
    pub msg: String,
    pub detail: String,
    /// Hint is what the plan can do instead ("" for none).
    pub hint: String,
    /// Matches is an ambiguous selection's count.
    pub matches: i64,
}

impl gostd::ErrorValue for Rejection {
    fn message(&self) -> String {
        self.msg.clone()
    }
}

impl From<Rejection> for gostd::Error {
    fn from(r: Rejection) -> gostd::Error {
        gostd::Error::of(r)
    }
}

/// Refuse returns a Rejection with code, field and a formatted message.
pub fn refuse(code: &str, field: &str, msg: impl Into<String>) -> Rejection {
    Rejection {
        code: code.into(),
        field: field.into(),
        msg: msg.into(),
        ..Rejection::default()
    }
}

/// FromEdit maps an error of the edit layer onto a Rejection at field:
/// edit.ErrNotFound is not_found, *edit.Unreadable unreadable_target with
/// its detail, and a content types stream no part can be registered in
/// (*opc.ContentTypesError) unreadable_target with what is wrong with it;
/// a Rejection passes; anything else is returned as it is (a
/// bug or an I/O failure: internal).
pub fn from_edit(err: gostd::Error, field: &str) -> gostd::Error {
    if let Some(r) = err.find::<Rejection>() {
        return r;
    }
    let unreadable = |msg: String, detail: String| Rejection {
        code: cli::CODE_UNREADABLE_TARGET.into(),
        field: field.into(),
        msg,
        detail,
        hint: String::new(),
        matches: 0,
    };
    if let Some(r) = err.with_as(|u: &xlsx_edit::Unreadable| {
        unreadable(
            format!("{} cannot be edited safely", u.target),
            agent_text(&u.detail),
        )
    }) {
        return r.into();
    }
    let not_found = xlsx_edit::err_not_found();
    if err.is(&not_found) {
        // The edit layer names what is missing after its sentinel
        // ("edit: not in the workbook: sheet Nope").
        let what = err.to_string();
        let what = what
            .split_once(&format!("{not_found}: "))
            .map_or(what.as_str(), |(_, rest)| rest);
        return refuse(
            cli::CODE_NOT_FOUND,
            field,
            format!("the workbook has no {}", agent_text(what)),
        )
        .into();
    }
    // A defect of the input's content types stream: the op that must
    // register or drop a part's type refuses up front (contract
    // section 10).
    if let Some(r) = err.with_as(|ct: &opc::ContentTypesError| {
        unreadable(
            "the package's content types cannot be edited safely".into(),
            ct.detail(),
        )
    }) {
        return r.into();
    }
    // A part of the workbook the op had to read: its zip member is damaged
    // or its XML is not well formed.
    if unreadable_part(&err) {
        return unreadable(
            "a part of the workbook cannot be read".into(),
            cli::explain(&err),
        )
        .into();
    }
    err
}

/// unreadable_part reports whether err comes from a part that cannot be read:
/// opc's error of the part, or the parser's of its text.
pub fn unreadable_part(err: &gostd::Error) -> bool {
    err.with_as(|_: &opc::PartError| ()).is_some()
        || err.with_as(|_: &ooxml_tree::SyntaxError| ()).is_some()
}

/// AgentText is an edit-layer message as an agent sees it: without the
/// layer's "edit: " prefixes, which name the package that failed, not
/// what is wrong.
pub fn agent_text(s: &str) -> String {
    s.replace("edit: ", "")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edit_errors_become_rejections() {
        let get = |e: gostd::Error| {
            from_edit(e, "at")
                .downcast_ref::<Rejection>()
                .cloned()
                .unwrap()
        };
        let missing = xlsx_edit::err_not_found();
        let r = get(gostd::errorf!(wrap missing; "{missing}: sheet Nope"));
        assert_eq!(
            (r.code.as_str(), r.field.as_str(), r.msg.as_str()),
            ("not_found", "at", "the workbook has no sheet Nope")
        );
        let r = get(gostd::Error::of(xlsx_edit::Unreadable {
            target: "sheet:A".into(),
            detail: "edit: bad row".into(),
        }));
        assert_eq!(
            (r.code.as_str(), r.msg.as_str(), r.detail.as_str()),
            (
                "unreadable_target",
                "sheet:A cannot be edited safely",
                "bad row"
            )
        );
        assert_eq!(
            get(refuse("ambiguous", "select", "m").into()).field,
            "select"
        );
        let other = gostd::errorf!("disk");
        assert!(from_edit(other.clone(), "at").same(&other));
    }
}
