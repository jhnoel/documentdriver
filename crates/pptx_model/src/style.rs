use crate::*;
use ooxml_tree::Node;
use pptx_derive::Link;
use std::rc::Rc;

impl Object {
    /// merge copies a derive read's notes onto the object, in order.
    pub(crate) fn merge(&self, n: pptx_derive::Notes) {
        for x in n.omitted {
            self.omit(&x.prop, x.reason);
        }
        for (k, origin) in &n.origin {
            self.set_origin(k, origin);
        }
    }
}

impl Reader<'_> {
    /// color resolves a colour element (derive.ColorCtx.ShowColor, the read
    /// half the property codecs share). Failures are recorded against prop.
    pub(crate) fn color(&self, o: &Object, prop: &str, el: Option<Node>) -> Option<Rc<Color>> {
        let mut n = pptx_derive::Notes::default();
        let c = self.cc.show_color(prop, el, None, &mut n);
        o.merge(n);
        c
    }

    /// fill resolves an object's fill (derive.ColorCtx.ReadFill, shared with
    /// the fill codec). chain holds spPr elements.
    pub(crate) fn fill(
        &self,
        o: &Object,
        chain: &[Link],
        style: Option<Node>,
        gfill: Option<&Rc<Fill>>,
        group: bool,
    ) -> Option<Rc<Fill>> {
        let mut n = pptx_derive::Notes::default();
        let f = self.cc.read_fill(chain, style, gfill, group, Some(&mut n));
        o.merge(n);
        f
    }

    /// line resolves each outline property separately (derive.ColorCtx.ReadLine,
    /// shared with the line codecs).
    pub(crate) fn line(&self, o: &Object, chain: &[Link], style: Option<Node>) -> Option<Rc<Line>> {
        let mut n = pptx_derive::Notes::default();
        let l = self.cc.read_line(chain, style, &mut n);
        o.merge(n);
        l
    }
}

/// ColorString is a compact form of a colour shared by both views and the
/// full-detail properties: "#RRGGBB" for sRGB, else the reference and its
/// modifiers followed by the displayed hex, as in "accent1 lumMod=75000
/// #2F5597" or "sys:windowText #000000". An unresolved hex is "#?".
pub fn color_string(c: Option<&Color>) -> String {
    let Some(shown) = c else {
        return String::new();
    };
    let c = &shown.color;
    let mut parts = Vec::new();
    match c.kind.as_str() {
        "srgb" => {
            if c.mods.is_empty() {
                return format!("#{}", c.val);
            }
            parts.push(format!("srgb:{}", c.val));
        }
        "scheme" => parts.push(c.val.clone()),
        "hsl" | "scrgb" => parts.push(format!(
            "{}:{},{},{}",
            c.kind, c.comp[0], c.comp[1], c.comp[2]
        )),
        _ => parts.push(format!("{}:{}", c.kind, c.val)),
    }
    for m in &c.mods {
        if m.val.is_empty() {
            parts.push(m.name.clone());
        } else {
            parts.push(format!("{}={}", m.name, m.val));
        }
    }
    parts.push(if shown.hex.is_empty() {
        "#?".to_string()
    } else {
        shown.hex.clone()
    });
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// color builds a shown colour of kind and val with the given modifiers.
    fn color(kind: &str, val: &str, mods: &[(&str, &str)], hex: &str) -> Color {
        let mods = mods
            .iter()
            .map(|(n, v)| pptx_derive::Mod {
                name: n.to_string(),
                val: v.to_string(),
            })
            .collect();
        let color = pptx_derive::Color {
            kind: kind.to_string(),
            val: val.to_string(),
            comp: [1, 2, 3],
            mods,
            ..Default::default()
        };
        Color {
            color,
            hex: hex.to_string(),
            alpha: 1.0,
        }
    }

    #[test]
    fn color_strings() {
        for (c, want) in [
            (color("srgb", "ff0000", &[], "#FF0000"), "#ff0000"),
            (
                color("srgb", "FF0000", &[("inv", "")], ""),
                "srgb:FF0000 inv #?",
            ),
            (
                color("scheme", "accent1", &[("lumMod", "75000")], "#2F5597"),
                "accent1 lumMod=75000 #2F5597",
            ),
            (
                color("sys", "windowText", &[], "#000000"),
                "sys:windowText #000000",
            ),
            (color("hsl", "", &[], "#010203"), "hsl:1,2,3 #010203"),
        ] {
            assert_eq!(color_string(Some(&c)), want);
        }
        assert_eq!(color_string(None), "");
    }

    #[test]
    fn addressable_ids() {
        for (raw, want) in [
            ("17", true),
            ("a b", true),
            ("", false),
            ("1/2", false),
            ("1#", false),
            ("a:b", false),
            ("4~2", false),
        ] {
            assert_eq!(addressable(raw), want, "{raw:?}");
        }
    }
}
