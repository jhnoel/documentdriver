use crate::*;
use gostd::json::Value;
use std::collections::HashMap;

/// share_cell_properties moves properties several cells have to
/// shared_cell_properties, in the order they first occur; such a cell has
/// shared_properties, the index there, in place of properties. A row like an
/// earlier one of its table becomes same_as_row. Encode sorts keys and
/// preserves empty objects and strings.
pub(crate) fn share_cell_properties(value: &mut Object) -> gostd::Result<()> {
    /// One distinct properties object, encoded, and the cells that have it
    /// (table, row and cell indexes).
    struct Shared {
        size: usize,
        cells: Vec<(usize, usize, usize)>,
    }
    let Some(Value::Array(tables)) = value.get_mut("tables") else {
        return Ok(());
    };
    let mut ordered: Vec<Shared> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    // The JSON of the value in hand: most repeat one seen, and need no copy.
    let mut key = String::new();
    for (ti, table) in tables.iter().enumerate() {
        for (ri, row) in items(table, "rows").iter().enumerate() {
            for (ci, cell) in items(row, "cells").iter().enumerate() {
                let Some(props @ Value::Object(_)) = cell.get("properties") else {
                    continue;
                };
                key.clear();
                encode_(&mut key, props, false, 0)?;
                let i = seen.get(&key).copied().unwrap_or_else(|| {
                    ordered.push(Shared {
                        size: key.len(),
                        cells: Vec::new(),
                    });
                    seen.insert(key.clone(), ordered.len() - 1);
                    ordered.len() - 1
                });
                ordered[i].cells.push((ti, ri, ci));
            }
        }
    }
    let mut pool: Vec<Value> = Vec::new();
    for e in &ordered {
        // Leave small repeats inline when the dictionary would cost more.
        // A reference is 8 bytes: its index and the longer key.
        let (n, size) = (e.cells.len() as i64, e.size as i64);
        if (n - 1) * size - 8 * n < 40 {
            continue;
        }
        let index = Value::Int(pool.len() as i64);
        let mut props = None;
        for &(ti, ri, ci) in &e.cells {
            let cell = items_mut(&mut tables[ti], "rows")
                .and_then(|rows| items_mut(&mut rows[ri], "cells"))
                .and_then(|cells| cells.get_mut(ci));
            if let Some(Value::Object(cell)) = cell {
                let old = cell.remove("properties");
                cell.insert("shared_properties".into(), index.clone());
                props = props.or(old);
            }
        }
        pool.extend(props);
    }
    // Compare complete rows after interning cells. References always point
    // directly at the first full row and never cross a table boundary.
    for table in tables.iter_mut() {
        let Some(rows) = items_mut(table, "rows") else {
            continue;
        };
        let mut first: HashMap<String, i64> = HashMap::new();
        for (i, row) in rows.iter_mut().enumerate() {
            key.clear();
            encode_(&mut key, row, false, 0)?;
            if key.len() <= 32 {
                continue;
            }
            if let Some(&n) = first.get(&key) {
                *row = object! { "same_as_row" => n }.into();
            } else {
                first.insert(key.clone(), i as i64 + 1);
            }
        }
    }
    if !pool.is_empty() {
        value.insert("shared_cell_properties".into(), pool.into());
    }
    Ok(())
}

/// The items of member key of object v, none when it is no list.
fn items<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).unwrap_or_default()
}

/// The items of member key of object v, to change.
fn items_mut<'a>(v: &'a mut Value, key: &str) -> Option<&'a mut Vec<Value>> {
    let Value::Object(o) = v else { return None };
    match o.get_mut(key) {
        Some(Value::Array(a)) => Some(a),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cell properties are interned without merging different cells.
    #[test]
    fn shares_properties() {
        let cell = |i: i64, props: Object| {
            Value::from(object! { "grid_column" => i, "properties" => props })
        };
        let mut cells: Vec<Value> =
            (1..=6).map(|i| cell(i, object! { "tcW" => object! { "w" => "1200", "type" => "dxa" }, "shd" => object! {} })).collect();
        cells.push(cell(7, object! { "tcW" => object! { "w" => "1201" } }));
        let mut value =
            object! { "tables" => vec![object! { "rows" => vec![object! { "cells" => cells }] }] };
        share_cell_properties(&mut value).unwrap();
        let got = encode(&value.into(), false).unwrap();
        assert!(
            got.starts_with(
                r#"{"shared_cell_properties":[{"shd":{},"tcW":{"type":"dxa","w":"1200"}}],"tables":"#
            ),
            "{got}"
        );
        assert_eq!(got.matches(r#""shared_properties":0"#).count(), 6, "{got}");
        assert!(
            got.contains(r#""properties":{"tcW":{"w":"1201"}}"#),
            "{got}"
        );
    }

    /// Identical rows point to the first occurrence in their own table and
    /// a different span stays explicit.
    #[test]
    fn row_references() {
        let row = |span: i64| object! { "cells" => vec![object! { "grid_column" => 1, "grid_span" => span }] };
        let table =
            |spans: &[i64]| object! { "rows" => spans.iter().map(|&s| row(s)).collect::<Vec<_>>() };
        let mut value = object! { "tables" => vec![table(&[2, 3, 2, 2]), table(&[2, 2])] };
        share_cell_properties(&mut value).unwrap();
        let same = || object! { "same_as_row" => 1 };
        let want = vec![
            object! { "rows" => vec![row(2), row(3), same(), same()] },
            object! { "rows" => vec![row(2), same()] },
        ];
        assert_eq!(value, object! { "tables" => want });
    }
}
