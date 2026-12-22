use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;

/// runProps is a run's w:rPr cascade as typed values: what the style
/// chains and direct properties set, the last setter winning, before it is
/// resolved to the formatting the projection renders (fmtState). It holds
/// what collectRunCSS writes as CSS for the style catalog.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RunProps {
    /// a palette name, "" for unset
    pub(crate) highlight: String,
    pub(crate) weight_set: bool,
    pub(crate) weight_normal: bool,
    pub(crate) style_set: bool,
    pub(crate) style_normal: bool,
    pub(crate) deco_set: bool,
    pub(crate) underline: bool,
    pub(crate) strike: bool,
    pub(crate) vert_set: bool,
    pub(crate) vert: VertAlign,
    pub(crate) color_set: bool,
    /// six hex digits
    pub(crate) color: String,
    pub(crate) size_set: bool,
    /// twips (model.HpsMeasure)
    pub(crate) size: u32,
    pub(crate) font_set: bool,
    /// as written, valid by parseFontFamily
    pub(crate) font: String,
}

/// collectRunProps adds the properties of the w:rPr p to r, as
/// collectRunCSS does to its CSS map. A property whose value read cannot
/// show (model.BadRunValue) is left out, so r keeps what it inherits.
pub(crate) fn collect_run_props(p: Node, r: &mut RunProps) {
    for n in p.children_seq() {
        if !docx_model::is_element(n) || !docx_model::bad_run_value(n).is_empty() {
            continue;
        }
        let name = n.local();
        let val = docx_model::attr_or(n, "val");
        let val = &*val;
        match name {
            "highlight" => {
                if is_highlight(val) {
                    r.highlight = val.to_string();
                }
            }
            "b" => (r.weight_set, r.weight_normal) = (true, OFF_VALUES.contains_key(val)),
            "i" => (r.style_set, r.style_normal) = (true, OFF_VALUES.contains_key(val)),
            "u" | "strike" => {
                let on = !matches!(val, "0" | "none" | "false" | "off");
                r.deco_set = true;
                if name == "u" {
                    r.underline = on;
                } else {
                    r.strike = on;
                }
            }
            "vertAlign" => {
                r.vert_set = true;
                r.vert = match val {
                    "superscript" => VertAlign::Superscript,
                    "subscript" => VertAlign::Subscript,
                    _ => VertAlign::Baseline,
                };
            }
            "color" => {
                if val.len() == 6 && all_hex(val) {
                    r.color_set = true;
                    r.color = val.to_string();
                }
            }
            "sz" => {
                if let Some(v) = size_twips(val) {
                    (r.size_set, r.size) = (true, v);
                }
            }
            "rFonts" => {
                if let Some(v) = docx_model::run_font(n) {
                    r.font_set = true;
                    r.font = v.into_owned();
                }
            }
            _ => {}
        }
    }
}

impl RunProps {
    /// clearSetBy unsets in r every property c sets.
    pub(crate) fn clear_set_by(&mut self, c: &RunProps) {
        if !c.highlight.is_empty() {
            self.highlight.clear();
        }
        if c.weight_set {
            (self.weight_set, self.weight_normal) = (false, false);
        }
        if c.style_set {
            (self.style_set, self.style_normal) = (false, false);
        }
        if c.deco_set {
            (self.deco_set, self.underline, self.strike) = (false, false, false);
        }
        if c.vert_set {
            (self.vert_set, self.vert) = (false, VertAlign::Baseline);
        }
        if c.color_set {
            self.color_set = false;
            self.color.clear();
        }
        if c.size_set {
            (self.size_set, self.size) = (false, 0);
        }
        if c.font_set {
            self.font_set = false;
            self.font.clear();
        }
    }
}

/// cssValue is what declarations makes of a declaration's value v: the
/// trimmed value, or None when it is not kept ("unset" is dropped) or is
/// unsafe, which fails the whole declaration list.
pub(crate) fn css_value(v: &str) -> Option<&str> {
    let v = rust_trim(v);
    let unsafe_ = v.is_empty()
        || v.contains(|r| is_control(r) || matches!(r, '<' | '>' | '{' | '}' | '!'))
        || ascii::lower(v).contains("url(");
    (!unsafe_ && !gostd::strings::equal_fold(v, "unset")).then_some(v)
}

impl RunProps {
    /// format resolves the cascade to the formatting the projection renders.
    /// Every value in r is one the projection can show (collectRunProps
    /// leaves the others out), so each property is carried on its own.
    pub(crate) fn format(&self) -> FmtState {
        let mut f = FmtState { highlight: self.highlight.clone(), ..FmtState::default() };
        if self.weight_set {
            f.resets |= RESET_BOLD;
            f.bold = !self.weight_normal;
        }
        if self.style_set {
            f.resets |= RESET_ITALIC;
            f.italic = !self.style_normal;
        }
        if self.deco_set {
            f.resets |= RESET_UNDERLINE | RESET_STRIKE;
            (f.underline, f.strike) = (self.underline, self.strike);
        }
        if self.vert_set {
            f.resets |= RESET_BASELINE;
            f.vert = self.vert;
        }
        if self.color_set {
            if let Ok(v) = u32::from_str_radix(&self.color, 16) {
                (f.color, f.has_color) = (v, true);
            }
        }
        if self.size_set {
            (f.size, f.has_size) = (self.size, true);
        }
        if self.font_set {
            if let Some(font) = css_value(&self.font).and_then(parse_font_family) {
                f.font = font;
                f.has_font = true;
            }
        }
        f
    }
}

