use crate::*;
use gostd::json::{self, RawMessage};
use gostd::{Result, bail, errorf, strconv, strings};
use ooxml_tree::Node;
use pptx_derive::{Arrow, Color, Fill, ShownColor};
use pptx_ops_edit::Handle;
use pptx_ops_prop as prop;
use pptx_ops_prop::Units;
use pptx_show as show;
use std::rc::Rc;

/// ColorSpec is a colour in the views' form: "#FF0000", {"hex": "#FF0000",
/// "mods": [{"lum_mod": 75000}, "inv"]}, or a reference with or without
/// modifiers: {"scheme": "accent1"}, {"sys": ...}, {"preset": ...}, {"hsl":
/// ...}, {"scrgb": ...}. A "hex" next to a reference is the displayed value
/// the views derive: it may be given back, and must then match. Type is a
/// paint that is no single colour, shown as {"type": "grad_fill"},
/// writable only unchanged.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct ColorSpec {
    pub fields: ColorFields,
}

/// ColorFields is the object a ColorSpec is written as; a string is its
/// hex.
#[derive(Clone, Debug, Default, PartialEq, godrive::Plan)]
pub struct ColorFields {
    #[tag(
        json = "scheme",
        doc = "A colour of the slide's theme.",
        enum_ = "bg1,tx1,bg2,tx2,accent1,accent2,accent3,accent4,accent5,accent6,hlink,fol_hlink,dk1,lt1,dk2,lt2",
        schema = "a:ST_SchemeColorVal"
    )]
    pub scheme: Opt<String>,
    #[tag(
        json = "sys",
        doc = "A system colour by its name in OOXML, such as window_text."
    )]
    pub sys: Opt<String>,
    #[tag(
        json = "preset",
        doc = "A named colour of OOXML, such as red or dk_blue."
    )]
    pub preset: Opt<String>,
    #[tag(
        json = "hsl",
        doc = "[hue in 60000ths of a degree, saturation, luminance in thousandths of a percent]."
    )]
    pub hsl: Opt<[i64; 3]>,
    #[tag(
        json = "scrgb",
        doc = "[red, green, blue], linear, in thousandths of a percent."
    )]
    pub sc_rgb: Opt<[i64; 3]>,
    #[tag(
        json = "mods",
        type_ = "list of (string or object of numbers)",
        doc = "Changes to the colour, in order: {\"lum_mod\": 75000}, or a name alone. In thousandths of a percent (75000 is 75%): tint, shade, alpha, alpha_off, alpha_mod, hue_mod, sat, sat_off, sat_mod, lum, lum_off, lum_mod, red, red_off, red_mod, green, green_off, green_mod, blue, blue_off, blue_mod; in 60000ths of a degree: hue, hue_off; alone: inv, gray, comp, gamma, inv_gamma."
    )]
    pub mods: Opt<Vec<RawMessage>>,
    #[tag(
        json = "hex",
        doc = "#RRGGBB, or without the #. Beside scheme, sys, preset, hsl or scrgb it is the colour displayed, as read derives it: sent back it must match."
    )]
    pub hex: Opt<String>,
    #[tag(
        json = "type",
        doc = "A paint that is no single colour (grad_fill, patt_fill, blip_fill, grp_fill), as read shows it: taken only unchanged."
    )]
    pub type_: Opt<String>,
    /// XML is the raw fill element read --detail full shows beside type:
    /// sent back, it must be the fill the object holds.
    #[tag(
        json = "xml",
        doc = "That paint's XML, as read --detail full shows it."
    )]
    pub xml: Opt<String>,
}

