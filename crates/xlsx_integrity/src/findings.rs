use crate::*;
use std::cell::RefCell;
use std::collections::BTreeSet;

/// Kind names a class of fault. Kinds are internal: they map to no hazard
/// or contract error wording.
pub type Kind = String;

/// The package.
pub const PACKAGE_UNREADABLE: &str = "package.unreadable";

pub const PACKAGE_NO_WORKBOOK: &str = "package.no-workbook";

pub const PACKAGE_RELS: &str = "package.rels";

pub const PACKAGE_CONTENT_TYPES: &str = "package.content-types";

pub const PACKAGE_NO_TYPE: &str = "package.no-content-type";

pub const PACKAGE_TYPE_MISMATCH: &str = "package.content-type-mismatch";

pub const PACKAGE_PART_MISSING: &str = "package.part-missing";

pub const PACKAGE_PART_READ: &str = "package.part-unreadable";

pub const PACKAGE_CALC_CHAIN: &str = "package.calcchain";

pub const PACKAGE_STRICT: &str = "package.strict";

pub const XML_MALFORMED: &str = "xml.malformed";

/// The workbook.
pub const WORKBOOK_ROOT: &str = "workbook.root";

pub const WORKBOOK_NO_SHEETS: &str = "workbook.no-sheets";

pub const WORKBOOK_NO_VISIBLE: &str = "workbook.no-visible-sheet";

pub const SHEET_NAME_DUPLICATE: &str = "sheet.name-duplicate";

pub const SHEET_NAME_INVALID: &str = "sheet.name-invalid";

pub const SHEET_NAME_HISTORY: &str = "sheet.name-history";

pub const SHEET_NAME_APOSTROPHE: &str = "sheet.name-apostrophe";

pub const SHEET_ID_DUPLICATE: &str = "sheet.id-duplicate";

pub const SHEET_RID_DUPLICATE: &str = "sheet.rid-duplicate";

pub const SHEET_RID_UNRESOLVED: &str = "sheet.rid-unresolved";

pub const NAME_DUPLICATE: &str = "name.duplicate";

pub const NAME_REF_SHAPED: &str = "name.ref-shaped";

pub const NAME_INVALID: &str = "name.invalid";

pub const NAME_LOCAL_SHEET: &str = "name.local-sheet-range";

pub const NAME_EMPTY_CONTAINER: &str = "name.empty-container";

pub const LIMIT_SHEET_NAME: &str = "limits.sheet-name";

pub const LIMIT_DEFINED_NAME_SIZE: &str = "limits.defined-name";

/// Worksheets.
pub const WORKSHEET_ROOT: &str = "worksheet.root";

pub const WORKSHEET_CHILD_ORDER: &str = "worksheet.child-order";

pub const WORKSHEET_CHILD_COUNT: &str = "worksheet.child-count";

pub const WORKSHEET_EMPTY: &str = "worksheet.empty-container";

pub const WORKSHEET_ROW_ORDER: &str = "worksheet.row-order";

pub const WORKSHEET_CELL_ORDER: &str = "worksheet.cell-order";

pub const WORKSHEET_CELL_ROW: &str = "worksheet.cell-row";

pub const WORKSHEET_CELL_REF: &str = "worksheet.cell-ref";

pub const WORKSHEET_CELL_TYPE: &str = "worksheet.cell-type";

pub const WORKSHEET_STYLE: &str = "worksheet.style-range";

pub const WORKSHEET_DXF: &str = "worksheet.dxf-range";

pub const WORKSHEET_SST: &str = "worksheet.sst-range";

pub const WORKSHEET_SHARED_ORPH: &str = "worksheet.shared-orphan";

pub const WORKSHEET_SHARED_DUP: &str = "worksheet.shared-duplicate-master";

pub const WORKSHEET_ARRAY_REF: &str = "worksheet.array-ref";

pub const WORKSHEET_MERGE_REF: &str = "worksheet.merge-ref";

pub const WORKSHEET_MERGE_OVER: &str = "worksheet.merge-overlap";

