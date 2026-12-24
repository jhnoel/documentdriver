//! The names PowerPoint gives new objects.
use crate::AddSpec;
use pptx_ops_edit::Ref;

/// The name of a new shape or connector by its preset, without its number,
/// sorted by preset, where it is not the preset's own words. The names are
/// those of objects whose name ends in their id less one in the decks and
/// workbooks written by PowerPoint and Excel in English among the test files
/// of apache-poi, libreoffice-core, python-pptx, ShapeCrawler,
/// pptx-automizer and the Open XML SDK. Of two names the newer is here
/// ("Arrow: Right", not "Right Arrow"), and an arrow, callout or star seen
/// with its older name only follows the newer pattern of the others.
const PRESETS: &[(&str, &str)] = &[
    ("bentConnector2", "Connector: Elbow"),
    ("bentConnector3", "Connector: Elbow"),
    ("bentConnector4", "Connector: Elbow"),
    ("bentConnector5", "Connector: Elbow"),
    ("bentUpArrow", "Bent-Up Arrow"),
    ("corner", "L-Shape"),
    ("curvedConnector2", "Connector: Curved"),
    ("curvedConnector3", "Connector: Curved"),
    ("curvedConnector4", "Connector: Curved"),
    ("curvedConnector5", "Connector: Curved"),
    ("diagStripe", "Diagonal Stripe"),
    ("downArrow", "Arrow: Down"),
    ("downArrowCallout", "Callout: Down Arrow"),
    ("ellipse", "Oval"),
    ("leftArrow", "Arrow: Left"),
    ("leftArrowCallout", "Callout: Left Arrow"),
    ("line", "Straight Connector"),
    ("pentagon", "Regular Pentagon"),
    ("pie", "Partial Circle"),
    ("plus", "Cross"),
    ("rect", "Rectangle"),
    ("rightArrow", "Arrow: Right"),
    ("rightArrowCallout", "Callout: Right Arrow"),
    ("round1Rect", "Round Single Corner Rectangle"),
    ("round2DiagRect", "Round Diagonal Corner Rectangle"),
    ("roundRect", "Rectangle: Rounded Corners"),
    ("rtTriangle", "Right Triangle"),
    ("snip1Rect", "Rectangle: Single Corner Snipped"),
    ("snip2SameRect", "Rectangle: Top Corners Snipped"),
    ("snipRoundRect", "Snip and Round Single Corner Rectangle"),
    ("star10", "Star: 10 Points"),
    ("star12", "Star: 12 Points"),
    ("star16", "Star: 16 Points"),
    ("star24", "Star: 24 Points"),
    ("star32", "Star: 32 Points"),
    ("star4", "Star: 4 Points"),
    ("star5", "Star: 5 Points"),
    ("star6", "Star: 6 Points"),
    ("star7", "Star: 7 Points"),
    ("star8", "Star: 8 Points"),
    ("straightConnector1", "Straight Arrow Connector"),
    ("triangle", "Isosceles Triangle"),
    ("upArrow", "Arrow: Up"),
    ("upArrowCallout", "Callout: Up Arrow"),
    ("wedgeRoundRectCallout", "Rounded Rectangular Callout"),
];

/// The families of presets PowerPoint names by a word of their own before
/// the rest: "Flowchart: Manual Input".
const FAMILIES: &[(&str, &str)] = &[
    ("flowChart", "Flowchart: "),
    ("actionButton", "Action Button: "),
];

impl AddSpec {
    /// new_name is the name of the new object r when the plan gives none:
    /// what the object is, as PowerPoint names it, and its id less one.
    pub(crate) fn new_name(&self, r: &Ref) -> String {
        let what = match self.kind.as_str() {
            "picture" => "Picture".into(),
            _ if self.path.set => "Freeform: Shape".into(),
            _ if self.non_visual.tx_box.v => "TextBox".into(),
            _ => preset_name(&self.geom.v),
        };
        numbered_name(&what, r)
    }
}

/// numbered_name is the name what of the new object r with its number.
pub(crate) fn numbered_name(what: &str, r: &Ref) -> String {
    let id: i64 = r.id().parse().unwrap_or_default();
    format!("{what} {}", id - 1)
}

/// preset_name is the name of a preset, its own words when the table does
/// not have it ("Left Right Arrow" for leftRightArrow).
fn preset_name(preset: &str) -> String {
    if let Ok(i) = PRESETS.binary_search_by_key(&preset, |p| p.0) {
        return PRESETS[i].1.into();
    }
    for (prefix, name) in FAMILIES {
        if let Some(rest) = preset.strip_prefix(prefix) {
            return format!("{name}{}", words(rest));
        }
    }
    words(preset)
}

/// words writes a token such as mathNotEqual as words: "Math Not Equal".
fn words(token: &str) -> String {
    let mut out = String::new();
    for (i, c) in token.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(if i == 0 { c.to_ascii_uppercase() } else { c });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stored;

    /// The table is sorted, and its presets are the schema's.
    #[test]
    fn table() {
        assert!(PRESETS.is_sorted_by_key(|p| p.0));
        for (preset, _) in PRESETS {
            let shown = pptx_show::geom(false, preset);
            assert_eq!(stored(pptx_show::SHAPE, &shown), *preset);
        }
    }

    #[test]
    fn names() {
        for (preset, want) in [
            ("rect", "Rectangle"),
            ("flowChartManualInput", "Flowchart: Manual Input"),
            ("actionButtonInformation", "Action Button: Information"),
            ("smileyFace", "Smiley Face"),
            ("cloud", "Cloud"),
            ("doubleWave", "Double Wave"),
        ] {
            assert_eq!(preset_name(preset), want);
        }
    }
}
