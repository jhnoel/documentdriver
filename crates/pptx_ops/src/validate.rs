use crate::*;
use gostd::fmt::q;
use gostd::strconv::{format_float, itoa};
use gostd::{Error, Result, bail, errorf};
use pptx_derive::format_num;
use pptx_ops_edit::check_attr;
use std::collections::BTreeMap;

/// checkFields checks, before the deck is opened, every value object.add
/// and object.set would write against the schema type of the attribute
/// it is written to (edit.CheckAttr, edit.CheckColor: tables generated
/// from the pinned schemas), so that a value outside the schema fails the
/// plan naming the field, the value and what the type allows, and nothing
/// is written. Values the tool's own vocabulary carries ("custom" geometry
/// and dashes, fills shown by type, first, glue syntax) are checked as far
/// as they can be without the deck. The HTML is parsed here too, by
/// parse: text.Parse for a new object, text.ParseEdit for an existing
/// one, whose text may already hold a value out of its range (read shows
/// it; the build refuses it only where the text does not hold it).
///
/// kept is nil for a new object. For an existing one (object.set) a
/// field whose value the schema does not allow is not a fault of the
/// plan: read shows such a value as the file stores it, so the field's
/// schema fault is recorded in kept, by field, and the operation refuses
/// it only where it would write it (keptField).
pub(crate) fn check_fields(
    f: &Fields,
    u: &pptx_ops_prop::Units,
    html: &Opt<String>,
    parse: &mut dyn FnMut(&str) -> Result<pptx_ops_text::Body>,
    mut kept: Option<&mut BTreeMap<String, Error>>,
) -> Result<()> {
    let mut fault = |field: &str, prefix: &str, r: Result<()>| -> Result<()> {
        let Err(err) = r else {
            return Ok(());
        };
        let err = errorf!(wrap err; "{prefix}{err}");
        if let Some(kept) = kept.as_deref_mut()
            && (err.is(&pptx_ops_edit::err_schema())
                || err.is(&pptx_ops_edit::err_placeholder_color()))
        {
            kept.entry(field.to_string()).or_insert(err);
            return Ok(());
        }
        Err(err)
    };
    if f.path.set {
        f.path.v.value(u)?;
    }
    if f.custom.set {
        f.custom.v.value(u, &pptx_ops_prop::CustomVal::default())?;
    }
    if f.geom.set && f.geom.v != "custom" {
        fault(
            "geom",
            "geom: ",
            check_attr("a:CT_PresetGeometry2D", "prst", &f.geom.v),
        )?;
    }
    if f.adj.set {
        for (name, v) in &f.adj.v {
            let fmla = adj_formula(name, v)?;
            let prefix = format!("adj {name}: ");
            fault("adj", &prefix, check_attr("a:CT_GeomGuide", "name", name))?;
            fault("adj", &prefix, check_attr("a:CT_GeomGuide", "fmla", &fmla))?;
        }
    }
    if f.transform.box_.set {
        let sides = [
            ("a:CT_Point2D", "x", "x"),
            ("a:CT_Point2D", "y", "y"),
            ("a:CT_PositiveSize2D", "cx", "width"),
            ("a:CT_PositiveSize2D", "cy", "height"),
        ];
        for ((typ, attr, name), b) in sides.into_iter().zip(f.transform.box_.v) {
            fault(
                "box",
                &format!("box {name} {}: ", format_num(b)),
                check_length(typ, attr, u, b),
            )?;
        }
    }
    for (name, pt) in [("from", f.from), ("to", f.to)] {
        if !pt.set {
            continue;
        }
        for (attr, x) in ["x", "y"].into_iter().zip(pt.v) {
            fault(
                name,
                &format!("{name} {attr}: "),
                check_length("a:CT_Point2D", attr, u, x),
            )?;
        }
    }
    if f.first.set && f.first.v != "h" && f.first.v != "v" {
        bail!("first {}: want h or v", q(&f.first.v));
    }
    for (name, spec) in [("from_glue", &f.start), ("to_glue", &f.end)] {
        if spec.set {
            fault(name, &format!("{name}: "), check_glue(&spec.v))?;
        }
    }
    if f.fill.set
        && !f.fill.v.none
        && let Some(color) = &f.fill.v.color
        && !color.type_.set
    {
        fault("fill", "fill: ", check_color(color))?;
    }
    if f.line.set {
        fault("line", "line ", check_line(&f.line.v, u))?;
    }
    if f.body.set {
        fault("text", "", check_body(&f.body.v, u))?;
    }
    if f.name.set {
        check_chars("name", &f.name.v)?;
    }
    for (attr, v) in [
        ("descr", &f.non_visual.descr),
        ("title", &f.non_visual.title),
    ] {
        if v.set {
            check_chars(attr, &v.v)?;
            fault(
                attr,
                &format!("{attr}: "),
                check_attr("a:CT_NonVisualDrawingProps", attr, &v.v),
            )?;
        }
    }
    check_picture(&f.pic, &mut fault)?;
    if html.set
        && let Err(err) = parse(&html.v)
    {
        bail!(wrap err; "html: {err}");
    }
    Ok(())
}

