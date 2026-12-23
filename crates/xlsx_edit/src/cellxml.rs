use gostd::bail;

/// ContentKind is the kind of content a new cell holds.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ContentKind {
    #[default]
    /// ContentEmpty is a style-only cell (<c r s/>).
    ContentEmpty = 0,
    /// ContentNumber is a number: <v> with no t (Num, finite).
    ContentNumber = 1,
    /// ContentString is text, written inline (decision 11): t="inlineStr"
    /// and <is><t>, never a shared string.
    ContentString = 2,
    /// ContentBool is t="b" and <v>1</v> or <v>0</v>.
    ContentBool = 3,
    /// ContentError is t="e" and the error literal in <v> (Text).
    ContentError = 4,
    /// ContentFormula is <f> with the stored formula (Formula) and no <v>
    /// and no t (E1): the tool never writes a value it computed.
    ContentFormula = 5,
}

/// Content is what a new cell holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    pub kind: ContentKind,
    /// Num is a ContentNumber's value.
    pub num: f64,
    /// Text is a ContentString's text (unescaped: the renderer applies the
    /// _xHHHH_ escapes) or a ContentError's literal.
    pub text: String,
    /// Bool is a ContentBool's value.
    pub bool: bool,
    /// Formula is a ContentFormula's stored text (formula.Store's output;
    /// no leading "=").
    pub formula: String,
}

