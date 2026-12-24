use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::LazyLock;

/// SetSectionLayout is section.set_layout (docxdriver's set_section_layout).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetSectionLayout {
    #[tag(
        json = "at",
        doc = "The section: section:0A1B2C3D as read shows it, section:final (the last), section:2 (counting from 1) or section:$name. Left out: section 1.",
        default_ = "null"
    )]
    pub at: Option<SectionAddress>,
    #[tag(
        json = "page_size",
        default_ = "null",
        enum_ = "letter,legal,a4,a3,a5",
        doc = "In place of width and height."
    )]
    pub page_size: Option<String>,
    #[tag(
        json = "width",
        default_ = "null",
        doc = "The page's width; with height."
    )]
    pub width: Option<Points>,
    #[tag(
        json = "height",
        default_ = "null",
        doc = "The page's height; with width."
    )]
    pub height: Option<Points>,
    #[tag(
        json = "orientation",
        default_ = "null",
        enum_ = "portrait,landscape",
        schema = "w:ST_PageOrientation",
        doc = "landscape is wider than high: the page's sides change places when they must."
    )]
    pub orientation: Option<String>,
    #[tag(
        json = "columns",
        default_ = "null",
        doc = "The number of text columns, 1 to 45."
    )]
    pub columns: Option<Whole>,
    #[tag(
        json = "column_spacing",
        default_ = "null",
        doc = "The space between columns."
    )]
    pub column_spacing: Option<Points>,
    #[tag(
        json = "column_widths",
        default_ = "null",
        doc = "A width for each column, when they differ."
    )]
    pub column_widths: Option<Vec<Points>>,
    #[tag(
        json = "column_separator",
        default_ = "null",
        doc = "A line between the columns."
    )]
    pub column_separator: Option<bool>,
    #[tag(
        json = "break_type",
        default_ = "null",
        enum_ = "next_page=nextPage,continuous,odd_page=oddPage,even_page=evenPage,next_column=nextColumn",
        schema = "w:ST_SectionMark",
        doc = "Where the section starts."
    )]
    pub break_type: Option<SectionBreak>,
    #[tag(
        json = "page_number_format",
        default_ = "null",
        enum_ = "decimal,upper_roman=upperRoman,lower_roman=lowerRoman,upper_letter=upperLetter,lower_letter=lowerLetter",
        schema = "w:ST_NumberFormat",
        doc = "How page numbers are written."
    )]
    pub page_number_format: Option<PageNumberFormat>,
    #[tag(
        json = "page_number_start",
        default_ = "null",
        doc = "The section's first page number."
    )]
    pub page_number_start: Option<Whole>,
    #[tag(
        json = "page_number_continue",
        default_ = "null",
        doc = "Only true: numbering goes on from the section before."
    )]
    pub page_number_continue: Option<bool>,
}

impl Spec for SetSectionLayout {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opSectionSetLayout is section.set_layout's entry in the operation table.
pub(crate) fn op_section_set_layout() -> OpDef {
    OpDef {
        name: "section.set_layout".into(),
        new: Some(Rc::new(|| Box::new(SetSectionLayout::default()))),
        rules: set_section_layout_rules(),
        track_guards: vec!["a pending section property change by another author".into()],
        direct_guards: vec!["a pending section property change".into()],
        ..Default::default()
    }
}

/// pageSizes are the named page sizes in twips (width, height, portrait).
pub(crate) static PAGE_SIZES: LazyLock<BTreeMap<&'static str, [i64; 2]>> = LazyLock::new(|| {
    BTreeMap::from([
        ("a3", [16838, 23811]),
        ("a4", [11906, 16838]),
        ("a5", [8391, 11906]),
        ("legal", [12240, 20160]),
        ("letter", [12240, 15840]),
    ])
});

/// satAdd returns the saturating sum of a and b.
pub(crate) fn sat_add(a: i64, b: i64) -> i64 {
    a.saturating_add(b)
}

/// satMul returns the saturating product of a and b.
pub(crate) fn sat_mul(a: i64, b: i64) -> i64 {
    if a == 0 || b == 0 {
        return 0;
    }
    let p = a.wrapping_mul(b);
    if p.wrapping_div(b) != a {
        return if (a > 0) == (b > 0) {
            i64::MAX
        } else {
            i64::MIN
        };
    }
    p
}