/// checkBody checks a plan's text body properties: each stored value
/// against its a:bodyPr attribute's type (a:ST_TextAnchoringType,
/// a:ST_TextWrappingType, a:ST_Coordinate32, a:ST_TextVerticalType,
/// a:ST_Angle, a:ST_TextColumnCount, a:ST_PositiveCoordinate32,
/// xsd:boolean, a:ST_TextVertOverflowType, a:ST_TextHorzOverflowType),
/// the autofit mode, and the scales against a:CT_TextNormalAutofit's
/// types, which need autofit shrink.
pub(crate) fn check_body(b: &BodySpec, u: &pptx_ops_prop::Units) -> Result<()> {
    let vals = b.attrs(u)?;
    for a in pptx_derive::BODY_ATTRS {
        let Some(v) = vals.get(*a) else {
            continue;
        };
        if let Err(err) = check_attr("a:CT_TextBodyProperties", a, v) {
            bail!(wrap err; "text {}: {err}", cli::snake(a));
        }
    }
    if b.autofit.set && !pptx_derive::AUTOFIT_ELEMS.contains_key(b.autofit.v.as_str()) {
        bail!(
            "text autofit {}: want none, shape (resize the shape to fit) or shrink (shrink text on overflow)",
            q(&b.autofit.v)
        );
    }
    for s in ["fontScale", "lnSpcReduction"] {
        let Some(v) = vals.get(s) else {
            continue;
        };
        if b.autofit.set && b.autofit.v != "shrink" {
            bail!("text {}: only with autofit shrink", cli::snake(s));
        }
        if let Err(err) = check_attr("a:CT_TextNormalAutofit", s, v) {
            bail!(wrap err; "text {}: {err}", cli::snake(s));
        }
    }
    Ok(())
}

/// lockName returns the a:picLocks attribute a plan's lock key names
/// (no_change_aspect is noChangeAspect), checked against the schema.
pub(crate) fn lock_name(key: &str) -> Option<String> {
    let name = cli::camel(key);
    if cli::snake(&name) != key {
        return None;
    }
    let typ = pptx_ops_edit::attr_type("a:CT_PictureLocking", &name)?;
    (typ == "xsd:boolean").then_some(name)
}

