use crate::*;

/// The reasons OfDxf gives for what a differential format (a dxfs/dxf
/// entry, which conditional formats name by dxfId) holds that its
/// fields do not show.
pub const REASON_DXF_FONT: &str = "a conditional format's font property other than bold, italic, underline and colour (a size, a name, a strikethrough) is not shown";

pub const REASON_DXF_NUM_FMT: &str = "a conditional format's number format is not shown";

pub const REASON_DXF_OTHER: &str = "a conditional format's alignment or protection is not shown";

pub const REASON_DXF_FILL: &str = "a conditional format's fill other than one solid colour (bgColor, as Excel stores it) is not shown";

/// OfDxf returns differential format dxf (one <dxf> element's bytes) in
/// range.format's fields and the reasons for what it holds that they do
/// not show, in a fixed order without repeats. A dxf sets only what it
/// names, so a false is shown too:
///   - bold, italic: the font's <b>, <i>: true when val is absent, "1" or
///     "true", false otherwise (Excel's <b val="0"/>);
///   - underline: <u> single (val absent) true, none false;
///   - color: the font's rgb="FFRRGGBB" colour as RRGGBB;
///   - fill: a patternFill whose patternType is absent or solid, its
///     bgColor rgb="FFRRGGBB" (a dxf's solid fill colour is its bgColor:
///     Excel writes <fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill>,
///     apache-poi NewStyleConditionalFormattings.xlsx), with no fgColor
///     or the automatic one (indexed 64);
///   - border, border_color: as Of reads a cell's border.
///
/// Never shown, each with a reason: a number format, an alignment or
/// protection, a font size, name or other property, a theme or indexed
/// colour, a pattern or gradient fill, unequal border edges.
pub fn of_dxf(dxf: &str) -> (Format, Vec<String>) {
    let mut f = Format::default();
    let mut why = Reasons::default();
    let Ok(kids) = parse(dxf).and_then(|e| e.children()) else {
        why.add(REASON_UNREADABLE);
        return (f, why.list);
    };
    for c in &kids {
        match c.local {
            "font" => dxf_font(c, &mut f, &mut why),
            "fill" => dxf_fill(c, &mut f, &mut why),
            "border" => border_fields(c, &mut f, &mut why),
            "numFmt" => why.add(REASON_DXF_NUM_FMT),
            "alignment" | "protection" => why.add(REASON_DXF_OTHER),
            "extLst" => {}
            _ => why.add(REASON_UNREADABLE),
        }
    }
    (f, why.list)
}

/// dxfFont sets bold, italic, underline and color from a dxf's <font>.
pub(crate) fn dxf_font(font: &Element, f: &mut Format, why: &mut Reasons) {
    let Ok(kids) = font.children() else {
        why.add(REASON_UNREADABLE);
        return;
    };
    for c in &kids {
        match c.local {
            "b" => f.bold = Some(on(c)),
            "i" => f.italic = Some(on(c)),
            "u" => match c.attr("val").as_deref() {
                None | Some("" | "single") => f.underline = Some(true),
                Some("none") => f.underline = Some(false),
                _ => why.add(REASON_UNDERLINE),
            },
            "color" => match opaque_rgb(c, Some(why)) {
                Some(rgb) => f.color = Some(rgb),
                None => why.add(REASON_THEME_COLOR), // an automatic colour too
            },
            _ => why.add(REASON_DXF_FONT),
        }
    }
}

