use crate::*;

/// hint_text_fields gives an error about a field of paragraph.format that is
/// text.format's a hint naming that operation; ops are the plan's operation
/// names.
pub(crate) fn hint_text_fields(errs: &mut cli::Errors, ops: &[String]) {
    let paragraph = |path: &str, field: &str| {
        ops.iter().enumerate().any(|(i, name)| {
            name == "paragraph.format" && path == cli::join(&cli::index("ops", i as i64), field)
        })
    };
    for e in &mut errs.0 {
        let Some((_, field)) = e.path.rsplit_once('.') else {
            continue;
        };
        if !e.message.starts_with("unknown field") || !paragraph(&e.path, field) {
            continue;
        }
        if text_fields().iter().any(|f| f == field) {
            e.hint = format!(
                "{field} is formatting of text: text.format sets it, at the same paragraph, for the text select names. {}",
                e.hint
            );
            e.suggestions.clear();
        }
    }
}

/// text_fields are the fields of text.format that say how text looks.
fn text_fields() -> Vec<String> {
    let docs = cli::field_docs(&FormatText::default(), None);
    docs.into_iter()
        .map(|f| f.name)
        .filter(|f| !["at", "select", "occurrence", "all", "clear"].contains(&f.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    /// hint is the first error's hint of a direct plan with one operation.
    fn hint(op: &str) -> String {
        let plan = format!(r#"{{"change_mode":"direct","ops":[{op}]}}"#);
        crate::parse_plan(plan.as_bytes()).1[0].hint.clone()
    }

    #[test]
    fn a_field_of_text_names_text_format() {
        let op = |f: &str| format!(r#"{{"op":"paragraph.format","at":"0000000A","{f}":12}}"#);
        assert!(hint(&op("font_size")).starts_with("font_size is formatting of text: text.format"));
        assert!(hint(&op("bold")).contains("fields: at, style, alignment"));
        assert!(!hint(&op("wide")).contains("text.format"));
        let width =
            r#"{"op":"table.format","at":"table:1","width":{"value":50,"unit":"percentage"}}"#;
        assert_eq!(hint(width), "write \"width\": \"50%\"");
    }

    #[test]
    fn a_missing_author_shows_the_line_to_add() {
        let plan = r#"{"change_mode":"track","ops":[{"op":"paragraph.delete","at":"0000000A"}]}"#;
        let errs = crate::parse_plan(plan.as_bytes()).1;
        assert_eq!(errs[0].path, "author");
        assert!(
            errs[0].hint.contains(r#""author": "Your Name","#),
            "{}",
            errs[0].hint
        );
    }
}
