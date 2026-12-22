use crate::*;
use gostd::Result;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use xlsx_formula::{Edit, EditKind};
use xlsx_model::{REF_NAME, REF_SHEET, REF_TABLE, parse_ref};
use xlsx_ops::UnitKind;

/// origins maps what a plan's ops see back to the input workbook, so
/// that the result's deleted lists only what the input had, under the
/// input's addresses (docs/contract.md §4): a sheet by its input name, a
/// name by its input id, rows and columns by their input numbers. A
/// sheet, name, table, row or column an earlier op of the plan made is
/// left out when a later op deletes it.
///
/// It needs nothing but what each op reports (ops.Env): sheet.add's
/// Created, name.add's changed names, table.add's changed tables, the
/// structural edits (Shifted) and the renames, in plan order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Origins {
    /// sheets maps a sheet's folded current name to its input name, or
    /// to "" for a sheet the plan made. A sheet that is not in it has
    /// its input name.
    pub(crate) sheets: BTreeMap<String, String>,
    /// newNames are the folded ids of the defined names the plan made.
    pub(crate) new_names: BTreeSet<String>,
    /// newTables are the folded names of the tables the plan made
    /// (table names are workbook-wide and do not follow sheet renames).
    pub(crate) new_tables: BTreeSet<String>,
    /// edits are the structural edits made so far on each input sheet
    /// (by folded input name), each in the frame it was made in.
    pub(crate) edits: BTreeMap<String, Vec<Edit>>,
}

/// Reported is what one operation reported in its Env, taken out of it
/// once the operation has run (the fields are ops.Env's).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reported {
    pub(crate) created: String,
    pub(crate) changed: Vec<xlsx_ops::Unit>,
    pub(crate) deleted: Vec<String>,
    pub(crate) ref_errors: Vec<String>,
    pub(crate) shifted: Vec<Edit>,
    pub(crate) renamed: Vec<[String; 2]>,
    pub(crate) removed: Vec<String>,
    pub(crate) copied: [String; 2],
}

impl Reported {
    /// take takes what the operation of env reported.
    pub(crate) fn take(env: &xlsx_ops::Env) -> Reported {
        Reported {
            created: env.created.take(),
            changed: env.changed.take(),
            deleted: env.deleted.take(),
            ref_errors: env.ref_errors.take(),
            shifted: env.shifted.take(),
            renamed: env.renamed.take(),
            removed: env.removed.take(),
            copied: env.copied.take(),
        }
    }
}

impl Origins {
    /// sheet returns the input name of the sheet now called name, and None
    /// when the plan made it.
    pub(crate) fn sheet(&self, name: &str) -> Option<String> {
        match self.sheets.get(&casefold::simple(name)) {
            None => Some(name.into()),
            Some(input) => Some(input.clone()).filter(|input| !input.is_empty()),
        }
    }

    /// sheetTables returns the tables on the sheet now called name that the
    /// plan did not make, in read's order (the sheet's relationships), as
    /// table addresses: what goes with the sheet when sheet.delete deletes
    /// it, taken before it runs. A sheet whose tables cannot be listed has
    /// none here: sheet.delete lists them with the same call and refuses on
    /// its error, so no result is built from such a sheet.
    pub(crate) fn sheet_tables(&self, ws: &xlsx_edit::Workspace, name: &str) -> Vec<String> {
        let refs = ws.tables(name).unwrap_or_default();
        refs.iter()
            .filter(|t| !self.new_tables.contains(&casefold::simple(&t.name)))
            .map(|t| xlsx_model::table_id(&t.name))
            .collect()
    }

