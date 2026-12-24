use crate::*;
use ooxml_tree::Node;
use pptx_derive::{PML, child, is};
use std::collections::HashMap;
use std::rc::Rc;

type Result<T> = std::result::Result<T, gostd::Error>;

/// SlideText is one text of a slide, as text_places found it.
#[derive(Clone)]
pub struct SlideText {
    /// The shape or the table frame that holds it.
    pub ref_: Ref,
    /// The row and column of its table cell, from 1; (0, 0) for a shape.
    pub cell: (i64, i64),
    pub body: Node,
    object: Node,
}

impl SlideText {
    /// address is where the text is, as a plan writes it.
    pub fn address(&self) -> String {
        match self.cell {
            (0, 0) => self.ref_.string(),
            (row, col) => format!("{}/row:{row}/cell:{col}", self.ref_),
        }
    }
}

impl Workspace {
    /// text_places returns the texts of the slide part in the order pptx find
    /// searches them: the shapes and the cells of the tables in paint order.
    /// A table whose cells cannot be read is left out, as find leaves it.
    pub fn text_places(&self, part: &str) -> Result<Vec<SlideText>> {
        let (_, tree) = self.sp_tree(part)?;
        let mut out = Vec::new();
        let mut seen: HashMap<String, i64> = HashMap::new();
        walk_projected(tree, &mut |e| {
            let id = object_id(e);
            let ord = seen.entry(id.clone()).or_default();
            *ord += 1;
            let mut add = |cell, body| {
                out.push(SlideText {
                    ref_: Ref {
                        part: part.to_string(),
                        id: id.clone(),
                        ord: *ord,
                    },
                    cell,
                    body,
                    object: e,
                });
            };
            if is(e, PML, "sp") {
                if let Some(body) = child(e, PML, "txBody") {
                    add((0, 0), body);
                }
            } else if let Some(tbl) = frame_table(e).flatten() {
                let g = pptx_derive::read_table(tbl);
                let rows = if g.cells_err.is_some() {
                    &[]
                } else {
                    &g.cells[..]
                };
                for (row, cells) in (1..).zip(rows) {
                    for (col, c) in (1..).zip(cells) {
                        if let Some(body) = c.body.filter(|_| !c.merged()) {
                            add((row, col), body);
                        }
                    }
                }
            }
            true
        });
        Ok(out)
    }

    /// notes_text returns the text of the one body placeholder of a notes
    /// slide part, None when it has none or several.
    pub fn notes_text(&self, part: &str) -> Result<Option<SlideText>> {
        let (_, tree) = self.sp_tree(part)?;
        let [object] = pptx_derive::placeholders_of(tree, "body")[..] else {
            return Ok(None);
        };
        Ok(child(object, PML, "txBody").map(|body| SlideText {
            ref_: Ref {
                part: part.to_string(),
                id: object_id(object),
                ord: 1,
            },
            cell: (0, 0),
            body,
            object,
        }))
    }

    /// text_handles returns a Handle on each of texts, declared as targets
    /// of the plan. The cells of one table stand together, as text_places
    /// gives them, so that its grid is read once.
    pub fn text_handles(self: &Rc<Self>, texts: &[SlideText]) -> Result<Vec<Rc<Handle>>> {
        let mut out = Vec::with_capacity(texts.len());
        for texts in texts.chunk_by(|a, b| a.object == b.object) {
            let [SlideText { ref_, object, .. }, ..] = texts else {
                continue;
            };
            let branches =
                counterparts(*object).map_err(|err| gostd::errorf!(wrap err; "{ref_}: {err}"))?;
            let handle = self.core.target(&ref_.part, &ref_.string(), &branches);
            if !is(*object, PML, "graphicFrame") {
                out.push(Rc::new(Handle {
                    handle,
                    w: self.clone(),
                    ref_: ref_.clone(),
                    cell: false,
                }));
                continue;
            }
            let grids = cell_grids(ref_, &branches)?;
            for t in texts {
                out.push(self.cell_handle(ref_, &grids, t.cell)?);
            }
        }
        Ok(out)
    }
}

/// frame_table is the a:tbl of a graphic frame that holds a table: None for
/// another object, Some(None) for a frame that says table and has none.
pub(crate) fn frame_table(e: Node) -> Option<Option<Node>> {
    is(e, PML, "graphicFrame").then(|| pptx_derive::table_elem(e))?
}