/// checkPicture checks a plan's picture fields (a schema fault of crop
/// or fill_rect through fault, as checkFields does): crop and fill rectangle
/// sides in a:ST_Percentage once rounded to 1000ths of a percent, the fill
/// mode's name, the lock flags against a:CT_PictureLocking, and that image
/// and svg name something. Whether a file or part is an image of the
/// right format is checked when the operation runs, against the deck.
pub(crate) fn check_picture(
    p: &PictureFields,
    fault: &mut dyn FnMut(&str, &str, Result<()>) -> Result<()>,
) -> Result<()> {
    for (name, v) in [("crop", p.crop), ("fill_rect", p.fill_rect)] {
        if !v.set {
            continue;
        }
        let pct = percents(v.v).map_err(|err| errorf!(wrap err; "{name}: {err}"))?;
        for (i, side) in pptx_derive::RECT_SIDES.into_iter().enumerate() {
            let r = check_attr("a:CT_RelativeRect", side, &itoa(pct[i]));
            fault(name, &format!("{name} {side} {}: ", format_num(v.v[i])), r)?;
        }
    }
    if p.fit.set && p.fit.v != "stretch" && p.fit.v != "tile" {
        bail!(
            "fit {}: want stretch (or tile, writable back unchanged only)",
            q(&p.fit.v)
        );
    }
    if p.locks.set {
        for n in p.locks.v.keys() {
            if lock_name(n).is_none() {
                bail!(
                    "locks: {} is not an a:picLocks flag (a:CT_PictureLocking)",
                    q(n)
                );
            }
        }
    }
    for (name, v) in [("image", &p.image), ("svg", &p.svg)] {
        if v.set && gostd::strings::trim_space(&v.v).is_empty() {
            bail!("{name}: empty; give a file or a part of the deck");
        }
    }
    if p.image.set && p.image.v == "none" {
        bail!("image: a picture needs an image; \"none\" is only for svg");
    }
    Ok(())
}

/// percents rounds [l, t, r, b] in percent to whole 1000ths of a percent,
/// the unit a:ST_Percentage stores.
pub(crate) fn percents(v: [f64; 4]) -> std::result::Result<[i64; 4], gostd::Error> {
    let mut out = [0i64; 4];
    for (o, x) in out.iter_mut().zip(v) {
        let y = (x * 1000.0).round();
        if y.is_nan() || y.abs() > f64::from(i32::MAX) {
            bail!("{} is out of range", format_num(x));
        }
        *o = y as i64;
    }
    Ok(out)
}

/// checkLength checks a length in the plan's units, rounded to whole EMU
/// as it would be stored, against the schema type of attr.
pub(crate) fn check_length(
    ctype: &str,
    attr: &str,
    u: &pptx_ops_prop::Units,
    v: f64,
) -> Result<()> {
    check_emu(ctype, attr, u.to_emu(v))
}

/// checkEMU checks a length in EMU, rounded to whole EMU as it would be
/// stored, against the schema type of attr, refusing before conversion a
/// value too large for an int64 (which would wrap).
pub(crate) fn check_emu(ctype: &str, attr: &str, x: f64) -> Result<()> {
    if x > (i64::MAX / 2) as f64 || x < (i64::MIN / 2) as f64 {
        let e = pptx_ops_edit::err_schema();
        bail!(wrap e; "{e}: {} EMU is out of range", format_float(x, 'g', -1, 64));
    }
    check_attr(ctype, attr, &itoa(pptx_derive::round_emu(x).0))
}

/// checkDelta checks a move's dx or dy (field) in the plan's units: in
/// EMU a whole number, since a stored offset is whole EMU and a move is
/// applied to it exactly; in any units no larger than a coordinate
/// (a:ST_Coordinate) can be, so that no arithmetic on it can overflow.
/// Whether the moved object still fits is known only with the deck.
pub(crate) fn check_delta(field: &str, u: &pptx_ops_prop::Units, v: Opt<f64>) -> Result<()> {
    if !v.set {
        return Ok(());
    }
    if u.0 == pptx_ops_prop::EMU && v.v != v.v.trunc() {
        bail!(
            "{field} {}: a length in EMU is a whole number",
            format_float(v.v, 'g', -1, 64)
        );
    }
    if let Err(err) = check_length("a:CT_Point2D", "x", u, v.v) {
        bail!(wrap err; "{field} {}: a move is at most what a coordinate holds: {err}", format_num(v.v));
    }
    Ok(())
}

