use crate::*;
use gostd::strconv::quote;

/// canonicalLaTeX is replace_equation's LaTeX in the canonical form the
/// plan's canonical JSON holds (math.CanonicalLaTeX), or why it is not an
/// equation the engine can write. The docx CLI takes equations as LaTeX
/// only (docxdriver's replace_equation took MathML).
///
/// The grammar is display math unless display is false. With display
/// unset the operation keeps the target equation's form, which is known
/// only when the plan is applied, so the plan accepts what display math
/// accepts (a superset: it adds lines separated by \\ at the top level);
/// applying such LaTeX to an inline equation is refused then.
pub(crate) fn canonical_la_te_x(e: &ReplaceEquation) -> std::result::Result<String, gostd::Error> {
    docx_math::canonical_la_te_x(&e.la_te_x, e.display.unwrap_or(true))
}

/// normalizeEquation canonicalises an equation's LaTeX when it parses.
pub(crate) fn normalize_equation(s: &mut dyn Spec) {
    if let Some(e) = spec_as_mut::<ReplaceEquation>(s)
        && let Ok(l) = canonical_la_te_x(e)
    {
        e.la_te_x = l;
    }
}

/// isZero reports whether an optional whole number is present and zero.
pub(crate) fn is_zero(p: Option<&Whole>) -> bool {
    p.is_some_and(|p| p.0 == 0)
}

pub(crate) fn replace_equation_rules() -> Vec<Rule> {
    vec![
        rule_x(
            "latex is LaTeX the equation converter reads (display math unless display is false)",
            |e: &ReplaceEquation| {
                canonical_la_te_x(e)
                    .err()
                    .map(|err| fault(err.to_string(), "latex"))
            },
            r#"{"op":"equation.replace","at":"0000000A","latex":"\\frac{a}"}"#,
        ),
        rule(
            "equation must be positive (1-based)",
            "at",
            |e: &ReplaceEquation| e.at.n == Some(0),
            r#"{"op":"equation.replace","at":"0000000A/equation:0","latex":"x^2"}"#,
        ),
    ]
}

pub(crate) fn delete_equation_rules() -> Vec<Rule> {
    vec![rule(
        "equation must be positive (1-based)",
        "at",
        |e: &DeleteEquation| e.at.n == Some(0),
        r#"{"op":"equation.delete","at":"0000000A/equation:0"}"#,
    )]
}

pub(crate) fn replace_text_rules() -> Vec<Rule> {
    vec![
        rule(
            "select must be non-empty",
            "select",
            |r: &ReplaceText| r.select.is_empty(),
            r#"{"op":"text.replace","at":"0000000A","select":"","with":"y"}"#,
        ),
        rule(
            "occurrence must be positive",
            "occurrence",
            |r: &ReplaceText| is_zero(r.occurrence.as_ref()),
            r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":0}"#,
        ),
        rule(
            "occurrence and all exclude each other",
            "all",
            |r: &ReplaceText| r.all && r.occurrence.is_some(),
            r#"{"op":"text.replace","at":"0000000A","select":"x","with":"y","occurrence":1,"all":true}"#,
        ),
    ]
}

pub(crate) fn replace_paragraph_rules() -> Vec<Rule> {
    vec![delete_rule(
        true,
        |r: &ReplaceParagraph| r.delete.clone(),
        r#"{"op":"paragraph.replace","at":"0000000A","html":"x","delete":["0000000A/table:1"]}"#,
    )]
}

