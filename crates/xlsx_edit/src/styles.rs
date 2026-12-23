use crate::*;
use gostd::{Error, Result, strconv};
use ooxml_tree::Node;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Styles is the working copy's styles part (xl/styles.xml), a small part
/// edited as a tree through the edit core. This file is the designer-owned
/// shell: it reads the lists into a StyleTable, asks the pure kernel
/// (stylekernel.go: PlanFormat, PlanNumFmt, NumFmtOf; kernel K6) what to
/// do, and appends what the plan says (numFmt, font, fill, xf), updating
/// each list's count. It never reorders, rewrites or removes an entry, so
/// every existing s index keeps its meaning.
#[derive(Clone)]
pub struct Styles {
    pub(crate) w: Rc<Workspace>,
    /// part is the styles part's name; "" while a workbook without one
    /// plans against DefaultStyles, until apply adds it (in namespace
    /// ns) on the first entry a plan appends.
    pub(crate) part: RefCell<String>,
    pub(crate) ns: String,
    pub(crate) h: RefCell<Option<Rc<ooxml_edit::Handle>>>,
    pub(crate) table: RefCell<Rc<StyleTable>>,
    /// cellStyleXfs is the number of cellStyleXfs entries (-1 when the
    /// part has none), for checkBase.
    pub(crate) cell_style_xfs: Cell<i64>,
    /// missing are the lists of DefaultStyles (whole elements) a styles
    /// part without cellXfs lacks, planned against and added by open
    /// (planDefaults).
    pub(crate) missing: RefCell<Vec<String>>,
    /// dxfsIn is the dxfs list as the plan found it (recorded by
    /// WithDxf before its first append), and added is set when this plan
    /// added the part (open): dropMadeDxfs restores them.
    pub(crate) dxfs_in: RefCell<DxfsInput>,
    pub(crate) added: Cell<bool>,
    /// named is the plan's scan for references past the end of the
    /// dxfs list (dxfNamedAt, ruling C13).
    pub(crate) named: RefCell<DxfNamedSet>,
}

/// CellFormat is a set of formatting changes (range.format). A nil field
/// leaves that property as the base xf has it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellFormat {
    /// NumberFormat is a format code ("0.00", "yyyy-mm-dd"); a built-in
    /// code is written as its built-in id.
    pub number_format: Option<String>,
    /// Bold, Italic and Underline (single) set the font's b, i and u.
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    /// Color is the font colour and Fill a solid fill, each "RRGGBB"
    /// (written as rgb="FFRRGGBB", upper case).
    pub color: Option<String>,
    pub fill: Option<String>,
    /// Align is alignment@horizontal and Valign alignment@vertical, as
    /// ST_HorizontalAlignment and ST_VerticalAlignment spell them; Wrap is
    /// alignment@wrapText.
    pub align: Option<String>,
    pub valign: Option<String>,
    pub wrap: Option<bool>,
    /// Border is every edge's style (ST_BorderStyle; "none" removes the
    /// edges) and BorderColor its colour, RRGGBB (nil: automatic).
    pub border: Option<String>,
    pub border_color: Option<String>,
}

gostd::sentinel! {
    /// ErrNoStyles is returned by Styles for a Strict workbook without a
    /// styles part (an op that needs one refuses with unreadable_target).
    pub fn err_no_styles = "edit: the workbook has no styles part"
}