/// col_elements are the w:col children of cols, in order.
fn col_elements(cols: Node) -> Vec<Node> {
    cols.elements()
        .into_iter()
        .filter(|n| docx_model::is_w(*n, "col"))
        .collect()
}

/// layoutPlan is what the operation writes, worked out before any change.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LayoutPlan {
    pub(crate) w: i64,
    pub(crate) h: i64,
    pub(crate) orient: String,
    pub(crate) count: i64,
    pub(crate) gap: i64,
    pub(crate) change_size: bool,
    pub(crate) change_columns: bool,
}

impl SetSectionLayout {
    /// plan works out the page size and the columns (layout.rs
    /// set_section_layout) and refuses columns that do not fit the text area.
    pub(crate) fn plan(
        &self,
        sect: Option<Node>,
        label: &str,
    ) -> std::result::Result<LayoutPlan, gostd::Error> {
        let mut p = LayoutPlan {
            w: sect_int(sect, "pgSz", "w", 12240),
            h: sect_int(sect, "pgSz", "h", 15840),
            ..Default::default()
        };
        if let Some(size) = &self.page_size {
            [p.w, p.h] = PAGE_SIZES.get(size.as_str()).copied().unwrap_or_default();
        }
        if let (Some(w), Some(h)) = (self.width, self.height) {
            (p.w, p.h) = (w.0, h.0);
        }
        p.orient = "portrait".into();
        if let Some(v) = sect
            .and_then(|s| docx_model::child_w(s, "pgSz"))
            .and_then(|sz| docx_model::attr(sz, "orient"))
        {
            p.orient = v.into_owned();
        }
        if let Some(v) = &self.orientation {
            p.orient = v.clone();
        }
        p.change_size =
            self.page_size.is_some() || self.width.is_some() || self.orientation.is_some();
        // A width and height are stored as given; a page size or an
        // orientation turns the page.
        let turned = self.page_size.is_some() || self.orientation.is_some();
        if turned && (p.orient == "landscape" && p.w < p.h || p.orient == "portrait" && p.w > p.h) {
            (p.w, p.h) = (p.h, p.w);
        }
        let area =
            p.w.wrapping_sub(sect_int(sect, "pgMar", "left", 1440))
                .wrapping_sub(sect_int(sect, "pgMar", "right", 1440))
                .wrapping_sub(sect_int(sect, "pgMar", "gutter", 0));
        let cols = sect
            .and_then(|s| docx_model::child_w(s, "cols"))
            .map(col_elements)
            .unwrap_or_default();
        let old_widths: Vec<i64> = cols.iter().filter_map(|c| attr_int(*c, "w")).collect();
        p.count = if let Some(n) = self.columns {
            n.int()
        } else if let Some(ws) = &self.column_widths {
            ws.len() as i64
        } else {
            let def = if old_widths.is_empty() {
                1
            } else {
                old_widths.len() as i64
            };
            sect_int(sect, "cols", "num", def)
        };
        p.gap = sect_int(sect, "cols", "space", 720);
        if let Some(v) = self.column_spacing {
            p.gap = v.0;
        }
        let mut gap_total = 0;
        if self.column_spacing.is_none()
            && self.column_widths.is_none()
            && self.columns.is_none()
            && !old_widths.is_empty()
        {
            for c in &cols[..cols.len() - 1] {
                gap_total = sat_add(gap_total, attr_int(*c, "space").unwrap_or(p.gap));
            }
        } else {
            gap_total = sat_mul(p.gap, p.count.wrapping_sub(1).max(0));
        }
        let unequal = match &self.column_widths {
            Some(ws) => ws.iter().map(|w| w.0).collect(),
            None => old_widths,
        };
        p.change_columns = self.columns.is_some()
            || self.column_spacing.is_some()
            || self.column_widths.is_some()
            || self.column_separator.is_some();
        if p.change_columns || p.change_size {
            if area <= 0 || gap_total >= area {
                return Err(reject(
                    "operation_failed",
                    "",
                    format!("blocked in {label}: columns do not fit the section text area"),
                ));
            }
            let sum = unequal.iter().fold(gap_total, |sum, w| sat_add(sum, *w));
            if !unequal.is_empty()
                && (self.columns.is_none() || self.column_widths.is_some())
                && sum > area
            {
                return Err(reject(
                    "operation_failed",
                    "column_widths",
                    format!(
                        "blocked in {label}: column widths and spacing exceed the section text area"
                    ),
                ));
            }
        }
        Ok(p)
    }

