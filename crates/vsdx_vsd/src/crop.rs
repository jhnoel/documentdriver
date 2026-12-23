//! The crop of a picture, as the formulas of its Img cells hold it.
use crate::*;
use std::borrow::Cow;

/// The crop, [left, top, right, bottom] in percent, that the formulas of
/// ImgWidth, ImgHeight, ImgOffsetX and ImgOffsetY hold, when they are in
/// the form a crop is written in.
pub fn crop_of_formulas([wf, hf, xf, yf]: &[Cow<str>; 4]) -> Option<[f64; 4]> {
    let (a, c) = (factor(wf, "Width")?, factor(hf, "Height")?);
    let (bx, by) = (factor(xf, "ImgWidth")?, factor(yf, "ImgHeight")?);
    if a <= 0.0 || c <= 0.0 {
        return None;
    }
    let (left, bottom) = (-bx * 100.0, -by * 100.0);
    let (right, top) = (100.0 - 100.0 / a - left, 100.0 - 100.0 / c - bottom);
    Some([left, top, right, bottom])
}

/// factor parses "Name*k" (spaces allowed) and returns k.
fn factor(f: &str, name: &str) -> Option<f64> {
    let f = f.replace(' ', "");
    let rest = f.strip_prefix(name)?.strip_prefix('*')?;
    let rest = rest.strip_prefix('(').unwrap_or(rest);
    number(rest.strip_suffix(')').unwrap_or(rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factors() {
        assert_eq!(factor("Width*1.25", "Width"), Some(1.25));
        assert_eq!(factor("ImgWidth * (-0.1)", "ImgWidth"), Some(-0.1));
        assert_eq!(factor("Height*2", "Width"), None);
        assert_eq!(factor("", "Width"), None);
    }
}
