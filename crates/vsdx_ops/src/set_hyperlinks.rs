use crate::*;

/// setHyperlinks writes want as the hyperlinks of the shape at at
/// (resolved through aliases) and returns its address when it wrote
/// anything (docs/contract.md §3, Hyperlinks). A list equal to the
/// effective one read shows (names, cells and order) writes nothing,
/// inherited or not, on any shape a page holds (a guide or a
/// container included: nothing is written). Otherwise it is refused,
/// operation_failed, for a guide shape, a container, list or callout
/// (at), a shape whose master stores Hyperlink rows (hyperlinks:
/// replacing the inherited rows on the instance would pin or hide
/// them, which is deferred) and
/// a shape whose own Hyperlink cells are bound to formulas (the
/// formula refusal form at hyperlinks). An address no hyperlink of the
/// shape stores (as read shows it) is new and must pass newAddressOK
/// (invalid_operation at hyperlinks[i].address, rulings F3 and R5); a
/// stored one is kept whatever it is (R4). Else the shape's own Hyperlink
/// section is replaced by want, or removed when want is empty. A
/// missing shape is not_found at at, an unreadable page part
/// unreadable_target.
pub(crate) fn set_hyperlinks(
    ws: &vsdx_edit::Workspace,
    at: &str,
    want: &[HyperlinkSpec],
    aliases: &std::collections::BTreeMap<String, String>,
) -> std::result::Result<Vec<String>, gostd::Error> {
    let addr = resolve_shape(at, aliases)?;
    let Ok(a) = vsdx_vsd::parse(&addr) else {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{addr} is not a shape address"
        )
        .into());
    };
    let st = load_shape_sheet(ws, &a, &addr)?;
    let shape = st.shape.as_deref();
    let cur = st.res.hyperlinks(shape);
    if hyperlinks_equal(want, &cur) {
        return Ok(Vec::new());
    }
    check_new_addresses(want, &cur)?;
    if let Some(typ) = st
        .node
        .and_then(|n| n.attr("Type"))
        .filter(|t| *t == vsdx_vsd::SHAPE_TYPE_GUIDE)
    {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{addr} is a {typ} shape: hyperlinks cannot be set"
        )
        .into());
    }
    shape_refusal(&st.res, shape, &addr, "at", false)?;
    let master_sheet = st
        .res
        .master_shape(shape)
        .and_then(|ms| ms.sheet.borrow().clone());
    if master_sheet.is_some_and(|sh| !sh.rows(vsdx_vsd::SECTION_HYPERLINK).is_empty()) {
        let master = vsdx_vsd::master_id(shape.map_or(0, |s| s.master.get()));
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "hyperlinks",
            "{addr} inherits hyperlinks from {master}: replacing a master's hyperlinks on an instance is not done in v1"
        )
        .with_hint("send the hyperlinks read shows unchanged, or leave hyperlinks out")
        .into());
    }
    let cells = hyperlink_formulas(shape);
    if !cells.is_empty() {
        formula_refusal(&addr, "hyperlinks", &cells)?;
    }
    let rows: Vec<vsdx_edit::HyperlinkRow> = want
        .iter()
        .enumerate()
        .map(|(i, h)| vsdx_edit::HyperlinkRow {
            name: hyperlink_row_name(h, i as i64),
            v: [
                h.description.clone(),
                h.address.clone(),
                h.sub_address.clone(),
                h.extra_info.clone(),
                h.frame.clone(),
                h.sort_key.clone(),
                link_bool(h.new_window),
                link_bool(h.default),
                link_bool(h.invisible),
            ],
        })
        .collect();
    ws.set_hyperlinks(&addr, &rows)?;
    Ok(vec![addr])
}

/// hyperlinksEqual reports whether want, with its default row names,
/// is the effective list cur in order, every cell equal, with no cell
/// of cur left out of read (a boolean that does not parse).
pub(crate) fn hyperlinks_equal(want: &[HyperlinkSpec], cur: &[vsdx_inherit::Hyperlink]) -> bool {
    want.len() == cur.len()
        && want.iter().zip(cur).enumerate().all(|(i, (h, c))| {
            c.bad.is_empty()
                && hyperlink_row_name(h, i as i64) == c.name
                && h.address == c.address
                && h.sub_address == c.sub_address
                && h.description == c.description
                && h.extra_info == c.extra_info
                && h.frame == c.frame
                && h.sort_key == c.sort_key
                && h.new_window == c.new_window
                && h.default == c.default
                && h.invisible == c.invisible
        })
}

/// hyperlinkFormulas returns the shape's own Hyperlink cells that are
/// bound to a formula (a stored F other than Inh and No Formula), named
/// as read --detail full names them (Hyperlink.Row_1.Address), in row
/// and vsd.HyperlinkCells order.
pub(crate) fn hyperlink_formulas(s: Option<&vsdx_inherit::Shape>) -> Vec<FormulaCell> {
    let Some(sheet) = s.and_then(|s| s.sheet.borrow().clone()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in sheet.rows(vsdx_vsd::SECTION_HYPERLINK) {
        for cell in vsdx_vsd::HYPERLINK_CELLS {
            let Some(c) = sheet.cell(&row.with_cell(cell)) else {
                continue;
            };
            if !c.has_f || c.f == vsdx_vsd::FORMULA_INHERITED || c.f == vsdx_vsd::FORMULA_NONE {
                continue;
            }
            out.push(FormulaCell {
                name: format!("{}.{}.{cell}", vsdx_vsd::SECTION_HYPERLINK, row.row),
                formula: c.f.into_owned(),
            });
        }
    }
    out
}

/// linkBool returns the stored form of a boolean Hyperlink cell.
pub(crate) fn link_bool(b: bool) -> String {
    if b { "1" } else { "0" }.to_string()
}

/// checkNewAddresses returns the fault of the first address of want
/// that is new (no hyperlink of cur, the shape's effective list, stores
/// it) and outside newAddressOK, at hyperlinks[i].address.
pub(crate) fn check_new_addresses(
    want: &[HyperlinkSpec],
    cur: &[vsdx_inherit::Hyperlink],
) -> std::result::Result<(), gostd::Error> {
    let stored: std::collections::HashSet<&str> = cur.iter().map(|c| c.address.as_str()).collect();
    for (i, h) in want.iter().enumerate() {
        if !stored.contains(h.address.as_str()) && !new_address_ok(&h.address) {
            return Err(address_error(
                &cli::join(&cli::index("hyperlinks", i as i64), "address"),
                &h.address,
            )
            .into());
        }
    }
    Ok(())
}