    /// step takes what op name reported in env and returns its deleted
    /// addresses as the input had them (none for what the plan made), then
    /// records what the op made, its structural edits and its renames for
    /// the ops after it. tables are the input tables on a sheet the op
    /// deletes (sheetTables, taken before it ran): they follow the sheet's
    /// address, before its names. A sheet the op renamed lists its input
    /// address and those of its scoped names, in read's order (ruling C14):
    /// they no longer resolve unless a later op makes them again
    /// (outputLacks).
    pub(crate) fn step(
        &mut self,
        name: &str,
        env: &Reported,
        ws: &xlsx_edit::Workspace,
        mut tables: Vec<String>,
    ) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut deletes = env
            .shifted
            .iter()
            .filter(|e| matches!(e.kind, EditKind::DeleteRows | EditKind::DeleteCols));
        for d in &env.deleted {
            let Ok(r) = parse_ref(d) else {
                out.push(d.clone()); // not a form this tracker models: as reported
                continue;
            };
            if r.kind == REF_SHEET {
                if let Some(input) = self.sheet(&r.sheet) {
                    out.push(xlsx_model::sheet_id(&input));
                    out.append(&mut tables);
                }
            } else if r.kind == REF_NAME {
                if self.new_names.contains(&new_name_key(&r)) {
                    continue;
                }
                if r.sheet.is_empty() {
                    out.push(d.clone());
                } else if let Some(input) = self.sheet(&r.sheet) {
                    out.push(xlsx_model::name_id(&input, &r.name));
                }
            } else if r.kind == REF_TABLE {
                if !self.new_tables.contains(&casefold::simple(&r.name)) {
                    out.push(d.clone());
                }
            } else if let Some(e) = deletes.next() {
                out.append(&mut self.input_lines(e));
            } else {
                out.push(d.clone());
            }
        }
        for e in &env.shifted {
            if let Some(input) = self.sheet(&e.sheet) {
                self.edits
                    .entry(casefold::simple(&input))
                    .or_default()
                    .push(e.clone());
            }
        }
        if !env.created.is_empty()
            && let Ok(r) = parse_ref(&env.created)
            && r.kind == REF_SHEET
        {
            self.sheets
                .insert(casefold::simple(&r.sheet), String::new());
        }
        for u in &env.changed {
            // table.add reports a table unit only for a table it made (an
            // identical table already there writes and reports nothing); the
            // structural ops and sheet.rename report input tables they moved.
            if name == "table.add"
                && u.kind == UnitKind::UnitTable
                && let Ok(r) = parse_ref(&u.id)
                && r.kind == REF_TABLE
            {
                self.new_tables.insert(casefold::simple(&r.name));
            }
            if name == "name.add"
                && u.kind == UnitKind::UnitName
                && let Ok(r) = parse_ref(&u.id)
                && r.kind == REF_NAME
            {
                self.new_names.insert(new_name_key(&r));
            }
        }
        for [old, now] in &env.renamed {
            let input = self.sheet(old);
            if let Some(input) = &input {
                out.append(&mut self.renamed_away(ws, input, old, now)?);
            }
            let folded = casefold::simple(old);
            self.sheets.remove(&folded);
            self.sheets
                .insert(casefold::simple(now), input.unwrap_or_default());
            let names =
                std::mem::take(&mut self.new_names)
                    .into_iter()
                    .map(|k| match parse_ref(&k) {
                        Ok(mut r)
                            if !r.sheet.is_empty() && casefold::simple(&r.sheet) == folded =>
                        {
                            r.sheet.clone_from(now);
                            new_name_key(&r)
                        }
                        _ => k,
                    });
            self.new_names = names.collect();
        }
        Ok(out)
    }
}

/// outputLacks returns deleted without the sheet, table and name
/// addresses that resolve in ws at the end of the plan (R1: deleted is
/// what resolved in the input and does not in the output; an address
/// deleted and made again is not listed). Rows and columns are
/// positions, not names, and stay as origins mapped them. Each address
/// is listed once already (origins drops a delete of what the plan made
/// again; a rename and a later delete of the same sheet both list it,
/// and the later entry is kept). The end state is read only for the
/// kinds deleted holds. Addresses are compared by unitKey, as the
/// workspace resolves them, ignoring case (ruling C20): a sheet renamed
/// in case only, or renamed and made again under its old name in another
/// case, still resolves and is not listed.
///
/// remade are the unitKeys of the addresses it leaves out: made again
/// after their delete, they are in changed only if they read differently
/// (dropUnread).
pub(crate) fn output_lacks(
    ws: &xlsx_edit::Workspace,
    deleted: Vec<String>,
) -> Result<(Vec<String>, BTreeSet<String>)> {
    let deleted = last_once(deleted);
    let (mut sheets, mut tables, mut names) = (false, false, false);
    let mut keys = Vec::with_capacity(deleted.len());
    for d in &deleted {
        keys.push(parse_ref(d).ok().and_then(|r| {
            match r.kind {
                REF_SHEET => sheets = true,
                REF_TABLE => tables = true,
                REF_NAME => names = true,
                _ => return None,
            }
            Some(unit_key(r.kind, &r.sheet, &r.name))
        }));
    }
    let mut remade = BTreeSet::new();
    if !(sheets || tables || names) {
        return Ok((deleted, remade));
    }
    let mut have = BTreeSet::new();
    if sheets {
        have.extend(ws.sheets().iter().map(|s| unit_key(REF_SHEET, &s.name, "")));
    }
    if tables {
        for s in ws.sheets() {
            // No op can have made a table on a sheet whose relationships
            // cannot be read (table.add needs them).
            let refs = ws.tables(&s.name).unwrap_or_default();
            have.extend(refs.iter().map(|t| unit_key(REF_TABLE, "", &t.name)));
        }
    }
    if names {
        for n in ws.defined_names()? {
            if n.sheet.is_empty() && n.local_id >= 0 {
                continue; // a scope naming no sheet: no address reaches it
            }
            have.insert(unit_key(REF_NAME, &n.sheet, &n.name));
        }
    }
    let mut out = Vec::with_capacity(deleted.len());
    for (d, key) in deleted.into_iter().zip(keys) {
        match key {
            Some(key) if have.contains(&key) => {
                remade.insert(key);
            }
            _ => out.push(d),
        }
    }
    Ok((out, remade))
}

