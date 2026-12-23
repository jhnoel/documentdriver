use ooxml_tree::Node;

/// ParagraphLength reports whether attribute local of a paragraph
/// property element named el (w:spacing, w:ind) is a length the html
/// writes: w:spacing's (s:ST_TwipsMeasure, w:ST_SignedTwipsMeasure) and
/// w:ind's (the margins and the first line's offset).
pub fn paragraph_length(el: &str, local: &str) -> bool {
    match el {
        "spacing" => matches!(local, "before" | "after" | "line"),
        "ind" => matches!(
            local,
            "left" | "right" | "start" | "end" | "firstLine" | "hanging"
        ),
        _ => false,
    }
}

/// ClassLengths writes the length attributes of n, a new w:spacing or
/// w:ind the html wrote in twips (html.ParagraphPropertiesIn), in the
/// form of its part's conformance class (model.NewTwips: in a Strict
/// part a universal measure in points, as Word's Strict files write
/// them; a Transitional part keeps the twips).
pub fn class_lengths(h: &ooxml_edit::Handle, n: Node) -> std::result::Result<(), gostd::Error> {
    if !docx_model::is_strict(n) {
        return Ok(());
    }
    for a in n.attrs() {
        let local = a.name.split_once(':').map_or(a.name, |(_, local)| local);
        if !paragraph_length(n.local(), local) {
            continue;
        }
        if let Some(t) = docx_model::twips_measure(&a.value) {
            h.set_node_attr(n, a.name, &docx_model::new_twips(n, t))?;
        }
    }
    Ok(())
}
