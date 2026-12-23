use crate::*;

/// Units returns the units of a document read with --kind document in
/// the markup view lists besides paragraphs, with cell properties inline: "tables",
/// "sections", "bookmarks" and, when there are threads, "comments". The edit result
/// reads its changed units with it from the models apply already holds,
/// rather than reading the whole document twice.
pub fn units(st: &docx_model::Document) -> Object {
    let mut value = object! {
        "tables" => docx_view::agent_table_inventory(&st.xml),
        "sections" => docx_view::prune_empty(section_inventory(st, false).into()),
    };
    value.extend(list_bookmarks(st));
    if let Ok(threads) = comment_threads(st)
        && !threads.is_empty()
    {
        value.insert("comments".into(), threads.into());
    }
    drop_null_members(&mut value);
    value
}