impl Workspace {
    /// Styles returns the styles part, opened on first use; *Unreadable when
    /// it does not parse or has no cellXfs. A transitional workbook without
    /// a styles part gets DefaultStyles, whose entry 0 is what the missing
    /// part meant: nothing is added until a plan appends an entry (apply),
    /// so a format that changes nothing still writes nothing. A Strict
    /// workbook without one is ErrNoStyles (the part would be the first
    /// Strict part this tool writes).
    pub fn styles(self: &Rc<Self>) -> Result<Rc<Styles>> {
        let opened = self.styles.borrow().clone();
        if let Some(st) = opened {
            return Ok(st);
        }
        let rels = self.pkg.rels(&self.wb)?;
        let mut part = String::new();
        // ctypes::is, not the exact type: Strict workbooks name the styles
        // part with the purl.oclc.org relationship type.
        for r in rels.all() {
            if !ooxml_ctypes::is(&r.type_, ooxml_ctypes::REL_STYLES) {
                continue;
            }
            if let Ok(p) = rels.target_part(&r)
                && !r.external()
                && self.pkg.has(&p)
            {
                part = p;
                break;
            }
        }
        let mut ns = "";
        let root = if part.is_empty() {
            ns = self.names_root()?.space();
            if ns != xlsx_sml::NS_MAIN {
                return Err(err_no_styles());
            }
            Some(default_styles_root(ns)?)
        } else {
            let unread = |err| unreadable(&part, format!("the styles part cannot be read: {err}"));
            self.small_tree_(&part).map_err(unread)?.root()
        };
        let root = match root {
            Some(root) if xlsx_sml::is_main(root.space()) && root.local() == "styleSheet" => root,
            _ => return Err(unreadable(&part, "the styles part has no cellXfs")),
        };
        let table = xlsx_cellfmt::read_lists(root);
        let mut ambiguous = table.ambiguous.to_string();
        let mut cell_style_xfs = -1;
        if let Some(c) = xlsx_sml::main_child(root, "cellStyleXfs") {
            let (xfs, ok) = xlsx_sml::entries(c, "xf");
            if !ok && ambiguous.is_empty() {
                ambiguous = "cellStyleXfs".to_string();
            }
            cell_style_xfs = xfs.len() as i64;
        }
        if !ambiguous.is_empty() {
            // An index past the AlternateContent would name an entry
            // whose position is not derived (sml.Entries).
            let detail = format!(
                "the styles part's {ambiguous} holds an mc:AlternateContent whose branches differ in entries"
            );
            return Err(unreadable(&part, detail));
        }
        let defaults = !part.is_empty() && xlsx_sml::main_child(root, "cellXfs").is_none();
        let st = Rc::new(Styles {
            w: self.clone(),
            part: RefCell::new(part),
            ns: ns.to_string(),
            h: RefCell::default(),
            table: RefCell::new(Rc::new(table)),
            cell_style_xfs: Cell::new(cell_style_xfs),
            missing: RefCell::default(),
            dxfs_in: RefCell::default(),
            added: Cell::new(false),
            named: RefCell::default(),
        });
        if defaults {
            st.plan_defaults(root)?;
        }
        *self.styles.borrow_mut() = Some(st.clone());
        Ok(st)
    }
}

/// unreadable is *Unreadable at target, with detail.
fn unreadable(target: &str, detail: impl Into<String>) -> Error {
    Error::of(Unreadable {
        target: target.to_string(),
        detail: detail.into(),
    })
}

/// countXfs is the number of xf entries of root's cellStyleXfs, -1 when
/// it has none.
pub(crate) fn count_xfs(root: Node) -> i64 {
    match xlsx_sml::main_child(root, "cellStyleXfs") {
        Some(c) => c.elements_seq().filter(|e| e.local() == "xf").count() as i64,
        None => -1,
    }
}

/// defaultLists are the lists of DefaultStyles that its cellXfs entry 0
/// stands on, in CT_Stylesheet's order: what a styles part without
/// cellXfs is given, each only when the part lacks it, before the first
/// entry a plan appends.
pub(crate) const DEFAULT_LISTS: &[&str] = &[
    "fonts",
    "fills",
    "borders",
    "cellStyleXfs",
    "cellXfs",
    "cellStyles",
];

impl Styles {
    /// planDefaults plans against a styles part whose styleSheet has no
    /// cellXfs (calamine nonstandard-xml-ns-prefix.xlsx, apache-poi
    /// 47889.xlsx, closedxml EmptyStyles.xlsx): every unstyled cell has the
    /// format cellXfs entry 0 of DefaultStyles gives (General, the default
    /// font), so a write that needs no style changes nothing here, and the
    /// lists the part lacks are taken from DefaultStyles, in the part's
    /// namespace, and written (open) only when a plan first appends an
    /// entry. A cell whose style names an entry is still a defect: checkBase
    /// refuses it (contract section 10).
    pub(crate) fn plan_defaults(&self, root: Node) -> Result<()> {
        let def = default_styles_root(root.space())?;
        let dt = xlsx_cellfmt::read_lists(def);
        let mut table = (*self.table()).clone();
        let mut missing = Vec::new();
        for &name in DEFAULT_LISTS {
            if xlsx_sml::main_child(root, name).is_some() {
                continue;
            }
            let Some(list) = xlsx_sml::main_child(def, name) else {
                continue;
            };
            missing.push(String::from_utf8_lossy(&list.bytes()).into_owned());
            match name {
                "fonts" => table.fonts = dt.fonts.clone(),
                "fills" => table.fills = dt.fills.clone(),
                "borders" => table.borders = dt.borders.clone(),
                "cellStyleXfs" => self.cell_style_xfs.set(count_xfs(def)),
                "cellXfs" => table.xfs = dt.xfs.clone(),
                _ => {}
            }
        }
        *self.table.borrow_mut() = Rc::new(table);
        self.missing.borrow_mut().extend(missing);
        Ok(())
    }