impl ColorSpec {
    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        "string or object".into()
    }

    /// Its fields in help, and which of them go together.
    pub fn help_object(&self) -> cli::ObjectHelp {
        const WITH: &[&str] = &["mods", "hex"];
        cli::ObjectHelp {
            name: "Color",
            fields: cli::field_docs(&ColorFields::default(), None),
            forms: &[
                (&["hex"], &["mods"]),
                (&["scheme"], WITH),
                (&["sys"], WITH),
                (&["preset"], WITH),
                (&["hsl"], WITH),
                (&["scrgb"], WITH),
                (&["type"], &["xml"]),
            ],
        }
    }

    /// DecodePlan implements cli.PlanDecoder: a string is the colour's hex.
    /// Whether it is one is checked with the other values, since an object
    /// may store one that is none.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        self.fields = ColorFields::default();
        match v.kind {
            cli::Kind::String => self.fields.hex = some(v.str.clone()),
            cli::Kind::Object => d.struct_(v, path, &mut self.fields, &[]),
            k => d.fail(
                cli::CODE_INVALID_PLAN,
                path,
                v,
                format!(
                    "expected a colour ({}) or an object, found {k}",
                    cli::COLOR_FORMS
                ),
            ),
        }
    }

    /// value returns the colour as the file stores it, enumerated names in
    /// OOXML's spelling, and the displayed value given beside a reference
    /// ("" for none). Which of the values are allowed is not checked. An
    /// error starts with the path of what it is about, path being the
    /// colour's.
    fn value(&self, path: &str) -> Result<(Color, String)> {
        let f = &self.fields;
        let name = |typ: &str, v: &Opt<String>| stored(typ, &v.v);
        let mut given = [
            (f.scheme.set, "scheme", name(show::SCHEME_COLOR, &f.scheme)),
            (f.sys.set, "sys", name(show::SYSTEM_COLOR, &f.sys)),
            (f.preset.set, "prst", name(show::PRESET_COLOR, &f.preset)),
            (f.hsl.set, "hsl", String::new()),
            (f.sc_rgb.set, "scrgb", String::new()),
        ]
        .into_iter()
        .filter(|g| g.0);
        let first = given.next();
        if given.next().is_some() {
            bail!("{path}: give one of scheme, sys, preset, hsl and scrgb");
        }
        let mut c = Color::default();
        let mut shown = String::new();
        match first {
            Some((_, kind, val)) => {
                (c.kind, c.val) = (kind.into(), val);
                c.comp = match kind {
                    "hsl" => f.hsl.v,
                    "scrgb" => f.sc_rgb.v,
                    _ => [0; 3],
                };
                if f.hex.set {
                    shown = cli::hex_color(&f.hex.v)
                        .ok_or_else(|| errorf!("{path}.hex: {}", not_a_color(&f.hex.v)))?;
                }
            }
            None if !f.hex.set => bail!("{path}: give hex or scheme"),
            None => {
                let digits = cli::hex_color(&f.hex.v).unwrap_or_else(|| f.hex.v.clone());
                c.kind = "srgb".into();
                c.val = strings::to_upper(digits.strip_prefix('#').unwrap_or(&digits));
            }
        }
        if f.mods.set {
            for (i, raw) in f.mods.v.iter().enumerate() {
                let m = parse_mod(raw).map_err(|e| errorf!(wrap e; "{path}.mods[{i}]: {e}"))?;
                c.mods.push(m);
            }
        }
        Ok((c, shown))
    }
}

/// not_a_color says that s is no colour, and which forms are.
fn not_a_color(s: &str) -> String {
    format!(
        "{} is not a colour: want {}",
        gostd::fmt::q(s),
        cli::COLOR_FORMS
    )
}

/// FillSpec is a fill in the views' form: "none", a colour (a solid fill),
/// or {"type": "grad_fill"} for a fill shown as raw XML, writable only
/// unchanged.
#[derive(Clone, Default, godrive::Plan)]
pub struct FillSpec {
    #[tag(go = "None")]
    pub none: bool,
    #[tag(go = "Color")]
    pub color: Option<ColorSpec>,
}

impl FillSpec {
    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        "string or object".into()
    }

    /// Its fields in help: a colour's.
    pub fn help_object(&self) -> cli::ObjectHelp {
        ColorSpec::default().help_object()
    }

    /// DecodePlan implements cli.PlanDecoder: "none" or a colour, with the
    /// path of any fault inside it.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        *self = FillSpec::default();
        if v.kind == cli::Kind::String && v.str == "none" {
            self.none = true;
            return;
        }
        self.color
            .insert(ColorSpec::default())
            .decode_plan(v, path, d);
    }
}

