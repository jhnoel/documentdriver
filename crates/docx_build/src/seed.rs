use crate::*;
use docx_edit::w;
use docx_html::{Fmt, RunSeed};
use docx_model::{attr, child_w, is_w};
use ooxml_tree::Node;

/// Only is the part of a formatting that is one property's value.
pub(crate) type Only = fn(&Fmt) -> Fmt;

/// seedProps are the w:rPr properties the HTML carries, by local name, in
/// runPropertiesOf's terms, each with the part of a formatting that is
/// its value.
pub(crate) const SEED_PROPS: [(&str, Only); 10] = [
    ("rStyle", |f| Fmt {
        character_style: f.character_style.clone(),
        ..Default::default()
    }),
    ("b", |f| Fmt {
        bold: f.bold,
        resets: f.resets & 1,
        ..Default::default()
    }),
    ("i", |f| Fmt {
        italic: f.italic,
        resets: f.resets & 2,
        ..Default::default()
    }),
    ("u", |f| Fmt {
        underline: f.underline,
        resets: f.resets & 4,
        ..Default::default()
    }),
    ("strike", |f| Fmt {
        strike: f.strike,
        resets: f.resets & 8,
        ..Default::default()
    }),
    ("vertAlign", |f| Fmt {
        vert_align: f.vert_align,
        resets: f.resets & 16,
        ..Default::default()
    }),
    ("highlight", |f| Fmt {
        highlight: f.highlight,
        ..Default::default()
    }),
    ("color", |f| Fmt {
        color: f.color,
        ..Default::default()
    }),
    ("sz", |f| Fmt {
        font_size: f.font_size,
        ..Default::default()
    }),
    ("rFonts", |f| Fmt {
        font_family: f.font_family.clone(),
        ..Default::default()
    }),
];

/// keptForNewText are the w:rPr properties read does not show that new
/// text keeps from the run at its place: fonts (their other scripts'),
/// complex-script bold, italic and size, right-to-left direction,
/// language and proofing. Nothing
/// that hides, moves or restyles text (w:vanish, w:caps, w:position, an
/// effect) is among them.
pub(crate) const KEPT_FOR_NEW_TEXT: [&str; 7] =
    ["rFonts", "bCs", "iCs", "szCs", "rtl", "lang", "noProof"];

/// seedShown reports whether property local is one the HTML carries.
pub(crate) fn seed_shown(local: &str) -> bool {
    SEED_PROPS.iter().any(|(p, _)| *p == local)
}

/// KeptForNewText returns the bytes of what a changed seed (RunSeed.Changed)
/// copies of run properties rpr (nil for none) besides the properties the
/// HTML carries: the keptForNewText children, in order. Two runs with the
/// same such bytes seed new text alike.
pub fn kept_for_new_text(rpr: impl Into<Option<Node>>) -> Vec<u8> {
    let mut b = Vec::new();
    if let Some(rpr) = rpr.into() {
        for c in rpr.elements_seq() {
            if KEPT_FOR_NEW_TEXT.contains(&c.local()) && is_w(c, c.local()) {
                b.extend_from_slice(&c.bytes());
            }
        }
    }
    b
}

/// SameAsShown reports whether formatting f is what the seed's run
/// already has: every property f carries equals the run's direct value
/// or the value it resolves to (an unset property counts as the direct
/// one when the run sets none, or when read leaves it out).
pub fn same_as_shown(f: &Fmt, seed: &RunSeed) -> bool {
    !SEED_PROPS
        .iter()
        .any(|(_, only)| changed_prop(*only, f, seed))
}

/// SameOnParagraph is SameAsShown for a run read shows only through its
/// paragraph (a paragraph of line breaks alone): of its formatting read
/// shows on the paragraph only the font, colour, size and bold or italic
/// switched off (view's inheritable formatting), so only those count.
pub fn same_on_paragraph(f: &Fmt, seed: &RunSeed) -> bool {
    let on_paragraph = |f: &Fmt| {
        let mut off = 0;
        if f.resets & 1 != 0 && !f.bold {
            off |= 1;
        }
        if f.resets & 2 != 0 && !f.italic {
            off |= 2;
        }
        Fmt {
            resets: off,
            color: f.color,
            font_size: f.font_size,
            font_family: f.font_family.clone(),
            ..Default::default()
        }
    };
    same_as_shown(
        &on_paragraph(f),
        &RunSeed {
            direct: on_paragraph(&seed.direct),
            resolved: on_paragraph(&seed.resolved),
            shown: on_paragraph(&seed.shown),
            ..Default::default()
        },
    )
}

/// changedProp reports whether the property only selects differs in f
/// from the seed's direct, its resolved and its shown formatting.
pub(crate) fn changed_prop(only: Only, f: &Fmt, seed: &RunSeed) -> bool {
    let v = only(&on_resets(f));
    [&seed.direct, &seed.resolved, &seed.shown]
        .iter()
        .all(|own| v != only(&on_resets(own)))
}

/// onResets returns f without the reset bits of the properties it
/// switches on: the HTML input marks a property it names (<b>) as reset
/// too, and a reset only means something for a property that is off.
pub(crate) fn on_resets(f: &Fmt) -> Fmt {
    let mut f = f.clone();
    for (bit, on) in [
        (1, f.bold),
        (2, f.italic),
        (4, f.underline),
        (8, f.strike),
        (16, f.vert_align.ok),
    ] {
        if on {
            f.resets &= !bit;
        }
    }
    f
}

