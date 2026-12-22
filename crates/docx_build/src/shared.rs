use docx_html::{Fmt, Opt};
use docx_model::{attr, attr_or, child_w, is_w};
use ooxml_tree::Node;

/// DirectFormat is the formatting the HTML can carry that run properties
/// rpr set directly (the inverse of runPropertiesOf): character style, bold, italic,
/// underline, strike, vertical alignment, highlight, colour, size and the
/// ascii font. A property switched off explicitly (w:b w:val="0") is a
/// reset. Properties the HTML cannot carry are not part of it, nor is a
/// value read leaves out (model.BadRunValue).
pub fn direct_format(rpr: impl Into<Option<Node>>) -> Fmt {
    let mut f = Fmt::default();
    let Some(rpr) = rpr.into() else {
        return f;
    };
    // prop is rpr's child local, none when its value is one read leaves
    // out (model.BadRunValue): read and the direct format agree.
    let prop =
        |local: &str| child_w(rpr, local).filter(|&c| docx_model::bad_run_value(c).is_empty());
    if let Some(id) = child_w(rpr, "rStyle").and_then(|rs| attr(rs, "val")) {
        f.character_style = Opt {
            v: id.into(),
            ok: true,
        };
    }
    let mut resets = 0;
    let mut toggle = |local: &str, bit: u8, on: &mut bool| {
        if let Some(c) = prop(local) {
            match &*attr_or(c, "val") {
                "0" | "false" | "off" => resets |= bit,
                _ => *on = true,
            }
        }
    };
    toggle("b", 1, &mut f.bold);
    toggle("i", 2, &mut f.italic);
    toggle("strike", 8, &mut f.strike);
    f.resets = resets;
    if let Some(u) = prop("u") {
        match &*attr_or(u, "val") {
            "none" => f.resets |= 4,
            "single" | "" => f.underline = true,
            _ => {}
        }
    }
    if let Some(v) = prop("vertAlign") {
        match &*attr_or(v, "val") {
            "superscript" => {
                f.vert_align = Opt {
                    v: docx_html::SUPERSCRIPT,
                    ok: true,
                }
            }
            "subscript" => {
                f.vert_align = Opt {
                    v: docx_html::SUBSCRIPT,
                    ok: true,
                }
            }
            "baseline" => f.resets |= 16,
            _ => {}
        }
    }
    if let Some(h) = prop("highlight") {
        let v = attr_or(h, "val");
        if let Ok(c) = docx_html::parse_highlight_color(&v)
            && v != "none"
        {
            f.highlight = Opt { v: c, ok: true };
        }
    }
    if let Some(c) = prop("color") {
        let v = attr_or(c, "val");
        if v.len() == 6
            && let Ok(n) = gostd::strconv::parse_uint(&v, 16, 32)
        {
            f.color = Opt {
                v: n as u32,
                ok: true,
            };
        }
    }
    if let Some(n) = prop("sz").and_then(|s| docx_model::hps_measure(&attr_or(s, "val")))
        && n <= i64::from(u32::MAX)
    {
        f.font_size = Opt {
            v: n as u32,
            ok: true,
        };
    }
    // As read: w:ascii, else w:hAnsi, an empty name passed over as
    // naming no font.
    if let Some(v) = prop("rFonts").and_then(docx_model::run_font)
        && let Ok(ff) = docx_html::parse_font_family(&v)
    {
        f.font_family = Opt { v: ff, ok: true };
    }
    f
}

/// SharedFormat is the direct formatting every text run of paragraph p
/// shares (docxdriver's with_shared_run_format, from the runs' own
/// properties rather than through the projection): read shows it on the
/// paragraph and leaves the text bare, so bare text in a replacement
/// keeps it. Runs inside nested stories do not count; a paragraph without
/// text runs shares nothing.
pub fn shared_format(p: Node) -> Fmt {
    let mut common: Option<Fmt> = None;
    p.walk(&mut |n| {
        if n != p && is_w(n, "p") {
            return false;
        }
        if !is_w(n, "r") {
            return true;
        }
        if child_w(n, "t").is_none() {
            return false;
        }
        let f = direct_format(child_w(n, "rPr"));
        common = Some(match common.take() {
            None => f,
            Some(c) => intersect(&c, &f),
        });
        false
    });
    common.unwrap_or_default()
}

/// intersect returns the format common to both a and b.
pub(crate) fn intersect(a: &Fmt, b: &Fmt) -> Fmt {
    /// The value both have, or none.
    fn same<T: Clone + Default + PartialEq>(a: &Opt<T>, b: &Opt<T>) -> Opt<T> {
        if a == b { a.clone() } else { Opt::default() }
    }
    Fmt {
        character_style: same(&a.character_style, &b.character_style),
        resets: a.resets & b.resets,
        bold: a.bold && b.bold,
        italic: a.italic && b.italic,
        underline: a.underline && b.underline,
        strike: a.strike && b.strike,
        vert_align: same(&a.vert_align, &b.vert_align),
        highlight: same(&a.highlight, &b.highlight),
        color: same(&a.color, &b.color),
        font_size: same(&a.font_size, &b.font_size),
        font_family: same(&a.font_family, &b.font_family),
    }
}

/// WithBase gives every character atom the formatting of base where its
/// own leaves a property unset (docxdriver's with_shared_run_format: a
/// piece's own formatting, an explicit reset included, wins).
pub fn with_base(atoms: &[docx_html::Atom], base: &Fmt) -> Vec<docx_html::Atom> {
    /// Sets f to base's value when f has none.
    fn inherit<T: Clone>(f: &mut Opt<T>, base: &Opt<T>) {
        if !f.ok {
            *f = base.clone();
        }
    }
    let mut out = atoms.to_vec();
    if *base == Fmt::default() {
        return out;
    }
    for a in &mut out {
        if a.kind != docx_html::AtomKind::AtomChar {
            continue;
        }
        let f = &mut a.fmt;
        inherit(&mut f.character_style, &base.character_style);
        inherit(&mut f.color, &base.color);
        inherit(&mut f.font_size, &base.font_size);
        inherit(&mut f.font_family, &base.font_family);
        inherit(&mut f.highlight, &base.highlight);
        if f.resets & 16 == 0 {
            inherit(&mut f.vert_align, &base.vert_align);
        }
        for (bit, own, inherited) in [
            (1, &mut f.bold, base.bold),
            (2, &mut f.italic, base.italic),
            (4, &mut f.underline, base.underline),
            (8, &mut f.strike, base.strike),
        ] {
            if !*own && f.resets & bit == 0 {
                *own = inherited;
            }
        }
    }
    out
}
