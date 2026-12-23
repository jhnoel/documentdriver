//! The hazards an edit result and a read list, in one table that every
//! format's help prints.

/// DEFECT is the kind of a hazard that is a finding of the integrity check
/// the input already had, on a part the plan touched; its reason is the
/// class of the check, one of DEFECT_REASONS.
pub const DEFECT: &str = "defect";

/// DOCUMENT is the at of a hazard that is about the whole document.
pub const DOCUMENT: &str = "document";

/// DEFECT_REASONS are the classes of the integrity check, with what a
/// finding of each says.
pub const DEFECT_REASONS: [(&str, &str); 4] = [
    (
        "schema",
        "an element or value the format's schema does not allow there",
    ),
    ("xml", "a part that is not well-formed XML"),
    (
        "integrity",
        "an id, name, count or reference that does not agree with the rest",
    ),
    (
        "package",
        "a part, content type or relationship that is missing or wrong",
    ),
];

/// The reason of a text_overflow whose text box would do but for its insets.
const INSETS: (&str, &str) = (
    "insets",
    "the insets of its text box leave no room for text",
);

/// HazardKind is one kind of hazard: the formats that report it, whether
/// their read does too (else only an edit result), what it says, and its
/// reasons where it has several causes.
pub struct HazardKind {
    pub kind: &'static str,
    pub formats: &'static [&'static str],
    pub on_read: bool,
    pub doc: &'static str,
    pub reasons: &'static [(&'static str, &'static str)],
}

/// HAZARD_KINDS are the kinds of every format.
pub const HAZARD_KINDS: &[HazardKind] = &[
    HazardKind {
        kind: "stale_values",
        formats: &["xlsx"],
        on_read: true,
        doc: "at \"document\": stored results of formulas may be out of date until Office opens the file and recalculates",
        reasons: &[],
    },
    HazardKind {
        kind: "stale_values",
        formats: &["vsdx"],
        on_read: true,
        doc: "at \"document\": stored results of formulas and connector routes may be out of date until Visio opens the file and recalculates",
        reasons: &[],
    },
    HazardKind {
        kind: "stale_connector",
        formats: &["pptx"],
        on_read: true,
        doc: "a connector's end is glued to an object but is not at the place it is glued to",
        reasons: &[
            ("off_site", "the end is away from its connection site"),
            (
                "site_not_derived",
                "it is glued to a site the object does not have",
            ),
        ],
    },
    HazardKind {
        kind: "stale_connector",
        formats: &["vsdx"],
        on_read: true,
        doc: "a connector's end is glued to a shape but is not at the place it is glued to",
        reasons: &[
            ("off_site", "the end is away from its connection point"),
            (
                "whole_shape_glue",
                "it is glued to the whole shape and lies outside it",
            ),
            (
                "route_geometry",
                "the shape moved, and the connector is not a straight line",
            ),
            (
                "formula_not_evaluated",
                "the shape moved, and the end is computed by a formula that is not evaluated",
            ),
            ("target_moved", "it is glued to a connector, which moved"),
            (
                "site_not_derived",
                "the shape moved, and where on it the end is glued cannot be derived",
            ),
        ],
    },
    HazardKind {
        kind: "dangling_glue",
        formats: &["pptx", "vsdx"],
        on_read: true,
        doc: "a connector is glued to an object that is not there",
        reasons: &[],
    },
    HazardKind {
        kind: "group_frame",
        formats: &["pptx"],
        on_read: true,
        doc: "an object extends outside the frame of its group",
        reasons: &[],
    },
    HazardKind {
        kind: "off_page",
        formats: &["pptx"],
        on_read: true,
        doc: "an object lies outside its slide",
        reasons: &[
            ("outside", "no part of it is on the slide"),
            (
                "crosses_edge",
                "part of it is; only for an object the plan changed, so not in read",
            ),
        ],
    },
    HazardKind {
        kind: "off_page",
        formats: &["vsdx"],
        on_read: true,
        doc: "an object lies outside its page",
        reasons: &[("outside", "no part of it is on the page")],
    },
    HazardKind {
        kind: "text_overflow",
        formats: &["pptx"],
        on_read: false,
        doc: "an object the plan changed cannot hold its text",
        reasons: &[
            INSETS,
            (
                "box",
                "the box is lower than one line of it or narrower than one character",
            ),
        ],
    },
    HazardKind {
        kind: "text_overflow",
        formats: &["vsdx"],
        on_read: false,
        doc: "an object the plan changed cannot hold its text",
        reasons: &[
            INSETS,
            (
                "box",
                "its text box is lower than one line or narrower than one character, taken as half its font size",
            ),
        ],
    },
    HazardKind {
        kind: "stale_picture",
        formats: &["pptx"],
        on_read: false,
        doc: "the picture that programs without equation support show instead of the text still shows the old text",
        reasons: &[],
    },
    HazardKind {
        kind: "dead_reference",
        formats: &["vsdx", "xlsx"],
        on_read: false,
        doc: "a formula, a link or a form control still names a shape, page or sheet the plan deleted; at is the object or cell that names it, or the sheet of a drawing or form control",
        reasons: &[],
    },
    HazardKind {
        kind: "ref_error",
        formats: &["xlsx"],
        on_read: false,
        doc: "at the cell or name: a delete turned a reference in its formula into #REF!",
        reasons: &[],
    },
    HazardKind {
        kind: "lost_direction",
        formats: &["docx"],
        on_read: false,
        doc: "at the part: a header or footer was written anew without the text direction its paragraphs had",
        reasons: &[],
    },
    HazardKind {
        kind: "text_box_copy",
        formats: &["docx"],
        on_read: false,
        doc: "at the paragraph of a text box stored twice: the copy for older programs read differently and still holds the old text",
        reasons: &[],
    },
    HazardKind {
        kind: DEFECT,
        formats: &["docx", "vsdx", "xlsx"],
        on_read: false,
        doc: "a fault the input already had in a part the plan touched; a plan that would add one is refused (invalid_output)",
        reasons: &DEFECT_REASONS,
    },
];