    /// table returns the lists as the plan has left them.
    pub(crate) fn table(&self) -> Rc<StyleTable> {
        self.table.borrow().clone()
    }

    /// Count returns the number of cellXfs entries: a valid s is below it.
    pub fn count(&self) -> i64 {
        self.table().xfs.len() as i64
    }

    /// NumFmt returns the number format of cellXfs entry xf: its id and its
    /// code (a built-in's from numfmt.BuiltIn), ok false when xf is out of
    /// range or the code cannot be found.
    pub fn num_fmt(&self, xf: i64) -> Option<(i64, String)> {
        num_fmt_of(&self.table(), xf)
    }

    /// checkBase is *Unreadable when cellXfs entry xf cannot be the base of a
    /// new entry: it does not exist, or names a font, fill, border or cell
    /// style the part does not have. A new entry would copy the broken reference, a
    /// fault the input had once made twice (the gate counts it introduced);
    /// the target is too broken to edit safely (contract §10).
    pub(crate) fn check_base(&self, xf: i64) -> Result<()> {
        let bad = |detail: String| {
            let part = self.part.borrow().clone();
            if part.is_empty() {
                return Err(unreadable(
                    &self.w.wb,
                    detail + " (the workbook has no styles part)",
                ));
            }
            Err(unreadable(&part, detail))
        };
        let t = self.table();
        let Some(tag) = usize::try_from(xf).ok().and_then(|i| t.xfs.get(i)) else {
            return bad(format!(
                "the cell's style {xf} is not in cellXfs ({} entries)",
                t.xfs.len()
            ));
        };
        let Ok(tok) = ooxml_xmlscan::next(tag, 0) else {
            return bad(format!("cellXfs entry {xf} cannot be read"));
        };
        // A part without borders gets its first with the edit.
        let borders = match t.borders.len() as i64 {
            0 => -1,
            n => n,
        };
        let lists = [
            ("fontId", t.fonts.len() as i64),
            ("fillId", t.fills.len() as i64),
            ("borderId", borders),
            ("xfId", self.cell_style_xfs.get()),
        ];
        for (attr, n) in lists {
            if n < 0 {
                continue;
            }
            // "0" is the schema default.
            let v = ooxml_xmlscan::find_attr(tag, tok, attr)
                .map_or(Cow::Borrowed("0"), |a| a.value(tag));
            if !strconv::atoi(&v).is_ok_and(|id| id >= 0 && id < n) {
                return bad(format!(
                    "cellXfs entry {xf} has {attr}={v}, the list has {n}"
                ));
            }
        }
        Ok(())
    }

    /// WithNumFmt returns the index of a cellXfs entry that is xf with its
    /// number format set to id (built-in) and applyNumberFormat="1",
    /// interning it. It is how a date written into a cell without a date
    /// format gets format 14 (date), 22 (date and time) or 21 (time)
    /// (decision 9, survey W7).
    pub fn with_num_fmt(&self, xf: i64, id: i64) -> Result<i64> {
        self.check_base(xf)?;
        let p = plan_num_fmt(&self.table(), xf, id)?;
        self.apply(&p)
    }

    /// WithFormat returns the index of a cellXfs entry that is xf with f
    /// applied (and the matching apply* attributes set), interning it and
    /// any font, fill or numFmt it needs. A bad value is an error that
    /// changes nothing. An xf that already holds f (Holds) is given back as
    /// it is, without checkBase: nothing is copied from it.
    pub fn with_format(&self, xf: i64, f: &CellFormat) -> Result<i64> {
        if self.holds(xf, f) {
            return Ok(xf);
        }
        self.check_base(xf)?;
        let p = plan_format(&self.table(), xf, f)?;
        self.apply(&p)
    }

