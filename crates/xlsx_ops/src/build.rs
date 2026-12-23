use crate::*;
use xlsx_model::REF_SHEET;

// Address builders for tests and new_plan. Each parses s as the plan
// decoder does and panics on an address that does not parse (a test's
// own mistake, never input).

/// mustRef parses s as a reference, panicking when it does not parse.
pub(crate) fn must_ref(s: &str) -> xlsx_model::Ref {
    xlsx_model::parse_ref(s).unwrap_or_else(|e| panic!("ops: {e}"))
}

/// AtCell is CellAddress s ("Budget!B2").
pub fn at_cell(s: &str) -> CellAddress {
    let r = must_ref(s);
    CellAddress {
        raw: s.into(),
        sheet: r.sheet,
        row: r.range.from.row,
        col: r.range.from.col,
    }
}

/// AtRange is RangeAddress s.
pub fn at_range(s: &str) -> RangeAddress {
    range_of(s, &must_ref(s))
}

/// AtRows is RowsAddress s ("Budget!5:7").
pub fn at_rows(s: &str) -> RowsAddress {
    let r = must_ref(s);
    let (from, _, to, _) = r.range.bounds();
    RowsAddress {
        raw: s.into(),
        sheet: r.sheet,
        from,
        to,
    }
}

/// AtCols is ColsAddress s ("Budget!C:E").
pub fn at_cols(s: &str) -> ColsAddress {
    let r = must_ref(s);
    let (_, from, _, to) = r.range.bounds();
    ColsAddress {
        raw: s.into(),
        sheet: r.sheet,
        from,
        to,
    }
}

/// AtText is TextScope s (a range or "sheet:Name").
pub fn at_text(s: &str) -> TextScope {
    let r = must_ref(s);
    if r.kind == REF_SHEET {
        return whole_sheet(s, &r.sheet);
    }
    TextScope {
        range_address: range_of(s, &r),
        whole: false,
        document: false,
    }
}

/// AtSheet is SheetAddress s ("sheet:Budget" or "$name").
pub fn at_sheet(s: &str) -> SheetAddress {
    match s.strip_prefix('$') {
        Some(alias) if !alias.is_empty() => SheetAddress {
            raw: s.into(),
            alias: alias.into(),
            name: String::new(),
        },
        _ => SheetAddress {
            raw: s.into(),
            name: must_ref(s).sheet,
            alias: String::new(),
        },
    }
}

/// AtName is NameAddress s ("name:Tax", "name:Budget!Local").
pub fn at_name(s: &str) -> NameAddress {
    let r = must_ref(s);
    NameAddress {
        raw: s.into(),
        name: r.name,
        sheet: r.sheet,
    }
}

/// AtTable is TableAddress s ("table:Sales").
pub fn at_table(s: &str) -> TableAddress {
    TableAddress {
        raw: s.into(),
        name: must_ref(s).name,
    }
}
