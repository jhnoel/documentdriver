use crate::*;
use gostd::strconv::format_float;
use std::io::Write;

/// svgWriter writes a scene as SVG, remembering the first write error.
struct SvgWriter<'a> {
    w: &'a mut dyn Write,
    err: Option<std::io::Error>,
}

impl SvgWriter<'_> {
    /// str writes s.
    fn str(&mut self, s: &str) {
        if self.err.is_none() {
            self.err = self.w.write_all(s.as_bytes()).err();
        }
    }

    /// attr writes name="value" with the value escaped by
    /// xmlscan.EscapeAttr (tab, newline and carriage return as character
    /// references, so attribute-value normalisation keeps them, as pptx
    /// read --format svg writes them).
    fn attr(&mut self, name: &str, value: &str) {
        self.str(" ");
        self.str(name);
        self.str("=\"");
        self.str(&ooxml_xmlscan::escape_attr(value, b'"'));
        self.str("\"");
    }
}

/// num formats a coordinate: at most three decimals, no trailing zeros.
fn num(f: f64) -> String {
    if f > -0.0005 && f < 0.0005 {
        return "0".to_string();
    }
    trim_num(format_float(f, 'f', 3, 64))
}

/// trimNum drops trailing zeros and a trailing point.
fn trim_num(mut s: String) -> String {
    if s.contains('.') {
        s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
    }
    if s == "-0" { "0".to_string() } else { s }
}

/// PathData returns p as SVG path data.
pub fn path_data(p: &Path) -> String {
    let xy = |b: &mut String, pt: &geom::Pt| {
        b.push_str(&num(pt.x));
        b.push(' ');
        b.push_str(&num(pt.y));
    };
    let mut b = String::with_capacity(16 * p.0.len());
    for (i, s) in p.0.iter().enumerate() {
        if i > 0 {
            b.push(' ');
        }
        match s.op {
            b'M' | b'L' => {
                b.push(s.op as char);
                xy(&mut b, &s.p[0]);
            }
            b'C' => {
                b.push('C');
                for (i, pt) in s.p.iter().enumerate() {
                    if i > 0 {
                        b.push(' ');
                    }
                    xy(&mut b, pt);
                }
            }
            b'Z' => b.push('Z'),
            _ => {}
        }
    }
    b
}

/// num6 formats a factor: at most six decimals, no trailing zeros.
fn num6(v: f64) -> String {
    trim_num(format_float(v, 'f', 6, 64))
}

/// matrix returns an SVG transform for m, "" for the identity.
fn matrix(m: geom::Affine) -> String {
    if m == geom::identity() {
        return String::new();
    }
    format!(
        "matrix({})",
        [m.a, m.b, m.c, m.d, m.e, m.f].map(num6).join(" ")
    )
}