/// RenderCell returns the <c> element for (row, col) with style s (0
/// writes no s) holding c, written with prefix (Sheet.Prefix: "" or
/// "x:"), for SetCell. It is pure.
///
/// Rules (chunk K2):
///   - r is always written (A1, no "$"); attributes in the order r, s, t.
///   - Numbers: <v> holds model.FormatNumber(Num) (the shortest
///     round-trip form); NaN and infinities are an error.
///   - Strings: t="inlineStr", <is><t>text</t></is>; xml:space="preserve"
///     on <t> when the text starts or ends with whitespace (space, tab,
///     newline) or holds a newline; C0 controls other than tab and
///     newline (carriage return included, as Excel writes it) and
///     U+FFFE, U+FFFF are written _xHHHH_ (upper-case hex), and a literal "_xHHHH_" in the text is
///     written with its underscore escaped (_x005F_xHHHH_), so that
///     sheet.UnescapeX gives the text back. Text longer than
///     model.MaxText UTF-16 units is an error.
///   - Booleans: t="b", <v>1</v> or <v>0</v>. Errors: t="e", <v>#N/A</v>
///     (Text must be one of Excel's error literals: an error otherwise).
///   - Formulas: <f>text</f> only: no <v>, no t (E1); Formula longer than
///     model.MaxFormula is an error.
///   - ContentEmpty: <c r s/>; with s 0 it is an error (no cell to write:
///     the caller deletes the cell instead).
///
/// Every byte comes from one splice.Writer, so the result is well formed
/// by construction; SetCell scans it again.
pub fn render_cell(
    prefix: &str,
    row: i64,
    col: i64,
    style: i64,
    c: &Content,
) -> gostd::Result<String> {
    if !(1..=xlsx_formula::MAX_ROWS).contains(&row)
        || !(1..=xlsx_formula::MAX_COLS).contains(&col)
        || style < 0
    {
        bail!("invalid cell coordinates or style");
    }
    let mut w = ooxml_splice::Writer::default();
    let name = |local: &str| format!("{prefix}{local}");
    w.start(&name("c"));
    w.attr("r", &xlsx_model::cell_key(row, col));
    if style != 0 {
        w.attr("s", &style.to_string());
    }
    match c.kind {
        ContentKind::ContentEmpty => {
            if style == 0 {
                bail!("empty cell has no style");
            }
        }
        ContentKind::ContentNumber => {
            if !c.num.is_finite() {
                bail!("cell number is not finite");
            }
            w.start(&name("v"));
            w.text(&xlsx_model::format_number(c.num));
            w.end();
        }
        ContentKind::ContentString => {
            if xlsx_model::text_len(&c.text, xlsx_model::MAX_TEXT) > xlsx_model::MAX_TEXT {
                bail!("invalid or overlong cell text");
            }
            w.attr("t", "inlineStr");
            w.start(&name("is"));
            w.start(&name("t"));
            let edge = [' ', '\t', '\n'];
            if c.text.contains('\n') || c.text.starts_with(edge) || c.text.ends_with(edge) {
                w.attr("xml:space", "preserve");
            }
            w.text(&xlsx_sml::escape_x(&c.text));
            w.end();
            w.end();
        }
        ContentKind::ContentBool => {
            w.attr("t", "b");
            w.start(&name("v"));
            w.text(if c.bool { "1" } else { "0" });
            w.end();
        }
        ContentKind::ContentError => {
            if !matches!(
                c.text.as_str(),
                "#NULL!"
                    | "#DIV/0!"
                    | "#VALUE!"
                    | "#REF!"
                    | "#NAME?"
                    | "#NUM!"
                    | "#N/A"
                    | "#GETTING_DATA"
            ) {
                bail!("invalid cell error {}", gostd::fmt::q(&c.text));
            }
            w.attr("t", "e");
            w.start(&name("v"));
            w.text(&c.text);
            w.end();
        }
        ContentKind::ContentFormula => {
            if xlsx_model::text_len(&c.formula, xlsx_model::MAX_FORMULA) > xlsx_model::MAX_FORMULA {
                bail!("formula is too long");
            }
            w.start(&name("f"));
            w.text(&c.formula);
            w.end();
        }
    }
    w.end();
    w.string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ContentKind::*;

    fn text(kind: ContentKind, text: &str) -> Content {
        Content {
            kind,
            text: text.to_string(),
            ..Default::default()
        }
    }

    fn number(num: f64) -> Content {
        Content {
            kind: ContentNumber,
            num,
            ..Default::default()
        }
    }

    fn formula(formula: &str) -> Content {
        Content {
            kind: ContentFormula,
            formula: formula.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn renders() {
        let yes = Content {
            kind: ContentBool,
            bool: true,
            ..Default::default()
        };
        for (prefix, row, col, style, c, want) in [
            ("", 2, 2, 0, number(1200.0), r#"<c r="B2"><v>1200</v></c>"#),
            (
                "",
                1,
                1,
                3,
                number(0.1),
                r#"<c r="A1" s="3"><v>0.1</v></c>"#,
            ),
            (
                "",
                1,
                1,
                0,
                text(ContentString, "a<b"),
                r#"<c r="A1" t="inlineStr"><is><t>a&lt;b</t></is></c>"#,
            ),
            (
                "",
                1,
                1,
                0,
                text(ContentString, ""),
                r#"<c r="A1" t="inlineStr"><is><t/></is></c>"#,
            ),
            (
                "",
                1,
                1,
                0,
                text(ContentString, " pad "),
                r#"<c r="A1" t="inlineStr"><is><t xml:space="preserve"> pad </t></is></c>"#,
            ),
            (
                "",
                1,
                1,
                0,
                text(ContentString, "a\nb"),
                "<c r=\"A1\" t=\"inlineStr\"><is><t xml:space=\"preserve\">a\nb</t></is></c>",
            ),
            (
                "",
                1,
                1,
                0,
                text(ContentString, "a\rb"),
                r#"<c r="A1" t="inlineStr"><is><t>a_x000D_b</t></is></c>"#,
            ),
            (
                "",
                1,
                1,
                0,
                text(ContentString, "a\x01b"),
                r#"<c r="A1" t="inlineStr"><is><t>a_x0001_b</t></is></c>"#,
            ),
            (
                "",
                1,
                1,
                0,
                text(ContentString, "_x0041_"),
                r#"<c r="A1" t="inlineStr"><is><t>_x005F_x0041_</t></is></c>"#,
            ),
            (
                "x:",
                1,
                1,
                0,
                yes,
                r#"<x:c r="A1" t="b"><x:v>1</x:v></x:c>"#,
            ),
            (
                "",
                1,
                1,
                0,
                text(ContentError, "#N/A"),
                r#"<c r="A1" t="e"><v>#N/A</v></c>"#,
            ),
            ("", 1, 1, 0, formula("B1+1"), r#"<c r="A1"><f>B1+1</f></c>"#),
            ("", 1, 1, 2, Content::default(), r#"<c r="A1" s="2"/>"#),
        ] {
            assert_eq!(render_cell(prefix, row, col, style, &c).unwrap(), want);
        }
    }

    #[test]
    fn limits() {
        assert!(render_cell("", 1, 1, 0, &text(ContentString, &"a".repeat(32767))).is_ok());
        assert!(render_cell("", 1, 1, 0, &formula(&("1+".repeat(4095) + "1"))).is_ok());
    }

    #[test]
    fn refuses() {
        for (row, col, style, c) in [
            (0, 1, 0, number(1.0)),
            (1, xlsx_formula::MAX_COLS + 1, 0, number(1.0)),
            (1, 1, -1, number(1.0)),
            (1, 1, 0, Content::default()),
            (1, 1, 0, number(f64::NAN)),
            (1, 1, 0, number(f64::INFINITY)),
            (1, 1, 0, text(ContentError, "#OOPS")),
            (1, 1, 0, text(ContentString, &"a".repeat(32768))),
            (1, 1, 0, text(ContentString, &"😀".repeat(32767 / 2 + 1))),
            (1, 1, 0, formula(&("1+".repeat(4096) + "1"))),
            (1, 1, 0, formula("\x01")),
        ] {
            assert!(
                render_cell("", row, col, style, &c).is_err(),
                "{row} {col} {style} {:?}",
                c.kind
            );
        }
    }
}
