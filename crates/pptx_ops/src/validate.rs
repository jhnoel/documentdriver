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
    let mut fault = |field: &str, r: Result<()>| -> Result<()> {
        let Err(err) = r else {
            return Ok(());
        };
        if let Some(kept) = kept.as_deref_mut()
            && is_kept(&err)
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
        fault("geom", check_token(pptx_show::SHAPE, &f.geom.v, "geom"))?;
    }
    if f.adj.set {
        for (name, v) in &f.adj.v {
            let fmla = adj_formula(name, v)?;
            for (attr, v) in [("name", name), ("fmla", &fmla)] {
                let r = check_attr("a:CT_GeomGuide", attr, v);
                fault(
                    "adj",
                    r.map_err(|e| errorf!(wrap e; "adj: {} is no value of {name}", q(v))),
                )?;
            }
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
                check_length(typ, attr, u, b, "box").map_err(|e| in_part(e, "box", name)),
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
                check_length("a:CT_Point2D", attr, u, x, name).map_err(|e| in_part(e, name, attr)),
            )?;
        }
    }
    if f.first.set && f.first.v != "h" && f.first.v != "v" {
        bail!("first {}: want h or v", q(&f.first.v));
    }
    for (name, spec) in [("from_glue", &f.start), ("to_glue", &f.end)] {
        if spec.set {
            fault(
                name,
                check_glue(&spec.v).map_err(|e| errorf!(wrap e; "{name}: {e}")),
            )?;
        }
    }
    if let Some(color) = &f.fill.v.color {
        fault("fill", check_color(color, "fill"))?;
    }
    if f.line.set {
        fault("line", check_line(&f.line.v, u))?;
    }
    if f.body.set {
        fault("text_block", check_body(&f.body.v, u))?;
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
                check_attr("a:CT_NonVisualDrawingProps", attr, &v.v)
                    .map_err(|e| errorf!(wrap e; "{attr}: {} is no text it can have", q(&v.v))),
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

/// in_part names the part of the field at path a length's fault is about:
/// "box: -5 ..." becomes "box: width -5 ...".
fn in_part(err: Error, path: &str, part: &str) -> Error {
    let msg = err.to_string();
    let rest = msg.strip_prefix(&format!("{path}: ")).unwrap_or(&msg);
    errorf!(wrap err; "{path}: {part} {rest}")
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
    fault: &mut dyn FnMut(&str, Result<()>) -> Result<()>,
) -> Result<()> {
    for (name, v) in [("crop", p.crop), ("fill_rect", p.fill_rect)] {
        if !v.set {
            continue;
        }
        for ((x, attr), side) in
            v.v.given()
                .into_iter()
                .zip(pptx_derive::RECT_SIDES)
                .zip(cli::SIDES)
        {
            let Some(x) = x else {
                continue;
            };
            let bad =
                |e: Error| errorf!(wrap e; "{name}.{side}: {} is out of range", format_num(x));
            let pct = percent(x).map_err(bad)?;
            let r = check_attr("a:CT_RelativeRect", attr, &itoa(pct)).map_err(bad);
            fault(name, r)?;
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
                    "locks: {} is not a lock a picture has, such as no_change_aspect",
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

/// percent rounds a percentage to whole 1000ths of a percent, the unit
/// a:ST_Percentage stores.
fn percent(x: f64) -> Result<i64> {
    let y = (x * 1000.0).round();
    if y.is_nan() || y.abs() > f64::from(i32::MAX) {
        bail!("{} is out of range", format_num(x));
    }
    Ok(y as i64)
}

/// sides_over returns the sides given, in percent, set over those now held,
/// in 1000ths of a percent (0 where there are none).
pub(crate) fn sides_over(given: &cli::Sides, now: Option<[i64; 4]>) -> Result<[i64; 4]> {
    let mut out = now.unwrap_or_default();
    for (o, x) in out.iter_mut().zip(given.given()) {
        if let Some(x) = x {
            *o = percent(x)?;
        }
    }
    Ok(out)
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
            "{field}: {} is not a whole number, as a length in EMU is",
            format_float(v.v, 'g', -1, 64)
        );
    }
    check_length("a:CT_Point2D", "x", u, v.v, field)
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
            "{}: want object:site, such as s12:3 or $cache:1, or none",
            q(s)
        );
    };
    if let Err(err) = check_attr("a:CT_Connection", "idx", site) {
        bail!(wrap err; "{} is not a site of {obj}: want its index, from 0", q(site));
    }
    if let Some(raw) = obj.strip_prefix('#') {
        if let Err(err) = check_attr("a:CT_Connection", "id", raw) {
            bail!(wrap err; "{} is not an object's id", q(raw));
        }
        return Ok(());
    }
    if pptx_ops_edit::parse_alias(obj).is_none() && !pptx_ops_edit::valid_object_id(obj) {
        bail!(
            "{}: {} is not an object on the connector's slide; want object:site as {} shows it, such as s12:3, s12~2:3 or $cache:1, or none",
            q(s),
            q(obj),
            cli::spell("pptx", "read")
        );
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
        match parse_plan(plan.as_bytes()).map(|mut p| p.compile()) {
            Err(err) | Ok(Err(err)) => return Some(err),
            Ok(Ok(_)) => {}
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
        for (op, want) in [
            (
                set(r#""geom": "notAShape""#),
                r##"geom: "notAShape" is not one of the 187 values; near it are notched_right_arrow, math_not_equal"##,
            ),
            (
                add.to_string(),
                r##"invalid_operation ops[0].geom: "notAShape" is not one of the 187 values; near it are notched_right_arrow, math_not_equal"##,
            ),
            (
                set(r#""line": {"dash": "foo"}"#),
                r##"line.dash: "foo" is not one of solid, dot, dash, lg_dash, dash_dot, lg_dash_dot, lg_dash_dot_dot, sys_dash, sys_dot, sys_dash_dot, sys_dash_dot_dot"##,
            ),
            (
                set(r#""line": {"cap": "round"}"#),
                r##"line.cap: "round" is not one of rnd, sq, flat"##,
            ),
            (
                set(r#""line": {"end": "foo"}"#),
                r##"line.end: "foo" is not one of none, triangle, stealth, diamond, oval, arrow"##,
            ),
            (
                set(r#""line": {"begin": {"arrow": "triangle", "size": "huge"}}"#),
                r##"line.begin.size: "huge" is not one of small, medium, large"##,
            ),
            (
                set(r#""line": {"begin": {"arrow": "triangle", "size": {"length": "lg"}}}"#),
                r##"invalid_operation ops[0].line.begin.size: "lg" is not one of small, medium, large"##,
            ),
            (
                set(r#""line": {"width": 1600}"#),
                r##"line.width: 1600 is not from 0 to 1584"##,
            ),
            (
                set(r#""line": {"width": -1}"#),
                r##"invalid_operation ops[0].line.width: width -1 is negative"##,
            ),
            (
                set(r#""line": {"color": "red"}"#),
                r##"line.color: "red" is not a colour: want #RRGGBB, RRGGBB or #RGB"##,
            ),
            (
                set(r#""fill": "red""#),
                r##"fill: "red" is not a colour: want #RRGGBB, RRGGBB or #RGB"##,
            ),
            (
                set(r#""fill": "FF000""#),
                r##"fill: "FF000" is not a colour: want #RRGGBB, RRGGBB or #RGB"##,
            ),
            (
                set(r#""fill": {"scheme": "accent9"}"#),
                r##"fill.scheme: "accent9" is not one of bg1, tx1, bg2, tx2, accent1, accent2, accent3, accent4, accent5, accent6, hlink, fol_hlink, dk1, lt1, dk2, lt2"##,
            ),
            (
                set(r#""fill": {"preset": "reddish"}"#),
                r##"fill.preset: "reddish" is not one of the 190 values"##,
            ),
            (
                set(r#""fill": {"sys": "notASystemColour"}"#),
                r##"fill.sys: "notASystemColour" is not one of the 30 values"##,
            ),
            (
                set(r#""line": {"color": {"hsl": [21600000, 0, 0]}}"#),
                r##"line.color.hsl[0]: 21600000 is not a whole number from 0 to 21599999"##,
            ),
            (
                set(r#""fill": {"scheme": "accent1", "mods": [{"alpha": 100001}]}"#),
                r##"fill.mods[0].alpha: 100001 is not a whole number from 0 to 100000"##,
            ),
            (
                set(r#""fill": {"scheme": "accent1", "mods": [{"frob": 1}]}"#),
                r##"fill.mods[0]: "frob" is not one of the 28 values"##,
            ),
            (
                set(r#""fill": {"scheme": "accent1", "mods": ["inv", "lum_mod"]}"#),
                r##"fill.mods[1]: modifier lum_mod needs a value, such as {"lum_mod": 50000}"##,
            ),
            (
                set(r#""from_glue": "s11:-1""#),
                r##"from_glue: "-1" is not a site of s11: want its index, from 0"##,
            ),
            (
                set(r#""box": [0, 0, -5, 10]"#),
                r##"box: width -5 is not from 0 to 2147483647"##,
            ),
            (
                set(r#""text_block": {"valign": "ctr"}"#),
                r##"invalid_operation ops[0].text_block.valign: "ctr" is not one of top, middle, bottom, justify, distributed"##,
            ),
            (
                set(r#""text_block": {"wrap": "word"}"#),
                r##"text_block.wrap: "word" is not one of none, square"##,
            ),
            (
                set(r#""text_block": {"insets": {"top": 1e12}}"#),
                r##"text_block.insets.top: 1000000000000 is not from -169093.2 to 169093.2"##,
            ),
            (
                set(r#""text_block": {"num_col": 17}"#),
                r##"text_block.num_col: 17 is not a whole number from 1 to 16"##,
            ),
        ] {
            let err = plan_fault(&op).unwrap_or_else(|| panic!("{op}: compiled"));
            assert_eq!(err.to_string(), want, "{op}");
            // A fault that refuses the plan at once has its code and path.
            let at_once = want.starts_with("invalid_operation ops[0]");
            assert!(at_once || is_kept(&err), "{op}: {err}");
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
            r#"{"op": "object.set", "at": "slide1/s10", "line": {"dash": "custom", "cap": "flat", "width": 1584, "begin": {"arrow": "stealth", "size": {"width": "large", "length": "small"}}, "end": "none"}}"#,
            r#"{"op": "object.set", "at": "slide1/s10", "fill": {"sys": "windowText", "mods": [{"lumMod": 50000}, "inv"]}}"#,
            r#"{"op": "object.set", "at": "slide1/s10", "fill": {"type": "gradFill"}}"#,
            r#"{"op": "object.set", "at": "slide1/s10", "geom": "round_rect", "fill": {"sys": "window_text", "mods": [{"lum_mod": 50000}]}, "text_block": {"valign": "justify", "insets": 0, "vert": "word_art_vert"}}"#,
            r##"{"op": "object.set", "at": "slide1/s10", "fill": "#F00", "line": {"color": {"hex": "ff0000", "mods": ["inv"]}}}"##,
            r#"{"op": "object.set", "at": "slide1/s10", "crop": {"left": 10}, "fill_rect": 0}"#,
            r##"{"op": "object.set", "at": "slide1/s12", "from_glue": "#999:4", "to_glue": "none"}"##,
        ] {
            assert_eq!(plan_fault(op).map(|e| e.to_string()), None, "{op}");
        }
    }

    #[test]
    fn rounds_percents() {
        assert_eq!(
            [12.3456, -0.0005, 0.0].map(|x| percent(x).ok()),
            [Some(12346), Some(-1), Some(0)]
        );
        let top = cli::Sides {
            top: Some(5.0),
            ..Default::default()
        };
        assert_eq!(
            sides_over(&top, Some([1, 2, 3, 4])).unwrap(),
            [1, 5000, 3, 4]
        );
        assert_eq!(
            percent(3e6).unwrap_err().to_string(),
            "3000000 is out of range"
        );
    }
}
