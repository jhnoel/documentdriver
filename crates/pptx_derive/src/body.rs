use crate::*;
use std::borrow::Cow;
use std::sync::LazyLock;

/// bodyDefaults are the values ECMA-376 (21.1.2.1.1 bodyPr) states are
/// implied when the attribute is omitted everywhere. Booleans are written
/// "0" (false).
pub(crate) static BODY_DEFAULTS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("anchor", "t"),
            ("anchorCtr", "0"),
            ("bIns", "45720"),
            ("compatLnSpc", "0"),
            ("forceAA", "0"),
            ("fromWordArt", "0"),
            ("horzOverflow", "overflow"),
            ("lIns", "91440"),
            ("numCol", "1"),
            ("rIns", "91440"),
            ("rot", "0"),
            ("rtlCol", "0"),
            ("spcCol", "0"),
            ("spcFirstLastPara", "0"),
            ("tIns", "45720"),
            ("upright", "0"),
            ("vert", "horz"),
            ("vertOverflow", "overflow"),
            ("wrap", "square"),
        ])
    });

/// BodyAttrs are the a:bodyPr attributes the views show and the body codec
/// writes, in the order the views show them: the insets, anchor and wrap,
/// then the other attributes with weight in the corpus.
pub static BODY_ATTRS: &[&str] = &[
    "anchor",
    "wrap",
    "lIns",
    "tIns",
    "rIns",
    "bIns",
    "vert",
    "rot",
    "numCol",
    "spcCol",
    "rtlCol",
    "anchorCtr",
    "upright",
    "vertOverflow",
    "horzOverflow",
    "compatLnSpc",
    "spcFirstLastPara",
    "fromWordArt",
    "forceAA",
];

/// Autofit modes as the views show them, by element.
pub(crate) static AUTOFIT_MODES: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("noAutofit", "none"),
            ("normAutofit", "shrink"),
            ("spAutoFit", "shape"),
        ])
    });

/// AutofitElems maps the views' autofit modes to their elements.
pub static AUTOFIT_ELEMS: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> =
    LazyLock::new(|| {
        std::collections::BTreeMap::from([
            ("none", "noAutofit"),
            ("shape", "spAutoFit"),
            ("shrink", "normAutofit"),
        ])
    });

/// ReadBodyAttr reads attribute name of a text body's a:bodyPr through an
/// object's placeholder chain (each link an object element, the object
/// first): the first link whose p:txBody/a:bodyPr has it, else the value
/// the specification implies (origin spec) for the attributes in
/// BodyAttrs. It is the read half the read model and the body codec share.
pub fn read_body_attr(chain: &[Link], name: &str) -> Option<(Cow<'static, str>, Origin)> {
    for l in chain {
        let Some(bp) = child(child(l.elem, PML, "txBody"), DML, "bodyPr") else {
            continue;
        };
        if let Some(v) = bp.attr(name) {
            return Some((v, l.origin.clone()));
        }
    }
    BODY_DEFAULTS
        .get(name)
        .map(|v| (Cow::from(*v), FROM_SPEC_DFLT.to_string()))
}

/// Autofit is a text body's autofit choice: the mode ("none" for
/// a:noAutofit, "shape" for a:spAutoFit, "shrink" for a:normAutofit) and,
/// for shrink, the stored @fontScale and @lnSpcReduction ("" when not
/// written), with the origin of the link that holds the choice.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Autofit {
    pub mode: String,
    pub font_scale: String,
    pub ln_spc_reduction: String,
    pub origin: Origin,
}

/// ReadAutofit reads a text body's autofit choice through the placeholder
/// chain: the first link whose a:bodyPr holds one of the three elements,
/// else a:noAutofit, which ECMA-376 states is implied when none is given
/// (origin spec). The scale PowerPoint stored with a:normAutofit is
/// reported as written; it is never computed.
pub fn read_autofit(chain: &[Link]) -> Autofit {
    for l in chain {
        let Some(bp) = child(child(l.elem, PML, "txBody"), DML, "bodyPr") else {
            continue;
        };
        for c in bp.elements_seq() {
            let Some(mode) = AUTOFIT_MODES.get(c.local()) else {
                continue;
            };
            if !in_(c, DML) {
                continue;
            }
            let mut a = Autofit {
                mode: mode.to_string(),
                origin: l.origin.clone(),
                ..Default::default()
            };
            if *mode == "shrink" {
                a.font_scale = attr_or_empty(c, "fontScale");
                a.ln_spc_reduction = attr_or_empty(c, "lnSpcReduction");
            }
            return a;
        }
    }
    Autofit {
        mode: "none".into(),
        origin: FROM_SPEC_DFLT.into(),
        ..Default::default()
    }
}