pub const WORKSHEET_COLS: &str = "worksheet.cols";

pub const WORKSHEET_DIMENSION: &str = "worksheet.dimension";

pub const WORKSHEET_TABLE_REL: &str = "worksheet.table-rel-unresolved";

pub const LIMIT_ROW: &str = "limits.row";

pub const LIMIT_COLUMN: &str = "limits.column";

pub const LIMIT_CELL_TEXT: &str = "limits.cell-text";

pub const LIMIT_FORMULA: &str = "limits.formula";

/// Tables.
pub const TABLE_HEADER_MISMATCH: &str = "table.header-mismatch";

pub const TABLE_HEADER_MISSING: &str = "table.header-missing";

pub const TABLE_HEADER_ROWS: &str = "table.header-row-count";

pub const TABLE_REF: &str = "table.ref";

pub const TABLE_COLUMN_COUNT: &str = "table.column-count";

pub const TABLE_COLUMN_DUP: &str = "table.column-name-duplicate";

pub const TABLE_NAME_DUPLICATE: &str = "table.name-duplicate";

pub const TABLE_ID_DUPLICATE: &str = "table.id-duplicate";

pub const TABLE_FILTER: &str = "table.autofilter-outside";

/// Styles and shared strings.
pub const STYLES_MISSING: &str = "styles.missing";

pub const STYLES_RANGE: &str = "styles.id-range";

pub const STYLES_COUNT: &str = "styles.count";

pub const STYLES_EMPTY: &str = "styles.empty-container";

pub const SST_UNIQUE_COUNT: &str = "sst.unique-count";

pub const LIMIT_SST_ITEM_LEN: &str = "limits.shared-string";

/// Finding is one error kind in one part: the identity the gate compares.
/// Key narrows the kind to what is at fault without saying where (a
/// lowercased sheet name, a style index, a header text), so moving a fault
/// does not make a new one; it is "" when the kind needs none.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Finding {
    pub kind: Kind,
    /// Part is the part name ("/xl/worksheets/sheet1.xml"), "" for the
    /// package as a whole.
    pub part: String,
    pub key: String,
    /// From is not part of the identity (Has, Count and the gate ignore
    /// it): on a finding GateScoped returns in a copy a plan made
    /// (Scope.Copies), the address of the input sheet the copy's markup
    /// came from, whose finding it carries ("sheet:Budget"), or its part
    /// name when the input lists no sheet for it; "" otherwise.
    pub from: String,
}

/// compareFindings compares two findings by part, kind and key for sorting.
pub(crate) fn compare_findings(a: &Finding, b: &Finding) -> std::cmp::Ordering {
    a.part
        .cmp(&b.part)
        .then_with(|| a.kind.cmp(&b.kind))
        .then_with(|| a.key.cmp(&b.key))
}

impl Finding {
    /// String returns the finding's kind, part and key as a readable string.
    pub fn string(&self) -> String {
        let mut s = self.kind.clone();
        if !self.part.is_empty() {
            s += " in ";
            s += &self.part;
        }
        if !self.key.is_empty() {
            s += " (";
            s += &self.key;
            s += ")";
        }
        if !self.from.is_empty() {
            s += "; copied from ";
            s += &self.from;
            s += ", which has it in the input";
        }
        s
    }
}

/// Instance is one occurrence of a Finding with where it was found, in the
/// words of the workbook ("Sheet1!B7"). The Detail is not part of its
/// identity.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Instance {
    pub finding: Finding,
    pub detail: String,
}

/// Bounds that keep a hostile package's findings small: instances kept per
/// kind and part, and distinct keys per kind and part (more share the
/// key "").
pub(crate) const MAX_INSTANCES: i64 = 200;

pub(crate) const MAX_KEYS: i64 = 256;

