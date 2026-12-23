/// CellBounds reports the bounds Visio applies to a value it computes
/// for the cell cell: a lower bound and an upper bound in internal
/// units, and ok false when no bound is evidenced for that cell.
/// The table has one entry, the Character section's Size cell (the
/// "Size" cell, spelled in a reference as Char.Size[1] and the like):
/// lo is 1/72 in (1 pt), the minimum font size Visio shows, and hi
/// is +Inf, as no upper bound is evidenced. The evidence is the four
/// corpus Char.Size cells with F="GUARD(0)" that cache 1 pt
/// (0.013888... in) while GUARD(0) is 0: libvisio testfile1 master
/// master5/s7, testfile3 master5/s7, testfile4 master2/s7 and
/// testfile6 master12/s7, each Char.Size[1]. Names match
/// case-insensitively, as Visio reads them, and a bare Size also
/// matches, as that is the cell's name in its section.
pub fn cell_bounds(cell: &str) -> Option<(f64, f64)> {
    let name = gostd::strings::trim_space(cell);
    let (prefix, base) = match name.rsplit_once('.') {
        Some((prefix, base)) => (Some(prefix), base),
        None => (None, name),
    };
    let base = base.split_once('[').map_or(base, |(b, _)| b);
    if !ascii::equal_fold(base, "Size") {
        return None;
    }
    if prefix.is_some_and(|p| !ascii::equal_fold(p, "Char") && !ascii::equal_fold(p, "Character")) {
        return None;
    }
    Some((1.0 / 72.0, f64::INFINITY))
}

/// Clamp returns v clamped to the bounds of CellBounds for the cell
/// cell, or v unchanged when that cell has no bounds. It is the one
/// helper every computed value for a cell passes through (the FL4
/// corpus sweep and the dependent rewrites), so a value below a
/// cell's minimum, such as a font size under 1 pt, is stored as the
/// size Visio shows.
pub fn clamp(cell: &str, v: f64) -> f64 {
    match cell_bounds(cell) {
        Some((lo, _)) if v < lo => lo,
        Some((_, hi)) if v > hi => hi,
        _ => v,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the Character section's Size has bounds.
    #[test]
    fn bounds_font_size() {
        for s in [
            "Size",
            "size",
            "Char.Size[1]",
            "char.size[10]",
            "Character.Size",
        ] {
            assert_eq!(cell_bounds(s), Some((1.0 / 72.0, f64::INFINITY)), "{s}");
        }
        for s in [
            "Width",
            "Char.Color[1]",
            "User.Size",
            "SizeX",
            "A.Char.Size",
            "",
        ] {
            assert_eq!(cell_bounds(s), None, "{s}");
        }
        assert_eq!(clamp("Char.Size[1]", 0.0), 1.0 / 72.0);
        assert_eq!(clamp("Char.Size[1]", 12.0 / 72.0), 12.0 / 72.0);
        assert_eq!(clamp("Width", -1.0), -1.0);
    }
}
