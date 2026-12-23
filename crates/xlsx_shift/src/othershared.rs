use crate::*;
use gostd::Result;
use std::collections::HashMap;
use xlsx_formula::{Edit, FormulaCell, Sheets, parse_cell, reads_sheet};
use xlsx_sheet::{FormulaType, RawCell};

/// otherShared collects the shared-formula groups of another worksheet
/// whose master reads the edited sheet (OtherSheet). No cell of that
/// sheet moves, but each member reads the master's text from its own
/// cell, so an edit may move the references of some members and not of
/// others.
#[derive(Default)]
pub(crate) struct OtherShared {
    groups: Vec<SharedGroup>,
    /// index is the place in groups of each collected master, by
    /// RawCell.Master.
    index: HashMap<i64, usize>,
    /// nextSI is above every si of the sheet's shared formulas.
    next_si: i64,
}

/// cell_at is the position of cell.
fn cell_at(cell: &RawCell) -> FormulaCell {
    FormulaCell {
        row: cell.row,
        col: cell.col,
        ..Default::default()
    }
}

impl OtherShared {
    /// noteSI keeps nextSI above cell's si.
    pub(crate) fn note_si(&mut self, cell: &RawCell) {
        if cell.f.type_ == FormulaType::Shared {
            self.next_si = self.next_si.max(cell.f.si.wrapping_add(1));
        }
    }

    /// addMaster starts a group at cell when cell is a shared formula's
    /// master that reads name, and reports whether it did.
    pub(crate) fn add_master(&mut self, cell: &RawCell, name: &str) -> bool {
        if cell.master == 0 || !reads_sheet(&cell.f.text, name) {
            return false;
        }
        let at = cell_at(cell);
        self.index.insert(cell.master, self.groups.len());
        self.groups.push(SharedGroup {
            si: cell.f.si,
            master: at,
            text: cell.f.text.clone(),
            ref_: Default::default(),
            members: vec![at],
        });
        true
    }

    /// addChild adds cell, a formula cell without text, to the collected
    /// group it belongs to, if any.
    pub(crate) fn add_child(&mut self, cell: &RawCell) {
        if let Some(&i) = self.index.get(&cell.master) {
            self.groups[i].members.push(cell_at(cell));
        }
    }

    /// rewrites adds to edits and stats those of the collected groups for
    /// e, in cell order: a group whose members all read true from the
    /// shifted master keeps its type, ref and si, with the master's text
    /// rewritten when it changes; any other is split into the groups and the
    /// plain formulas that read true (PlanShared). room is check_room's.
    pub(crate) fn rewrites(
        &self,
        edits: &mut Vec<FormulaEdit>,
        stats: &Stats,
        sh: &Sheets,
        e: &Edit,
        room: i64,
    ) -> Result<()> {
        if self.groups.is_empty() {
            return Ok(());
        }
        check_room(&self.groups, sh, e, room)?;
        let (cells, st) = plan_shared(&self.groups, self.next_si, sh, e)?;
        for g in &self.groups {
            for c in &g.members {
                let Some(cell) = cells.get(c) else {
                    continue;
                };
                // It stays as it is, or a child of the si it has.
                let stays = if cell.kept {
                    !cell.master || cell.text == g.text
                } else {
                    cell.shared && !cell.master && cell.si == g.si && *c != g.master
                };
                if stays {
                    continue;
                }
                edits.push(FormulaEdit {
                    row: c.row,
                    col: c.col,
                    text: cell.text.clone(),
                    plain: !cell.shared,
                    shared: cell.shared && !cell.kept,
                    si: if cell.kept { 0 } else { cell.si },
                    ref_: if cell.kept {
                        String::new()
                    } else {
                        cell.ref_.clone()
                    },
                });
            }
        }
        edits.sort_by_key(|f| (f.row, f.col));
        stats.adjusted.set(stats.adjusted.get() + st.adjusted.get());
        let mut ref_errors = stats.ref_errors.borrow_mut();
        ref_errors.append(&mut st.ref_errors.take());
        ref_errors.sort_by_cached_key(|c| {
            let c = parse_cell(c).unwrap_or_default();
            (c.row, c.col)
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    use xlsx_formula::EditKind::{DeleteRows, InsertRows};

    // A shared group on another sheet stays shared while every member reads
    // true from the shifted master; else it is split where the edit reaches
    // what its members read.
    #[test]
    fn shared_on_another_sheet() {
        let sh = Rc::new(Sheets {
            own: "Other".into(),
            order: vec!["Budget".into(), "Other".into()],
        });
        for (master, kind, at, want, adjusted, ref_errors) in [
            (
                "Budget!A3",
                InsertRows,
                3,
                &[(1, 2, "Budget!A4", false), (1, 3, "Budget!A5", false)][..],
                2,
                &[][..],
            ),
            (
                "Budget!A3",
                InsertRows,
                5,
                &[(1, 2, "Budget!A3", false), (3, 2, "Budget!A6", true)],
                1,
                &[],
            ),
            (
                "Budget!A3",
                DeleteRows,
                4,
                &[
                    (1, 2, "Budget!A3", true),
                    (1, 3, "Budget!#REF!", false),
                    (2, 2, "Budget!#REF!", true),
                    (3, 2, "Budget!A4", true),
                ],
                3,
                &["C1", "B2"],
            ),
            (
                "Budget!A3",
                DeleteRows,
                3,
                &[
                    (1, 2, "Budget!#REF!", true),
                    (1, 3, "Budget!A3", false),
                    (2, 2, "Budget!A3", false),
                ],
                3,
                &["B1"],
            ),
            (
                "Budget!$A$5",
                InsertRows,
                5,
                &[(1, 2, "Budget!$A$6", false)],
                1,
                &[],
            ),
            ("A3", InsertRows, 5, &[], 0, &[]),
        ] {
            let src = format!(
                r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="B1"><f t="shared" ref="B1:B3" si="0">{master}</f></c><c r="C1"><f>Budget!A4</f></c></row><row r="2"><c r="B2"><f t="shared" si="0"/></c></row><row r="3"><c r="B3"><f t="shared" si="0"/></c></row></sheetData></worksheet>"#
            );
            let e = Edit {
                sheet: "Budget".into(),
                kind,
                at,
                count: 1,
            };
            let (edits, stats) = other_sheet(&src, &sh, &e).unwrap();
            let got: Vec<_> = edits
                .iter()
                .map(|f| (f.row, f.col, f.text.as_str(), f.plain))
                .collect();
            assert_eq!(got, want, "{master} {e:?}");
            let refs: Vec<_> = edits
                .iter()
                .filter(|f| f.shared)
                .map(|f| f.ref_.as_str())
                .collect();
            let want_refs: &[&str] = match (kind, at, master) {
                (InsertRows, 5, "Budget!A3") => &["B1:B2"],
                (DeleteRows, 3, _) => &["B2:B3"],
                _ => &[],
            };
            assert_eq!(refs, want_refs, "{master} {e:?}");
            assert_eq!(stats.adjusted.get(), adjusted, "{master} {e:?}");
            assert_eq!(stats.ref_errors.take(), ref_errors, "{master} {e:?}");
        }
    }
}