/// Findings counts the findings of one workbook. The zero value is ready.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Findings {
    pub(crate) counts: RefCell<std::collections::BTreeMap<Finding, i64>>,
    pub(crate) instances: RefCell<Vec<Instance>>,
    pub(crate) per_kind: RefCell<std::collections::BTreeMap<[String; 2], i64>>,
    pub(crate) keys: RefCell<std::collections::BTreeMap<[String; 2], i64>>,
    /// totals counts the occurrences per kind and part, whatever their key.
    pub(crate) totals: RefCell<std::collections::BTreeMap<[String; 2], i64>>,
    pub(crate) notes: RefCell<Vec<String>>,
    /// sheets maps each worksheet's part key to its sheet name, as the
    /// workbook lists it; from maps a copy's part key to what Finding.From
    /// says of its findings (labelCopies).
    pub(crate) sheets: RefCell<std::collections::BTreeMap<String, String>>,
    pub(crate) from: RefCell<std::collections::BTreeMap<String, String>>,
}

impl Findings {
    /// add records one occurrence.
    pub(crate) fn add(&self, kind: &str, part: &str, key: &str, detail: &str) {
        let kp = [kind.to_string(), part.to_string()];
        let mut k = Finding {
            kind: kind.into(),
            part: part.into(),
            key: key.into(),
            from: String::new(),
        };
        let mut counts = self.counts.borrow_mut();
        if !key.is_empty() && !counts.contains_key(&k) {
            let mut keys = self.keys.borrow_mut();
            match keys.get_mut(&kp) {
                Some(n) if *n >= MAX_KEYS => k.key.clear(),
                Some(n) => *n += 1,
                None => {
                    keys.insert(kp.clone(), 1);
                }
            }
        }
        match counts.get_mut(&k) {
            Some(n) => *n += 1,
            None => {
                counts.insert(k.clone(), 1);
            }
        }
        *self.totals.borrow_mut().entry(kp.clone()).or_insert(0) += 1;
        let mut per_kind = self.per_kind.borrow_mut();
        let n = per_kind.entry(kp).or_insert(0);
        if *n < MAX_INSTANCES {
            *n += 1;
            self.instances.borrow_mut().push(Instance {
                finding: k,
                detail: detail.into(),
            });
        }
    }

    /// sheet records that the worksheet at part is the sheet name, for
    /// labelCopies and SheetName; the first name the workbook gives a part is kept.
    pub(crate) fn sheet(&self, part: &str, name: &str) {
        let k = opc::part_key(part);
        self.sheets
            .borrow_mut()
            .entry(k)
            .or_insert_with(|| name.into());
    }

    /// SheetName returns the name the checked workbook gives the worksheet at
    /// part (its first, when it lists the part twice), or false when it lists
    /// no sheet there or its workbook could not be read. A hazard on a
    /// worksheet's finding is reported at that sheet's address (ruling C12).
    pub fn sheet_name(&self, part: &str) -> Option<String> {
        let k = opc::part_key(part);
        self.sheets.borrow().get(&k).cloned()
    }

    /// note records a statement about what was not checked, once.
    pub(crate) fn note(&self, s: &str) {
        let mut notes = self.notes.borrow_mut();
        if !notes.iter().any(|n| n == s) {
            notes.push(s.into());
        }
    }

    /// Kinds returns the findings, ordered by part, kind, then key, a
    /// finding in a copy with its From.
    pub fn kinds(&self) -> Vec<Finding> {
        let mut out: Vec<Finding> = self.counts.borrow().keys().cloned().collect();
        out.sort_by(compare_findings);
        if !self.from.borrow().is_empty() {
            for f in &mut out {
                let k = opc::part_key(&f.part);
                f.from = self.from.borrow().get(&k).cloned().unwrap_or_default();
            }
        }
        out
    }
}

/// identity returns k without its From, the key its count is kept under.
pub(crate) fn identity(k: &Finding) -> Finding {
    Finding {
        from: String::new(),
        ..k.clone()
    }
}

impl Findings {
    /// Count returns how often the finding k occurs (k.From is ignored).
    pub fn count(&self, k: &Finding) -> i64 {
        let counts = self.counts.borrow();
        let n = if k.from.is_empty() {
            counts.get(k)
        } else {
            counts.get(&identity(k))
        };
        n.copied().unwrap_or(0)
    }