pub(crate) fn insert_text_rules() -> Vec<Rule> {
    vec![
        rule(
            "text.insert takes with (plain text) or html (text, <footnote> and <endnote>)",
            "with",
            |i: &InsertText| i.with.is_none() && i.html.is_none(),
            r#"{"op":"text.insert","at":"0000000A","position":"after"}"#,
        ),
        rule(
            "with and html exclude each other; choose one",
            "html",
            |i: &InsertText| i.with.is_some() && i.html.is_some(),
            r#"{"op":"text.insert","at":"0000000A","position":"after","with":"y","html":"y"}"#,
        ),
        rule(
            "select must be non-empty; omit it to insert at the start or end of the paragraph",
            "select",
            |i: &InsertText| i.select.as_deref() == Some(""),
            r#"{"op":"text.insert","at":"0000000A","select":"","position":"after","with":"y"}"#,
        ),
        rule(
            "occurrence must be positive",
            "occurrence",
            |i: &InsertText| is_zero(i.occurrence.as_ref()),
            r#"{"op":"text.insert","at":"0000000A","select":"x","occurrence":0,"position":"after","with":"y"}"#,
        ),
        rule(
            "occurrence requires select",
            "occurrence",
            |i: &InsertText| i.occurrence.is_some() && i.select.is_none(),
            r#"{"op":"text.insert","at":"0000000A","occurrence":1,"position":"after","with":"y"}"#,
        ),
    ]
}

pub(crate) fn revise_text_rules() -> Vec<Rule> {
    vec![
        missing(rule(
            "give at (a paragraph) or all: true (the whole body)",
            "",
            |r: &ReviseText| r.at.is_none() && !r.all,
            r#"{"op":"text.revise","edits":[{"select":"a","with":"b"}]}"#,
        )),
        rule(
            "at and all exclude each other",
            "all",
            |r: &ReviseText| r.at.is_some() && r.all,
            r#"{"op":"text.revise","at":"0000000A","all":true,"edits":[{"select":"a","with":"b"}]}"#,
        ),
        rule(
            "within must be non-empty when given",
            "within",
            |r: &ReviseText| r.within.as_deref() == Some(""),
            r#"{"op":"text.revise","all":true,"within":"","edits":[{"select":"a","with":"b"}]}"#,
        ),
        rule(
            "occurrence must be positive",
            "occurrence",
            |r: &ReviseText| is_zero(r.occurrence.as_ref()),
            r#"{"op":"text.revise","all":true,"within":"w","occurrence":0,"edits":[{"select":"a","with":"b"}]}"#,
        ),
        rule(
            "occurrence picks a within match; it requires within",
            "occurrence",
            |r: &ReviseText| r.occurrence.is_some() && r.within.is_none(),
            r#"{"op":"text.revise","all":true,"occurrence":1,"edits":[{"select":"a","with":"b"}]}"#,
        ),
        rule(
            "edits must list at least one replacement",
            "edits",
            |r: &ReviseText| r.edits.is_empty(),
            r#"{"op":"text.revise","all":true,"edits":[]}"#,
        ),
        rule_x(
            "each edits[N] has a non-empty select, an occurrence of at least 1 when given, and not both all and occurrence",
            |r: &ReviseText| {
                r.edits.iter().enumerate().find_map(|(i, e)| {
                    let at = format!("edits[{i}]");
                    if e.select.is_empty() {
                        return Some(fault(
                            format!("{at}.select must be non-empty"),
                            format!("{at}.select"),
                        ));
                    }
                    if is_zero(e.occurrence.as_ref()) {
                        return Some(fault(
                            format!("{at}.occurrence must be positive"),
                            format!("{at}.occurrence"),
                        ));
                    }
                    (e.all && e.occurrence.is_some()).then(|| {
                        fault(format!("{at} sets both all and occurrence; choose one"), at)
                    })
                })
            },
            r#"{"op":"text.revise","all":true,"edits":[{"select":"a","with":"b"},{"select":"c","with":"d","all":true,"occurrence":2}]}"#,
        ),
    ]
}

/// formatTextClear are the properties format_text's clear may name.
pub(crate) static FORMAT_TEXT_CLEAR: &[&str] = &[
    "bold",
    "italic",
    "underline",
    "strike",
    "superscript",
    "subscript",
    "highlight",
    "color",
    "font_size",
    "style",
];