    /// Run sets the section's page size and orientation, columns, break type
    /// and page numbering (layout.rs set_section_layout). A section with a
    /// pending property change is refused in direct mode, and in track mode
    /// when another author made it; track mode records the properties before
    /// the change in a w:sectPrChange, direct mode accepts it.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let mut s = env.section(self.at.as_ref())?;
        s.guard_change(true)?;
        let p = self.plan(s.sect, &s.label())?;
        s.change(&mut |h, sect| self.apply(h, sect, &p))?;
        Ok(())
    }

    /// apply writes the layout into sect.
    pub(crate) fn apply(
        &self,
        h: &ooxml_edit::Handle,
        sect: Node,
        p: &LayoutPlan,
    ) -> std::result::Result<(), gostd::Error> {
        let child = |local: &str| h.ensure_in(sect, &docx_edit::w(local.to_string()));
        if p.change_size {
            let n = child("pgSz")?;
            // A page already of this size and orientation is left as it is
            // (an absent w:orient is portrait); otherwise the size is
            // written, a length already of its value as it is stored, a
            // changed one in the form it holds and a new one in the
            // conformance class's (setTwips), and w:orient only where the
            // plan gives an orientation: a stored one is kept, and none is
            // made for a size alone (ruling B65).
            let orient = docx_model::attr(n, "orient")
                .map_or_else(|| "portrait".to_string(), |v| v.into_owned());
            let same = orient == p.orient
                && sect_int(sect, "pgSz", "w", -1) == p.w
                && sect_int(sect, "pgSz", "h", -1) == p.h;
            if !same {
                set_twips(h, n, "w", p.w)?;
                set_twips(h, n, "h", p.h)?;
                if self.orientation.is_some() {
                    set_w(h, n, "orient", &p.orient)?;
                }
            }
        }
        if p.change_columns {
            let n = child("cols")?;
            if self.columns.is_some() || self.column_widths.is_some() {
                set_w(h, n, "num", &p.count.to_string())?;
            }
            if let Some(v) = self.column_spacing {
                set_twips(h, n, "space", v.0)?;
            }
            if let Some(on) = self.column_separator {
                set_w(h, n, "sep", if on { "1" } else { "0" })?;
            }
            if self.column_widths.is_some() || self.columns.is_some() {
                for c in col_elements(n) {
                    h.remove_node(c)?;
                }
                set_w(
                    h,
                    n,
                    "equalWidth",
                    if self.column_widths.is_some() {
                        "0"
                    } else {
                        "1"
                    },
                )?;
            }
            if self.column_spacing.is_some()
                && self.column_widths.is_none()
                && self.columns.is_none()
            {
                let cols = col_elements(n);
                for (i, c) in cols.iter().enumerate() {
                    set_twips(h, *c, "space", if i == cols.len() - 1 { 0 } else { p.gap })?;
                }
            }
            if let Some(ws) = &self.column_widths {
                for (i, w) in ws.iter().enumerate() {
                    let g = if i == ws.len() - 1 { 0 } else { p.gap };
                    let frag = format!(
                        r#"<w:col w:w="{}" w:space="{}"/>"#,
                        docx_model::new_twips(n, w.0),
                        docx_model::new_twips(n, g)
                    );
                    let nodes = h.workspace().parse(
                        n,
                        frag.as_bytes(),
                        &BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]),
                    )?;
                    h.place_at(n, nodes[0], None)?;
                }
            }
        }
        if let Some(v) = &self.break_type {
            let n = child("type")?;
            set_w(h, n, "val", &v.0)?;
        }
        let continues = is_true(self.page_number_continue.as_ref());
        if self.page_number_format.is_some() || self.page_number_start.is_some() || continues {
            let n = child("pgNumType")?;
            if let Some(v) = &self.page_number_format {
                set_w(h, n, "fmt", &v.0)?;
            }
            if let Some(v) = self.page_number_start {
                set_w(h, n, "start", &v.0.to_string())?;
            }
            if continues {
                remove_w(h, n, "start")?;
            }
        }
        Ok(())
    }
}