/// LineSpec is an outline in the views' form: "none", or the properties to
/// set. Properties left out keep the value shown.
#[derive(Clone, Default, godrive::Plan)]
pub struct LineSpec {
    #[tag(go = "None")]
    pub none: bool,
    /// width is in the plan's units.
    #[tag(go = "Width")]
    pub width: Option<f64>,
    #[tag(go = "Color")]
    pub color: Option<ColorSpec>,
    #[tag(go = "Dash")]
    pub dash: Option<String>,
    #[tag(go = "Cap")]
    pub cap: Option<String>,
    #[tag(go = "Begin")]
    pub begin: Option<LineEndSpec>,
    #[tag(go = "End")]
    pub end: Option<LineEndSpec>,
}

/// LineEndSpec is one end of a line: the arrow's name, "none" included, and
/// the sizes given. Sizes left out keep the value shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::Plan)]
pub struct LineEndSpec {
    pub arrow: String,
    pub width: Option<String>,
    pub length: Option<String>,
}

/// LineFields is the object a LineSpec is written as.
#[derive(Default, godrive::Plan)]
struct LineFields {
    #[tag(
        json = "width",
        type_ = "length",
        doc = "0 or more, in the plan's units."
    )]
    width: Opt<f64>,
    #[tag(json = "color", doc = "A colour, as fill takes one.")]
    color: Option<ColorSpec>,
    #[tag(
        json = "dash",
        doc = "The dash pattern; custom is taken only where read shows it.",
        enum_ = "solid,dot,dash,lg_dash,dash_dot,lg_dash_dot,lg_dash_dot_dot,sys_dash,sys_dot,sys_dash_dot,sys_dash_dot_dot,custom",
        schema = "a:ST_PresetLineDashVal"
    )]
    dash: Opt<String>,
    #[tag(
        json = "cap",
        doc = "How dashes end: round, square or flat.",
        enum_ = "rnd,sq,flat",
        schema = "a:ST_LineCap"
    )]
    cap: Opt<String>,
}

/// LineEndFields is the object an end of a line may be written as.
#[derive(Default, godrive::Plan)]
struct LineEndFields {
    #[tag(
        json = "arrow",
        doc = "The arrowhead, or none.",
        enum_ = "none,triangle,stealth,diamond,oval,arrow",
        schema = "a:ST_LineEndType"
    )]
    arrow: String,
    #[tag(
        json = "size",
        type_ = "small|medium|large or object",
        doc = "The arrowhead's size, medium where the file states none; left out it stays. {\"width\", \"length\"} gives the two apart, as read shows them when they differ."
    )]
    size: Opt<SizeFields>,
}

/// SizeFields is an arrowhead's size with its width and length apart.
#[derive(Clone, Debug, Default, PartialEq, Eq, godrive::Plan)]
struct SizeFields {
    #[tag(json = "width", doc = "Across the line.", enum_ = "small,medium,large")]
    width: Opt<String>,
    #[tag(json = "length", doc = "Along the line.", enum_ = "small,medium,large")]
    length: Opt<String>,
}

impl SizeFields {
    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        cli::ObjectHelp {
            name: "ArrowSize",
            fields: cli::field_docs(&SizeFields::default(), None),
            forms: &[],
        }
    }
}

impl LineSpec {
    /// Its plan type in help.
    pub fn help_type(&self) -> String {
        "object|\"none\"".into()
    }

    /// Its fields in help.
    pub fn help_object(&self) -> cli::ObjectHelp {
        const END: &str = "none|triangle|stealth|diamond|oval|arrow or object";
        let mut fields = cli::field_docs(&LineFields::default(), None);
        for (name, doc) in [
            (
                "begin",
                "The arrowhead where the line starts (from): its name, which stands for {\"arrow\": name}, or \"none\".",
            ),
            ("end", "The same where the line ends (to)."),
        ] {
            let end = cli::field_docs(&LineEndFields::default(), None);
            fields.push(cli::field_doc(name, END, doc).holding("LineEnd", end));
        }
        cli::ObjectHelp {
            name: "Line",
            fields,
            forms: &[],
        }
    }

