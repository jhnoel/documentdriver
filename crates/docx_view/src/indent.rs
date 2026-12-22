use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;

/// indentSide is one of a w:ind's three indents (start margin, end
/// margin, first line) as read shows it: the CSS property, the twips
/// attributes that state it (the transitional name first, then the
/// strict one) and the character-unit attributes that override them.
pub(crate) struct IndentSide {
    pub(crate) css: &'static str,
    pub(crate) twips: [&'static str; 2],
    pub(crate) chars: &'static [usize],
}

/// indentSides are the w:ind indents read shows (ECMA-376 Part 1
/// §17.3.1.12): w:left and w:start name the same start margin, w:right
/// and w:end the same end margin; w:firstLine and w:hanging are the
/// first line's offset, w:hanging winning when both are given. A
/// nonzero character-unit attribute (w:leftChars or w:startChars,
/// w:rightChars or w:endChars, w:firstLineChars or w:hangingChars)
/// overrides the twips of its indent; zero leaves the twips in effect,
/// which is how Word cancels a style's character indent.
pub(crate) static INDENT_SIDES: [IndentSide; 3] = [
    IndentSide {
        css: "margin-left",
        twips: ["left", "start"],
        chars: &[0],
    },
    IndentSide {
        css: "margin-right",
        twips: ["right", "end"],
        chars: &[1],
    },
    IndentSide {
        css: "text-indent",
        twips: ["firstLine", "hanging"],
        chars: &[2, 3],
    },
];

/// indentCharsNames are the character-unit attributes a w:ind may hold:
/// each is resolved under its first name, and w:startChars and
/// w:endChars, the strict names of w:leftChars and w:rightChars, count
/// as them ("" for none).
pub(crate) static INDENT_CHARS_NAMES: [[&str; 2]; 4] = [
    ["leftChars", "startChars"],
    ["rightChars", "endChars"],
    ["firstLineChars", ""],
    ["hangingChars", ""],
];

/// indentState is the paragraph indent a cascade of property layers
/// (document defaults, the style chain, the paragraph's own) gives,
/// attribute by attribute: each indent's CSS value from the last layer
/// that states it in twips ("" when that layer's value cannot be read
/// faithfully: w:left and w:start both given and different), and each
/// character-unit attribute's value, in hundredths of a character, from
/// the last layer stating it (zero: the twips are in effect).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct IndentState {
    pub(crate) twips: [String; 3],
    pub(crate) chars: [i64; 4],
}

impl IndentState {
    /// add applies w:ind element ind, one layer of the cascade, to st.
    pub(crate) fn add(&mut self, ind: Option<Node>) {
        let Some(ind) = ind else { return };
        for (i, twips) in self.twips.iter_mut().enumerate() {
            if let Some(v) = indent_twips_css(ind, i) {
                *twips = v;
            }
        }
        for (chars, names) in self.chars.iter_mut().zip(&INDENT_CHARS_NAMES) {
            let given = names.iter().filter(|n| !n.is_empty());
            let mut given =
                given.filter_map(|n| docx_model::parse_i64(&docx_model::attr_or(ind, n)));
            if let Some(first) = given.next() {
                // The first nonzero value given, else zero.
                *chars = if first == 0 {
                    given.next().unwrap_or(0)
                } else {
                    first
                };
            }
        }
    }
}

/// indentTwipsCSS returns the CSS value w:ind element ind states in
/// twips for indentSides[i], and false when it states none. The first
/// line's offset is w:hanging (shown negative, a zero as -0pt) when
/// that is given, else w:firstLine; a margin is w:left or w:start,
/// "" when both are given and differ.
pub(crate) fn indent_twips_css(ind: Node, i: usize) -> Option<String> {
    let side = &INDENT_SIDES[i];
    let twips = |name: &str| docx_model::twips_measure(&docx_model::attr_or(ind, name));
    let points = |v: i64| format_float(v as f64 / 20.0) + "pt";
    if side.css == "text-indent" {
        if let Some(v) = twips("hanging").filter(|&v| v >= 0) {
            return Some(format!("-{}", points(v)));
        }
        return twips("firstLine").map(points);
    }
    match (twips(side.twips[0]), twips(side.twips[1])) {
        (Some(a), Some(b)) if a != b => Some(String::new()),
        (a, b) => a.or(b).map(points),
    }
}