pub(crate) fn format_text_rules() -> Vec<Rule> {
    vec![
        rule(
            FONT_SIZE_MSG,
            "font_size",
            |f: &FormatText| f.font_size.is_some_and(|p| !font_size_stored(p)),
            r#"{"op":"text.format","at":"0000000A","select":"x","font_size":10.25}"#,
        ),
        rule(
            "select must be non-empty",
            "select",
            |f: &FormatText| f.select.is_empty(),
            r#"{"op":"text.format","at":"0000000A","select":"","bold":true}"#,
        ),
        rule(
            "occurrence must be positive",
            "occurrence",
            |f: &FormatText| is_zero(f.occurrence.as_ref()),
            r#"{"op":"text.format","at":"0000000A","select":"x","occurrence":0,"bold":true}"#,
        ),
        rule(
            "superscript and subscript cannot both be enabled",
            "superscript",
            |f: &FormatText| is_true(f.superscript.as_ref()) && is_true(f.subscript.as_ref()),
            r#"{"op":"text.format","at":"0000000A","select":"x","superscript":true,"subscript":true}"#,
        ),
        rule(
            "color must be #RRGGBB with A to F in upper case",
            "color",
            |f: &FormatText| f.color.as_ref().is_some_and(|c| !text_color(c)),
            r##"{"op":"text.format","at":"0000000A","select":"x","color":"#abcdef"}"##,
        ),
        rule(
            "text.format requires a property",
            "",
            |f: &FormatText| {
                f.style.is_none()
                    && f.bold.is_none()
                    && f.italic.is_none()
                    && f.underline.is_none()
                    && f.strike.is_none()
                    && f.superscript.is_none()
                    && f.subscript.is_none()
                    && f.highlight.is_none()
                    && f.color.is_none()
                    && f.font_size.is_none()
                    && f.clear.is_empty()
            },
            r#"{"op":"text.format","at":"0000000A","select":"x"}"#,
        ),
        rule_x(
            "text.format clear contains an unknown property",
            |f: &FormatText| {
                let i = f
                    .clear
                    .iter()
                    .position(|c| !FORMAT_TEXT_CLEAR.contains(&c.as_str()))?;
                Some(fault(
                    "text.format clear contains an unknown property",
                    format!("clear[{i}]"),
                ))
            },
            r#"{"op":"text.format","at":"0000000A","select":"x","clear":["bold","shadow"]}"#,
        ),
    ]
}

/// isTrue reports whether an optional boolean is present and true.
pub(crate) fn is_true(b: Option<&bool>) -> bool {
    b == Some(&true)
}

/// textColor is format_text's color check: "#" and six uppercase hex
/// digits.
pub(crate) fn text_color(c: &str) -> bool {
    c.strip_prefix('#').is_some_and(|x| hex_digits(x, 6)) && c == c.to_ascii_uppercase()
}

/// overIndent reports whether an indentation is present and longer, in
/// either direction, than Word's largest length.
pub(crate) fn over_indent(p: Option<&SignedPoints>) -> bool {
    p.is_some_and(|p| p.0 > MAX_LENGTH || p.0 < -MAX_LENGTH)
}

/// badIndent returns the first of the three indents overIndent holds for,
/// by its field name.
pub(crate) fn bad_indent(
    left: Option<&SignedPoints>,
    right: Option<&SignedPoints>,
    first_line: Option<&SignedPoints>,
) -> Option<&'static str> {
    if over_indent(left) {
        Some("indent_left")
    } else if over_indent(right) {
        Some("indent_right")
    } else if over_indent(first_line) {
        Some("first_line_indent")
    } else {
        None
    }
}