/// The width help texts wrap at.
const WIDTH: usize = 78;

/// entry writes text after a name padded to width, at indent, wrapped with
/// its lines aligned.
pub(crate) fn entry(out: &mut String, indent: usize, name: &str, width: usize, text: &str) {
    let left = indent + width + 2;
    let mut line = format!("{:indent$}{name:<width$} ", "");
    for word in text.split(' ') {
        if line.len() + 1 + word.len() > WIDTH && line.len() > left {
            out.push_str(line.trim_end());
            out.push('\n');
            line = " ".repeat(left - 1);
        }
        line.push(' ');
        line.push_str(word);
    }
    out.push_str(&line);
    out.push('\n');
}

/// hazards_help is what a format's help says of hazards: their form and,
/// from HAZARD_KINDS, the kinds it reports.
pub fn hazards_help(format: &str) -> String {
    let kinds = || HAZARD_KINDS.iter().filter(|k| k.formats.contains(&format));
    let width = kinds().map(|k| k.kind.len()).max().unwrap_or(0);
    let mut out = String::from(
        "A hazard is {\"kind\", \"at\", \"new\"}, with a \"reason\" where the kind has several\ncauses and a \"detail\" to read, whose wording may change. at is an address, a\npart name or \"document\"; new is true when the plan made the hazard, false\nwhen the input had it.",
    );
    if kinds().any(|k| k.on_read) {
        out.push_str(" read lists those marked (read) too, without new.");
    }
    out.push('\n');
    for k in kinds() {
        let doc = if k.on_read {
            format!("(read) {}", k.doc)
        } else {
            k.doc.to_string()
        };
        entry(&mut out, 2, k.kind, width, &doc);
        let reasons = k.reasons.iter().map(|(r, _)| r.len()).max().unwrap_or(0);
        for (reason, doc) in k.reasons {
            entry(&mut out, width + 4, reason, reasons, doc);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind and reason is snake_case, and a format's help names each
    /// of its kinds and no other, in lines that fit.
    #[test]
    fn help_names_the_kinds_of_a_format() {
        let snake = |s: &str| s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
        for k in HAZARD_KINDS {
            assert!(snake(k.kind) && k.reasons.iter().all(|(r, _)| snake(r)));
        }
        for format in ["docx", "pptx", "vsdx", "xlsx"] {
            let help = hazards_help(format);
            assert!(help.lines().all(|l| l.len() <= WIDTH), "{help}");
            for k in HAZARD_KINDS {
                let named = help.contains(&format!("\n  {} ", k.kind));
                let has = HAZARD_KINDS
                    .iter()
                    .any(|o| o.kind == k.kind && o.formats.contains(&format));
                assert_eq!(named, has, "{format} {}:\n{help}", k.kind);
            }
        }
    }
}
