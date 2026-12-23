use crate::*;
use ooxml_xmlscan::escape_attr;

/// theme_xml returns a theme part of the look: name, its colours, its two
/// fonts and a plain format scheme (flat fills, thin lines, no effects),
/// so that nothing in the deck has a gradient or a shadow it was not given.
pub(crate) fn theme_xml(name: &str, look: &Look) -> String {
    let accents: String = (1..)
        .zip(&look.accents)
        .map(|(i, c)| format!(r#"<a:accent{i}><a:srgbClr val="{c}"/></a:accent{i}>"#))
        .collect();
    let font = |tag: &str, face: &str| {
        // The PANOSE number lets a program without Calibri choose a humanist
        // sans serif in its place; that of another font is not known here.
        let panose = match face {
            FONT => r#" panose="020F0502020204030204""#,
            _ => "",
        };
        format!(
            r#"<a:{tag}><a:latin typeface="{}"{panose}/><a:ea typeface=""/><a:cs typeface=""/></a:{tag}>"#,
            escape_attr(face, b'"')
        )
    };
    format!(
        concat!(
            "{decl}<a:theme xmlns:a=\"{ns}\" name=\"{name}\"><a:themeElements>",
            r#"<a:clrScheme name="{name}"><a:dk1><a:srgbClr val="1C2430"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1>"#,
            r#"<a:dk2><a:srgbClr val="22324A"/></a:dk2><a:lt2><a:srgbClr val="F1F4F8"/></a:lt2>{accents}"#,
            r#"<a:hlink><a:srgbClr val="1F5BB5"/></a:hlink><a:folHlink><a:srgbClr val="6A4BA3"/></a:folHlink></a:clrScheme>"#,
            r#"<a:fontScheme name="{name}">{major}{minor}</a:fontScheme><a:fmtScheme name="{name}">"#,
            "<a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst>",
            "<a:lnStyleLst>{thin}{medium}{thick}</a:lnStyleLst>",
            "<a:effectStyleLst>{effect}{effect}{effect}</a:effectStyleLst>",
            "<a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst>",
            "</a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>\n"
        ),
        decl = DECL,
        ns = pptx_derive::DML[0],
        name = name,
        accents = accents,
        major = font("majorFont", &look.heading),
        minor = font("minorFont", &look.body),
        fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#,
        thin = line(9525),
        medium = line(12700),
        thick = line(19050),
        effect = "<a:effectStyle><a:effectLst/></a:effectStyle>",
    )
}

/// line returns a line style of the theme, w EMU wide.
fn line(w: i64) -> String {
    format!(
        r#"<a:ln w="{w}" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:prstDash val="solid"/><a:miter lim="800000"/></a:ln>"#
    )
}
