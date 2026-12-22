
/// shownLength reports whether v, a plan length in the plan's units
/// (scale points each: 1 for pt, vsd.PointsPerInch for in), is cur, a
/// view length in points, as read shows it in those units
/// (vsd.SameShown over vsd.ShowPoints): the identity check of every
/// length an operation compares before it writes, so read's value
/// sent back writes nothing and any other value is written.
pub(crate) fn shown_length(v: f64, scale: f64, cur: f64) -> bool {
    let in_ = scale != 1.0;
    vsdx_vsd::same_shown(v, in_, &vsdx_vsd::show_points(cur, in_))
}
