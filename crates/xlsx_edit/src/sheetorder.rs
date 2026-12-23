use crate::*;
use gostd::bail;
use ooxml_tree::Node;
use xlsx_sml::main_child;

impl Workspace {
    /// MoveSheet moves the from-th sheet entry (tab order) to just before
    /// (after false) or after (after true) the to-th, then ReloadBook. What
    /// names a sheet by tab index follows it: every definedName@localSheetId
    /// and each workbookView's activeTab (0 when absent, so moving the first
    /// sheet writes it, and a move to 0 removes it, as Excel writes 0); a value that names no sheet is left as it is.
    /// workbookView@firstSheet is where the tab bar is scrolled, not a
    /// sheet, and stays. It returns the new position of every old
    /// index. Moving a sheet next to itself, or to where it already is,
    /// changes nothing.
    pub fn move_sheet(
        &self,
        from: i64,
        to: i64,
        after: bool,
    ) -> std::result::Result<Vec<i64>, gostd::Error> {
        let n = self.sheets.borrow().len() as i64;
        if from < 0 || from >= n || to < 0 || to >= n {
            bail!("edit: sheet move {from} to {to} outside {n} sheets");
        }
        let perm = moved_order(n, from, to, after);
        if perm.iter().enumerate().all(|(old, pos)| *pos == old as i64) {
            return Ok(perm);
        }
        let h = self.workbook_handle()?;
        let root = h.elem(0);
        let Some(sheets) = main_child(root, "sheets") else {
            bail!("edit: the workbook has no sheets element");
        };
        // As xlsx_sml::sheet_entries counts.
        let entries: Vec<Node> = sheets
            .elements_seq()
            .filter(|e| e.is(sheets.space(), "sheet"))
            .collect();
        if entries.len() as i64 != n {
            bail!("edit: {} sheet entries for {n} sheets", entries.len());
        }
        let (moving, target) = (entries[from as usize], entries[to as usize]);
        if after {
            h.put_after(moving, target)?;
        } else {
            h.put_before(moving, target)?;
        }
        let remap = |e: Node, attr: &str, absent: Option<&'static str>| -> gostd::Result<()> {
            let Some(v) = e.attr(attr).or(absent.map(Into::into)) else {
                return Ok(());
            };
            let Some(i) = xlsx_sml::parse_index(&v).filter(|i| (0..n).contains(i)) else {
                return Ok(());
            };
            let new = perm[i as usize];
            if new == i {
                return Ok(());
            }
            if new == 0 && absent.is_some() {
                // 0 is the default, which Excel leaves unwritten.
                return h.remove_node_attr(e, attr);
            }
            h.set_node_attr(e, attr, &new.to_string())
        };
        if let Some(names) = main_child(root, "definedNames") {
            for e in names
                .elements_seq()
                .filter(|e| e.is(names.space(), "definedName"))
            {
                remap(e, "localSheetId", None)?;
            }
        }
        let mut views = main_child(root, "bookViews");
        if views.is_none() && perm[0] != 0 {
            // No bookViews is one view on sheet 0, which moved.
            views = self.ensure_book_view()?;
        }
        if let Some(views) = views {
            for e in views
                .elements_seq()
                .filter(|e| e.is(views.space(), "workbookView"))
            {
                remap(e, "activeTab", Some("0"))?;
            }
        }
        self.reload_book()?;
        Ok(perm)
    }
}

/// moved_order returns the new position of each of n old indices when the
/// from-th goes just before (or after) the to-th.
fn moved_order(n: i64, from: i64, to: i64, after: bool) -> Vec<i64> {
    let mut order = Vec::with_capacity(n as usize); // old indices in their new order
    for i in 0..n {
        if from == to {
            order.push(i);
            continue;
        }
        if i == from {
            continue;
        }
        if i == to && !after {
            order.push(from);
        }
        order.push(i);
        if i == to && after {
            order.push(from);
        }
    }
    let mut perm = vec![0; order.len()];
    for (pos, old) in order.into_iter().enumerate() {
        perm[old as usize] = pos as i64;
    }
    perm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_old_index_gets_its_new_position() {
        assert_eq!(moved_order(4, 0, 2, true), [2, 0, 1, 3]);
        assert_eq!(moved_order(4, 0, 2, false), [1, 0, 2, 3]);
        assert_eq!(moved_order(4, 3, 0, false), [1, 2, 3, 0]);
        // Next to itself, or where it already is: nothing moves.
        assert_eq!(moved_order(3, 1, 1, true), [0, 1, 2]);
        assert_eq!(moved_order(3, 1, 0, true), [0, 1, 2]);
        assert_eq!(moved_order(3, 1, 2, false), [0, 1, 2]);
    }
}
