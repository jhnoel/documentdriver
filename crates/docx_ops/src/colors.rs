use crate::*;

/// isColor reports whether c is a colour: #RRGGBB, or the same six hex
/// digits in either case with or without the #, which can only mean it.
pub(crate) fn is_color(c: &str) -> bool {
    hex_digits(c.strip_prefix('#').unwrap_or(c), 6)
}

/// standardColor rewrites an optional colour in the form results show,
/// #RRGGBB in upper case.
fn standard_color(c: &mut Option<String>) {
    if let Some(c) = c
        && is_color(c)
    {
        *c = format!("#{}", c.trim_start_matches('#').to_ascii_uppercase());
    }
}

/// standardBorders rewrites the colours of borders in the standard form.
fn standard_borders(b: &mut Option<TableBorders>) {
    let Some(b) = b else {
        return;
    };
    for side in [
        &mut b.top,
        &mut b.left,
        &mut b.bottom,
        &mut b.right,
        &mut b.inside_horizontal,
        &mut b.inside_vertical,
    ]
    .into_iter()
    .flatten()
    {
        standard_color(&mut side.color);
    }
}

/// normalizeFormatText rewrites text.format's colour in the standard form.
pub(crate) fn normalize_format_text(s: &mut dyn Spec) {
    if let Some(f) = spec_as_mut::<FormatText>(s) {
        standard_color(&mut f.color);
    }
}

/// normalizeFormatTable rewrites table.format's colours in the standard
/// form.
pub(crate) fn normalize_format_table(s: &mut dyn Spec) {
    if let Some(f) = spec_as_mut::<FormatTable>(s) {
        standard_borders(&mut f.format.borders);
    }
}

/// normalizeFormatCell rewrites cell.format's colours in the standard form.
pub(crate) fn normalize_format_cell(s: &mut dyn Spec) {
    if let Some(f) = spec_as_mut::<FormatCell>(s) {
        standard_borders(&mut f.format.borders);
        standard_color(&mut f.format.fill);
    }
}

/// normalizeSetList takes the # off a level's marker_color, whose standard
/// form has none.
pub(crate) fn normalize_set_list(s: &mut dyn Spec) {
    if let Some(l) = spec_as_mut::<SetList>(s) {
        for level in l.levels.iter_mut().flatten() {
            if let Some(c) = &mut level.marker_color
                && c.starts_with('#')
            {
                c.remove(0);
            }
        }
    }
}