    /// DecodePlan implements cli.PlanDecoder: "none" or an object of the
    /// properties to set, with the path of any fault inside it.
    pub fn decode_plan(&mut self, v: &cli::Value, path: &str, d: &mut cli::Decoder) {
        *self = LineSpec::default();
        let parts = match d.line(v, path, &["cap"]) {
            None => return,
            Some(cli::PlanLine::None) => {
                self.none = true;
                return;
            }
            Some(cli::PlanLine::Parts(parts)) => parts,
        };
        self.width = parts.width;
        if let Some(c) = parts.color {
            let at = cli::join(path, "color");
            d.value(c, &at, self.color.insert(ColorSpec::default()));
        }
        let cap = parts.more.first().map(|m| &*m.value);
        for (dst, name, v) in [
            (&mut self.dash, "dash", parts.dash),
            (&mut self.cap, "cap", cap),
        ] {
            if let Some(v) = v {
                d.value(v, &cli::join(path, name), dst.insert(String::new()));
            }
        }
        for (dst, name, end) in [
            (&mut self.begin, "begin", parts.begin),
            (&mut self.end, "end", parts.end),
        ] {
            if let Some(end) = end {
                *dst = Some(line_end(&end, &cli::join(path, name), d));
            }
        }
    }
}

/// line_end decodes one end of a line at path.
fn line_end(end: &cli::LineEndParts, path: &str, d: &mut cli::Decoder) -> LineEndSpec {
    let mut out = LineEndSpec {
        arrow: end.arrow.str.clone(),
        ..Default::default()
    };
    let Some(size) = end.size else {
        return out;
    };
    let at = cli::join(path, "size");
    match size.kind {
        cli::Kind::String => {
            (out.width, out.length) = (Some(size.str.clone()), Some(size.str.clone()))
        }
        cli::Kind::Object if size.members.is_empty() => d.fail(
            cli::CODE_INVALID_PLAN,
            &at,
            size,
            "give at least one of width, length",
        ),
        cli::Kind::Object => {
            let mut f = SizeFields::default();
            d.struct_(size, &at, &mut f, &[]);
            out.width = f.width.set.then_some(f.width.v);
            out.length = f.length.set.then_some(f.length.v);
        }
        k => d.fail(
            cli::CODE_INVALID_PLAN,
            &at,
            size,
            format!("expected small, medium, large or an object, found {k}"),
        ),
    }
    out
}

/// colorValue turns a plan colour into the value the views would show,
/// with the displayed hex derived on the handle's slide. A hex given next
/// to a reference must match the derived one. A system colour's displayed
/// value is the lastClr PowerPoint caches beside it: the one prev (the
/// colour shown now) carries when it is the same system colour, else the
/// hex given when there are no modifiers (as text.set writes it), else
/// none.
fn color_value(
    h: &Handle,
    cs: &ColorSpec,
    prev: Option<&ShownColor>,
    path: &str,
) -> Result<ShownColor> {
    let (mut c, hex) = cs.value(path)?;
    if c.kind == "sys" {
        match prev.map(|p| &p.color) {
            Some(p) if p.kind == "sys" && p.val == c.val && !p.last_clr.is_empty() => {
                c.last_clr = p.last_clr.clone()
            }
            _ if c.mods.is_empty() => c.last_clr = hex.trim_start_matches('#').into(),
            _ => {}
        }
    }
    let shown = prop::show_color(h, &c).map_err(|e| errorf!(wrap e; "{path}: {e}"))?;
    if !hex.is_empty() && !strings::equal_fold(&hex, &shown.hex) {
        let displayed = if shown.hex.is_empty() {
            "no colour that can be derived"
        } else {
            &shown.hex
        };
        bail!(
            "{path}.hex: {hex} is not the colour displayed, {displayed}; give the reference or the hex alone"
        );
    }
    Ok(shown)
}