    /// Has reports whether the finding k occurs (k.From is ignored).
    pub fn has(&self, k: &Finding) -> bool {
        self.count(k) > 0
    }

    /// HasKind reports whether any finding of the kind occurs.
    pub fn has_kind(&self, k: &str) -> bool {
        self.counts.borrow().keys().any(|f| f.kind == k)
    }

    /// Len returns the number of distinct findings.
    pub fn len(&self) -> i64 {
        self.counts.borrow().len() as i64
    }

    /// Empty reports whether there are no findings.
    pub fn empty(&self) -> bool {
        self.counts.borrow().is_empty()
    }

    /// Instances returns the occurrences kept (at most 200 per kind and part),
    /// in the order found.
    pub fn instances(&self) -> Vec<Instance> {
        self.instances.borrow().clone()
    }

    /// Notes returns what Check did not check (pending work), in the order
    /// noted.
    pub fn notes(&self) -> Vec<String> {
        self.notes.borrow().clone()
    }
}

/// Introduced returns the findings of which after has more occurrences
/// than before: new ones, and more of a kind the input already had in that
/// part with that key. Faults the input had never count: where before has
/// MAX_KEYS keys of a kind in a part, a key it does not name may be one it
/// counted without, so such a finding is introduced only when the part has
/// more of the kind in all.
pub fn introduced(before: &Findings, after: &Findings) -> Vec<Finding> {
    let mut out = after.kinds();
    out.retain(|k| after.count(k) > before.count(k) && !before.may_hold(after, k));
    out
}

impl Findings {
    /// may_hold reports whether self may have counted k without its key: it
    /// ran out of keys for k's kind and part, does not name it, and has as
    /// many occurrences of the kind there as after.
    fn may_hold(&self, after: &Findings, k: &Finding) -> bool {
        let kp = [k.kind.to_string(), k.part.clone()];
        let of = |m: &RefCell<std::collections::BTreeMap<[String; 2], i64>>| {
            m.borrow().get(&kp).copied().unwrap_or(0)
        };
        of(&self.keys) >= MAX_KEYS
            && (k.key.is_empty() || !self.has(k))
            && of(&after.totals) <= of(&self.totals)
    }
}

/// GateFailure is a refusal: what the edit would have broken.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GateFailure {
    pub introduced: Vec<Finding>,
    /// Instances are the occurrences of the introduced findings that
    /// were kept, for the message.
    pub instances: Vec<Instance>,
}

impl gostd::ErrorValue for GateFailure {
    fn message(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        for i in &self.instances {
            let mut l = i.finding.string();
            if !i.detail.is_empty() {
                l += ": ";
                l += &i.detail;
            }
            lines.push(l);
        }
        if lines.is_empty() {
            lines.extend(self.introduced.iter().map(Finding::string));
        }
        const SHOWN: usize = 12;
        if lines.len() > SHOWN {
            let more = lines.len() - SHOWN;
            lines.truncate(SHOWN);
            lines.push(format!("and {more} more"));
        }
        format!("the edit would damage the workbook: {}", lines.join("; "))
    }
}

/// Gate is the commit rule: output may not have a finding input lacks. It
/// returns nil or a *GateFailure.
pub fn gate(
    input: &(impl opc::Input + ?Sized),
    output: &(impl opc::Input + ?Sized),
) -> std::result::Result<(), gostd::Error> {
    gate_findings(&check(input), &check(output))
}

/// GateFindings is Gate over two checks already made.
pub fn gate_findings(before: &Findings, after: &Findings) -> std::result::Result<(), gostd::Error> {
    let introduced = introduced(before, after);
    if introduced.is_empty() {
        return Ok(());
    }
    let intro: BTreeSet<Finding> = introduced.iter().map(identity).collect();
    let instances = after
        .instances
        .borrow()
        .iter()
        .filter(|i| intro.contains(&i.finding))
        .cloned()
        .collect();
    Err(gostd::Error::of(GateFailure {
        introduced,
        instances,
    }))
}
