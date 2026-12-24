use crate::*;

/// Units returns the units of a document read with --kind document in
/// the markup view lists besides paragraphs, with cell properties inline: "tables",
/// "sections" and, when there are threads, "comments"; then the "bookmarks"
/// of --kind bookmarks, the "styles" of --kind styles, the "properties", and "even_and_odd", whether even
/// pages have headers and footers of their own, when the file says. The edit result
/// reads its changed units with it from the models apply already holds,
/// rather than reading the whole document twice.
pub fn units(st: &docx_model::Document) -> Object {
    let mut value = object! {
        "tables" => docx_view::agent_table_inventory(&st.xml),
        "sections" => docx_view::prune_empty(section_inventory(st, false).into()),
    };
    if let Ok(threads) = comment_threads(st)
        && !threads.is_empty()
    {
        value.insert("comments".into(), threads.into());
    }
    value.extend(list_bookmarks(st));
    // Styles that cannot be read are none here; the read's note says so.
    value.extend(list_styles(&st.pkg).unwrap_or_default());
    value.insert("properties".into(), properties(&st.pkg).into());
    if let Some(on) = even_and_odd(st) {
        value.insert("even_and_odd".into(), on.into());
    }
    drop_null_members(&mut value);
    value
}

/// even_and_odd is whether the settings of st give even pages headers and
/// footers of their own (w:evenAndOddHeaders), None when they do not say.
pub fn even_and_odd(st: &docx_model::Document) -> Option<bool> {
    let settings = st.pkg.part(&st.pkg.settings_part_name());
    settings
        .and_then(|x| docx_model::child_w(x.root()?, "evenAndOddHeaders"))
        .map(|n| !matches!(&*docx_model::attr_or(n, "val"), "0" | "false" | "off"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read gives even_and_odd only when the settings say it.
    #[test]
    fn even_and_odd_is_shown_when_stored() {
        for (setting, want) in [
            ("", None),
            ("<w:evenAndOddHeaders/>", Some(true)),
            (r#"<w:evenAndOddHeaders w:val="true"/>"#, Some(true)),
            (r#"<w:evenAndOddHeaders w:val="0"/>"#, Some(false)),
            (r#"<w:evenAndOddHeaders w:val="off"/>"#, Some(false)),
        ] {
            let w = docx_model::NSW;
            let xml = format!(r#"<w:settings xmlns:w="{w}">{setting}</w:settings>"#);
            let b = testdoc::doc("<w:p/>", &[("word/settings.xml", &xml)]);
            let res = read(&b, "document", "", &Options::default()).expect("reads");
            let got = res.object().get("even_and_odd").and_then(|v| v.as_bool());
            assert_eq!(got, want, "{setting}");
        }
    }
}
