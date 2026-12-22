use ooxml_xmlscan as xmlscan;

/// ExtLstFormulas walks an extLst element's markup (xml) and passes the
/// text of every element whose local name is f, decoded (a CDATA
/// section's content as it is), to fn; where fn returns other text, an
/// edit replacing that text node with it escaped is returned. fn's error
/// stops the walk and is returned. Errors: markup xmlscan cannot lex and
/// unbalanced tags.
pub fn ext_lst_formulas(
    xml: &str,
    fn_: &mut dyn FnMut(&str) -> std::result::Result<String, gostd::Error>,
) -> std::result::Result<Vec<ooxml_xmlscan::Edit>, gostd::Error> {
    let mut edits = Vec::new();
    let mut stack: Vec<&str> = Vec::new(); // element names, for balance
    let mut in_f = 0; // depth of the innermost open f element, 0 for none
    let mut i = 0;
    while i < xml.len() as i64 {
        let t = xmlscan::next(xml, i)?;
        match t.kind {
            xmlscan::Kind::StartTag => {
                stack.push(t.name(xml));
                if t.local(xml) == "f" {
                    in_f = stack.len();
                }
            }
            xmlscan::Kind::EndTag => {
                if stack.last() != Some(&t.name(xml)) {
                    return Err(gostd::errors::new("extLst: mismatched tag"));
                }
                if in_f == stack.len() {
                    in_f = 0;
                }
                stack.pop();
            }
            xmlscan::Kind::Text | xmlscan::Kind::CData if in_f != 0 && in_f == stack.len() => {
                let raw = &xml[t.start as usize..t.end as usize];
                let text = if t.kind == xmlscan::Kind::CData {
                    raw[9..raw.len() - 3].into()
                } else {
                    xmlscan::decode_text(raw)
                };
                let changed = fn_(&text)?;
                if changed != text {
                    edits.push(xmlscan::Edit {
                        start: t.start,
                        end: t.end,
                        text: xmlscan::escape_text(&changed).into_owned(),
                    });
                }
            }
            _ => {}
        }
        i = t.end;
    }
    if !stack.is_empty() {
        return Err(gostd::errors::new("extLst: unclosed element"));
    }
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_texts() {
        let xml = "<extLst><x:f>A1&amp;B1</x:f><f><![CDATA[A1<2]]></f><f/><g>A1</g><f><h>A1</h></f></extLst>";
        let mut seen = Vec::new();
        let edits = ext_lst_formulas(xml, &mut |text| {
            seen.push(text.to_string());
            Ok(text.replace("A1", "C3"))
        })
        .unwrap();
        assert_eq!(seen, ["A1&B1", "A1<2"]);
        assert_eq!(edits.len(), 2);
        for (e, want) in edits
            .iter()
            .zip([("A1&amp;B1", "C3&amp;B1"), ("<![CDATA[A1<2]]>", "C3&lt;2")])
        {
            assert_eq!(
                (&xml[e.start as usize..e.end as usize], e.text.as_str()),
                want
            );
        }
        for (bad, message) in [
            ("<a></b>", "extLst: mismatched tag"),
            ("</a>", "extLst: mismatched tag"),
            ("<a>", "extLst: unclosed element"),
        ] {
            assert_eq!(
                ext_lst_formulas(bad, &mut |t| Ok(t.to_string()))
                    .unwrap_err()
                    .to_string(),
                message
            );
        }
        let stop = gostd::errors::new("stop");
        assert!(
            ext_lst_formulas(xml, &mut |_| Err(stop.clone()))
                .unwrap_err()
                .is(&stop)
        );
    }
}