/// unitKey is the key outputLacks compares a sheet, table or name by:
/// its kind and the simple case folds of its sheet and name (a sheet's
/// name is its sheet; a table has no sheet; a name's sheet is "" for
/// workbook scope), so quoting and case do not tell two spellings apart.
/// It is the one test of "the same address" in the result lists (ruling
/// C20): two keys are equal exactly when the workspace's lookups
/// (edit.Workspace.SheetRef, its name lookup, table.delete's) take one
/// spelling for the other, since casefold.Simple folds are equal exactly
/// when strings.EqualFold, their comparison, is.
pub(crate) fn unit_key(kind: xlsx_model::RefKind, sheet: &str, name: &str) -> String {
    format!(
        "{}\0{}\0{}",
        kind.0,
        casefold::simple(sheet),
        casefold::simple(name)
    )
}

/// newNameKey is the key of the defined name ref in origins.newNames: its
/// id, folded.
pub(crate) fn new_name_key(ref_: &xlsx_model::Ref) -> String {
    casefold::simple(&xlsx_model::name_id(&ref_.sheet, &ref_.name))
}

impl Origins {
    /// inputLines returns the rows or columns delete e removed, as the input
    /// numbered them: e's lines mapped back through the edits made before
    /// it on its sheet, without those an earlier insert made. They may come
    /// out as several runs (lines an earlier delete took lie between them).
    /// A sheet the plan made has none.
    pub(crate) fn input_lines(&self, e: &Edit) -> Vec<String> {
        let Some(input) = self.sheet(&e.sheet) else {
            return Vec::new();
        };
        let rows = e.kind == EditKind::DeleteRows;
        let address = if rows {
            xlsx_model::rows
        } else {
            xlsx_model::cols
        };
        let runs = self.input_runs(&input, rows, [e.at, e.at + e.count - 1]);
        runs.iter().map(|r| address(&input, r[0], r[1])).collect()
    }

    /// input_runs maps run (rows or columns, in the frame after the edits
    /// made so far) of the sheet whose input name is input back to the
    /// input's numbering, without the lines the plan inserted.
    pub(crate) fn input_runs(&self, input: &str, rows: bool, run: [i64; 2]) -> Vec<[i64; 2]> {
        let mut runs = vec![run];
        let prior = self
            .edits
            .get(&casefold::simple(input))
            .map_or(&[][..], Vec::as_slice);
        for p in prior.iter().rev().filter(|p| is_row_edit(p) == rows) {
            if runs.is_empty() {
                break;
            }
            runs = undo(&runs, p);
        }
        runs
    }
}

/// undo maps runs of lines (first, last; 1-based, ascending, disjoint)
/// from the frame after edit p to the frame before it: an insert's lines
/// go (they were not there before it) and the lines after them move
/// back; after a delete, the lines from its index on move forward past
/// what it took, which splits a run across it.
pub(crate) fn undo(runs: &[[i64; 2]], p: &Edit) -> Vec<[i64; 2]> {
    let insert = matches!(p.kind, EditKind::InsertRows | EditKind::InsertCols);
    let mut out: Vec<[i64; 2]> = Vec::new();
    let mut add = |a: i64, b: i64| {
        if a > b {
            return;
        }
        match out.last_mut() {
            Some(last) if last[1] + 1 == a => last[1] = b,
            _ => out.push([a, b]),
        }
    };
    for &[a, b] in runs {
        add(a, b.min(p.at - 1));
        if insert {
            add(a.max(p.at + p.count) - p.count, b - p.count);
        } else {
            add(a.max(p.at) + p.count, b + p.count);
        }
    }
    out
}

