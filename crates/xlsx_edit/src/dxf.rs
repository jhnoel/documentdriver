use crate::*;
use gostd::{Result, strings};
use std::rc::Rc;

gostd::sentinel! {
    /// errDxfField is DxfXML's error for a CellFormat field a dxf does not
    /// take.
    pub(crate) fn err_dxf_field = "edit: a differential format takes bold, italic, underline, color, fill, border and border_color only"
}

/// DxfXML returns f as the <dxf> element Excel writes for a conditional
/// format, unprefixed, children in CT_Dxf order (font, fill, border):
///   - font: <b/> or <b val="0"/>, <i/> or <i val="0"/>, <u/> or
///     <u val="none"/>, <color rgb="FFRRGGBB"/>, in CT_Font order
///     (apache-poi 56274.xlsx, written by Excel: <font><b/><i val="0"/></font>;
///     open-xml-sdk missingcalcchainpart.xlsx: <u val="none"/>);
///   - fill: <fill><patternFill><bgColor rgb="FFRRGGBB"/></patternFill></fill>,
///     the bgColor a dxf's solid fill takes (apache-poi
///     NewStyleConditionalFormattings.xlsx, Excel's "Light red fill with
///     dark red text": <font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill>);
///   - border: left, right, top and bottom of style Border, each with
///     <color rgb="FFRRGGBB"/> (BorderColor) or <color auto="1"/>
///     (openpyxl conditional-formatting.xlsx, saved by Excel; apache-poi
///     StructuredRefs-lots-with-lookups.xlsx for the automatic colour).
///
/// Colours are written upper case. A field a dxf does not take
/// (NumberFormat, Align, Valign, Wrap), a colour that is not RRGGBB, a
/// border style the schema does not list or "none", border_color
/// without border, and an f that sets nothing are errors.
pub fn dxf_xml(f: &CellFormat) -> Result<String> {
    if f.number_format.is_some() || f.align.is_some() || f.valign.is_some() || f.wrap.is_some() {
        return Err(err_dxf_field());
    }
    for c in [&f.color, &f.fill, &f.border_color].into_iter().flatten() {
        if c.len() != 6 || ooxml_schema::check_attr("x:CT_Color", "rgb", &format!("FF{c}")).is_err()
        {
            gostd::bail!("edit: a colour must be six hex digits, RRGGBB");
        }
    }
    if let Some(b) = &f.border
        && (b == "none" || !ooxml_schema::enum_("x:ST_BorderStyle").contains(&b.as_str()))
    {
        gostd::bail!("edit: a differential format's border must be a line style other than none");
    }
    if f.border_color.is_some() && f.border.is_none() {
        gostd::bail!("edit: border_color comes with border");
    }
    let font = f.bold.is_some() || f.italic.is_some() || f.underline.is_some() || f.color.is_some();
    if !font && f.fill.is_none() && f.border.is_none() {
        gostd::bail!("edit: a differential format sets nothing");
    }
    let rgb = |c: &str| format!("FF{}", strings::to_upper(c));
    let mut w = ooxml_splice::Writer::default();
    w.start("dxf");
    if font {
        w.start("font");
        for (name, v, off) in [
            ("b", f.bold, "0"),
            ("i", f.italic, "0"),
            ("u", f.underline, "none"),
        ] {
            let Some(on) = v else {
                continue;
            };
            w.start(name);
            if !on {
                w.attr("val", off);
            }
            w.end();
        }
        if let Some(c) = &f.color {
            w.start("color");
            w.attr("rgb", &rgb(c));
            w.end();
        }
        w.end();
    }
    if let Some(c) = &f.fill {
        w.start("fill");
        w.start("patternFill");
        w.start("bgColor");
        w.attr("rgb", &rgb(c));
        w.end();
        w.end();
        w.end();
    }
    if let Some(style) = &f.border {
        w.start("border");
        for side in EDGE_NAMES {
            w.start(side);
            w.attr("style", style);
            w.start("color");
            match &f.border_color {
                Some(c) => w.attr("rgb", &rgb(c)),
                None => w.attr("auto", "1"),
            }
            w.end();
            w.end();
        }
        w.end();
    }
    w.end();
    w.string()
}

/// PlanDxf returns the dxfId of dxf in t: an existing entry whose bytes
/// are dxf's (the first), else len(t.Dxfs), the entry to append (add
/// true).
pub fn plan_dxf(t: &StyleTable, dxf: &str) -> (i64, bool) {
    match t.dxfs.iter().position(|x| x == dxf) {
        Some(i) => (i as i64, false),
        None => (t.dxfs.len() as i64, true),
    }
}

impl Styles {
    /// Dxf returns the bytes of dxfs entry i, false when there is none.
    pub fn dxf(&self, i: i64) -> Option<String> {
        self.table().dxfs.get(usize::try_from(i).ok()?).cloned()
    }
}

gostd::sentinel! {
    /// ErrDxfsOther is WithDxf's error on a styles part whose dxfs list
    /// holds an mc:AlternateContent whose branches differ in entries
    /// (cellfmt.Lists.DxfsAmbiguous), for a format it would append: the id
    /// the new entry would take is not derived.
    pub fn err_dxfs_other = "the styles part's dxfs list holds an mc:AlternateContent whose branches differ in entries; the tool does not add a conditional format's format to it"
}

