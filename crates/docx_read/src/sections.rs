use crate::*;
use gostd::json::{Number, Value};
use ooxml_tree::Node;
use std::collections::HashMap;

/// boundaryParagraph is the paragraph whose w:pPr holds sect, or nil.
pub(crate) fn boundary_paragraph(sect: Node) -> Option<Node> {
    sect.parent()?
        .parent()
        .filter(|&p| docx_model::is_w(p, "p"))
}

/// sectionInventory lists the body's sections (commands/sections.rs
/// inventory): handle (by the address of the paragraph ending it), the
/// paragraph range, page size, margins, columns, page numbering, break
/// type, title page and header and footer stories. A body without a final
/// w:sectPr gets an implicit final section. With original, a tracked
/// section property change's snapshot stands in.
pub(crate) fn section_inventory(st: &docx_model::Document, original: bool) -> Vec<Value> {
    let x = &*st.xml;
    let ids = st.para_ids();
    let chrome = docx_view::chrome_map(&st.pkg, x);
    let paragraphs = x.paragraphs();
    let position: HashMap<Node, usize> = paragraphs
        .iter()
        .enumerate()
        .map(|(i, p)| (p.node, i))
        .collect();
    // The stories of a section, all inherited ones when implicit.
    let stories = |s: Option<&docx_view::ChromeSection>, implicit: bool| -> Vec<Object> {
        let slot = |s: &docx_view::ChromeSlot| {
            object! {
                "scope" => s.scope.as_str(), "kind" => s.kind.as_str(), "part" => docx_model::rooted(&s.part),
                "explicit" => s.explicit && !implicit,
            }
        };
        s.into_iter().flat_map(|s| &s.slots).map(slot).collect()
    };
    let mut values: Vec<Value> = Vec::new();
    let mut start = 0;
    for (i, direct) in docx_view::sect_pr_nodes(x).into_iter().enumerate() {
        let anchor = boundary_paragraph(direct);
        let id = anchor
            .and_then(|a| ids.ids.get(&a))
            .map(|id| id.id.as_str());
        let handle = format!("section:{}", id.unwrap_or("final"));
        let end = anchor
            .and_then(|a| position.get(&a))
            .map_or(paragraphs.len(), |pos| pos + 1);
        let snapshot = || {
            docx_model::child_w(direct, "sectPrChange")
                .and_then(|ch| docx_model::child_w(ch, "sectPr"))
        };
        let sect = if original {
            snapshot().unwrap_or(direct)
        } else {
            direct
        };
        let attrs = |name: &str| -> Value {
            let Some(n) = docx_model::child_w(sect, name) else {
                return Value::Null;
            };
            let mut o = docx_view::stored_attributes(n, docx_view::SECTION_PROPERTIES);
            point_lengths(&mut o, section_lengths(name));
            if name == "cols" {
                let defs: Vec<Object> = n
                    .children_seq()
                    .filter(|&c| docx_model::is_w(c, "col"))
                    .map(|c| object! { "width" => points_attr(c, "w"), "spacing" => points_attr(c, "space") })
                    .collect();
                o.insert("definitions".into(), defs.into());
            }
            o.into()
        };
        let break_type = docx_model::child_w(sect, "type").and_then(|t| {
            docx_view::stored_attributes(t, docx_view::SECTION_PROPERTIES).remove("val")
        });
        let first_page = docx_model::child_w(sect, "titlePg").is_some_and(|tp| {
            docx_model::attr(tp, "val").is_none_or(|v| v != "0" && v != "false" && v != "off")
        });
        values.push(Value::Object(object! {
            "id" => handle, "index" => i as i64 + 1, "boundary_after" => opt_value(id), "paragraph_start" => start as i64,
            "paragraph_end" => end as i64, "final" => anchor.is_none(), "page_size" => attrs("pgSz"),
            "margins" => attrs("pgMar"), "columns" => attrs("cols"), "page_numbering" => attrs("pgNumType"),
            "break_type" => break_type.unwrap_or_default(), "first_page" => first_page, "stories" => stories(chrome.get(i), false),
        }));
        start = end;
    }
    if x.body()
        .and_then(|b| docx_model::child_w(b, "sectPr"))
        .is_none()
    {
        values.push(Value::Object(object! {
            "id" => "section:final", "index" => values.len() as i64 + 1, "boundary_after" => Value::Null,
            "paragraph_start" => start as i64, "paragraph_end" => paragraphs.len() as i64, "final" => true, "implicit" => true,
            "page_size" => Value::Null, "margins" => Value::Null, "columns" => Value::Null, "page_numbering" => Value::Null,
            "break_type" => Value::Null, "first_page" => false, "stories" => stories(chrome.last(), true),
        }));
    }
    values
}

