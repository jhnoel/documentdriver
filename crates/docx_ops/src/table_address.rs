use crate::*;
use docx_model as model;
use gostd::fmt::q;
use ooxml_tree::Node;

/// tablePart is one component of a table address.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TablePart {
    /// table, row, cell or column
    pub(crate) kind: String,
    /// 1-based
    pub(crate) n: i64,
}

/// parseTableAddress splits at into its components; the first may be an
/// alias, returned as alias with n 0. The rules have checked the form.
pub(crate) fn parse_table_address(at: &str) -> Option<(String, Vec<TablePart>)> {
    let mut alias = String::new();
    let mut parts = Vec::new();
    for (i, p) in at.split('/').enumerate() {
        if i == 0 && p.starts_with('$') {
            alias = p.to_string();
            continue;
        }
        let (kind, num) = p.split_once(':')?;
        let n = gostd::strconv::atoi(num).ok().filter(|n| *n >= 1)?;
        parts.push(TablePart {
            kind: kind.to_string(),
            n,
        });
    }
    Some((alias, parts))
}

/// nthTable returns the n-th (1-based) table of the body, walking no
/// further than it.
pub(crate) fn nth_table(body: Node, n: i64) -> Option<Node> {
    let mut found = None;
    let mut i = 0;
    body.walk(&mut |c| {
        if found.is_some() {
            return false;
        }
        if c != body && model::is_w(c, "tbl") {
            i += 1;
            if i == n {
                found = Some(c);
                return false;
            }
        }
        true
    });
    found
}

/// tableRows returns a table's rows (its w:tr children).
pub(crate) fn table_rows(t: Node) -> Vec<Node> {
    children_w(t, "tr")
}

/// rowCells returns a row's cells (its w:tc children).
pub(crate) fn row_cells(r: Node) -> Vec<Node> {
    children_w(r, "tc")
}

/// childrenW returns n's WordprocessingML children named local.
pub(crate) fn children_w(n: Node, local: &str) -> Vec<Node> {
    n.elements_seq()
        .filter(|c| model::is_w(*c, local))
        .collect()
}

/// tableTarget is a resolved table address: the table, and the row and
/// cell when the address names them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TableTarget {
    pub(crate) table: Option<Node>,
    pub(crate) row: Option<Node>,
    pub(crate) cell: Option<Node>,
    /// column is the 1-based grid column of a column address.
    pub(crate) column: i64,
    /// at is the address as the plan gave it, for messages.
    pub(crate) at: String,
}

impl Env {
    /// resolveTable resolves a table, row, cell or column address against the
    /// main document as it stands. A component past the end, or an alias no
    /// earlier op bound, is not_found at at; a table, row or cell an earlier
    /// operation removed is not_found too.
    pub(crate) fn resolve_table(&self, at: &str) -> gostd::Result<TableTarget> {
        let Some((alias, parts)) = parse_table_address(at) else {
            return Err(reject(
                "invalid_operation",
                "at",
                format!("invalid table address {}", q(at)),
            ));
        };
        let mut rest = &parts[..];
        let (mut table, mut row, mut cell, mut column) = (None, None, None, 0);
        if !alias.is_empty() {
            // An alias binds the table, or a row or cell under it by suffix:
            // take the longest bound prefix.
            let reg = self.work().registry();
            let mut n = parts.len();
            let cur = loop {
                let mut key = alias.clone();
                for p in &parts[..n] {
                    key.push_str(&format!("/{}:{}", p.kind, p.n));
                }
                match reg.table(&key) {
                    Ok((node, _)) => break node,
                    Err(err) if err.is(&docx_edit::err_deleted_handle()) => {
                        return Err(reject(
                            "not_found",
                            "at",
                            format!(
                                "{key} names a table, row or cell an earlier operation removed"
                            ),
                        ));
                    }
                    Err(_) if n == 0 => {
                        return Err(reject(
                            "not_found",
                            "at",
                            format!("unknown plan-local alias {alias}"),
                        ));
                    }
                    Err(_) => n -= 1,
                }
            };
            rest = &parts[n..];
            if model::is_w(cur, "tbl") {
                table = Some(cur);
            } else if model::is_w(cur, "tr") {
                (row, table) = (Some(cur), cur.parent());
            } else if model::is_w(cur, "tc") {
                (cell, row) = (Some(cur), cur.parent());
                table = row.and_then(Node::parent);
            }
        } else {
            let (_, x) = self.main()?;
            let (Some(body), Some(first)) = (x.body(), rest.first().filter(|p| p.kind == "table"))
            else {
                return Err(reject(
                    "not_found",
                    "at",
                    format!("table address {} is out of range", q(at)),
                ));
            };
            table = nth_table(body, first.n);
            if table.is_none() {
                return Err(reject(
                    "not_found",
                    "at",
                    format!(
                        "table address {} is out of range: the document has fewer tables",
                        q(at)
                    ),
                ));
            }
            rest = &rest[1..];
        }
        for p in rest {
            match (p.kind.as_str(), table, row) {
                ("row", Some(t), None) => {
                    let rows = table_rows(t);
                    row = rows.get(p.n as usize - 1).copied();
                    if row.is_none() {
                        return Err(reject(
                            "not_found",
                            "at",
                            format!(
                                "row address {} is out of range: the table has {} rows",
                                q(at),
                                rows.len()
                            ),
                        ));
                    }
                }
                ("cell", _, Some(r)) if cell.is_none() => {
                    let cells = row_cells(r);
                    cell = cells.get(p.n as usize - 1).copied();
                    if cell.is_none() {
                        return Err(reject(
                            "not_found",
                            "at",
                            format!(
                                "cell address {} is out of range: the row has {} cells",
                                q(at),
                                cells.len()
                            ),
                        ));
                    }
                }
                ("column", Some(_), None) => column = p.n,
                _ => {
                    return Err(reject(
                        "not_found",
                        "at",
                        format!("table address {} does not name a table, row or cell", q(at)),
                    ));
                }
            }
        }
        let Some(tbl) = table else {
            return Err(reject(
                "not_found",
                "at",
                format!("table address {} does not name a table", q(at)),
            ));
        };
        // What read does not show is not edited: a table in a text box is
        // inside a placeholder, whose bytes a send-back keeps (contract §7).
        if !docx_view::table_shown(tbl) {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "{at} is a table read does not show: it is inside a text box, which read shows as a placeholder, or inside other content read leaves out; the table operations do not edit it"
                ),
            ));
        }
        Ok(TableTarget {
            table,
            row,
            cell,
            column,
            at: at.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_addresses() {
        let part = |kind: &str, n| TablePart {
            kind: kind.into(),
            n,
        };
        assert_eq!(
            parse_table_address("table:2/row:3/cell:1"),
            Some((
                String::new(),
                vec![part("table", 2), part("row", 3), part("cell", 1)]
            ))
        );
        assert_eq!(
            parse_table_address("$t/row:2"),
            Some(("$t".into(), vec![part("row", 2)]))
        );
        assert_eq!(parse_table_address("$t"), Some(("$t".into(), Vec::new())));
        for bad in [
            "",
            "table",
            "table:0",
            "table:x",
            "table:1/",
            "table:1/$t",
            "table:99999999999999999999",
        ] {
            assert_eq!(parse_table_address(bad), None, "{bad}");
        }
    }
}