/// parseMod reads one modifier as the views show it: "inv", or
/// {"lum_mod": 75000}.
fn parse_mod(raw: &RawMessage) -> Result<pptx_derive::Mod> {
    let names = show::mod_names();
    let stored = |name: String| match cli::token(&name, &names) {
        Some(n) => n.to_string(),
        None => name,
    };
    if let Ok(name) = json::parse_string(raw) {
        return Ok(pptx_derive::Mod {
            name: stored(name),
            ..Default::default()
        });
    }
    let mut members = json::raw_object(raw).unwrap_or_default().into_iter();
    let (Some((name, v)), None) = (members.next(), members.next()) else {
        bail!(
            "modifier {}: want \"name\" or {{\"name\": value}}",
            raw.as_str()
        );
    };
    let s = json::parse_string(&v);
    // The text of a number, written as one or in a string.
    let number = match &s {
        Err(_) if is_number(v.as_str()) => Some(v.as_str()),
        Ok(_) if v.first() == Some(&b'n') => Some(""),
        Ok(s) if is_number(s) => Some(s.as_str()),
        _ => None,
    };
    if let Some(n) = number
        && strconv::parse_int(n, 10, 64).is_err()
    {
        bail!("modifier {name}: {n} is not a whole number");
    }
    let val = match (number, &s) {
        (Some(n), _) => n.to_string(),
        (None, Ok(s)) => s.clone(),
        (None, Err(_)) => bail!("modifier {name}: want a number"),
    };
    Ok(pptx_derive::Mod {
        name: stored(name),
        val,
    })
}

/// is_number reports whether s is a JSON number and nothing else.
fn is_number(s: &str) -> bool {
    let b = s.as_bytes();
    b.first().is_some_and(|c| *c == b'-' || c.is_ascii_digit())
        && b.last().is_some_and(u8::is_ascii_digit)
        && json::valid(b)
}

/// paint_type returns the element a plan's paint type names.
fn paint_type(s: &str) -> String {
    cli::token(s, &show::FILL_TYPES).unwrap_or(s).to_string()
}

/// fillValue turns a plan fill into the value the views would show.
pub(crate) fn fill_value(h: &Handle, f: &FillSpec) -> Result<Fill> {
    if f.none {
        return Ok(Fill {
            type_: "none".into(),
            ..Default::default()
        });
    }
    let color = f.color.clone().unwrap_or_default();
    let cur = (prop::fill().read)(h, 0).get();
    if color.fields.type_.set {
        // A fill shown by type only ({"type": "grad_fill"}, or "solid"
        // without a readable colour): writable back unchanged only. With
        // the xml read --detail full shows, it must be the fill held.
        let typ = paint_type(&color.fields.type_.v);
        let xml = &color.fields.xml;
        if xml.set && !cur.is_some_and(|cur| cur.type_ == typ && cur.xml == xml.v) {
            let e = prop::err_read_only();
            bail!(wrap e; "fill: {e}: a {} fill is writable back unchanged only, and xml is not the fill the object holds", color.fields.type_.v);
        }
        return Ok(Fill {
            type_: typ,
            ..Default::default()
        });
    }
    let prev = cur.and_then(|cur| cur.color);
    let c = color_value(h, &color, prev.as_deref(), "fill")?;
    Ok(Fill {
        type_: "solid".into(),
        color: Some(Rc::new(c)),
        ..Default::default()
    })
}

/// lineValue applies a plan line to the line shown.
pub(crate) fn line_value(
    h: &Handle,
    c: &prop::Codec<pptx_derive::Line>,
    u: &Units,
    l: &LineSpec,
) -> Result<pptx_derive::Line> {
    if l.none {
        return Ok(pptx_derive::Line {
            none: true,
            ..Default::default()
        });
    }
    let cur = (c.read)(h, 0).get().unwrap_or_default();
    let mut want = cur.clone();
    if let Some(color) = &l.color {
        want.none = false;
        want.color = None;
        want.fill_xml = String::new();
        let f = &color.fields;
        if f.type_.set {
            if cur.fill_xml.is_empty()
                || show::fill_type(&cur.fill_xml) != paint_type(&f.type_.v)
                || f.xml.set && f.xml.v != cur.fill_xml
            {
                let e = prop::err_read_only();
                bail!(wrap e; "line.color: {e}: a {} line is not editable; give a colour", f.type_.v);
            }
            want.fill_xml = cur.fill_xml.clone();
        } else {
            let col = color_value(h, color, cur.color.as_deref(), "line.color")?;
            want.color = Some(Rc::new(col));
        }
    }
    let more = l.width.is_some() || l.dash.is_some() || l.cap.is_some();
    if want.none && (more || l.begin.is_some() || l.end.is_some()) {
        bail!("line: the line is none; give line.color to draw it");
    }
    if let Some(w) = l.width {
        want.w = Some(u.to_emu(w));
    }
    if let Some(v) = &l.dash {
        want.dash = stored(show::DASH, v);
    }
    if let Some(v) = &l.cap {
        want.cap = stored(show::CAP, v);
    }
    if let Some(e) = &l.begin {
        want.head = Some(Rc::new(e.over(cur.head.as_deref())?));
    }
    if let Some(e) = &l.end {
        want.tail = Some(Rc::new(e.over(cur.tail.as_deref())?));
    }
    let painted = want.none || want.color.is_some() || !want.fill_xml.is_empty();
    if !painted && (c.show)(&want) != (c.show)(&cur) && !line_from_elsewhere(h) {
        want.color = Some(Rc::new(color_value(h, &text_color(), None, "line.color")?));
    }
    Ok(want)
}