/// checkChars refuses a string field (field names it) holding a
/// character XML 1.0 cannot store (xmlscan.InvalidCharAt: a control
/// character other than tab, line feed and carriage return, U+FFFE or
/// U+FFFF), in cli.CharFault's words. It runs in Compile, so the fault
/// is reported with the plan's other document-free faults.
pub(crate) fn check_chars(field: &str, s: &str) -> Result<()> {
    let msg = cli::char_fault(field, s);
    if msg.is_empty() {
        Ok(())
    } else {
        Err(gostd::errors::new(msg))
    }
}

/// checkGlue checks a glue reference's syntax and site index; the object
/// it names resolves when the operation runs.
pub(crate) fn check_glue(s: &str) -> Result<()> {
    if s == "none" {
        return Ok(());
    }
    let Some((obj, site)) = s.rsplit_once(':') else {
        bail!(
            "glue {}: want object:site, such as s12:3 or $cache:1, or none",
            q(s)
        );
    };
    if let Err(err) = check_attr("a:CT_Connection", "idx", site) {
        bail!(wrap err; "glue {}: site: {err}", q(s));
    }
    if let Some(raw) = obj.strip_prefix('#') {
        if let Err(err) = check_attr("a:CT_Connection", "id", raw) {
            bail!(wrap err; "glue {}: id: {err}", q(s));
        }
        return Ok(());
    }
    if pptx_ops_edit::parse_alias(obj).is_none() && !pptx_ops_edit::valid_object_id(obj) {
        bail!(
            "glue {}: {} is not an object on the connector's slide; want object:site as {} shows it, such as s12:3, s12~2:3 or $cache:1, or none",
            q(s),
            q(obj),
            cli::spell("pptx", "read")
        );
    }
    Ok(())
}

/// checkColor checks a plan colour: one kind, its value, components and
/// modifiers in the schema.
pub(crate) fn check_color(cs: &ColorSpec) -> Result<()> {
    if cs.xml.set {
        bail!("colour: xml goes with type, a fill shown as raw XML");
    }
    let none = [0i64; 3];
    let given = [
        (cs.scheme.set, "scheme", cs.scheme.v.as_str(), none),
        (
            cs.rgb.set,
            "srgb",
            cs.rgb.v.strip_prefix('#').unwrap_or(&cs.rgb.v),
            none,
        ),
        (cs.sys.set, "sys", cs.sys.v.as_str(), none),
        (cs.preset.set, "prst", cs.preset.v.as_str(), none),
        (cs.hsl.set, "hsl", "", cs.hsl.v),
        (cs.sc_rgb.set, "scrgb", "", cs.sc_rgb.v),
    ];
    let mut kinds = given.into_iter().filter(|g| g.0);
    let first = kinds.next();
    if kinds.next().is_some() {
        bail!("colour: give one of scheme, rgb, sys, preset, hsl, scrgb or hex");
    }
    if first.is_none() && !cs.hex.set {
        bail!("colour: give scheme or hex");
    }
    if cs.hex.set
        && !valid_hex(&gostd::strings::to_upper(
            cs.hex.v.strip_prefix('#').unwrap_or(&cs.hex.v),
        ))
    {
        bail!("colour: hex {} is not #RRGGBB", q(&cs.hex.v));
    }
    let Some((_, kind, val, comp)) = first else {
        if cs.mods.set {
            bail!("colour: modifiers go with scheme or rgb, not hex (hex is the displayed value)");
        }
        return Ok(());
    };
    let mut c = pptx_derive::Color {
        kind: kind.into(),
        val: val.into(),
        comp,
        ..Default::default()
    };
    if cs.mods.set {
        for raw in &cs.mods.v {
            c.mods.push(parse_mod(raw)?);
        }
    }
    if let Err(err) = pptx_ops_edit::check_slide_color(&c) {
        bail!(wrap err; "colour: {err}");
    }
    Ok(())
}