/// hasInlineCSS reports whether inlineCSS(f) is not empty.
pub(crate) fn has_inline_css(f: &FmtState) -> bool {
    let set = |bits| f.resets & bits != 0;
    set(RESET_BOLD) && !f.bold
        || set(RESET_ITALIC) && !f.italic
        || set(RESET_UNDERLINE | RESET_STRIKE) && !f.underline && !f.strike
        || set(RESET_BASELINE) && f.vert == VertAlign::Baseline
        || !f.highlight.is_empty()
        || f.has_color
        || f.has_size
        || f.has_font
}

/// inheritFmt is the run formatting a paragraph carries for its bare text:
/// the inheritable properties (color, font family, size, style and
/// weight) of its runs' inline CSS, typed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct InheritFmt {
    pub(crate) weight_normal: bool,
    pub(crate) style_normal: bool,
    pub(crate) has_color: bool,
    pub(crate) has_size: bool,
    pub(crate) has_font: bool,
    pub(crate) color: u32,
    pub(crate) size: u32,
    /// as declarations reads it back
    pub(crate) font: String,
}

/// inheritable is the inheritable part of the inline CSS of a run with
/// formatting f, without color when the paragraph has a hyperlink: what
/// parsing inlineCSS(f) with declarations and keeping those properties
/// gives.
pub(crate) fn inheritable(f: &FmtState, has_link: bool) -> InheritFmt {
    let font = if f.has_font { css_value(&f.font) } else { None };
    InheritFmt {
        weight_normal: f.resets & RESET_BOLD != 0 && !f.bold,
        style_normal: f.resets & RESET_ITALIC != 0 && !f.italic,
        has_color: f.has_color && !has_link,
        has_size: f.has_size,
        has_font: font.is_some(),
        color: f.color,
        size: f.size,
        font: font.unwrap_or_default().to_string(),
    }
}

impl Styles {
    /// hoistable is what a run with formatting f offers its paragraph to
    /// carry (inheritable), less every property its character style sets:
    /// the style's span sits inside the paragraph and its CSS overrides the
    /// paragraph's, so a direct value that differs from the style's must stay
    /// on the span, where it applies over the style.
    pub(crate) fn hoistable(&self, f: &FmtState, has_link: bool) -> InheritFmt {
        let mut in_ = inheritable(f, has_link);
        if f.character_style.is_empty() {
            return in_;
        }
        let c = self.character_props(&f.character_style);
        in_.weight_normal &= !c.weight_set;
        in_.style_normal &= !c.style_set;
        in_.has_color &= !c.color_set;
        in_.has_size &= !c.size_set;
        in_.has_font &= !c.font_set;
        in_
    }
}

impl InheritFmt {
    /// intersect keeps the properties in and o share with equal values.
    pub(crate) fn intersect(&mut self, o: &InheritFmt) {
        self.weight_normal &= o.weight_normal;
        self.style_normal &= o.style_normal;
        self.has_color = self.has_color && o.has_color && self.color == o.color;
        self.has_size = self.has_size && o.has_size && self.size == o.size;
        self.has_font = self.has_font && o.has_font && self.font == o.font;
    }

    /// keepDistinct restricts paragraph-level sharing to values that survive
    /// subtraction of the named style. Explicit coincident values stay on runs.
    pub(crate) fn keep_distinct(&mut self, base: &BTreeMap<String, String>) {
        let is = |key: &str, v: &str| base.get(key).is_some_and(|b| b == v);
        if self.has_color && is("color", &format!("#{}", hex6(self.color))) {
            self.has_color = false;
        }
        if self.has_font && is("font-family", &self.font) {
            self.has_font = false;
        }
        if self.has_size && is("font-size", &size_css(self.size)) {
            self.has_size = false;
        }
        if is("font-style", "normal") {
            self.style_normal = false;
        }
        if is("font-weight", "normal") {
            self.weight_normal = false;
        }
    }

    /// declare writes the properties into the declaration map m.
    pub(crate) fn declare(&self, m: &mut BTreeMap<String, String>) {
        if self.has_color {
            m.insert("color".into(), format!("#{}", hex6(self.color)));
        }
        if self.has_font {
            m.insert("font-family".into(), self.font.clone());
        }
        if self.has_size {
            m.insert("font-size".into(), size_css(self.size));
        }
        if self.style_normal {
            m.insert("font-style".into(), "normal".into());
        }
        if self.weight_normal {
            m.insert("font-weight".into(), "normal".into());
        }
    }
}
