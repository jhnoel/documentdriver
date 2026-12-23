use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// InsertTable is table.insert (docxdriver's insert_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct InsertTable {
    #[tag(
        json = "at",
        doc = "The paragraph to insert beside, by the id read shows, or $name."
    )]
    pub at: ParagraphAddress,
    #[tag(json = "position", doc = "Before or after at.")]
    pub position: InsertPosition,
    #[tag(json = "rows", doc = "1 to 100.")]
    pub rows: Whole,
    #[tag(json = "columns", doc = "1 to 100.")]
    pub columns: Whole,
    #[tag(
        json = "cells",
        default_ = "null",
        chars = "xml",
        doc = "The cells' content, a list for each row: inline HTML. Cells left out are empty."
    )]
    pub cells: Option<Vec<Vec<String>>>,
    #[tag(
        json = "as",
        default_ = "null",
        doc = "A name for what is new; later operations write $name for it. Its cells' paragraphs are $name_r1c1, $name_r1c2, ..."
    )]
    pub alias: Option<String>,
}

impl Spec for InsertTable {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opTableInsert is table.insert's entry in the operation table.
pub(crate) fn op_table_insert() -> OpDef {
    OpDef {
        name: "table.insert".into(),
        new: Some(Rc::new(|| Box::new(InsertTable::default()))),
        rules: insert_table_rules(),
        track_guards: vec!["inserting after the last block of a table cell".into()],
        ..Default::default()
    }
}

/// onlyMarkers reports whether no block follows in the cell from ref, its
/// next element, on: only markers (bookmark ends, range ends) or nothing.
fn only_markers(ref_: Option<Node>) -> bool {
    std::iter::successors(ref_, |&n| docx_model::next_element(n)).all(|n| {
        docx_model::BODY_MILESTONES
            .iter()
            .any(|l| docx_model::is_w(n, l))
    })
}

impl InsertTable {
    /// Run inserts a rows x columns table before or after a paragraph of the
    /// body or of a table cell (table_structure.rs insert), its cells filled
    /// row by row with the inline content of cells (the build lowering,
    /// build.NewTable and build.Inline). Every cell paragraph gets its id at
    /// once, so later operations address it; with `as`, "$as" names the table
    /// (and "$as/row:N/cell:M" its cells) and "$as_rNcM" the paragraph of row N
    /// column M. Tracked, every row is a row insertion and every cell's
    /// content an insertion, as Word writes an inserted table. A table that
    /// would end a cell needs a paragraph after it: direct mode adds one;
    /// track mode refuses, since rejecting could not take it away. A
    /// section-break paragraph is refused as the anchor.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (part, _) = env.main()?;
        let (p, id) = env.body_paragraph(&self.at, "table.insert")?;
        if docx_model::child_w(p, "pPr")
            .is_some_and(|ppr| docx_model::child_w(ppr, "sectPr").is_some())
        {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "paragraph {id} ends a section: a table cannot be inserted at a section-boundary paragraph"
                ),
            ));
        }
        let c = match p.parent() {
            Some(c) if docx_model::is_w(c, "body") || docx_model::is_w(c, "tc") => c,
            _ => {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!("paragraph {id} is not a paragraph of the body or of a table cell"),
                ));
            }
        };
        let (rows, cols) = (self.rows.int(), self.columns.int());
        let mut contents = vec![ParagraphHTML::default(); (rows * cols) as usize];
        for (r, row) in self.cells.iter().flatten().enumerate() {
            for (k, s) in row.iter().enumerate() {
                if s.is_empty() {
                    continue;
                }
                let mut h = match parse_paragraph_html(s) {
                    Ok(h) => h,
                    Err(err) => {
                        let mut field = cell_field(r as i64, k as i64);
                        if let Some(attr) =
                            err.with_as::<docx_html::AttrError, _>(|at| at.attr.clone())
                        {
                            field = format!("{field}@{attr}");
                        }
                        return Err(reject("invalid_operation", &field, err.to_string()));
                    }
                };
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
                contents[r * cols as usize + k] = h;
            }
        }
        let ws = env.work();
        let reg = ws.registry();
        let before = self.position.0 == "before";
        let ref_ = if before {
            Some(p)
        } else {
            docx_model::next_element(reg.insert_after(p))
        };
        let ends_cell = docx_model::is_w(c, "tc") && only_markers(ref_);
        if ends_cell && env.mode.0 == MODE_TRACK {
            return Err(reject(
                "refused_in_mode",
                "",
                "table.insert cannot be tracked as the last block of a table cell: the cell needs a new paragraph after it, which rejecting cannot take away; insert before the paragraph or use a change_mode direct plan",
            ));
        }
        if let Some(alias) = &self.alias {
            for r in 1..=rows {
                for k in 1..=cols {
                    let name = format!("{alias}_r{r}c{k}");
                    if reg.taken(&name) {
                        return Err(reject(
                            "invalid_operation",
                            "as",
                            format!(
                                "cell alias {} of table alias {} is already defined",
                                gostd::fmt::q(&name),
                                gostd::fmt::q(alias)
                            ),
                        ));
                    }
                }
            }
        }
        let core = ws.core();
        let label = format!("table.insert at {id}");
        let anchor = core.range(&part, &label, p, p)?;
        let (tbl, paras) = docx_build::new_table(&anchor, c, rows, cols)?;
        anchor.place_at(c, tbl, ref_)?;
        if !before {
            reg.note_inserted_after(p, tbl);
        }
        let h = core.range(&part, &label, tbl, tbl)?;
        if ends_cell {
            append_paragraph(env, &anchor, c)?;
        }
        let w14 = docx_edit::w14();
        core.ensure_root_namespace(&part, w14.prefix, w14.uris[0], true)?;
        let ids = ws.para_ids(&part, env.index, 1, paras.len() as i64)?;
        let (style_env, link_env) = (env.clone(), env.clone());
        let opt = docx_build::Options {
            character_style: Some(Rc::new(move |id: &str| style_env.character_style(id))),
            link: Some(Rc::new(move |target: &str| link_env.hyperlink(target))),
            link_anchor: Some(docx_build::link_splitter(ws, ws.document_part())),
            ..Default::default()
        };
        let mut groups: Vec<Vec<Node>> = Vec::new();
        let para_id = format!("{}:paraId", w14.prefix);
        for (i, &cp) in paras.iter().enumerate() {
            h.set_node_attr(cp, &para_id, &ids[i])?;
            reg.bind_paragraph(&ids[i], cp);
            let ct = &contents[i];
            let field = || cell_field(i as i64 / cols, i as i64 % cols);
            if let Some(attrs) = &ct.attrs
                && let Err(err) = docx_build::properties(&h, cp, attrs)
            {
                return Err(build_rejection(&err, &field()));
            }
            if ct.atoms.is_empty() && ct.attrs.is_none() {
                continue;
            }
            match docx_build::inline(&h, cp, None::<Node>, &ct.atoms, &opt) {
                Ok(content) => groups.extend(content.groups),
                Err(err) => return Err(build_rejection(&err, &field())),
            }
        }
        if env.mode.0 == MODE_TRACK {
            for tr in table_rows(tbl) {
                env.reviser().mark_row(&h, tr, "ins")?;
            }
            for g in &groups {
                env.reviser().insert(&h, g)?;
            }
        }
        env.refresh_tables()?;
        if let Some(alias) = &self.alias {
            if let Err(err) = reg.bind_table(alias, tbl) {
                return Err(reject("invalid_operation", "as", err.to_string()));
            }
            for (i, cid) in ids.iter().enumerate() {
                let name = format!("{alias}_r{}c{}", i as i64 / cols + 1, i as i64 % cols + 1);
                if let Err(err) = reg.define_alias(&name, cid) {
                    return Err(reject("invalid_operation", "as", err.to_string()));
                }
            }
        }
        Ok(())
    }
}

/// cellField is the plan path of one cell's html.
pub(crate) fn cell_field(r: i64, c: i64) -> String {
    format!("cells[{r}][{c}]")
}