/// text_color is the theme's text colour, which a line gets that is given
/// no colour and has none: without one it is not drawn.
pub(crate) fn text_color() -> ColorSpec {
    let mut c = ColorSpec::default();
    c.fields.scheme = some("tx1".to_string());
    c
}

/// line_from_elsewhere reports whether what the object's own properties say
/// nothing of may still draw its line: a style with a line, or the
/// placeholder of the layout.
fn line_from_elsewhere(h: &Handle) -> bool {
    let is = |n: Node, name: &str| pptx_derive::is(n, pptx_derive::PML, name);
    let draws = |n: Node| {
        let line = pptx_derive::child(n, pptx_derive::DML, "lnRef");
        is(n, "style") && pptx_derive::ref_idx(line).is_some_and(|idx| idx != 0)
    };
    (0..h.branches()).any(|i| {
        let parts = || h.elem(i).elements_seq();
        let names = parts().flat_map(|n| n.elements_seq());
        parts().any(draws) || names.flat_map(|n| n.elements_seq()).any(|n| is(n, "ph"))
    })
}

impl LineEndSpec {
    /// over returns the end once what the plan gives is set over the one
    /// shown now.
    fn over(&self, cur: Option<&Arrow>) -> Result<Arrow> {
        let mut a = cur.cloned().unwrap_or_default();
        a.type_ = stored(show::ARROW, &self.arrow);
        for (dst, given) in [(&mut a.w, &self.width), (&mut a.len, &self.length)] {
            if let Some(v) = given {
                *dst = named(&show::ARROW_SIZES, v)?;
            }
        }
        Ok(a)
    }
}

/// checkColor checks a plan colour at path: one kind, its value, components
/// and modifiers in the schema.
pub(crate) fn check_color(cs: &ColorSpec, path: &str) -> Result<()> {
    if cs.fields.type_.set {
        return Ok(());
    }
    if cs.fields.xml.set {
        bail!("{path}: xml goes with type, a paint shown as raw XML");
    }
    let (c, _) = cs.value(path)?;
    let e = pptx_ops_edit::err_schema();
    let f = &cs.fields;
    match c.kind.as_str() {
        "srgb" if cli::hex_color(&f.hex.v).is_none() => {
            bail!(wrap e; "{path}: {}", not_a_color(&f.hex.v));
        }
        "scheme" if c.val == "phClr" => {
            let e = pptx_ops_edit::err_placeholder_color();
            bail!(wrap e; "{path}.scheme: {e}");
        }
        "scheme" => {
            let mut names = ooxml_schema::enum_(show::SCHEME_COLOR).to_vec();
            names.retain(|n| *n != "phClr");
            if cli::token(&f.scheme.v, &names).is_none() {
                bail!(wrap e; "{path}.scheme: {}", cli::not_a_token(&f.scheme.v, &names));
            }
        }
        "sys" => check_token(show::SYSTEM_COLOR, &f.sys.v, &format!("{path}.sys"))?,
        "prst" => check_token(show::PRESET_COLOR, &f.preset.v, &format!("{path}.preset"))?,
        _ => {}
    }
    let typ = pptx_ops_edit::color_type(&c.kind).unwrap_or_default();
    let (names, components) = pptx_derive::color_components(&c.kind);
    if components {
        for (i, (attr, v)) in names.iter().zip(c.comp).enumerate() {
            check_number(
                &typ,
                attr,
                &v.to_string(),
                &format!("{path}.{}[{i}]", c.kind),
            )?;
        }
    }
    for (i, m) in c.mods.iter().enumerate() {
        let at = format!("{path}.mods[{i}]");
        let Some(mt) = pptx_ops_edit::child_type(&typ, &format!("a:{}", m.name)) else {
            bail!(wrap e; "{at}: {}", cli::not_a_token(&m.name, &show::mod_names()));
        };
        let name = cli::snake(&m.name);
        match (
            pptx_ops_edit::attr_type(&mt, "val").is_some(),
            m.val.is_empty(),
        ) {
            (true, true) => {
                bail!(wrap e; "{at}: modifier {name} needs a value, such as {{\"{name}\": 50000}}")
            }
            (false, false) => bail!(wrap e; "{at}: modifier {name} takes no value"),
            (true, false) => check_number(&mt, "val", &m.val, &format!("{at}.{name}"))?,
            (false, true) => {}
        }
    }
    Ok(())
}