    /// apply appends what plan p says, in list order, and returns p.XF. A
    /// new cellXfs entry whose index a style of the input already names is
    /// *Unreadable, nothing appended (xfNamedAt, ruling C18).
    pub(crate) fn apply(&self, p: &StylePlan) -> Result<i64> {
        let new = [
            &p.new_num_fmt,
            &p.new_font,
            &p.new_fill,
            &p.new_border,
            &p.new_xf,
        ];
        if new.iter().all(|x| x.is_empty()) {
            return Ok(p.xf);
        }
        if !p.new_xf.is_empty() {
            self.xf_named_at(p.xf)?;
        }
        let h = self.open()?;
        self.append_member(&h, "numFmts", "x:CT_NumFmts", "numFmt", &p.new_num_fmt)?;
        self.append_member(&h, "fonts", "x:CT_Fonts", "font", &p.new_font)?;
        self.append_member(&h, "fills", "x:CT_Fills", "fill", &p.new_fill)?;
        self.append_member(&h, "borders", "x:CT_Borders", "border", &p.new_border)?;
        self.append_member(&h, "cellXfs", "x:CT_CellXfs", "xf", &p.new_xf)?;
        let table = Rc::new(xlsx_cellfmt::read_lists(h.elem(0)));
        *self.table.borrow_mut() = table;
        Ok(p.xf)
    }

    /// open makes the styles part editable: added (DefaultStyles in the
    /// workbook's namespace) when the workbook has none, its handle taken
    /// from the edit core, and the lists a part without cellXfs lacks
    /// (planDefaults) inserted where CT_Stylesheet puts them. It returns the
    /// part's handle.
    pub(crate) fn open(&self) -> Result<Rc<ooxml_edit::Handle>> {
        let mut part = self.part.borrow().clone();
        if part.is_empty() {
            part = self.w.add_styles_part(&self.ns)?;
            *self.part.borrow_mut() = part.clone();
            self.added.set(true);
        }
        let opened = self.h.borrow().clone();
        let h = match opened {
            Some(h) => h,
            None => {
                let h = self.w.core.part(&part)?;
                *self.h.borrow_mut() = Some(h.clone());
                h
            }
        };
        loop {
            let first = self.missing.borrow().first().cloned();
            let Some(x) = first else {
                return Ok(h);
            };
            let name = x[1..].split([' ', '>']).next().unwrap_or_default();
            self.w
                .insert_small(&part, h.elem(0), "x:CT_Stylesheet", name, &x)?;
            self.missing.borrow_mut().remove(0);
        }
    }

    /// appendMember appends element x ("" for none) to the root's container
    /// list (of schema type ctype, members named member), creating the
    /// container where CT_Stylesheet puts it when the part has none, and
    /// sets the container's count to its number of entries (sml.Entries). h is
    /// the open part (open).
    pub(crate) fn append_member(
        &self,
        h: &ooxml_edit::Handle,
        container: &str,
        ctype: &str,
        member: &str,
        x: &str,
    ) -> Result<()> {
        if x.is_empty() {
            return Ok(());
        }
        let part = self.part.borrow().clone();
        let root = h.elem(0);
        let c = match xlsx_sml::main_child(root, container) {
            Some(c) => c,
            None => {
                let empty = format!(r#"<{container} count="0"></{container}>"#);
                self.w
                    .insert_small(&part, root, "x:CT_Stylesheet", container, &empty)?;
                match xlsx_sml::main_child(root, container) {
                    Some(c) => c,
                    None => gostd::bail!("edit: the {container} list was not inserted"),
                }
            }
        };
        self.w.insert_small(&part, c, ctype, member, x)?;
        // count is the number of entries (an mc:AlternateContent is its
        // Fallback's members), what the index of the member just added is
        // one below; a count the input had wrong is corrected, as the
        // element is rewritten here anyway.
        let (entries, _) = xlsx_sml::entries(c, member);
        let path = ooxml_edit::Path(vec![sml().name(container.to_string())]);
        h.set_attr(&path, "count", &entries.len().to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::sheet::tests::open_book;
    use crate::*;
    use std::rc::Rc;

    /// An entry that names a border the part does not have is no base for a
    /// new one; a part without borders has none to check.
    #[test]
    fn check_base_border() {
        let st = open_book("", "<sheetData/>", "", "").styles().unwrap();
        let mut table = StyleTable {
            fonts: vec!["<font/>".into()],
            fills: vec!["<fill/>".into()],
            xfs: vec![
                r#"<xf fontId="0" fillId="0" borderId="0"/>"#.into(),
                r#"<xf fontId="0" fillId="0" borderId="9"/>"#.into(),
            ],
            ..Default::default()
        };
        *st.table.borrow_mut() = Rc::new(table.clone());
        assert!(st.check_base(1).is_ok());
        table.borders = vec!["<border/>".into()];
        *st.table.borrow_mut() = Rc::new(table);
        assert!(st.check_base(0).is_ok());
        assert!(st.check_base(1).unwrap_err().find::<Unreadable>().is_some());
    }
}