/// dxfFill sets fill from a dxf's <fill>: a solid (or untyped)
/// patternFill's bgColor.
pub(crate) fn dxf_fill(fill: &Element, f: &mut Format, why: &mut Reasons) {
    let Ok(kids) = fill.children() else {
        why.add(REASON_UNREADABLE);
        return;
    };
    for c in &kids {
        if c.local != "patternFill" {
            why.add(REASON_PATTERN);
            continue;
        }
        match c.attr("patternType").as_deref() {
            None | Some("" | "solid") => {}
            Some("none") => {
                why.add(REASON_DXF_FILL);
                continue;
            }
            _ => {
                why.add(REASON_PATTERN);
                continue;
            }
        }
        let Ok(colours) = c.children() else {
            why.add(REASON_UNREADABLE);
            return;
        };
        let mut bg = None;
        for g in &colours {
            match g.local {
                "bgColor" => match opaque_rgb(g, Some(why)) {
                    Some(rgb) => bg = Some(rgb),
                    None => why.add(REASON_THEME_COLOR),
                },
                "fgColor" => {
                    if is_automatic(g) {
                        continue;
                    }
                    why.add(REASON_DXF_FILL);
                    return;
                }
                _ => {}
            }
        }
        if bg.is_none() {
            why.add(REASON_DXF_FILL);
            return;
        }
        f.fill = bg;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// dxfs as Excel and other writers store them (the corpus file each comes
    /// from is named), as read shows them, with the reasons for what they
    /// leave out.
    #[test]
    fn dxfs() {
        let cases: &[(&str, &str, &str, &[&str])] = &[
            (
                "Excel's light red fill with dark red text (apache-poi NewStyleConditionalFormattings.xlsx)",
                r#"<dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf>"#,
                r#"{"color":"9C0006","fill":"FFC7CE"}"#,
                &[],
            ),
            (
                "bold, not italic, thin automatic borders (apache-poi ConditionalFormattingSamples.xlsx, dxf 61)",
                r#"<dxf><font><b/><i val="0"/></font><fill><patternFill><bgColor rgb="FF00B0F0"/></patternFill></fill><border><left style="thin"><color auto="1"/></left><right style="thin"><color auto="1"/></right><top style="thin"><color auto="1"/></top><bottom style="thin"><color auto="1"/></bottom><vertical/><horizontal/></border></dxf>"#,
                r#"{"bold":true,"italic":false,"fill":"00B0F0","border":"thin"}"#,
                &[],
            ),
            (
                "a solid fill with the automatic pattern colour (open-xml-sdk missingcalcchainpart.xlsx)",
                r#"<dxf><font><u val="none"/></font><fill><patternFill patternType="solid"><fgColor indexed="64"/><bgColor rgb="FFE6E6E6"/></patternFill></fill></dxf>"#,
                r#"{"underline":false,"fill":"E6E6E6"}"#,
                &[],
            ),
            (
                "legacy font resets and a number format (apache-poi ConditionalFormattingSamples.xlsx, dxf 64)",
                r#"<dxf><font><condense val="0"/><extend val="0"/><color rgb="FF9C6500"/></font><numFmt numFmtId="177" formatCode="0"/></dxf>"#,
                r#"{"color":"9C6500"}"#,
                &[REASON_DXF_FONT, REASON_DXF_NUM_FMT],
            ),
            (
                "a pattern colour and a theme fill (apache-poi ConditionalFormattingSamples.xlsx, dxf 63)",
                r#"<dxf><fill><patternFill patternType="solid"><fgColor rgb="FF00B0F0"/><bgColor theme="4" tint="0.8"/></patternFill></fill></dxf>"#,
                "{}",
                &[REASON_DXF_FILL],
            ),
            (
                "a bottom border only (apache-poi StructuredRefs-lots-with-lookups.xlsx)",
                r#"<dxf><border><bottom style="thin"><color auto="1"/></bottom><vertical/><horizontal/></border></dxf>"#,
                "{}",
                &[REASON_BORDER_EDGES],
            ),
            (
                "a pattern fill",
                r#"<dxf><fill><patternFill patternType="darkVertical"><bgColor rgb="FFFFC7CE"/></patternFill></fill><alignment horizontal="center"/></dxf>"#,
                "{}",
                &[REASON_PATTERN, REASON_DXF_OTHER],
            ),
            ("not a dxf", r#"<dxf><font>"#, "{}", &[REASON_UNREADABLE]),
        ];
        for (name, dxf, want, why) in cases {
            let (f, got_why) = of_dxf(dxf);
            let json = String::from_utf8(gostd::json::marshal(&f).unwrap()).unwrap();
            assert_eq!(
                (json.as_str(), got_why),
                (*want, why.iter().map(|s| s.to_string()).collect()),
                "{name}"
            );
        }
    }
}
