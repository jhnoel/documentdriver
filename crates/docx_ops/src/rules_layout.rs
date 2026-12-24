use crate::*;
use std::rc::Rc;

/// sectionBreaks are the section break types the layout ops write.
pub(crate) static SECTION_BREAKS: &[&str] = &[
    "nextPage",
    "continuous",
    "oddPage",
    "evenPage",
    "nextColumn",
];

/// sectioned is an op with a section address (optional in
/// section.set_first_page only).
pub(crate) trait Sectioned {}

impl<T: Sectioned> Sectioned for Rc<T> {}

/// sectionOf returns the section address held by section specs, or nil.
pub(crate) fn section_of(s: &dyn std::any::Any) -> Option<&SectionAddress> {
    if let Some(x) = s.downcast_ref::<SetFirstPageMode>() {
        return x.at.as_ref();
    }
    if let Some(x) = s.downcast_ref::<SetHeader>() {
        return Some(&x.at);
    }
    if let Some(x) = s.downcast_ref::<SetFooter>() {
        return Some(&x.at);
    }
    if let Some(x) = s.downcast_ref::<ClearHeader>() {
        return Some(&x.at);
    }
    s.downcast_ref::<ClearFooter>().map(|x| &x.at)
}

/// fault is a broken rule's message and path, as rule_x's explain returns
/// them.
pub(crate) fn fault(msg: impl Into<String>, path: impl Into<String>) -> (String, String) {
    (msg.into(), path.into())
}

/// not_one_of reports whether v is present and not one of names.
pub(crate) fn not_one_of(v: &Option<String>, names: &[&str]) -> bool {
    v.as_ref().is_some_and(|v| !names.contains(&v.as_str()))
}

pub(crate) const SECTION_MSG: &str = "at must be a section address: section:<paraId> (as read shows it), section:final, section:N (N from 1) or section:$name";

/// badSection reports whether a given section address is malformed.
pub(crate) fn bad_section(at: Option<&SectionAddress>) -> bool {
    at.is_some_and(|at| !at.valid())
}

/// sectionRules is the one check of the header, footer and first-page ops.
pub(crate) fn section_rules<T: 'static + Sectioned>(example: &str) -> Vec<Rule> {
    vec![rule(
        SECTION_MSG,
        "at",
        |t: &T| bad_section(section_of(t)),
        example,
    )]
}