impl Origins {
    /// renamedAway returns the input addresses a rename of the sheet old to
    /// now took away: the sheet's (in, its input name) and those of the
    /// names scoped to it that the plan did not make, in read's order, under
    /// the input name. outputLacks drops those that still resolve (a
    /// case-only rename, ruling C20).
    pub(crate) fn renamed_away(
        &self,
        ws: &xlsx_edit::Workspace,
        in_: &str,
        old: &str,
        now: &str,
    ) -> Result<Vec<String>> {
        let mut out = vec![xlsx_model::sheet_id(in_)];
        for n in ws.defined_names()? {
            if n.sheet.is_empty()
                || !gostd::strings::equal_fold(&n.sheet, now)
                || self
                    .new_names
                    .contains(&casefold::simple(&xlsx_model::name_id(old, &n.name)))
            {
                continue;
            }
            out.push(xlsx_model::name_id(in_, &n.name));
        }
        Ok(out)
    }
}

/// lastOnce returns addresses with each listed once, at its last place:
/// a sheet renamed and then deleted is listed by both ops, and the
/// delete's entry (the sheet, then its tables and names) is kept.
pub(crate) fn last_once(addresses: Vec<String>) -> Vec<String> {
    let last: HashMap<&str, usize> = addresses
        .iter()
        .enumerate()
        .map(|(i, a)| (a.as_str(), i))
        .collect();
    if last.len() == addresses.len() {
        return addresses;
    }
    addresses
        .iter()
        .enumerate()
        .filter(|(i, a)| last[a.as_str()] == *i)
        .map(|(_, a)| a.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(kind: EditKind, at: i64, count: i64) -> Edit {
        Edit {
            sheet: "Budget".into(),
            kind,
            at,
            count,
        }
    }

    #[test]
    fn undo_maps_runs_back() {
        let insert = edit(EditKind::InsertRows, 5, 2);
        assert_eq!(undo(&[[1, 3]], &insert), [[1, 3]]);
        assert_eq!(undo(&[[5, 6]], &insert), Vec::<[i64; 2]>::new());
        assert_eq!(undo(&[[4, 8]], &insert), [[4, 6]]);
        assert_eq!(undo(&[[6, 9], [12, 12]], &insert), [[5, 7], [10, 10]]);
        let delete = edit(EditKind::DeleteRows, 5, 2);
        assert_eq!(undo(&[[4, 5]], &delete), [[4, 4], [7, 7]]);
        assert_eq!(undo(&[[1, 2], [5, 6]], &delete), [[1, 2], [7, 8]]);
    }

    #[test]
    fn an_address_is_listed_at_its_last_place() {
        let list = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(last_once(list("a b a c b")), list("a c b"));
        assert_eq!(last_once(list("a b c")), list("a b c"));
    }

    #[test]
    fn unit_keys_ignore_case_and_tell_kinds_apart() {
        assert_eq!(
            unit_key(REF_NAME, "Side", "Loc"),
            unit_key(REF_NAME, "SIDE", "loc")
        );
        assert_ne!(unit_key(REF_NAME, "", "T3"), unit_key(REF_TABLE, "", "T3"));
        assert!(unit_key(REF_SHEET, "a", "").starts_with("1\0"));
    }

    #[test]
    fn deleted_rows_take_their_input_numbers() {
        let mut o = Origins::default();
        o.edits.insert(
            casefold::simple("Budget"),
            vec![
                edit(EditKind::DeleteRows, 3, 1),
                edit(EditKind::DeleteCols, 1, 1),
                edit(EditKind::InsertRows, 6, 1),
            ],
        );
        // Rows 2..7 now are input rows 2, 4..6, the inserted one and 7.
        assert_eq!(
            o.input_lines(&edit(EditKind::DeleteRows, 2, 6)),
            ["Budget!2:2", "Budget!4:7"]
        );
        assert_eq!(
            o.input_lines(&edit(EditKind::DeleteRows, 6, 1)),
            Vec::<String>::new()
        );
        assert_eq!(
            o.input_lines(&edit(EditKind::DeleteCols, 1, 2)),
            ["Budget!B:C"]
        );
        o.sheets.insert(casefold::simple("Budget"), String::new());
        assert_eq!(
            o.input_lines(&edit(EditKind::DeleteRows, 2, 6)),
            Vec::<String>::new()
        );
    }
}
