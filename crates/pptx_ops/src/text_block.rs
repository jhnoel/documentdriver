use crate::*;
use gostd::Result;
use gostd::fmt::{q, v_f64};
use gostd::strconv::{format_float, itoa};
use pptx_ops_prop::Units;
use std::collections::BTreeMap;

/// BodySpec is a shape's text body properties in the views' form
/// (`text_block` in --detail full): valign (a:bodyPr@anchor), the other
/// enumerated attributes by their names in snake_case, insets and spc_col in
/// the plan's units, rot in degrees, num_col a count, the flags as
/// booleans, autofit "none", "shape" (a:spAutoFit) or "shrink"
/// (a:normAutofit) with font_scale and ln_spc_reduction in percent.
/// Properties left out keep the value shown.
#[derive(Clone, Default, godrive::Plan)]
pub struct BodySpec {
    #[tag(
        json = "valign",
        doc = "Where the text stands in the shape.",
        enum_ = "top,middle,bottom,justify,distributed"
    )]
    pub valign: Opt<String>,
    #[tag(
        json = "wrap",
        doc = "square wraps lines at the shape's width, none does not.",
        enum_ = "none,square",
        schema = "a:ST_TextWrappingType"
    )]
    pub wrap: Opt<String>,
    #[tag(
        json = "insets",
        doc = "The space between the shape's sides and the text, in the plan's units: one number for all four, or an object; sides left out keep their value."
    )]
    pub insets: Option<cli::Insets>,
    #[tag(
        json = "autofit",
        doc = "none; shape: the shape takes the text's height; shrink: the text shrinks to the shape.",
        enum_ = "none,shape,shrink"
    )]
    pub autofit: Opt<String>,
    #[tag(
        json = "font_scale",
        doc = "The font size in percent of the text's own; only with autofit shrink."
    )]
    pub font_scale: Opt<f64>,
    #[tag(
        json = "ln_spc_reduction",
        doc = "What is taken off the line spacing, in percent; only with autofit shrink."
    )]
    pub ln_spc_reduction: Opt<f64>,
    #[tag(
        json = "vert",
        doc = "The direction the text runs in.",
        enum_ = "horz,vert,vert270,word_art_vert,ea_vert,mongolian_vert,word_art_vert_rtl",
        schema = "a:ST_TextVerticalType"
    )]
    pub vert: Opt<String>,
    #[tag(json = "rot", doc = "The text's rotation in the shape, in degrees.")]
    pub rot: Opt<f64>,
    #[tag(json = "num_col", doc = "The number of text columns, 1 to 16.")]
    pub num_col: Opt<i64>,
    #[tag(
        json = "spc_col",
        type_ = "length",
        doc = "The space between columns, in the plan's units."
    )]
    pub spc_col: Opt<f64>,
    #[tag(json = "rtl_col", doc = "Columns run right to left.")]
    pub rtl_col: Opt<bool>,
    #[tag(
        json = "anchor_ctr",
        doc = "The text is centred as a block, left to right."
    )]
    pub anchor_ctr: Opt<bool>,
    #[tag(
        json = "upright",
        doc = "The text stays upright when the shape is rotated."
    )]
    pub upright: Opt<bool>,
    #[tag(
        json = "vert_overflow",
        doc = "What becomes of text below the shape.",
        enum_ = "overflow,ellipsis,clip",
        schema = "a:ST_TextVertOverflowType"
    )]
    pub vert_overflow: Opt<String>,
    #[tag(
        json = "horz_overflow",
        doc = "What becomes of text beside the shape.",
        enum_ = "overflow,clip",
        schema = "a:ST_TextHorzOverflowType"
    )]
    pub horz_overflow: Opt<String>,
    #[tag(
        json = "compat_ln_spc",
        doc = "Line spacing as PowerPoint 95 computed it."
    )]
    pub compat_ln_spc: Opt<bool>,
    #[tag(
        json = "spc_first_last_para",
        doc = "Space before the first and after the last paragraph counts."
    )]
    pub spc_first_last_para: Opt<bool>,
    #[tag(json = "from_word_art", doc = "The text came from WordArt.")]
    pub from_word_art: Opt<bool>,
    #[tag(json = "force_aa", doc = "The text is always drawn with smooth edges.")]
    pub force_aa: Opt<bool>,
}

/// token_type returns the simple type of the enumerated attribute attr of
/// a text body.
fn token_type(attr: &str) -> &'static str {
    let typ = pptx_show::BODY_TOKENS.iter().find(|(k, _)| *k == attr);
    typ.map_or("", |(_, t)| *t)
}

