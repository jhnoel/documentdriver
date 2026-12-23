//! table.add: a new table on a slide.
use crate::*;
use gostd::{Result, bail, errorf};
use pptx_ops_edit as edit;
use pptx_ops_prop as prop;
use pptx_ops_prop::Units;
use pptx_ops_text as text;
use std::rc::Rc;

/// The rows and the columns a new table may have at most, as docx bounds
/// table.insert.
const MAX_SIDE: i64 = 100;

/// How far, in EMU, the sum of column_widths may be from the box's width:
/// half a point, what rounding the widths may leave.
const WIDTHS_SLACK: f64 = 6350.0;

/// The graphic frame of a new table, trimmed from a PowerPoint-authored
/// deck: ShapeCrawler's ShapeCrawler.Tests/Assets/autoshapes/001.pptx (MIT;
/// written by Microsoft Office PowerPoint 16.0000, sha256 19cfe04f7ddd...),
/// slide2, the p:graphicFrame "Table 4". Kept: what CT_GraphicalObjectFrame
/// requires, the lock against grouping, and a:tblPr as PowerPoint writes it
/// for a new table: a header row, banded rows and the id of its default
/// style, Medium Style 2 - Accent 1, which the program knows without a
/// definition in the deck. Removed: the a16 ids of the object, rows and
/// columns, p:ph, and the grid and the rows, which the plan gives.
const TABLE_TEMPLATE: &str = concat!(
    r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="0" name=""/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>"#,
    r#"<p:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/></p:xfrm><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">"#,
    r#"<a:tbl><a:tblPr firstRow="1" bandRow="1"><a:tableStyleId>{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}</a:tableStyleId></a:tblPr><a:tblGrid/>"#,
    r#"</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"#,
);

/// The empty cell PowerPoint's table has: a text body with one paragraph.
const EMPTY_CELL: &str =
    "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p/></a:txBody><a:tcPr/></a:tc>";

/// TableAddSpec is table.add.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct TableAddSpec {
    #[tag(json = "at", doc = "The slide (slide3, or $name).")]
    pub at: String,
    #[tag(
        json = "as",
        doc = "A name for the new table; later operations write $name for it, and $name/row:2/cell:1 for a cell."
    )]
    pub alias: Opt<String>,
    #[tag(
        json = "name",
        doc = "The object's name; left out, the one PowerPoint gives: \"Table \" and its id less one."
    )]
    pub name: Opt<String>,
    #[tag(
        json = "box",
        plan = "needed",
        doc = "[x, y, width, height] on the slide, in the plan's units. The rows share the height; PowerPoint draws a row higher when its text needs it."
    )]
    pub box_: Opt<[f64; 4]>,
    #[tag(
        json = "cells",
        doc = "The rows, each a list of its cells' html, which takes what text.set takes. The table has as many rows, and as many columns as the longest row; cells left out of a row are empty."
    )]
    pub cells: Opt<Vec<Vec<String>>>,
    #[tag(
        json = "rows",
        doc = "The number of rows of an empty table, 1 to 100; beside cells it must be theirs."
    )]
    pub rows: Opt<i64>,
    #[tag(
        json = "columns",
        doc = "The number of columns of an empty table, 1 to 100; beside cells it must be theirs."
    )]
    pub columns: Opt<i64>,
    #[tag(
        json = "column_widths",
        doc = "The width of each column, in the plan's units; together the width of box. Left out, the columns are equally wide."
    )]
    pub column_widths: Opt<Vec<f64>>,
    #[tag(
        json = "header",
        doc = "The first row is drawn as a header; default true."
    )]
    pub header: Opt<bool>,
}

impl PlanOp for TableAddSpec {
    fn op_name(&self) -> String {
        "table.add".into()
    }
}

impl TableAddSpec {
    /// counts returns the rows and columns of the table, from cells or, for
    /// an empty table, from rows and columns.
    fn counts(&self) -> Result<(usize, usize)> {
        let widest = self.cells.v.iter().map(Vec::len).max().unwrap_or(0);
        let sides = [
            ("rows", self.rows, self.cells.v.len(), "a row"),
            ("columns", self.columns, widest, "a cell"),
        ];
        let mut counts = [0; 2];
        for ((field, given, held, one), count) in sides.into_iter().zip(&mut counts) {
            if self.cells.set {
                if held == 0 {
                    bail!(
                        "cells: a table has at least {one}; for an empty one give rows and columns"
                    );
                }
                if held > MAX_SIDE as usize {
                    bail!("cells: {held} {field}, and a new table has at most {MAX_SIDE}");
                }
                if given.set && given.v != held as i64 {
                    bail!(
                        "{field}: {}, but cells has {held}; leave {field} out",
                        given.v
                    );
                }
                *count = held;
                continue;
            }
            if !given.set {
                return Err(if self.rows.set || self.columns.set {
                    missing_field(field, "a table without cells takes both rows and columns")
                } else {
                    missing_field("cells", "or rows and columns for an empty table")
                });
            }
            if !(1..=MAX_SIDE).contains(&given.v) {
                bail!("{field}: {} is not from 1 to {MAX_SIDE}", given.v);
            }
            *count = given.v as usize;
        }
        Ok((counts[0], counts[1]))
    }