/// checkLine checks a plan outline's width, colour, dash, cap and ends.
pub(crate) fn check_line(l: &LineSpec, u: &Units) -> Result<()> {
    if let Some(w) = l.width {
        check_length("a:CT_LineProperties", "w", u, w, "line.width")?;
    }
    if let Some(color) = &l.color {
        check_color(color, "line.color")?;
    }
    if let Some(v) = &l.dash
        && v != "custom"
    {
        check_token(show::DASH, v, "line.dash")?;
    }
    if let Some(v) = &l.cap {
        check_token(show::CAP, v, "line.cap")?;
    }
    for (path, end) in [("line.begin", &l.begin), ("line.end", &l.end)] {
        let Some(end) = end else {
            continue;
        };
        check_token(show::ARROW, &end.arrow, path)?;
        for v in [&end.width, &end.length].into_iter().flatten() {
            check_named(&show::ARROW_SIZES, v, &format!("{path}.size"))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// modifier reads raw as parse_mod does: "name=value", or the error.
    fn modifier(raw: &str) -> String {
        match parse_mod(&RawMessage::from(raw)) {
            Ok(m) => format!("{}={}", m.name, m.val),
            Err(e) => e.to_string(),
        }
    }

    /// Modifiers are taken in snake_case and as the file stores them.
    #[test]
    fn reads_colour_modifiers() {
        for (raw, want) in [
            ("\"inv\"", "inv="),
            ("\"inv_gamma\"", "invGamma="),
            ("{\"lum_mod\": 75000}", "lumMod=75000"),
            ("{\"lumMod\": 75000}", "lumMod=75000"),
            ("{\"lum_mod\": \"-5\"}", "lumMod=-5"),
            ("{\"lum_mod\": \"5 \"}", "lumMod=5 "),
            (
                "{\"lum_mod\": \"1e3\"}",
                "modifier lum_mod: 1e3 is not a whole number",
            ),
            ("{\"lum_mod\": [1]}", "modifier lum_mod: want a number"),
            ("{}", "modifier {}: want \"name\" or {\"name\": value}"),
        ] {
            assert_eq!(modifier(raw), want);
        }
    }

    /// An end keeps the sizes a plan leaves out.
    #[test]
    fn line_ends_keep_what_is_left_out() {
        let cur = Arrow {
            type_: "oval".into(),
            w: "lg".into(),
            len: "sm".into(),
        };
        let mut end = LineEndSpec {
            arrow: "triangle".into(),
            width: Some("medium".into()),
            length: None,
        };
        let a = end.over(Some(&cur)).expect("an arrow");
        assert_eq!(
            (a.type_.as_str(), a.w.as_str(), a.len.as_str()),
            ("triangle", "med", "sm")
        );
        end.length = Some("lg".into());
        assert!(end.over(None).is_err(), "the stored spelling is no size");
    }
}