impl Styles {
    /// WithDxf returns the dxfId of the differential format f (DxfXML):
    /// an existing entry with the same bytes, else one appended to dxfs
    /// (created where CT_Stylesheet puts it, count kept right). A bad f is
    /// an error that changes nothing; so are ErrDxfsOther (an entry would be
    /// appended past an mc:AlternateContent whose branches differ) and
    /// *DxfTaken (a reference the workbook already holds names the index the
    /// entry would take, ruling C13: dxfNamedAt).
    pub fn with_dxf(&self, f: &CellFormat) -> Result<i64> {
        let x = dxf_xml(f)?;
        let (id, add) = plan_dxf(&self.table(), &x);
        if !add {
            return Ok(id);
        }
        if self.table().dxfs_ambiguous {
            return Err(err_dxfs_other());
        }
        self.dxf_named_at(id)?;
        let h = self.open()?;
        self.record_dxfs(&h);
        self.append_member(&h, "dxfs", "x:CT_Dxfs", "dxf", &x)?;
        Rc::make_mut(&mut *self.table.borrow_mut()).dxfs.push(x);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_dxf_excel_writes() {
        let edge = |n: &str| format!(r#"<{n} style="thin"><color auto="1"/></{n}>"#);
        let edges: String = EDGE_NAMES.iter().map(|n| edge(n)).collect();
        let none = CellFormat::default;
        for (f, want) in [
            (
                CellFormat {
                    color: Some("9c0006".into()),
                    fill: Some("FFC7CE".into()),
                    ..none()
                },
                r#"<dxf><font><color rgb="FF9C0006"/></font><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf>"#,
            ),
            (
                CellFormat {
                    bold: Some(true),
                    italic: Some(false),
                    ..none()
                },
                r#"<dxf><font><b/><i val="0"/></font></dxf>"#,
            ),
            (
                CellFormat {
                    underline: Some(true),
                    bold: Some(false),
                    ..none()
                },
                r#"<dxf><font><b val="0"/><u/></font></dxf>"#,
            ),
            (
                CellFormat {
                    underline: Some(false),
                    ..none()
                },
                r#"<dxf><font><u val="none"/></font></dxf>"#,
            ),
            (
                CellFormat {
                    border: Some("thin".into()),
                    ..none()
                },
                &format!("<dxf><border>{edges}</border></dxf>"),
            ),
        ] {
            assert_eq!(dxf_xml(&f).unwrap(), want);
        }
        for bad in [
            none(),
            CellFormat {
                number_format: Some("0".into()),
                ..none()
            },
            CellFormat {
                wrap: Some(true),
                ..none()
            },
            CellFormat {
                color: Some("red".into()),
                ..none()
            },
            CellFormat {
                fill: Some("12345".into()),
                ..none()
            },
            CellFormat {
                border: Some("none".into()),
                ..none()
            },
            CellFormat {
                border: Some("solid".into()),
                ..none()
            },
            CellFormat {
                bold: Some(true),
                border_color: Some("000000".into()),
                ..none()
            },
        ] {
            assert!(dxf_xml(&bad).is_err(), "{bad:?}");
        }
    }

    /// What dxf_xml writes, of_dxf shows as it was given (colours in upper
    /// case), with no reason.
    #[test]
    fn reads_back() {
        let flags = [None, Some(true), Some(false)];
        let colors = [None, Some("000000".to_string()), Some("9c0006".to_string())];
        let borders = [
            None,
            Some("thin".to_string()),
            Some("mediumDashDotDot".to_string()),
        ];
        let up = |c: &Option<String>| c.as_ref().map(|c| c.to_uppercase());
        // Every combination, as the digits of n in base 3.
        for n in 1..3usize.pow(7) {
            let digit = |i: u32| n / 3usize.pow(i) % 3;
            let border = borders[digit(5)].clone();
            let f = CellFormat {
                bold: flags[digit(0)],
                italic: flags[digit(1)],
                underline: flags[digit(2)],
                color: colors[digit(3)].clone(),
                fill: colors[digit(4)].clone(),
                border_color: border.as_ref().and(colors[digit(6)].clone()),
                border,
                ..Default::default()
            };
            let Ok(x) = dxf_xml(&f) else {
                continue; // nothing set
            };
            let (got, why) = xlsx_cellfmt::of_dxf(&x);
            let want = xlsx_cellfmt::Format {
                bold: f.bold,
                italic: f.italic,
                underline: f.underline,
                color: up(&f.color),
                fill: up(&f.fill),
                border: f.border.clone(),
                border_color: up(&f.border_color),
                ..Default::default()
            };
            assert_eq!(got, want, "{x}");
            assert!(why.is_empty(), "{x}: {why:?}");
        }
    }

    #[test]
    fn reuses_an_entry_with_the_same_bytes() {
        let dxf = |x: &str| format!("<dxf><font><{x}/></font></dxf>");
        let t = StyleTable {
            dxfs: vec![dxf("b"), dxf("i")],
            ..Default::default()
        };
        assert_eq!(plan_dxf(&t, &dxf("i")), (1, false));
        assert_eq!(plan_dxf(&t, &dxf("u")), (2, true));
    }
}