    /// check checks the values of the plan's fields but the cells' html.
    pub(crate) fn check(&self, u: &Units) -> Result<()> {
        let (_, columns) = self.counts()?;
        if self.name.set {
            check_chars("name", &self.name.v)?;
        }
        if !self.box_.set {
            return Err(missing_field("box", "[x, y, w, h] of the new table"));
        }
        let fields = Fields {
            transform: Transform {
                box_: self.box_,
                ..Transform::default()
            },
            ..Fields::default()
        };
        check_fields(&fields, u, &Opt::default(), &mut text::parse, None)?;
        for (name, v) in ["width", "height"].into_iter().zip(&self.box_.v[2..]) {
            if u.to_emu(*v) < MAX_SIDE as f64 {
                bail!("box: a table's {name} must be more than 0");
            }
        }
        if !self.column_widths.set {
            return Ok(());
        }
        let widths = &self.column_widths.v;
        if widths.len() != columns {
            bail!(
                "column_widths: {} widths for {columns} columns",
                widths.len()
            );
        }
        for (i, v) in widths.iter().enumerate() {
            let at = cli::index("column_widths", i as i64);
            check_length("a:CT_PositiveSize2D", "cx", u, *v, &at)?;
            if u.to_emu(*v) < 1.0 {
                bail!("{at}: a column's width must be more than 0");
            }
        }
        let sum: f64 = widths.iter().sum();
        if (u.to_emu(sum) - u.to_emu(self.box_.v[2])).abs() > WIDTHS_SLACK {
            let num = pptx_derive::format_num;
            bail!(
                "column_widths: they add up to {}, and box is {} wide",
                num(sum),
                num(self.box_.v[2])
            );
        }
        Ok(())
    }