pub(crate) fn format_paragraph_rules() -> Vec<Rule> {
    vec![
        rule_x(
            SPACING_MSG,
            |f: &FormatParagraph| {
                if over_length(f.space_before.as_ref()) {
                    return Some(fault(SPACING_MSG, "space_before"));
                }
                over_length(f.space_after.as_ref()).then(|| fault(SPACING_MSG, "space_after"))
            },
            r#"{"op":"paragraph.format","at":"0000000A","space_before":1600}"#,
        ),
        stored(rule_x(
            INDENT_MSG,
            |f: &FormatParagraph| {
                bad_indent(
                    f.indent_left.as_ref(),
                    f.indent_right.as_ref(),
                    f.first_line_indent.as_ref(),
                )
                .map(|field| fault(INDENT_MSG, field))
            },
            r#"{"op":"paragraph.format","at":"0000000A","indent_left":1584.1}"#,
        )),
        stored(rule_x(
            LINE_SPACING_MSG,
            |f: &FormatParagraph| {
                let l = f.line_spacing.as_ref()?;
                (l.mode != "multiple" && over_length(Some(&l.points)))
                    .then(|| fault(LINE_SPACING_MSG, "line_spacing.value"))
            },
            r#"{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"exact","value":1584.05}}"#,
        )),
        stored(rule_x(
            LINE_MULTIPLE_MSG,
            |f: &FormatParagraph| {
                let l = f.line_spacing.as_ref()?;
                (l.mode == "multiple" && bad_multiple(l.multiple))
                    .then(|| fault(LINE_MULTIPLE_MSG, "line_spacing.value"))
            },
            r#"{"op":"paragraph.format","at":"0000000A","line_spacing":{"mode":"multiple","value":132.1}}"#,
        )),
        rule(
            "style must be non-empty",
            "style",
            |f: &FormatParagraph| f.style.as_deref() == Some(""),
            r#"{"op":"paragraph.format","at":"0000000A","style":""}"#,
        ),
        rule(
            "alignment must be justify, not both",
            "alignment",
            |f: &FormatParagraph| f.alignment.as_deref() == Some("both"),
            r#"{"op":"paragraph.format","at":"0000000A","alignment":"both"}"#,
        ),
        rule(
            "invalid alignment",
            "alignment",
            |f: &FormatParagraph| not_one_of(&f.alignment, &["left", "center", "right", "justify"]),
            r#"{"op":"paragraph.format","at":"0000000A","alignment":"start"}"#,
        ),
        rule(
            "paragraph.format requires a property",
            "",
            |f: &FormatParagraph| {
                f.indent_left.is_none()
                    && f.indent_right.is_none()
                    && f.first_line_indent.is_none()
                    && f.space_before.is_none()
                    && f.space_after.is_none()
                    && f.line_spacing.is_none()
                    && f.style.is_none()
                    && f.alignment.is_none()
                    && f.clear.is_empty()
            },
            r#"{"op":"paragraph.format","at":"0000000A"}"#,
        ),
    ]
}

pub(crate) fn insert_paragraph_rules() -> Vec<Rule> {
    vec![
        rule(
            ALIAS_MSG,
            "as",
            |p: &InsertParagraph| p.alias.as_ref().is_some_and(|a| !cli::valid_alias(a)),
            r#"{"op":"paragraph.insert","at":"0000000A","position":"after","as":"1st"}"#,
        ),
        rule(
            "an html list must not be empty",
            "html",
            |p: &InsertParagraph| p.html.list && p.html.items.is_empty(),
            r#"{"op":"paragraph.insert","at":"0000000A","position":"after","html":[]}"#,
        ),
    ]
}

pub(crate) fn delete_paragraphs_rules() -> Vec<Rule> {
    vec![rule(
        "at must not be empty",
        "at",
        |d: &DeleteParagraphs| d.at.is_empty(),
        r#"{"op":"paragraph.delete","at":[]}"#,
    )]
}

/// listFormats are the numbering formats set_list writes.
pub(crate) static LIST_FORMATS: &[&str] = &[
    "bullet",
    "decimal",
    "lowerLetter",
    "upperLetter",
    "lowerRoman",
    "upperRoman",
];

pub(crate) const MAX_I32: u64 = 2147483647;

/// badID reports whether an optional id is zero or above signed 32-bit max.
pub(crate) fn bad_id(p: Option<&Whole>) -> bool {
    p.is_some_and(|p| p.0 == 0 || p.0 > MAX_I32)
}

/// badStart reports whether an optional list start is above the tool's
/// limit, signed 32-bit max (Word's own limit is unconfirmed).
pub(crate) fn bad_start(p: Option<&Whole>) -> bool {
    p.is_some_and(|p| p.0 > MAX_I32)
}

