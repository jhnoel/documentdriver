use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// SetPageMargins is section.set_margins (docxdriver's set_page_margins).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetPageMargins {
    #[tag(
        json = "at",
        doc = "The section: section:0A1B2C3D as read shows it, section:final (the last), section:2 (counting from 1) or section:$name. Left out: section 1.",
        default_ = "null"
    )]
    pub at: Option<SectionAddress>,
    #[tag(
        json = "top",
        default_ = "null",
        doc = "From the page's edge to the text."
    )]
    pub top: Option<Points>,
    #[tag(
        json = "right",
        default_ = "null",
        doc = "From the page's edge to the text."
    )]
    pub right: Option<Points>,
    #[tag(
        json = "bottom",
        default_ = "null",
        doc = "From the page's edge to the text."
    )]
    pub bottom: Option<Points>,
    #[tag(
        json = "left",
        default_ = "null",
        doc = "From the page's edge to the text."
    )]
    pub left: Option<Points>,
    #[tag(
        json = "header",
        default_ = "null",
        doc = "From the page's top edge to the header."
    )]
    pub header: Option<Points>,
    #[tag(
        json = "footer",
        default_ = "null",
        doc = "From the page's bottom edge to the footer."
    )]
    pub footer: Option<Points>,
    #[tag(
        json = "gutter",
        default_ = "null",
        doc = "Extra space for the binding."
    )]
    pub gutter: Option<Points>,
}

impl Spec for SetPageMargins {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opSectionSetMargins is section.set_margins's entry in the operation table.
pub(crate) fn op_section_set_margins() -> OpDef {
    OpDef {
        name: "section.set_margins".into(),
        new: Some(Rc::new(|| Box::new(SetPageMargins::default()))),
        rules: set_page_margins_rules(),
        track_guards: vec!["a pending section property change by another author".into()],
        ..Default::default()
    }
}

/// pageMarginDefaults are the margins a new w:pgMar starts from: CT_PageMar
/// requires all seven attributes, and these are Word's (layout.rs
/// ensure_pg_mar).
pub(crate) static PAGE_MARGIN_DEFAULTS: [(&str, i64); 7] = [
    ("top", 1440),
    ("right", 1440),
    ("bottom", 1440),
    ("left", 1440),
    ("header", 720),
    ("footer", 720),
    ("gutter", 0),
];

impl SetPageMargins {
    /// Run sets the section's page margins (layout.rs set_page_margins_typed):
    /// the given attributes of its w:pgMar, created with Word's defaults when
    /// the section has none. Track mode records the properties before the
    /// change in a w:sectPrChange (its author's own pending one keeps its
    /// snapshot; another author's is refused); direct mode accepts it.
    /// Margins already as given write nothing.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let mut s = env.section(self.at.as_ref())?;
        s.guard_change(false)?;
        let want = [
            self.top,
            self.right,
            self.bottom,
            self.left,
            self.header,
            self.footer,
            self.gutter,
        ];
        self.text_area(s.sect)?;
        s.change(&mut |h, sect| {
            let mar = match docx_model::child_w(sect, "pgMar") {
                Some(mar) => mar,
                None => {
                    let mar = h.ensure_in(sect, &docx_edit::w("pgMar"))?;
                    for (local, v) in PAGE_MARGIN_DEFAULTS {
                        set_twips(h, mar, local, v)?;
                    }
                    mar
                }
            };
            for (v, (local, _)) in want.iter().zip(PAGE_MARGIN_DEFAULTS) {
                if let Some(v) = v {
                    set_twips(h, mar, local, v.0)?;
                }
            }
            Ok(())
        })?;
        Ok(())
    }

    /// textArea refuses margins that leave the page no text area: left and
    /// right together as wide as the page or wider, or top and bottom (each
    /// by its size: a negative one keeps the text clear of the header or
    /// footer at that distance) as tall or taller. Margins the op leaves out
    /// are the section's (Word's defaults when it has none), and so is the
    /// page (Word's default letter page when it has no w:pgSz). The fault is
    /// at the first of the pair the op sets.
    pub(crate) fn text_area(&self, sect: Option<Node>) -> std::result::Result<(), gostd::Error> {
        let side = |v: Option<Points>, local: &str| -> i64 {
            if let Some(v) = v {
                return v.0;
            }
            let stored = sect.is_some_and(|s| docx_model::child_w(s, "pgMar").is_some());
            let t = sect_int(sect, "pgMar", local, if stored { 0 } else { 1440 });
            if t < 0 { t.wrapping_neg() } else { t }
        };
        let pairs = [
            (
                self.left,
                self.right,
                "left",
                "right",
                sect_int(sect, "pgSz", "w", 12240),
                "wide",
            ),
            (
                self.top,
                self.bottom,
                "top",
                "bottom",
                sect_int(sect, "pgSz", "h", 15840),
                "tall",
            ),
        ];
        for (a, b, la, lb, page, dimension) in pairs {
            if a.is_none() && b.is_none() {
                continue;
            }
            let sum = sat_add(side(a, la), side(b, lb));
            if sum < page {
                continue;
            }
            let field = if a.is_none() { lb } else { la };
            return Err(reject(
                "invalid_operation",
                field,
                format!(
                    "{la} and {lb} margins of {} pt leave no text area on a page {} pt {dimension}",
                    format_points(sum),
                    format_points(page)
                ),
            ));
        }
        Ok(())
    }
}

/// formatPoints writes a length in twips as points for a message.
pub(crate) fn format_points(twips: i64) -> String {
    gostd::strconv::format_float(twips as f64 / 20.0, 'f', -1, 64)
}
