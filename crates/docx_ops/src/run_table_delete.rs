use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// DeleteTable is table.delete (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct DeleteTable {
    #[tag(json = "at", doc = "The table, table:1 as read shows it, or $name.")]
    pub at: String,
}

impl Spec for DeleteTable {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opTableDelete is table.delete's entry in the operation table.
pub(crate) fn op_table_delete() -> OpDef {
    OpDef {
        name: "table.delete".into(),
        new: Some(Rc::new(|| Box::new(DeleteTable::default()))),
        rules: delete_table_rules(),
        ..Default::default()
    }
}

impl DeleteTable {
    /// Run deletes a table (table_structure.rs edit, delete). Tracked, every
    /// row is a tracked row deletion with its content deleted, as Word records
    /// a deleted table, and rows the author inserted go outright (the table
    /// with the last of them); direct, the table is removed. A cell or text
    /// box the table leaves without a closing paragraph gets an empty one. A
    /// table without rows is refused in both modes: it has nothing a tracked
    /// deletion could mark (docxdriver removes it untracked).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let t = env.resolve_table(&self.at)?;
        if t.row.is_some() || t.column != 0 {
            return Err(reject(
                "not_found",
                "at",
                format!("{} does not name a table", self.at),
            ));
        }
        let table = t.table.expect("a resolved address names a table");
        env.guard_table(table, &self.at)?;
        let rows = table_rows(table);
        if rows.is_empty() {
            return Err(reject(
                "unreadable_target",
                "at",
                format!(
                    "{} has no rows (w:tr): there is nothing a deletion could mark",
                    self.at
                ),
            ));
        }
        let (h, _) = env.table_region(table, &self.at)?;
        let container = table.parent();
        if env.mode.0 == MODE_DIRECT {
            h.remove_node(table)?;
        } else {
            // The story keeps a closing paragraph once the table goes: a tracked
            // inserted one, which rejecting removes with the deletion.
            if let Some(c) = container
                && !docx_model::is_w(c, "body")
                && last_block(c) == Some(table)
            {
                close_story(env, &h, c, true)?;
            }
            for tr in rows {
                env.delete_row_tracked(&h, tr)?;
            }
        }
        if table.parent().is_none() {
            close_story(env, &h, container, false)?;
        }
        env.refresh_tables()
    }
}

/// closeStory gives a cell or text box that a removed table left without
/// a closing paragraph (a story other than the body must end with one) an
/// empty paragraph.
pub(crate) fn close_story(
    env: &Env,
    h: &Rc<ooxml_edit::Handle>,
    c: impl Into<Option<Node>>,
    tracked: bool,
) -> std::result::Result<(), gostd::Error> {
    let c = match c.into() {
        Some(c) if !docx_model::is_w(c, "body") => c,
        _ => return Ok(()),
    };
    if last_block(c).is_some_and(|last| docx_model::is_w(last, "p")) {
        return Ok(());
    }
    let p = empty_paragraph(env, c)?;
    if docx_edit::type_(c).is_some() {
        h.place_at(c, p, None::<Node>)?;
    } else {
        // A text box's content (w:txbxContent under a DrawingML or VML
        // shape) has no tabulated parent: the paragraph goes in at the end.
        let (main, _) = env.main()?;
        env.work()
            .core()
            .insert(&main, ooxml_edit::into(c), p, &[])?;
    }
    if tracked {
        env.reviser().mark_paragraph(h, p, "ins")?;
    }
    Ok(())
}

/// lastBlock returns c's last paragraph or table child, or nil.
pub(crate) fn last_block(c: Node) -> Option<Node> {
    c.elements()
        .into_iter()
        .rev()
        .find(|&el| docx_model::is_w(el, "p") || docx_model::is_w(el, "tbl"))
}
