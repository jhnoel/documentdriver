use gostd::math;

/// OneD returns the transform cells Visio derives for a 1-D shape from
/// its ends (inches, y up), as the corpus's connectors store them:
/// PinX = (BeginX+EndX)/2, PinY = (BeginY+EndY)/2,
/// Width = SQRT((EndX-BeginX)^2+(EndY-BeginY)^2),
/// Angle = ATAN2(EndY-BeginY, EndX-BeginX) in radians; LocPinX is
/// Width*0.5 and LocPinY 0. ok is false when the ends coincide (Width 0,
/// angle undefined), when any end is NaN or infinite, or when a derived
/// cell is not finite: a pin or the width overflowing, or the width the
/// stored SQRT(dx^2+dy^2) formula evaluates overflowing though the true
/// length (math.Hypot, computed without that intermediate overflow) is
/// finite, as at ends (0,0) and (1e308,1e308). Chunk K2, revised K2F.
pub fn one_d(begin_x: f64, begin_y: f64, end_x: f64, end_y: f64) -> (f64, f64, f64, f64, bool) {
    const NONE: (f64, f64, f64, f64, bool) = (0.0, 0.0, 0.0, 0.0, false);
    if [begin_x, begin_y, end_x, end_y]
        .iter()
        .any(|v| !v.is_finite())
    {
        return NONE;
    }
    let dx = end_x - begin_x;
    let dy = end_y - begin_y;
    let pin_x = (begin_x + end_x) / 2.0;
    let pin_y = (begin_y + end_y) / 2.0;
    let width = math::hypot(dx, dy);
    if width == 0.0 {
        return (pin_x, pin_y, 0.0, 0.0, false);
    }
    let angle = math::atan2(dy, dx);
    if [pin_x, pin_y, width, angle].iter().any(|v| !v.is_finite())
        || (dx * dx + dy * dy).is_infinite()
    {
        return NONE;
    }
    (pin_x, pin_y, width, angle, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The transform of a 1-D shape, and the ends that have none.
    #[test]
    fn derives_the_transform() {
        assert_eq!(one_d(3.0, 9.5, 5.0, 9.5), (4.0, 9.5, 2.0, 0.0, true));
        assert_eq!(
            one_d(3.0, 8.0, 3.0, 7.0),
            (3.0, 7.5, 1.0, -std::f64::consts::FRAC_PI_2, true)
        );
        assert_eq!(
            one_d(0.0, 0.0, 3.0, 4.0),
            (1.5, 2.0, 5.0, 0.9272952180016122, true)
        );
        assert_eq!(
            one_d(5.0, 9.5, 3.0, 9.5),
            (4.0, 9.5, 2.0, std::f64::consts::PI, true)
        );
        assert_eq!(one_d(1.0, 1.0, 1.0, 1.0), (1.0, 1.0, 0.0, 0.0, false));
        for (a, b, c, d) in [
            (f64::NAN, 0.0, 1.0, 1.0),
            (0.0, 0.0, 1.0, f64::NEG_INFINITY),
            (0.0, 0.0, 1e308, 1e308),
            (1e308, 0.0, 1e308, 1.0),
            (-1e308, 0.0, 1e308, 0.0),
        ] {
            assert!(!one_d(a, b, c, d).4);
        }
    }
}
