use crate::*;
use docx_edit::w;
use docx_html::Fmt;
use ooxml_tree::Node;

/// runProperty is one w:rPr child a formatting asks for: its name and its
/// attributes (local name, value), "val" when it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RunProperty {
    pub(crate) local: &'static str,
    pub(crate) attrs: Vec<(&'static str, String)>,
}

/// runPropertiesOf lists the run properties formatting f writes (docxdriver's
/// styles.rs append_rpr): bold, italic, underline (single), strike,
/// vertical alignment, highlight, explicit resets (w:b w:val="0" and so on
/// for a property the HTML switched off), colour, size in half-points and
/// font family (ascii and hAnsi). The list's order is irrelevant: each goes
/// where the schema's declaration order puts it.
pub(crate) fn run_properties_of(f: &Fmt) -> Vec<RunProperty> {
    let mut out = Vec::new();
    let val = |local, v: String| RunProperty {
        local,
        attrs: vec![("val", v)],
    };
    let on = |local| RunProperty {
        local,
        attrs: Vec::new(),
    };
    if f.character_style.ok {
        out.push(val("rStyle", f.character_style.v.clone()));
    }
    if f.bold {
        out.push(on("b"));
    }
    if f.italic {
        out.push(on("i"));
    }
    if f.underline {
        out.push(val("u", "single".into()));
    }
    if f.strike {
        out.push(on("strike"));
    }
    if f.vert_align.ok {
        out.push(val("vertAlign", f.vert_align.v.docx_val().to_string()));
    }
    if f.highlight.ok {
        out.push(val("highlight", f.highlight.v.string().to_string()));
    }
    let resets = [
        (1, f.bold, "b", "0"),
        (2, f.italic, "i", "0"),
        (4, f.underline, "u", "none"),
        (8, f.strike, "strike", "0"),
        (16, f.vert_align.ok, "vertAlign", "baseline"),
    ];
    for (bit, on, local, action) in resets {
        if f.resets & bit != 0 && !on {
            out.push(val(local, action.into()));
        }
    }
    if f.color.ok {
        out.push(val("color", format!("{:06X}", f.color.v)));
    }
    if f.font_size.ok {
        // The value written is fontSize's, on the element it goes to.
        out.push(val(
            "sz",
            (i64::from(f.font_size.v) / docx_model::TWIPS_PER_HALF_POINT).to_string(),
        ));
    }
    if f.font_family.ok {
        let font = f.font_family.v.to_string();
        out.push(RunProperty {
            local: "rFonts",
            attrs: vec![("ascii", font.clone()), ("hAnsi", font)],
        });
    }
    out
}

/// fontSize is the w:val to write on w:sz element c for a size of v
/// twips (html.Fmt's): the one it holds when that already reads as v
/// ("10pt" for 200, "11.3pt" for 226: a stored size kept as it is), else
/// v in whole half points, in the form it holds or, with none, in the
/// form of the part's conformance class (model.FormatHalfPoints). A new
/// size that is not a whole number of half points is refused as content:
/// Word stores sizes in half points, and only the document can say that
/// the html sent such a size back unchanged.
pub(crate) fn font_size(c: Node, v: u32) -> std::result::Result<String, gostd::Error> {
    let cur = docx_model::attr(c, "val").map(|s| s.to_string());
    if let Some(cur) = &cur
        && docx_model::hps_measure(cur) == Some(i64::from(v))
    {
        return Ok(cur.clone());
    }
    let h = docx_model::half_points(i64::from(v))
        .ok_or_else(|| content_err("font-size must be a positive multiple of .5pt"))?;
    Ok(docx_model::format_half_points(
        cur.as_deref().unwrap_or_default(),
        cur.is_some(),
        docx_model::is_strict(c),
        h,
    ))
}

/// runProperties gives run r (placed, held by h) the run properties of f:
/// a w:rPr where the schema puts it, and each property in it through
/// EnsureIn, so the children stand in the schema's declaration order.
/// The default formatting writes no w:rPr.
pub(crate) fn run_properties(
    h: &ooxml_edit::Handle,
    r: Node,
    f: &Fmt,
) -> std::result::Result<(), gostd::Error> {
    let props = run_properties_of(f);
    if props.is_empty() {
        return Ok(());
    }
    let rpr = h.ensure_in(r, &w("rPr"))?;
    for p in props {
        let c = h.ensure_in(rpr, &w(p.local))?;
        for (name, mut v) in p.attrs {
            if p.local == "sz" {
                v = font_size(c, f.font_size.v)?;
            }
            if docx_model::attr(c, name).is_some_and(|cur| cur == v) {
                continue;
            }
            h.set_node_attr(c, &wq(c, name), &v)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use docx_html::Opt;

    /// The properties of f as "local name=value ...".
    fn shown(f: &Fmt) -> Vec<String> {
        run_properties_of(f)
            .iter()
            .map(|p| {
                p.attrs
                    .iter()
                    .fold(p.local.to_string(), |s, (n, v)| format!("{s} {n}={v}"))
            })
            .collect()
    }

    #[test]
    fn a_reset_is_written_only_for_a_property_that_is_off() {
        let f = Fmt {
            bold: true,
            resets: 1 | 2 | 4 | 16,
            ..Default::default()
        };
        assert_eq!(
            shown(&f),
            ["b", "i val=0", "u val=none", "vertAlign val=baseline"]
        );
        assert!(shown(&Fmt::default()).is_empty());
    }

    #[test]
    fn colour_size_and_font() {
        let f = Fmt {
            color: Opt {
                v: 0xff00,
                ok: true,
            },
            font_size: Opt { v: 240, ok: true },
            font_family: Opt {
                v: "Arial".into(),
                ok: true,
            },
            ..Default::default()
        };
        assert_eq!(
            shown(&f),
            [
                "color val=00FF00",
                "sz val=24",
                "rFonts ascii=Arial hAnsi=Arial"
            ]
        );
    }
}
