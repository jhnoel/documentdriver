use crate::*;
use gostd::strings::equal_fold;
use ooxml_ctypes as ctypes;

// What table.add and table.delete read besides the tables themselves:
// the workbook's table style names.

/// tableContentType is a table part's content type.
pub(crate) const TABLE_CONTENT_TYPE: &str = ctypes::CT_SPREADSHEETML_TABLE;

/// pivotTableRel is a sheet's relationship to a pivot table part.
pub(crate) const PIVOT_TABLE_REL: &str = ctypes::REL_PIVOT_TABLE;

gostd::sentinel! {
    /// errNoLocation is a pivot table part without a location@ref the tool
    /// can parse.
    pub(crate) fn err_no_location = "the pivot table has no location the tool can read"
}

/// tableStyleNames returns the table style names a new table may take,
/// in order, and the workbook's default (tableStyles@defaultTableStyle,
/// "" when its styles part names none): the default, the styles part's
/// own tableStyle names, and the tableStyleInfo names of the workbook's
/// table parts (book.styles). The tool holds no list of Excel's built-in
/// styles (they are not in the repository's schemas), so a built-in
/// style is accepted only where the workbook already names it. A styles
/// part that does not parse is unreadable_target at style.
pub(crate) fn table_style_names(
    env: &Env,
    book: &BookTables,
) -> gostd::Result<(Vec<String>, String)> {
    let (mut allowed, mut def) = (Vec::new(), String::new());
    let mut add = |n: &str| {
        if !n.is_empty() && !allowed.iter().any(|a: &String| equal_fold(a, n)) {
            allowed.push(n.to_string());
        }
    };
    let part = styles_part(env)?;
    if !part.is_empty() {
        let Some(root) = env.ws.small_tree(&part).ok().and_then(|doc| doc.root()) else {
            let msg = "the styles part cannot be read, so its table styles are unknown";
            return Err(Rejection {
                detail: part,
                ..refuse(cli::CODE_UNREADABLE_TARGET, "style", msg)
            }
            .into());
        };
        if let Some(ts) = root.child(root.space(), "tableStyles") {
            def = ts
                .attr("defaultTableStyle")
                .unwrap_or_default()
                .into_owned();
            add(&def);
            for e in ts
                .elements_seq()
                .filter(|e| e.is(root.space(), "tableStyle"))
            {
                add(&e.attr("name").unwrap_or_default());
            }
        }
    }
    for n in book.styles.values() {
        add(n);
    }
    Ok((allowed, def))
}

/// stylesPart returns the workbook's styles part ("" when it has none).
pub(crate) fn styles_part(env: &Env) -> gostd::Result<String> {
    let pkg = env.ws.package();
    let rels = pkg.rels(&env.ws.workbook_part())?;
    let styles = rels
        .all()
        .into_iter()
        .filter(|r| !r.external() && ctypes::is(&r.type_, ctypes::REL_STYLES));
    Ok(styles
        .filter_map(|r| rels.target_part(&r).ok())
        .find(|p| pkg.has(p))
        .unwrap_or_default())
}