    /// fragment is the graphic frame of the table, its cells empty.
    fn fragment(&self, u: &Units) -> Result<String> {
        let (rows, columns) = self.counts()?;
        let size = |v: f64| pptx_derive::round_emu(u.to_emu(v)).0;
        let widths: Vec<f64> = if self.column_widths.set {
            self.column_widths.v.iter().map(|w| u.to_emu(*w)).collect()
        } else {
            vec![1.0; columns]
        };
        let mut grid = String::from("<a:tblGrid>");
        for w in edit::shares(size(self.box_.v[2]), &widths) {
            grid += &format!(r#"<a:gridCol w="{w}"/>"#);
        }
        grid += "</a:tblGrid>";
        let cells = EMPTY_CELL.repeat(columns);
        for h in edit::shares(size(self.box_.v[3]), &vec![1.0; rows]) {
            grid += &format!(r#"<a:tr h="{h}">{cells}</a:tr>"#);
        }
        let frame = TABLE_TEMPLATE.replace("<a:tblGrid/>", &grid);
        Ok(if self.header.set && !self.header.v {
            frame.replace(r#" firstRow="1""#, "")
        } else {
            frame
        })
    }
}

impl Compiler {
    /// compile_table_add compiles table.add.
    pub(crate) fn compile_table_add(&mut self, s: &TableAddSpec, units: &Units) -> Box<dyn Op> {
        let (slide, id) = self.addr("at", &s.at, false).unwrap_or_default();
        if !id.is_empty() {
            self.fail(
                "at",
                format!("{} names an object; a table is added to a slide", s.at),
            );
        }
        self.check(s.check(units));
        for (r, row) in s.cells.v.iter().enumerate() {
            for (c, html) in row.iter().enumerate() {
                if let Err(err) = text::parse(html) {
                    self.fail_html(&cell_field(r, c), err);
                }
            }
        }
        self.define(&s.alias, &slide);
        Box::new(TableAdd {
            slide,
            units: units.clone(),
            spec: s.clone(),
        })
    }
}

/// cell_field is the path of a cell of cells, counted from 0.
fn cell_field(r: usize, c: usize) -> String {
    format!("cells[{r}][{c}]")
}

/// TableAdd is table.add: a new table in front of every other object on
/// the slide, its cells' text written as text.set writes it.
#[derive(Clone, Default)]
pub struct TableAdd {
    pub slide: String,
    pub units: Units,
    pub spec: TableAddSpec,
}

impl Op for TableAdd {
    fn name(&self) -> String {
        "table.add".into()
    }

    /// apply inserts the empty table, then writes its box, name and cells.
    fn apply(&mut self, t: &Rc<Tx>) -> Result<()> {
        let s = &self.spec;
        let part = t.slide_at("at", &self.slide)?;
        let frame = s.fragment(&self.units)?;
        let r =
            t.ws.insert_object(&part, frame.as_bytes(), &template_ns(), &edit::front())
                .map_err(|e| refuse_at("at", "", e))?;
        t.mark_made(&r, false);
        t.bind(&s.alias, &r).map_err(|e| refuse_at("as", "", e))?;
        let who = "the new table";
        let h = t.ws.target(&r).map_err(|e| refuse_at("at", "", e))?;
        let name = if s.name.set {
            s.name.v.clone()
        } else {
            numbered_name("Table", &r)
        };
        prop::set(&h, &prop::name(), &name).map_err(|e| refuse_at("name", who, e))?;
        let tf = Transform {
            box_: s.box_,
            ..Transform::default()
        };
        set_transform(&h, &self.units, tf).map_err(|e| refuse_at("box", who, e))?;
        if !s.cells.set {
            return Ok(());
        }
        let bodies = t.ws.table_bodies(&r)?;
        for (i, (row, cells)) in s.cells.v.iter().zip(&bodies).enumerate() {
            for (k, (html, h)) in row.iter().zip(cells).enumerate() {
                if html.is_empty() {
                    continue;
                }
                text::set_with(&**h, html, Some(Rc::new(h.rels())))
                    .map_err(|e| refuse_at(&cell_field(i, k), who, e))?;
            }
        }
        Ok(())
    }
}

impl Tx {
    /// is_table reports whether the object at r is a table.
    pub(crate) fn is_table(&self, r: &edit::Ref) -> bool {
        self.ws
            .peek(r)
            .is_ok_and(|h| pptx_derive::table_elem(h.elem(0)).is_some())
    }

    /// placed resolves an object that an operation will move, size or
    /// delete: one writable takes, or a table, whose frame these change.
    pub(crate) fn placed(&self, slide: &str, id: &str) -> Result<edit::Ref> {
        let r = self.resolve(slide, id)?;
        if self.is_table(&r) {
            return Ok(r);
        }
        self.writable(slide, id)
    }

    /// set_table is object.set of the table at r, of which only the box is
    /// written: its columns and rows keep their proportions.
    pub(crate) fn set_table(&self, r: &edit::Ref, u: &Units, s: &SetSpec) -> Result<()> {
        let mut f = s.fields();
        let box_ = std::mem::take(&mut f.transform.box_);
        if let Some(field) = f.first_set().or(s.html.set.then_some("html")) {
            let e = err_read_only_object();
            let e = errorf!(wrap e; "{e}: of a table object.set writes only box; its cells take text.set");
            return Err(refuse_at(field, "", e));
        }
        let who = r.string();
        let unreadable = |err: gostd::Error| {
            let e = prop::err_not_derived();
            refuse_at("at", &who, errorf!(wrap e, err; "{e}: {err}"))
        };
        let h = self.ws.target(r).map_err(|e| refuse_at("at", &who, e))?;
        let tf = Transform {
            box_,
            ..Transform::default()
        };
        if transform_held(&h, u, tf) {
            return Ok(());
        }
        // A side given as read shows it is kept, whatever its lines add up to.
        let shown = (prop::transform(u).read)(&h, 0);
        let shown = shown.get().map(|x| [u.length(x.w), u.length(x.h)]);
        let mut sized = [true; 2];
        for (i, (name, v)) in ["width", "height"]
            .into_iter()
            .zip(&box_.v[2..])
            .enumerate()
        {
            sized[i] = shown
                .as_ref()
                .is_none_or(|s| s[i] != u.length(u.to_emu(*v)));
            if sized[i] && u.to_emu(*v) < MAX_SIDE as f64 {
                let e = errorf!("a table's {name} must be more than 0");
                return Err(refuse_at("box", "", e));
            }
        }
        set_transform(&h, u, tf).map_err(|e| refuse_at("box", &who, e))?;
        self.ws.fit_table(r, sized).map_err(unreadable)
    }
}
