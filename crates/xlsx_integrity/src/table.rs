use crate::*;
use gostd::strings;
use std::collections::{BTreeMap, BTreeSet};

/// tableInfo is a table part as the checks need it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TableInfo {
    pub(crate) part: String,
    pub(crate) ref_: Rect,
    /// headerRowCount
    pub(crate) headers: i64,
    pub(crate) names: Vec<String>,
}

impl Checker {
    /// readTable parses a table part (a small part, as a tree) and checks what
    /// needs no sheet: its ref, header row count, column list and names.
    pub(crate) fn read_table(
        &self,
        part: &str,
        ids: &mut BTreeSet<String>,
        names: &mut BTreeSet<String>,
    ) -> Option<TableInfo> {
        let doc = self.tree(part)?;
        let Some(root) = doc.root().filter(|r| r.is(xlsx_sml::NS_MAIN, "table")) else {
            self.f.add(TABLE_REF, part, "root", "root is not table");
            return None;
        };
        let ref_ = attr(root, "ref");
        let Some(r) = parse_range(&ref_).filter(|r| r.in_limits()) else {
            self.f
                .add(TABLE_REF, part, "", &format!("table ref {ref_}"));
            return None;
        };
        let mut t = TableInfo {
            part: part.into(),
            ref_: r,
            headers: 1,
            names: Vec::new(),
        };
        if let Some(v) = root.attr("headerRowCount") {
            match xlsx_sml::parse_index(&v) {
                Some(n) if n <= 1 => t.headers = n,
                _ => self
                    .f
                    .add(TABLE_HEADER_ROWS, part, &v, &format!("headerRowCount={v}")),
            }
        }
        let id = attr(root, "id");
        if !id.is_empty() && !ids.insert(id.to_string()) {
            self.f.add(
                TABLE_ID_DUPLICATE,
                part,
                &id,
                &format!("table id {id} is used twice"),
            );
        }
        for n in ["name", "displayName"] {
            let v = strings::to_lower(&attr(root, n));
            if v.is_empty() {
                continue;
            }
            if names.contains(&v) {
                self.f.add(
                    TABLE_NAME_DUPLICATE,
                    part,
                    &v,
                    &format!("{n} {v} is used twice"),
                );
            }
            names.insert(v);
            if n == "name" && !attr(root, "displayName").is_empty() {
                break;
            }
        }
        if let Some(cols) = root.child(xlsx_sml::NS_MAIN, "tableColumns") {
            let mut seen = BTreeSet::new();
            for e in cols.elements_seq() {
                let name = attr(e, "name");
                let k = strings::to_lower(&name);
                if seen.contains(&k) {
                    self.f.add(
                        TABLE_COLUMN_DUP,
                        part,
                        &k,
                        &format!("column name {name} is used twice"),
                    );
                } else {
                    seen.insert(k);
                }
                t.names.push(name.into_owned());
            }
            if let Some(v) = cols.attr("count")
                && xlsx_sml::parse_index(&v) != Some(t.names.len() as i64)
            {
                let detail = format!("tableColumns count {v}, {} columns", t.names.len());
                self.f.add(TABLE_COLUMN_COUNT, part, "count", &detail);
            }
        }
        let width = r.c2 - r.c1 + 1;
        if t.names.len() as i64 != width {
            let detail = format!(
                "ref {ref_} is {width} columns wide, {} tableColumns",
                t.names.len()
            );
            self.f.add(TABLE_COLUMN_COUNT, part, "ref", &detail);
        }
        if let Some(af) = root.child(xlsx_sml::NS_MAIN, "autoFilter") {
            let af = attr(af, "ref");
            if !parse_range(&af)
                .is_some_and(|a| a.c1 >= r.c1 && a.c2 <= r.c2 && a.r1 >= r.r1 && a.r2 <= r.r2)
            {
                self.f.add(
                    TABLE_FILTER,
                    part,
                    "",
                    &format!("autoFilter ref {af} is not within {ref_}"),
                );
            }
        }
        Some(t)
    }

    /// checkHeaders compares each table's header cells with its column names:
    /// Excel repairs a workbook whose header text differs from the name. text
    /// resolves shared string indexes.
    pub(crate) fn check_headers(
        &self,
        sheet: &str,
        ts: &[TableInfo],
        hdr: &BTreeMap<[i64; 2], HeaderCell>,
        text: &BTreeMap<i64, String>,
    ) {
        for t in ts {
            if t.headers != 1 {
                continue;
            }
            for (i, name) in t.names.iter().enumerate() {
                let (col, row) = (t.ref_.c1 + i as i64, t.ref_.r1);
                let Some(h) = hdr.get(&[row, col]).filter(|h| h.set) else {
                    let detail = format!(
                        "no header cell {} on {sheet} for column {name}",
                        cell_name(col, row)
                    );
                    self.f.add(
                        TABLE_HEADER_MISSING,
                        &t.part,
                        &strings::to_lower(name),
                        &detail,
                    );
                    continue;
                };
                let got = if h.t == "s" {
                    text.get(&xlsx_sml::parse_index(&h.text).unwrap_or(0))
                        .map_or("", String::as_str)
                } else {
                    &h.text
                };
                if xlsx_sml::unescape_x(got) != xlsx_sml::unescape_x(name) {
                    let detail = format!(
                        "header {} on {sheet} reads {got}, the column is named {name}",
                        cell_name(col, row)
                    );
                    self.f.add(
                        TABLE_HEADER_MISMATCH,
                        &t.part,
                        &strings::to_lower(name),
                        &detail,
                    );
                }
            }
        }
    }
}