/// checkLine checks a plan outline's width, cap, dash, arrows and colour.
pub(crate) fn check_line(l: &LineSpec, u: &pptx_ops_prop::Units) -> Result<()> {
    if l.none {
        return Ok(());
    }
    if l.w.set
        && let Err(err) = check_length("a:CT_LineProperties", "w", u, l.w.v)
    {
        bail!(wrap err; "w {}: {err}", format_num(l.w.v));
    }
    if l.cap.set
        && let Err(err) = check_attr("a:CT_LineProperties", "cap", &l.cap.v)
    {
        bail!(wrap err; "cap: {err}");
    }
    if l.dash.set
        && l.dash.v != "custom"
        && let Err(err) = check_attr("a:CT_PresetLineDashProperties", "val", &l.dash.v)
    {
        bail!(wrap err; "dash: {err}");
    }
    for (name, spec) in [("head", &l.head), ("tail", &l.tail)] {
        if !spec.set {
            continue;
        }
        let a = parse_arrow(&spec.v).map_err(|err| errorf!(wrap err; "{name}: {err}"))?;
        for (attr, v) in [("type", &a.type_), ("w", &a.w), ("len", &a.len)] {
            if v.is_empty() {
                continue;
            }
            if let Err(err) = check_attr("a:CT_LineEndProperties", attr, v) {
                bail!(wrap err; "{name} {attr}: {err}");
            }
        }
    }
    if let Some(color) = &l.color
        && !color.type_.set
        && let Err(err) = check_color(color)
    {
        bail!(wrap err; "color: {err}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::any::Any;

    /// plan_fault returns the fault the plan's checks find in the plan of
    /// one op: the compile error, else, for object.set, the schema fault it
    /// records in Kept (refused by the operation where the object does not
    /// already hold the value; docs/contract.md section 10), else None.
    fn plan_fault(op: &str) -> Option<Error> {
        let plan = format!(r#"{{"ops": [{op}]}}"#);
        if let Err(err) = parse_plan(plan.as_bytes()).unwrap().compile() {
            return Some(err);
        }
        let p = parse_plan(plan.as_bytes()).unwrap();
        let s = (&*p.ops[0] as &dyn Any).downcast_ref::<SetSpec>()?;
        let mut kept = BTreeMap::new();
        let units = pptx_ops_prop::Units(p.units.clone());
        check_fields(
            &s.fields(),
            &units,
            &s.html,
            &mut pptx_ops_text::parse_edit,
            Some(&mut kept),
        )
        .unwrap();
        kept.into_values().next()
    }

    /// A value outside the schema type of the attribute it would be written
    /// to fails object.add's plan at compile, before the deck is opened,
    /// naming the field, the value and some valid values. For object.set the
    /// same fault is recorded by field in the operation's Kept.
    #[test]
    fn names_values_out_of_schema() {
        let set = |f: &str| format!(r#"{{"op": "object.set", "at": "slide1/s10", {f}}}"#);
        let add = r#"{"op": "object.add", "at": "slide1", "kind": "shape", "name": "x", "geom": "notAShape", "box": [1, 2, 3, 4]}"#;
        for (op, field, value, valid) in [
            (
                set(r#""geom": "notAShape""#),
                "geom",
                "notAShape",
                "rtTriangle",
            ),
            (add.to_string(), "geom", "notAShape", "rect"),
            (
                set(r#""line": {"dash": "foo"}"#),
                "line dash",
                "foo",
                "dashDot",
            ),
            (
                set(r#""line": {"cap": "round"}"#),
                "line cap",
                "round",
                "rnd",
            ),
            (
                set(r#""line": {"tail": "foo"}"#),
                "line tail type",
                "foo",
                "triangle",
            ),
            (
                set(r#""line": {"head": "triangle w=huge"}"#),
                "line head w",
                "huge",
                "med",
            ),
            (
                set(r#""line": {"head": "triangle len=huge"}"#),
                "line head len",
                "huge",
                "lg",
            ),
            (
                set(r#""line": {"w": 1600}"#),
                "line w 1600",
                "20320000",
                "20116800",
            ),
            (set(r#""line": {"w": -1}"#), "line w -1", "-12700", "from 0"),
            (
                set(r#""fill": {"scheme": "accent9"}"#),
                "fill: colour: scheme colour",
                "accent9",
                "accent1",
            ),
            (
                set(r#""fill": {"preset": "reddish"}"#),
                "fill: colour: prst colour",
                "reddish",
                "aliceBlue",
            ),
            (
                set(r#""fill": {"sys": "notASystemColour"}"#),
                "fill: colour: sys colour",
                "notASystemColour",
                "scrollBar",
            ),
            (
                set(r#""line": {"color": {"hsl": [21600000, 0, 0]}}"#),
                "line color: colour: hsl hue",
                "21600000",
                "21599999",
            ),
            (
                set(r#""fill": {"scheme": "accent1", "mods": [{"alpha": 100001}]}"#),
                "modifier alpha",
                "100001",
                "100000",
            ),
            (
                set(r#""fill": {"scheme": "accent1", "mods": [{"frob": 1}]}"#),
                "fill: colour",
                "frob",
                "tint",
            ),
            (
                set(r#""fill": {"scheme": "accent1", "mods": ["lumMod"]}"#),
                "modifier lumMod",
                "",
                "needs a value",
            ),
            (
                set(r#""from_glue": "s11:-1""#),
                "from_glue",
                "-1",
                "0 to 4294967295",
            ),
            (
                set(r#""box": [0, 0, -5, 10]"#),
                "box width -5",
                "-63500",
                "from 0",
            ),
        ] {
            let err = plan_fault(&op).unwrap_or_else(|| panic!("{op}: compiled"));
            let msg = err.to_string();
            assert!(
                msg.contains(field) && msg.contains(value) && msg.contains(valid),
                "{op}: {msg}\nwant {field}, {value} and {valid}"
            );
            if !value.is_empty() && field != "fill: colour" {
                assert!(
                    err.is(&pptx_ops_edit::err_schema()),
                    "{op}: {msg} does not wrap err_schema"
                );
            }
        }
    }

    /// phClr, valid only in a theme's style matrix, is refused as a slide
    /// colour wherever a plan gives one.
    #[test]
    fn refuses_the_placeholder_colour() {
        for op in [
            r#"{"op": "object.set", "at": "slide1/s10", "fill": {"scheme": "phClr"}}"#,
            r#"{"op": "object.set", "at": "slide1/s10", "fill": {"scheme": "phClr", "mods": [{"lumMod": 50000}]}}"#,
            r#"{"op": "object.set", "at": "slide1/s10", "line": {"color": {"scheme": "phClr"}}}"#,
            r#"{"op": "object.add", "at": "slide1", "kind": "shape", "name": "x", "geom": "rect", "box": [1, 2, 3, 4], "fill": {"scheme": "phClr"}}"#,
        ] {
            let msg = plan_fault(op).map(|e| e.to_string()).unwrap_or_default();
            assert!(
                msg.contains("phClr is the placeholder colour"),
                "{op}: {msg}"
            );
        }
    }

    /// Values the schema allows compile, including the tool's own words for
    /// shown-only values.
    #[test]
    fn accepts_schema_values() {
        for op in [
            r#"{"op": "object.set", "at": "slide1/s10", "geom": "custom"}"#,
            r#"{"op": "object.set", "at": "slide1/s10", "line": {"dash": "custom", "cap": "flat", "w": 1584, "head": "stealth w=lg len=sm"}}"#,
            r#"{"op": "object.set", "at": "slide1/s10", "fill": {"sys": "windowText", "mods": [{"lumMod": 50000}, "inv"]}}"#,
            r#"{"op": "object.set", "at": "slide1/s10", "fill": {"type": "gradFill"}}"#,
            r##"{"op": "object.set", "at": "slide1/s12", "from_glue": "#999:4", "to_glue": "none"}"##,
        ] {
            assert_eq!(plan_fault(op).map(|e| e.to_string()), None, "{op}");
        }
    }

    #[test]
    fn rounds_percents() {
        assert_eq!(
            percents([12.3456, -0.0005, 0.0, 100.0]).unwrap(),
            [12346, -1, 0, 100000]
        );
        assert_eq!(
            percents([0.0, 3e6, 0.0, 0.0]).unwrap_err().to_string(),
            "3000000 is out of range"
        );
    }
}