impl BodySpec {
    /// tokens returns the enumerated attributes besides the anchor, with what
    /// the plan gives for each.
    fn tokens(&self) -> [(&'static str, &Opt<String>); 4] {
        [
            ("wrap", &self.wrap),
            ("vert", &self.vert),
            ("vertOverflow", &self.vert_overflow),
            ("horzOverflow", &self.horz_overflow),
        ]
    }

    /// attrs returns the stored a:bodyPr attribute values the spec gives,
    /// in derive.BodyAttrs order (the insets and lengths rounded to whole EMU
    /// in units u), and the stored autofit scales. Values are checked by the
    /// caller against the schema.
    pub(crate) fn attrs(&self, u: &Units) -> Result<BTreeMap<String, String>> {
        let mut out = BTreeMap::new();
        if self.valign.set {
            let v = named(&pptx_show::VALIGN, &self.valign.v)
                .map_err(|e| gostd::errorf!(wrap e; "text_block.valign: {e}"))?;
            out.insert("anchor".to_string(), v);
        }
        for (k, v) in self.tokens() {
            if v.set {
                out.insert(k.to_string(), stored(token_type(k), &v.v));
            }
        }
        if let Some(insets) = &self.insets {
            for (k, v) in ["lIns", "tIns", "rIns", "bIns"]
                .into_iter()
                .zip(insets.sides.given())
            {
                if let Some(v) = v {
                    out.insert(k.to_string(), emu_string(u.to_emu(v)));
                }
            }
        }
        if self.rot.set {
            let x = (self.rot.v * 60000.0).round();
            if x.abs() > f64::from(i32::MAX) {
                gostd::bail!("text_block.rot: {} is out of range", v_f64(self.rot.v));
            }
            out.insert("rot".to_string(), itoa(x as i64));
        }
        if self.num_col.set {
            out.insert("numCol".to_string(), itoa(self.num_col.v));
        }
        if self.spc_col.set {
            out.insert("spcCol".to_string(), emu_string(u.to_emu(self.spc_col.v)));
        }
        let flags = [
            ("rtlCol", self.rtl_col),
            ("anchorCtr", self.anchor_ctr),
            ("upright", self.upright),
            ("compatLnSpc", self.compat_ln_spc),
            ("spcFirstLastPara", self.spc_first_last_para),
            ("fromWordArt", self.from_word_art),
            ("forceAA", self.force_aa),
        ];
        for (k, v) in flags {
            if v.set {
                out.insert(k.to_string(), if v.v { "1" } else { "0" }.to_string());
            }
        }
        for (k, v) in [
            ("fontScale", self.font_scale),
            ("lnSpcReduction", self.ln_spc_reduction),
        ] {
            if v.set {
                let x = (v.v * 1000.0).round();
                if x.abs() > f64::from(i32::MAX) {
                    gostd::bail!(
                        "text_block.{}: {} is out of range",
                        cli::snake(k),
                        v_f64(v.v)
                    );
                }
                out.insert(k.to_string(), itoa(x as i64));
            }
        }
        Ok(out)
    }
}

/// emuString rounds an EMU length to whole EMU, out of range values
/// becoming a string the schema check refuses.
pub(crate) fn emu_string(x: f64) -> String {
    if x > (i64::MAX / 2) as f64 || x < (i64::MIN / 2) as f64 {
        return format_float(x, 'g', -1, 64);
    }
    itoa(x.round() as i64)
}

/// checkBody checks a plan's text body properties: each value against its
/// a:bodyPr attribute's type, the autofit mode, and the scales against
/// a:normAutofit's types, which need autofit shrink.
pub(crate) fn check_body(b: &BodySpec, u: &Units) -> Result<()> {
    if b.valign.set {
        check_named(&pptx_show::VALIGN, &b.valign.v, "text_block.valign")?;
    }
    for (k, v) in b.tokens() {
        if v.set {
            let path = format!("text_block.{}", cli::snake(k));
            check_token(token_type(k), &v.v, &path)?;
        }
    }
    let vals = b.attrs(u)?;
    let sides = b.insets.map_or([None; 4], |s| s.sides.given());
    let mut lengths: Vec<(&str, String, f64)> = Vec::new();
    for ((attr, side), v) in ["lIns", "tIns", "rIns", "bIns"]
        .into_iter()
        .zip(cli::SIDES)
        .zip(sides)
    {
        if let Some(v) = v {
            lengths.push((attr, format!("text_block.insets.{side}"), v));
        }
    }
    if b.spc_col.set {
        lengths.push(("spcCol", "text_block.spc_col".into(), b.spc_col.v));
    }
    for (attr, path, v) in &lengths {
        check_length("a:CT_TextBodyProperties", attr, u, *v, path)?;
    }
    for (attr, v) in &vals {
        if attr == "numCol" || attr == "rot" {
            let path = format!("text_block.{}", cli::snake(attr));
            check_number("a:CT_TextBodyProperties", attr, v, &path)?;
        }
    }
    if b.autofit.set && !pptx_derive::AUTOFIT_ELEMS.contains_key(b.autofit.v.as_str()) {
        gostd::bail!(
            "text_block.autofit: {} is not one of none, shape, shrink",
            q(&b.autofit.v)
        );
    }
    for (s, given) in [
        ("fontScale", b.font_scale),
        ("lnSpcReduction", b.ln_spc_reduction),
    ] {
        let Some(v) = vals.get(s) else {
            continue;
        };
        let path = format!("text_block.{}", cli::snake(s));
        if b.autofit.set && b.autofit.v != "shrink" {
            gostd::bail!("{path}: only with autofit shrink");
        }
        if let Err(err) = pptx_ops_edit::check_attr("a:CT_TextNormalAutofit", s, v) {
            gostd::bail!(wrap err; "{path}: {} is no percentage it can have", v_f64(given.v));
        }
    }
    Ok(())
}