/// sectionLengths are the attributes of section property name that are
/// lengths in twips (w:ST_TwipsMeasure or w:ST_SignedTwipsMeasure), which
/// read shows in points, the unit section.set_margins and
/// section.set_layout take.
pub(crate) fn section_lengths(name: &str) -> &'static [&'static str] {
    match name {
        "pgSz" => &["w", "h"],
        "pgMar" => &[
            "top", "right", "bottom", "left", "header", "footer", "gutter",
        ],
        "cols" => &["space"],
        _ => &[],
    }
}

/// pointLengths replaces each length attribute of o, a property's
/// attributes as stored strings, with its value in points; one that is
/// not a twips measure is left out (never guessed).
pub(crate) fn point_lengths(o: &mut Object, lengths: &[&str]) {
    for &k in lengths {
        let Some(v) = o.get_mut(k) else { continue };
        match v.as_str().and_then(docx_model::twips_measure) {
            Some(t) => *v = points(t),
            None => {
                o.remove(k);
            }
        }
    }
}

/// pointsAttr returns n's length attribute local in points, or null when
/// it is absent or not a twips measure.
pub(crate) fn points_attr(n: Node, local: &str) -> Value {
    docx_model::attr(n, local)
        .and_then(|v| docx_model::twips_measure(&v))
        .map_or(Value::Null, points)
}

/// points is a length in twips as points: a whole number when it is one,
/// else the exact decimal (a multiple of 0.05, as the plans take it).
pub(crate) fn points(twips: i64) -> Value {
    if twips % 20 == 0 {
        return Value::Int(twips / 20);
    }
    let sign = if twips < 0 { "-" } else { "" };
    let u = twips.unsigned_abs();
    let frac = format!("{:02}", u % 20 * 5);
    Number(format!("{sign}{}.{}", u / 20, frac.trim_end_matches('0'))).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twips_as_points() {
        let text = |t| encode(&points(t), false).unwrap();
        for (twips, want) in [
            (0, "0"),
            (240, "12"),
            (-20, "-1"),
            (12345, "617.25"),
            (-1, "-0.05"),
            (10, "0.5"),
            (i64::MIN, "-461168601842738790.4"),
        ] {
            assert_eq!(text(twips), want);
        }
    }

    #[test]
    fn lengths_that_do_not_read_are_left_out() {
        let mut o = object! { "w" => "12345", "h" => "tall", "orient" => "landscape" };
        point_lengths(&mut o, section_lengths("pgSz"));
        assert_eq!(
            encode(&o.into(), false).unwrap(),
            r#"{"orient":"landscape","w":617.25}"#
        );
    }

    /// A wrapped break and the empty final section.
    #[test]
    fn inventory() {
        let b = testdoc::doc_only(
            r#"<w:sdt><w:sdtContent><w:p w14:paraId="0000000A"><w:pPr><w:sectPr><w:pgSz w:w="12345"/><w:cols w:equalWidth="0"/><w:pgNumType w:fmt="lowerRoman" w:start="2"/><w:type w:val="nextPage"/><w:titlePg/></w:sectPr></w:pPr></w:p></w:sdtContent></w:sdt><w:sectPr/>"#,
        );
        let sections = section_inventory(&docx_model::open_document(&b).unwrap(), false);
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].get("id"), Some(&"section:0000000A".into()));
        assert_eq!(
            sections[0].get("page_size").and_then(|p| p.get("w")),
            Some(&Number::from("617.25").into())
        );
        let inside = |k: &str, a: &str| sections[0].get(k).and_then(|p| p.get(a));
        assert_eq!(inside("columns", "equal_width"), Some(&"0".into()));
        assert_eq!(inside("page_numbering", "fmt"), Some(&"lower_roman".into()));
        assert_eq!(sections[0].get("break_type"), Some(&"next_page".into()));
        assert_eq!(sections[0].get("first_page"), Some(&true.into()));
        assert_eq!(sections[1].get("id"), Some(&"section:final".into()));
    }
}