/// levelProblem is set_list's check of one new list level, at index i.
pub(crate) fn level_problem(i: i64, l: &ListLevel) -> Option<(String, String)> {
    let at = format!("levels[{i}]");
    let level = |field: &str| {
        Some(fault(
            "invalid list level format, label, start or restart ancestor",
            format!("{at}.{field}"),
        ))
    };
    let marker = |field: &str| {
        Some(fault(
            "invalid list marker font or six-digit RGB color",
            format!("{at}.{field}"),
        ))
    };
    if !LIST_FORMATS.contains(&l.format.as_str()) {
        return level("format");
    }
    if bad_start(l.start.as_ref()) {
        return level("start");
    }
    if l.label.is_empty() || l.label.len() > 255 {
        return level("label");
    }
    if l.restart_after.is_some_and(|r| r.int() >= i) {
        return level("restart_after");
    }
    if let Some(field) = bad_indent(
        l.indent_left.as_ref(),
        l.indent_right.as_ref(),
        l.first_line_indent.as_ref(),
    ) {
        return Some(fault(INDENT_MSG, format!("{at}.{field}")));
    }
    if let Some(msg) = docx_model::level_text_fault(&l.label, i) {
        return Some(fault(
            format!("{} {msg}", quote(&l.label)),
            format!("{at}.label"),
        ));
    }
    if l.marker_font.as_deref() == Some("") {
        return marker("marker_font");
    }
    if l.marker_color.as_ref().is_some_and(|c| !hex_digits(c, 6)) {
        return marker("marker_color");
    }
    None
}

/// hexDigits reports whether s is exactly n hexadecimal digits.
pub(crate) fn hex_digits(s: &str, n: usize) -> bool {
    s.len() == n && s.bytes().all(is_hex_digit)
}

pub(crate) fn set_list_rules() -> Vec<Rule> {
    vec![
        rule(
            "levels requires a new list with 1..9 definitions covering the selected level",
            "levels",
            |l: &SetList| {
                let Some(levels) = &l.levels else {
                    return false;
                };
                let n = levels.len();
                n == 0
                    || n > 9
                    || l.num_id.is_some()
                    || l.remove
                    || l.format.is_some()
                    || l.level.0 >= n as u64
            },
            r#"{"op":"list.set","at":["0000000A"],"level":1,"levels":[{"format":"decimal","label":"%1."}]}"#,
        ),
        rule_x(
            "each levels[N] has a valid format, label, start and restart ancestor, indentation in range, a label (the level's text as read shows it in data-level-text) with no % other than %1 up to the level's own number, and a valid marker font and six-digit RGB marker color",
            |l: &SetList| {
                l.levels
                    .as_ref()?
                    .iter()
                    .zip(0..)
                    .find_map(|(lv, i)| level_problem(i, lv))
            },
            r#"{"op":"list.set","at":["0000000A"],"levels":[{"format":"decimal","label":"%1.","marker_color":"red"},{"format":"roman","label":"%2"}]}"#,
        ),
        rule_x(
            "list.set requires paragraphs, level 0..8, start 0..2147483647 and num_id 1..2147483647",
            |l: &SetList| {
                let msg = "list.set requires paragraphs, level 0..8, start 0..2147483647 and num_id 1..2147483647";
                if l.at.is_empty() {
                    return Some(fault(msg, "at"));
                }
                if l.level.0 > 8 {
                    return Some(fault(msg, "level"));
                }
                if bad_start(l.start.as_ref()) {
                    return Some(fault(msg, "start"));
                }
                bad_id(l.num_id.as_ref()).then(|| fault(msg, "num_id"))
            },
            r#"{"op":"list.set","at":["0000000A"],"num_id":0}"#,
        ),
        rule(
            "list.set remove cannot be combined with list settings",
            "remove",
            |l: &SetList| {
                l.remove
                    && (l.num_id.is_some()
                        || l.format.is_some()
                        || l.start.is_some()
                        || l.level.0 != 0)
            },
            r#"{"op":"list.set","at":["0000000A"],"remove":true,"level":1}"#,
        ),
        rule(
            "unsupported list.set format",
            "format",
            |l: &SetList| not_one_of(&l.format, LIST_FORMATS),
            r#"{"op":"list.set","at":["0000000A"],"format":"roman"}"#,
        ),
        rule(
            "format cannot restyle an existing list; create a new list",
            "format",
            |l: &SetList| l.format.is_some() && l.num_id.is_some(),
            r#"{"op":"list.set","at":["0000000A"],"format":"bullet","num_id":3}"#,
        ),
    ]
}