impl IndentState {
    /// declare sets m's indent declarations from st: an indent whose
    /// character-unit form is in effect is left out (its length depends on
    /// the font's character width, which read does not derive), as is one
    /// no layer states in a form read can show.
    pub(crate) fn declare(&self, m: &mut BTreeMap<String, String>) {
        for (side, v) in INDENT_SIDES.iter().zip(&self.twips) {
            if self.chars_for(side) || v.is_empty() {
                m.remove(side.css);
            } else {
                m.insert(side.css.to_string(), v.clone());
            }
        }
    }

    /// charsFor reports whether a nonzero character-unit attribute of side
    /// is in effect in st.
    pub(crate) fn chars_for(&self, side: &IndentSide) -> bool {
        side.chars.iter().any(|&n| self.chars[n] != 0)
    }
}

/// indentCharsKeys are the keys of data-indent-chars, by indentSides
/// index: the start margin, the end margin and the first line.
pub(crate) static INDENT_CHARS_KEYS: [&str; 3] = ["left", "right", "first-line"];

impl IndentState {
    /// charsAttr is the value of the data-indent-chars attribute read shows
    /// on a paragraph whose indent state is st: each indent whose
    /// character-unit form is in effect, as "key:number" joined by ";" in
    /// indentSides order, the number the stored hundredths of a character
    /// divided by 100 ("left:2;first-line:-1.5"). The first line is
    /// w:hangingChars, shown negative, when that is nonzero, else
    /// w:firstLineChars, as w:hanging wins over w:firstLine. "" when no
    /// character unit is in effect.
    pub(crate) fn chars_attr(&self) -> String {
        let mut b = String::new();
        for (side, key) in INDENT_SIDES.iter().zip(INDENT_CHARS_KEYS) {
            if !self.chars_for(side) {
                continue;
            }
            let v = match side.chars.get(1).map(|&n| self.chars[n]) {
                Some(hanging) if hanging != 0 => hanging.wrapping_neg(),
                _ => self.chars[side.chars[0]],
            };
            if !b.is_empty() {
                b.push(';');
            }
            b.extend([key, ":", &hundredths(v)]);
        }
        b
    }
}

/// hundredths writes v hundredths as a decimal number, exactly: "2" for
/// 200, "1.5" for 150, "-0.05" for -5.
pub(crate) fn hundredths(v: i64) -> String {
    let sign = if v < 0 { "-" } else { "" };
    let u = v.unsigned_abs();
    let (whole, frac) = (u / 100, u % 100);
    match frac {
        0 => format!("{sign}{whole}"),
        _ if frac % 10 == 0 => format!("{sign}{whole}.{}", frac / 10),
        _ => format!("{sign}{whole}.{frac:02}"),
    }
}

impl Styles {
    /// paragraphCascade adds to m the paragraph CSS of the document
    /// defaults, then style id's w:basedOn chain (when has), then ppr (the
    /// paragraph's own properties, nil for none), the last setter winning;
    /// the indents resolve across the layers attribute by attribute
    /// (indentState). It returns the indent state.
    pub(crate) fn paragraph_cascade(
        &self,
        id: &str,
        has: bool,
        ppr: Option<Node>,
        m: &mut BTreeMap<String, String>,
    ) -> IndentState {
        let mut st = IndentState::default();
        let mut layer = |p: Node| {
            collect_css(p, false, m);
            st.add(docx_model::child_w(p, "ind"));
        };
        if let Some(p) = self.p_default.and_then(|d| docx_model::child_w(d, "pPr")) {
            layer(p);
        }
        if self.x.is_some() && has {
            for p in self
                .chain(id)
                .iter()
                .filter_map(|&n| docx_model::child_w(n, "pPr"))
            {
                layer(p);
            }
        }
        if let Some(ppr) = ppr {
            layer(ppr);
        }
        st.declare(m);
        st
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hundredths_are_exact() {
        for (v, want) in [
            (0, "0"),
            (200, "2"),
            (150, "1.5"),
            (216, "2.16"),
            (7, "0.07"),
            (-5, "-0.05"),
            (-150, "-1.5"),
            (1000, "10"),
            (i64::from(i32::MAX), "21474836.47"),
            (i64::from(i32::MIN), "-21474836.48"),
            (i64::MIN, "-92233720368547758.08"),
        ] {
            assert_eq!(hundredths(v), want);
        }
    }

    #[test]
    fn character_indents() {
        let st = IndentState {
            twips: ["1pt".into(), "2pt".into(), "3pt".into()],
            chars: [200, 0, 50, 150],
        };
        assert_eq!(st.chars_attr(), "left:2;first-line:-1.5");
        let mut m = BTreeMap::from([("margin-left".to_string(), "9pt".to_string())]);
        st.declare(&mut m);
        assert_eq!(css_string(&m), "margin-right:2pt;");
    }
}
