use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

// The content and the ids of new table cells, for table.insert,
// row.insert and column.insert.

/// cellHTML parses the html s of a new cell, given at field; "" is an
/// empty cell. An equation is a new one, whatever address it was read at.
pub(crate) fn cell_html(s: &str, field: &str) -> gostd::Result<ParagraphHTML> {
    if s.is_empty() {
        return Ok(ParagraphHTML::default());
    }
    let mut h = parse_paragraph_html(s).map_err(|err| {
        let mut field = field.to_string();
        if let Some(attr) = err.with_as::<docx_html::AttrError, _>(|at| at.attr.clone()) {
            field = format!("{field}@{attr}");
        }
        reject("invalid_operation", &field, err.to_string())
    })?;
    for a in &mut h.atoms {
        if a.kind != docx_html::AtomKind::AtomEquation {
            continue;
        }
        if let Some(o) = a.atom_object.as_ref().filter(|o| !o.ref_.is_empty()) {
            let mut obj = (**o).clone();
            obj.ref_ = String::new();
            a.atom_object = Some(Rc::new(obj));
        }
    }
    Ok(h)
}

/// fillCell writes ct, the html given at field, into the empty paragraph
/// p of a new cell. The groups are what a tracked insertion records.
pub(crate) fn fill_cell(
    h: &Rc<ooxml_edit::Handle>,
    p: Node,
    ct: &ParagraphHTML,
    opt: &docx_build::Options,
    field: &str,
) -> gostd::Result<Vec<Vec<Node>>> {
    let refused = |err: gostd::Error| build_rejection(&err, field);
    if let Some(attrs) = &ct.attrs {
        docx_build::properties(h, p, attrs).map_err(refused)?;
    }
    if ct.atoms.is_empty() && ct.attrs.is_none() {
        return Ok(Vec::new());
    }
    let content = docx_build::inline(h, p, None::<Node>, &ct.atoms, opt).map_err(refused)?;
    Ok(content.groups)
}

/// lineHTML parses cells, the html of each of the n cells of one new row
/// or column (line), in order; more than n are refused.
pub(crate) fn line_html(
    cells: Option<&[String]>,
    line: &str,
    n: i64,
) -> gostd::Result<Vec<ParagraphHTML>> {
    let cells = cells.unwrap_or_default();
    if cells.len() as i64 > n {
        return Err(reject(
            "operation_failed",
            "cells",
            format!(
                "cells has {} entries but the {line} has {n} cells: remove cells[{n}..]",
                cells.len()
            ),
        ));
    }
    (cells.iter().enumerate())
        .map(|(i, s)| cell_html(s, &line_field(i)))
        .collect()
}

/// lineField is the plan path of the html of cell i of one new row or
/// column.
fn line_field(i: usize) -> String {
    format!("cells[{i}]")
}

impl Env {
    /// fillLine writes contents (lineHTML) into the first of paras, the empty
    /// paragraphs of new cells. The groups are what a tracked insertion
    /// records.
    pub(crate) fn fill_line(
        self: &Rc<Self>,
        h: &Rc<ooxml_edit::Handle>,
        paras: &[Node],
        contents: &[ParagraphHTML],
    ) -> gostd::Result<Vec<Vec<Node>>> {
        let opt = self.cell_options();
        let mut groups = Vec::new();
        for (i, (c, &p)) in contents.iter().zip(paras).enumerate() {
            groups.extend(fill_cell(h, p, c, &opt, &line_field(i))?);
        }
        Ok(groups)
    }

    /// cellOptions is how the content of new cells is built.
    pub(crate) fn cell_options(self: &Rc<Self>) -> docx_build::Options {
        let ws = self.work();
        let (style_env, link_env) = (self.clone(), self.clone());
        docx_build::Options {
            character_style: Some(Rc::new(move |id: &str| style_env.character_style(id))),
            link: Some(Rc::new(move |target: &str| link_env.hyperlink(target))),
            link_anchor: Some(docx_build::link_splitter(ws, ws.document_part())),
            ..Default::default()
        }
    }

    /// cellIDs gives the paragraphs paras of new cells of part their ids, so
    /// that later operations address them.
    pub(crate) fn cell_ids(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        part: &str,
        paras: &[Node],
    ) -> gostd::Result<()> {
        let (ws, w14) = (self.work(), docx_edit::w14());
        ws.core()
            .ensure_root_namespace(part, w14.prefix, w14.uris[0], true)?;
        let ids = ws.para_ids(part, self.index, 1, paras.len() as i64)?;
        let para_id = format!("{}:paraId", w14.prefix);
        for (id, &p) in ids.iter().zip(paras) {
            h.set_node_attr(p, &para_id, id)?;
            ws.registry().bind_paragraph(id, p);
        }
        Ok(())
    }
}