/// WriteSVG writes the scene as a self-contained SVG document in
/// points: width, height and viewBox are the page size, a rectangle
/// paints the background, and each group is a g with its id and data
/// attributes. Only fills, solid strokes, text and embedded images
/// appear (see Scene).
pub fn write_svg(out: &mut dyn Write, s: &Scene) -> gostd::Result<()> {
    let mut w = SvgWriter { w: out, err: None };
    w.str(r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" version="1.1""#);
    w.attr("width", &num(s.w));
    w.attr("height", &num(s.h));
    w.attr("viewBox", &format!("0 0 {} {}", num(s.w), num(s.h)));
    w.attrs(&s.attrs);
    w.str(">\n");
    if !s.background.is_empty() {
        w.str("  <rect");
        w.attr("width", &num(s.w));
        w.attr("height", &num(s.h));
        w.attr("fill", &s.background);
        w.str("/>\n");
    }
    for g in &s.groups {
        w.str("  <g");
        if !g.id.is_empty() {
            w.attr("id", &g.id);
        }
        w.attrs(&g.attrs);
        w.str(">\n");
        for it in &g.items {
            w.item(it);
        }
        w.str("  </g>\n");
    }
    w.str("</svg>\n");
    match w.err {
        Some(e) => Err(e.into()),
        None => Ok(()),
    }
}

impl SvgWriter<'_> {
    /// attrs writes data attributes.
    fn attrs(&mut self, attrs: &[[String; 2]]) {
        for [name, value] in attrs {
            self.attr(name, value);
        }
    }

    /// item writes one item's element.
    fn item(&mut self, it: &Item) {
        match it.kind {
            FILL_ITEM | STROKE_ITEM => {
                if it.path.0.is_empty() {
                    return;
                }
                self.str("    <path");
                self.attrs(&it.attrs);
                self.attr("d", &path_data(&it.path));
                let clear = it.opacity > 0.0 && it.opacity < 1.0;
                if it.kind == FILL_ITEM {
                    self.attr("fill", &it.color);
                    if clear {
                        self.attr("fill-opacity", &num(it.opacity));
                    }
                    self.attr("stroke", "none");
                } else {
                    self.attr("fill", "none");
                    self.attr("stroke", &it.color);
                    self.attr("stroke-width", &num(it.width));
                    self.attr("stroke-linecap", "butt");
                    self.attr("stroke-linejoin", "round");
                    if clear {
                        self.attr("stroke-opacity", &num(it.opacity));
                    }
                }
                self.str("/>\n");
            }
            TEXT_ITEM => self.text(it),
            IMAGE_ITEM => self.image(it),
            _ => {}
        }
    }

    /// text writes a text line as a text element of tspans.
    fn text(&mut self, it: &Item) {
        let Some(t) = it.text.as_ref().filter(|t| !t.spans.is_empty()) else {
            return;
        };
        self.str("    <text");
        self.attrs(&it.attrs);
        // One span: the viewer anchors it, with its own font metrics. Several
        // spans: each starts at an x from the width tables, because some
        // rasterisers (MuPDF) anchor every tspan of a line on its own.
        let starts = span_starts(t);
        let several = t.spans.len() > 1;
        let (x, anchor) = if several {
            (starts[0], "start")
        } else {
            (t.x, t.anchor.as_str())
        };
        self.attr("x", &num(x));
        self.attr("y", &num(t.y));
        if !anchor.is_empty() && anchor != "start" {
            self.attr("text-anchor", anchor);
        }
        let m = matrix(t.frame);
        if !m.is_empty() {
            self.attr("transform", &m);
        }
        self.attr("xml:space", "preserve");
        self.str(">");
        for (sp, &start) in t.spans.iter().zip(&starts) {
            self.str("<tspan");
            if several {
                self.attr("x", &num(start));
            }
            self.attr("font-family", &sp.family);
            self.attr("font-size", &num(sp.size));
            if sp.bold {
                self.attr("font-weight", "bold");
            }
            if sp.italic {
                self.attr("font-style", "italic");
            }
            self.attr("fill", &sp.color);
            self.str(">");
            self.str(&ooxml_xmlscan::escape_text(&svg_text(&sp.text)));
            self.str("</tspan>");
        }
        self.str("</text>\n");
    }
}

/// svgText drops the characters XML 1.0 cannot hold (controls other
/// than tab, newline and carriage return, surrogates, U+FFFE and
/// U+FFFF) and turns tabs and line ends into spaces.
pub(crate) fn svg_text(s: &str) -> String {
    s.chars()
        .filter_map(|r| match r {
            '\t' | '\n' | '\r' => Some(' '),
            r => ooxml_xmlscan::is_xml_char(r).then_some(r),
        })
        .collect()
}

impl SvgWriter<'_> {
    /// image writes an image as an embedded data URI, cropped by a nested
    /// svg viewport.
    fn image(&mut self, it: &Item) {
        let Some(im) = &it.image else { return };
        self.str("    <g");
        self.attrs(&it.attrs);
        let m = matrix(im.frame);
        if !m.is_empty() {
            self.attr("transform", &m);
        }
        self.str(">");
        let crop = im.shown();
        let cropped = crop != [0.0, 0.0, 1.0, 1.0];
        if cropped {
            self.str(r#"<svg x="0" y="0" width="1" height="1" preserveAspectRatio="none" overflow="hidden""#);
            self.attr("viewBox", &crop.map(num6).join(" "));
            self.str(">");
        }
        self.str(r#"<image x="0" y="0" width="1" height="1" preserveAspectRatio="none""#);
        let data = gostd::base64::STD_ENCODING.encode_to_string(&im.data[..]);
        self.attr("xlink:href", &format!("data:{};base64,{data}", im.type_));
        self.str("/>");
        if cropped {
            self.str("</svg>");
        }
        self.str("</g>\n");
    }
}

/// spanStarts returns where each span of a line starts, from the width
/// tables and the line's anchor.
pub(crate) fn span_starts(t: &TextLine) -> Vec<f64> {
    let ws: Vec<f64> = t
        .spans
        .iter()
        .map(|sp| text_width(&sp.family, sp.bold, sp.italic, sp.size, &sp.text))
        .collect();
    let mut width = 0.0;
    for w in &ws {
        width += w;
    }
    let mut x = match t.anchor.as_str() {
        "middle" => t.x - width / 2.0,
        "end" => t.x - width,
        _ => t.x,
    };
    let mut out = Vec::with_capacity(ws.len());
    for w in ws {
        out.push(x);
        x += w;
    }
    out
}