impl Builder<'_> {
    /// seededProperties gives run r (placed, held by the builder's handle)
    /// the properties of f starting from the seed's run: a copy of its w:rPr
    /// (recorded as a copy, so it may keep the source's faults), with each
    /// property f carries that differs from what the run shows set, reset or
    /// removed (rFonts keeps its other scripts' fonts; a theme font or colour
    /// that would override the new value goes). A copy left empty goes.
    pub(crate) fn seeded_properties(
        &self,
        r: Node,
        f: &Fmt,
        seed: &RunSeed,
    ) -> std::result::Result<(), gostd::Error> {
        let h = self.h;
        let mut rpr = None;
        if let Some(src) = seed.r_pr {
            let copy = one_node(
                h.workspace().parse(r, &src.bytes(), &Default::default()),
                "build: copying a replaced run's properties",
            )?;
            h.workspace().record_copy(copy, src);
            h.place_new(r, copy)?;
            rpr = Some(copy);
            if seed.changed {
                drop_for_new_text(h, copy)?;
            }
        }
        for (local, only) in SEED_PROPS {
            if !changed_prop(only, f, seed)
                && !(seed.changed
                    && local == "rStyle"
                    && f.character_style != seed.direct.character_style)
            {
                continue;
            }
            let Some(want) = run_properties_of(&only(f)).into_iter().next() else {
                remove_prop(h, rpr, local)?;
                continue;
            };
            let bag = match rpr {
                Some(bag) => bag,
                None => h.ensure_in(r, &w("rPr"))?,
            };
            rpr = Some(bag);
            let c = h.ensure_in(bag, &w(local))?;
            // What the new value overrides: a toggle's off value, a theme
            // font or colour that wins over the one written.
            let drop: &[&str] = match local {
                "b" | "i" | "strike" => &["val"],
                "rFonts" => &["asciiTheme", "hAnsiTheme"],
                "color" => &["themeColor", "themeTint", "themeShade"],
                _ => &[],
            };
            for d in drop {
                if attr(c, d).is_some() {
                    h.remove_node_attr(c, &wq(c, d))?;
                }
            }
            for (name, mut v) in want.attrs {
                if local == "sz" {
                    v = font_size(c, f.font_size.v)?;
                }
                h.set_node_attr(c, &wq(c, name), &v)?;
            }
        }
        match rpr {
            Some(rpr) if rpr.first_element().is_none() => h.remove_node(rpr),
            _ => Ok(()),
        }
    }
}

/// ChangedDiffers reports whether a changed seed of seed's run
/// (RunSeed.Changed) would give new text other properties than seed
/// itself: its w:rPr has a property dropForNewText removes, or a
/// character style read does not show.
pub fn changed_differs(seed: &RunSeed) -> bool {
    let Some(rpr) = seed.r_pr else {
        return false;
    };
    seed.direct.character_style != seed.resolved.character_style
        || rpr.elements_seq().any(|c| !stays_for_new_text(c))
}

/// stays_for_new_text reports whether c, a child of a w:rPr, is a property
/// the HTML carries or one new text keeps (keptForNewText).
fn stays_for_new_text(c: Node) -> bool {
    is_w(c, c.local()) && (seed_shown(c.local()) || KEPT_FOR_NEW_TEXT.contains(&c.local()))
}

/// dropForNewText removes from rpr, a copy for new text, every property
/// that is neither one the HTML carries nor one new text keeps
/// (keptForNewText).
pub(crate) fn drop_for_new_text(
    h: &ooxml_edit::Handle,
    rpr: Node,
) -> std::result::Result<(), gostd::Error> {
    for c in rpr.elements() {
        if !stays_for_new_text(c) {
            h.remove_node(c)?;
        }
    }
    Ok(())
}

/// removeProp removes property local from rpr (nil: there is none): the
/// element, or for rFonts its ascii and hAnsi fonts (and their themes),
/// the element only when no font is left.
pub(crate) fn remove_prop(
    h: &ooxml_edit::Handle,
    rpr: Option<Node>,
    local: &str,
) -> std::result::Result<(), gostd::Error> {
    let Some(c) = rpr.and_then(|rpr| child_w(rpr, local)) else {
        return Ok(());
    };
    if local == "rFonts" {
        for a in ["ascii", "hAnsi", "asciiTheme", "hAnsiTheme"] {
            if attr(c, a).is_some() {
                h.remove_node_attr(c, &wq(c, a))?;
            }
        }
        if c.has_attrs() {
            return Ok(());
        }
    }
    h.remove_node(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_property_changes_only_when_neither_direct_nor_resolved_has_it() {
        let bold = Fmt {
            bold: true,
            resets: 1,
            ..Default::default()
        };
        let plain = Fmt::default();
        let seed = |direct: &Fmt, resolved: &Fmt| RunSeed {
            direct: direct.clone(),
            resolved: resolved.clone(),
            ..Default::default()
        };
        assert!(same_as_shown(
            &bold,
            &seed(
                &plain,
                &Fmt {
                    bold: true,
                    ..Default::default()
                }
            )
        ));
        assert!(same_as_shown(&plain, &seed(&plain, &bold)));
        assert!(!same_as_shown(&bold, &seed(&plain, &plain)));
        // A direct value read leaves out, and one it shows.
        let left_out = RunSeed {
            shown: plain.clone(),
            ..seed(&bold, &bold)
        };
        let shown = RunSeed {
            shown: bold.clone(),
            ..seed(&bold, &bold)
        };
        assert!(same_as_shown(&plain, &left_out) && !same_as_shown(&plain, &shown));
        // Bold is not shown on the paragraph; bold switched off is.
        assert!(same_on_paragraph(&bold, &seed(&plain, &plain)));
        assert!(!same_on_paragraph(
            &Fmt {
                resets: 1,
                ..Default::default()
            },
            &seed(&plain, &plain)
        ));
    }
}
