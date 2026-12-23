use crate::*;
use std::collections::HashSet;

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
/// stored one is kept whatever it is (R4). A shape that stores a hyperlink
/// read does not show is refused: the new list would drop it. Else the shape's own Hyperlink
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
    check_new_links(want, &cur)?;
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
    let hidden = shape
        .and_then(|s| s.sheet.borrow().clone())
        .map_or(0, |sheet| vsdx_inherit::hidden_hyperlinks(&sheet));
    if hidden > 0 {
        let links = if hidden == 1 {
            "hyperlink"
        } else {
            "hyperlinks"
        };
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "hyperlinks",
            "{addr} stores {hidden} {links} that read does not show, with the name of another: a new list would drop what they hold"
        )
        .with_hint("leave hyperlinks out, or give each link its own name in Visio first")
        .into());
    }
    let cells = hyperlink_formulas(shape, &cur);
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
/// by the link's name in cur, the shape's list (Hyperlink.Row_1.Address), in
/// row and vsd.HyperlinkCells order. The caller refuses a shape whose master
/// has hyperlinks, so cur is the shape's own rows in their order.
pub(crate) fn hyperlink_formulas(
    s: Option<&vsdx_inherit::Shape>,
    cur: &[vsdx_inherit::Hyperlink],
) -> Vec<FormulaCell> {
    let Some(sheet) = s.and_then(|s| s.sheet.borrow().clone()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut rows = sheet.rows(vsdx_vsd::SECTION_HYPERLINK);
    rows.retain(|row| !sheet.deleted(row));
    for (row, link) in rows.iter().zip(cur) {
        for cell in vsdx_vsd::HYPERLINK_CELLS {
            let Some(c) = sheet.cell(&row.with_cell(cell)) else {
                continue;
            };
            if !c.has_f || c.f == vsdx_vsd::FORMULA_INHERITED || c.f == vsdx_vsd::FORMULA_NONE {
                continue;
            }
            out.push(FormulaCell {
                name: format!("{}.{}.{cell}", vsdx_vsd::SECTION_HYPERLINK, link.name),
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

/// checkNewLinks returns the first fault of a value of want that is new: no
/// hyperlink of cur, the shape's effective list, stores it in that member. A
/// new name must pass the row-name rule, a new address newAddressOK, and a
/// new text has no control character; no row name is given twice.
pub(crate) fn check_new_links(
    want: &[HyperlinkSpec],
    cur: &[vsdx_inherit::Hyperlink],
) -> std::result::Result<(), gostd::Error> {
    /// A text member of a hyperlink: its name, and what a plan and the
    /// drawing hold in it.
    type Member = (
        &'static str,
        fn(&HyperlinkSpec) -> &str,
        fn(&vsdx_inherit::Hyperlink) -> &str,
    );
    const TEXTS: [Member; 6] = [
        ("address", |h| &h.address, |c| &c.address),
        ("sub_address", |h| &h.sub_address, |c| &c.sub_address),
        ("description", |h| &h.description, |c| &c.description),
        ("extra_info", |h| &h.extra_info, |c| &c.extra_info),
        ("frame", |h| &h.frame, |c| &c.frame),
        ("sort_key", |h| &h.sort_key, |c| &c.sort_key),
    ];
    let mut names = HashSet::new();
    let named: HashSet<&str> = cur.iter().map(|c| c.name.as_str()).collect();
    let stored = TEXTS.map(|(_, _, get)| cur.iter().map(get).collect::<HashSet<&str>>());
    for (i, h) in want.iter().enumerate() {
        let path = cli::index("hyperlinks", i as i64);
        if !h.name.is_empty() && !named.contains(h.name.as_str()) && !cli::valid_identifier(&h.name)
        {
            return Err(name_error(&cli::join(&path, "name"), &h.name).into());
        }
        for ((member, get, _), stored) in TEXTS.iter().zip(&stored) {
            let text = get(h);
            if stored.contains(text) {
                continue;
            }
            let path = cli::join(&path, member);
            if let Some(e) = control_error(&path, text) {
                return Err(e.into());
            }
            if *member == "address" && !new_address_ok(text) {
                return Err(address_error(&path, text).into());
            }
        }
        let name = hyperlink_row_name(h, i as i64);
        if names.contains(&name) {
            return Err(twice_error(&path, &name).into());
        }
        names.insert(name);
    }
    Ok(())
}
