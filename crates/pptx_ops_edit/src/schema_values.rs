/// ErrSchema is returned for a value outside the schema type of the
/// attribute it would be written to (schema.ErrSchema).
pub fn err_schema() -> gostd::Error {
    ooxml_schema::err_schema()
}

/// AttrType returns the simple type of attribute attr of complex type
/// ctype ("a:CT_LineProperties", "w"), from the generated tables
/// (schema.AttrType).
pub fn attr_type(ctype: &str, attr: &str) -> Option<String> {
    ooxml_schema::attr_type(ctype, attr).map(|t| t.to_string())
}

/// ChildType returns the complex type of child (a qualified name such as
/// "a:lumMod") in the tabulated complex type ctype (schema.ChildType).
pub fn child_type(ctype: &str, child: &str) -> Option<String> {
    ooxml_schema::child_type(ctype, child).map(|t| t.to_string())
}

/// Enum returns the enumeration of simple type typ (nil when it has none).
pub fn enum_(typ: &str) -> Vec<String> {
    ooxml_schema::enum_(typ)
        .iter()
        .map(|v| v.to_string())
        .collect()
}

/// CheckAttr checks v against the schema type of attribute attr of complex
/// type ctype (schema.CheckAttr). An attribute the tables do not hold
/// fails too, so that a codec never writes an attribute unchecked.
pub fn check_attr(ctype: &str, attr: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    ooxml_schema::check_attr(ctype, attr, v)
}

/// CheckValue checks v against simple type typ or an xsd: built-in
/// (schema.CheckValue).
pub fn check_value(typ: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    ooxml_schema::check_value(typ, v)
}

/// ColorType returns the complex type of a colour kind's element (scheme
/// is a:CT_SchemeColor), from the colour choice of CT_SolidColorFillProperties.
pub fn color_type(kind: &str) -> Option<String> {
    let el = pptx_derive::color_element(kind);
    if el.is_empty() {
        return None;
    }
    child_type("a:CT_SolidColorFillProperties", &format!("a:{el}"))
}

/// CheckColor checks a colour against the schema of its element: the
/// value (scheme, system or preset name, sRGB hex), a system colour's
/// lastClr, the hsl and scRGB components, and each modifier (a child the
/// colour type allows, with a val exactly when its type has one, in its
/// type's range). Errors wrap ErrSchema and name the part at fault.
pub fn check_color(c: &pptx_derive::Color) -> std::result::Result<(), gostd::Error> {
    let Some(ct) = color_type(&c.kind) else {
        gostd::bail!(wrap err_schema(); "{}: colour kind {}", err_schema(), gostd::fmt::q(&c.kind));
    };
    let (names, components) = pptx_derive::color_components(&c.kind);
    if components {
        for (a, v) in names.iter().zip(c.comp) {
            check_attr(&ct, a, &v.to_string())
                .map_err(|err| gostd::errorf!(wrap err; "{} {a}: {err}", c.kind))?;
        }
    } else {
        check_attr(&ct, "val", &c.val)
            .map_err(|err| gostd::errorf!(wrap err; "{} colour: {err}", c.kind))?;
        if !c.last_clr.is_empty() {
            check_attr(&ct, "lastClr", &c.last_clr)
                .map_err(|err| gostd::errorf!(wrap err; "{} lastClr: {err}", c.kind))?;
        }
    }
    for m in &c.mods {
        let Some(mt) = child_type(&ct, &format!("a:{}", m.name)) else {
            let slots = ooxml_schema::slots(&ct).unwrap_or_default();
            let names: Vec<_> = slots
                .iter()
                .flat_map(|s| s.names)
                .map(|n| n.local)
                .filter(|&n| n != "extLst")
                .collect();
            gostd::bail!(wrap err_schema(); "{}: {} is not a colour modifier (want one of {})", err_schema(), gostd::fmt::q(&m.name), ooxml_schema::list_some(&names));
        };
        match (attr_type(&mt, "val").is_some(), m.val.is_empty()) {
            (true, true) => {
                gostd::bail!(wrap err_schema(); "{}: modifier {} needs a value", err_schema(), m.name)
            }
            (false, false) => {
                gostd::bail!(wrap err_schema(); "{}: modifier {} takes no value", err_schema(), m.name)
            }
            (true, false) => check_attr(&mt, "val", &m.val)
                .map_err(|err| gostd::errorf!(wrap err; "modifier {}: {err}", m.name))?,
            (false, true) => {}
        }
    }
    Ok(())
}

gostd::sentinel! {
    /// ErrPlaceholderColor is returned for the scheme colour phClr outside a
    /// theme's style matrix.
    pub fn err_placeholder_color = "phClr is the placeholder colour of theme style matrices, not a slide colour; give a scheme colour such as accent1"
}

/// CheckSlideColor checks a colour written on a slide: CheckColor, and
/// not phClr. phClr is in a:ST_SchemeColorVal, but means "the colour the
/// style reference supplies" and is valid only inside a theme's
/// fillStyleLst, lnStyleLst, effectStyleLst and bgFillStyleLst.
pub fn check_slide_color(c: &pptx_derive::Color) -> std::result::Result<(), gostd::Error> {
    if c.kind == "scheme" && c.val == "phClr" {
        return Err(err_placeholder_color());
    }
    check_color(c)
}