pub(crate) fn set_header_rules() -> Vec<Rule> {
    let mut rules =
        section_rules::<SetHeader>(r#"{"op":"header.set","at":"section:0","html":"<p>x</p>"}"#);
    rules.push(delete_rule(
        false,
        |h: &SetHeader| h.delete.clone(),
        r#"{"op":"header.set","at":"section:1","html":"<p>x</p>","delete":["0000000A/opaque:0"]}"#,
    ));
    rules
}

pub(crate) fn set_footer_rules() -> Vec<Rule> {
    let mut rules =
        section_rules::<SetFooter>(r#"{"op":"footer.set","at":"section:0","html":"<p>x</p>"}"#);
    rules.push(delete_rule(
        false,
        |f: &SetFooter| f.delete.clone(),
        r#"{"op":"footer.set","at":"section:1","html":"<p>x</p>","delete":["0000000A/opaque:0"]}"#,
    ));
    rules
}

pub(crate) fn set_page_margins_rules() -> Vec<Rule> {
    vec![
        rule(
            SECTION_MSG,
            "at",
            |m: &SetPageMargins| bad_section(m.at.as_ref()),
            r#"{"op":"section.set_margins","at":"section:0","top":72}"#,
        ),
        rule_x(
            MARGIN_MSG,
            |m: &SetPageMargins| {
                let margins = [
                    (&m.top, "top"),
                    (&m.right, "right"),
                    (&m.bottom, "bottom"),
                    (&m.left, "left"),
                    (&m.header, "header"),
                    (&m.footer, "footer"),
                    (&m.gutter, "gutter"),
                ];
                margins
                    .iter()
                    .find(|(v, _)| over_length(v.as_ref()))
                    .map(|(_, local)| fault(MARGIN_MSG, *local))
            },
            r#"{"op":"section.set_margins","at":"section:1","top":1600}"#,
        ),
        rule(
            "section.set_margins requires a margin",
            "",
            |m: &SetPageMargins| {
                [
                    &m.top, &m.right, &m.bottom, &m.left, &m.header, &m.footer, &m.gutter,
                ]
                .iter()
                .all(|v| v.is_none())
            },
            r#"{"op":"section.set_margins","at":"section:1"}"#,
        ),
    ]
}

pub(crate) fn set_section_boundary_rules() -> Vec<Rule> {
    vec![
        rule(
            "removing a boundary cannot set break_type",
            "break_type",
            |b: &SetSectionBoundary| b.remove && b.break_type.is_some(),
            r#"{"op":"section.set_boundary","at":"0000000A","remove":true,"break_type":"nextPage"}"#,
        ),
        rule(
            "unsupported section break_type",
            "break_type",
            |b: &SetSectionBoundary| not_one_of(&b.break_type, SECTION_BREAKS),
            r#"{"op":"section.set_boundary","at":"0000000A","break_type":"nextpage"}"#,
        ),
    ]
}

/// maxLength is Word's largest length, in twips: 1584 points (22
/// inches), its largest page; the schema's twips measures are wider
/// (unsigned long), and a longer spacing, margin or page is not one Word
/// stores.
pub(crate) const MAX_LENGTH: i64 = 31680;

/// The messages of the length bounds.
pub(crate) const SPACING_MSG: &str =
    "space_before and space_after must be between 0 and 1584 points";

pub(crate) const INDENT_MSG: &str =
    "indent_left, indent_right and first_line_indent must be between -1584 and 1584 points";

/// The limit of a multiple is maxLength in 240ths of a line.
pub(crate) const LINE_SPACING_MSG: &str =
    "an exact or at_least line_spacing must be between 0 and 1584 points";

pub(crate) const LINE_MULTIPLE_MSG: &str = "a multiple line_spacing must be greater than 0 (at least 1/240, what a document stores) and at most 132 lines";

pub(crate) const MARGIN_MSG: &str = "page margins must be between 0 and 1584 points";

pub(crate) const FONT_SIZE_MSG: &str =
    "font_size must be a multiple of 0.5 between 1 and 1638 points";

/// overLength reports whether points are present and longer than Word's
/// largest length.
pub(crate) fn over_length(p: Option<&Points>) -> bool {
    p.is_some_and(|p| p.0 > MAX_LENGTH)
}

/// lineUnits is a line-spacing multiple in 240ths of a line, the nearest.
pub(crate) fn line_units(multiple: f64) -> f64 {
    (multiple * 240.0).round()
}

/// badMultiple reports whether a line-spacing multiple lies outside the
/// range a line height is stored in.
pub(crate) fn bad_multiple(multiple: f64) -> bool {
    line_units(multiple) < 1.0 || multiple * 240.0 > MAX_LENGTH as f64
}

/// fontSizeStored reports whether a font size is one w:sz stores as
/// given: whole half-points (w:ST_HpsMeasure) from 1 to 1638 points,
/// Word's range (the schema's is wider). A size between half-points would
/// be stored rounded, so read would show another value.
pub(crate) fn font_size_stored(p: Points) -> bool {
    p.0 % 10 == 0 && (20..=32760).contains(&p.0)
}

/// badLength reports whether points are present and outside 1 to 31680.
pub(crate) fn bad_length(p: Option<&Points>) -> bool {
    p.is_some_and(|p| p.0 <= 0 || p.0 > 31680)
}

pub(crate) fn set_section_layout_rules() -> Vec<Rule> {
    vec![
        rule(
            SECTION_MSG,
            "at",
            |l: &SetSectionLayout| bad_section(l.at.as_ref()),
            r#"{"op":"section.set_layout","at":"1","orientation":"landscape"}"#,
        ),
        rule(
            "page_size must be letter/legal/a4/a3/a5",
            "page_size",
            |l: &SetSectionLayout| not_one_of(&l.page_size, &["letter", "legal", "a4", "a3", "a5"]),
            r#"{"op":"section.set_layout","page_size":"A9"}"#,
        ),
        rule(
            "page_size conflicts with width/height",
            "page_size",
            |l: &SetSectionLayout| {
                l.page_size.is_some() && (l.width.is_some() || l.height.is_some())
            },
            r#"{"op":"section.set_layout","page_size":"a4","width":595,"height":842}"#,
        ),
        rule_x(
            "width and height must be supplied together",
            |l: &SetSectionLayout| {
                let msg = "width and height must be supplied together";
                match (&l.width, &l.height) {
                    (Some(_), None) => Some(fault(msg, "height")),
                    (None, Some(_)) => Some(fault(msg, "width")),
                    _ => None,
                }
            },
            r#"{"op":"section.set_layout","width":612}"#,
        ),
        rule_x(
            "page dimensions must be >0 and <=1584 points",
            |l: &SetSectionLayout| {
                let msg = "page dimensions must be >0 and <=1584 points";
                if bad_length(l.width.as_ref()) {
                    return Some(fault(msg, "width"));
                }
                bad_length(l.height.as_ref()).then(|| fault(msg, "height"))
            },
            r#"{"op":"section.set_layout","width":612,"height":2000}"#,
        ),
        rule(
            "orientation must be portrait/landscape",
            "orientation",
            |l: &SetSectionLayout| not_one_of(&l.orientation, &["portrait", "landscape"]),
            r#"{"op":"section.set_layout","orientation":"wide"}"#,
        ),
        rule(
            "columns must be between 1 and 45",
            "columns",
            |l: &SetSectionLayout| l.columns.is_some_and(|c| c.0 == 0 || c.0 > 45),
            r#"{"op":"section.set_layout","columns":46}"#,
        ),
        rule(
            "column_spacing must be between 0 and 1584 points",
            "column_spacing",
            |l: &SetSectionLayout| l.column_spacing.is_some_and(|s| s.0 < 0 || s.0 > 31680),
            r#"{"op":"section.set_layout","column_spacing":1600}"#,
        ),
        rule_x(
            "column_widths requires 1..45 positive widths of at most 1584 points",
            |l: &SetSectionLayout| {
                let msg = "column_widths requires 1..45 positive widths of at most 1584 points";
                let ws = l.column_widths.as_ref()?;
                if ws.is_empty() || ws.len() > 45 {
                    return Some(fault(msg, "column_widths"));
                }
                ws.iter()
                    .position(|w| bad_length(Some(w)))
                    .map(|i| fault(msg, format!("column_widths[{i}]")))
            },
            r#"{"op":"section.set_layout","column_widths":[200,0]}"#,
        ),
        rule(
            "columns must match column_widths length",
            "columns",
            |l: &SetSectionLayout| matches!((&l.columns, &l.column_widths), (Some(c), Some(ws)) if c.0 != ws.len() as u64),
            r#"{"op":"section.set_layout","columns":3,"column_widths":[200,200]}"#,
        ),
        rule(
            "unsupported section break_type",
            "break_type",
            |l: &SetSectionLayout| not_one_of(&l.break_type, SECTION_BREAKS),
            r#"{"op":"section.set_layout","break_type":"page"}"#,
        ),
        rule(
            "unsupported page_number_format",
            "page_number_format",
            |l: &SetSectionLayout| {
                not_one_of(
                    &l.page_number_format,
                    &[
                        "decimal",
                        "upperRoman",
                        "lowerRoman",
                        "upperLetter",
                        "lowerLetter",
                    ],
                )
            },
            r#"{"op":"section.set_layout","page_number_format":"roman"}"#,
        ),
        rule(
            "page_number_continue only accepts true; use page_number_start to restart",
            "page_number_continue",
            |l: &SetSectionLayout| l.page_number_continue == Some(false),
            r#"{"op":"section.set_layout","page_number_continue":false}"#,
        ),
        rule(
            "page_number_start must be between 1 and 2147483647",
            "page_number_start",
            |l: &SetSectionLayout| bad_id(l.page_number_start.as_ref()),
            r#"{"op":"section.set_layout","page_number_start":0}"#,
        ),
        rule(
            "page_number_start conflicts with page_number_continue",
            "page_number_start",
            |l: &SetSectionLayout| {
                l.page_number_start.is_some() && is_true(l.page_number_continue.as_ref())
            },
            r#"{"op":"section.set_layout","page_number_start":3,"page_number_continue":true}"#,
        ),
        rule(
            "section.set_layout requires a property",
            "",
            |l: &SetSectionLayout| {
                l.page_size.is_none()
                    && l.width.is_none()
                    && l.orientation.is_none()
                    && l.columns.is_none()
                    && l.column_spacing.is_none()
                    && l.column_widths.is_none()
                    && l.column_separator.is_none()
                    && l.break_type.is_none()
                    && l.page_number_format.is_none()
                    && l.page_number_start.is_none()
                    && l.page_number_continue.is_none()
            },
            r#"{"op":"section.set_layout","at":"section:2"}"#,
        ),
    ]
}
