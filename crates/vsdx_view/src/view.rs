use gostd::strconv::atoi;
use std::collections::HashMap;
use std::rc::Rc;

/// Media returns the bytes and content type of a media part, false
/// when it cannot be read.
pub type Media = Rc<dyn Fn(&str) -> Option<(Rc<Vec<u8>>, String)>>;

/// Options are the view's inputs beyond the page.
#[derive(Clone, Default)]
pub struct Options {
    /// Media reads a picture's image part; nil draws no pictures.
    pub media: Option<Media>,
}

/// Limits lists what the view never draws or draws only approximately,
/// whatever the page holds; help and the docs show it.
pub static LIMITS: &[&str] = &[
    "text is wrapped and drawn with the embedded Carlito, Liberation Sans and Liberation Serif (metric-compatible with Calibri, Arial and Times New Roman); other faces are drawn as Arial, so a line may break a word early or late; a character those lack comes from DejaVu Sans, and one no embedded font has is left out with a note; glyphs are unhinted and not kerned",
    "dashes follow LibreOffice's LinePattern table, multiples of the line weight",
    "arrowheads are drawn at LibreOffice's size for the line weight; BeginArrowSize and EndArrowSize are not applied; only triangle (4), stealth (5) and dot (10) have their own shape; the other built-in arrows (1 to 3, 6 to 9 and 11 to 45) are drawn as triangles, with a note",
    "patterns 9 to 18, which have no name in fill.pattern, are drawn as dots",
    "PolylineTo, NURBSTo and spline rows are drawn as straight lines to their end points",
    "a gradient fill (FillPattern 25 to 40) is drawn solid in its foreground colour; fill and line transparency, rounded corners, line caps and joins are not applied",
    "a fill, line or text value read cannot derive (a Themed cell whose theme value is not derived) is not drawn, with a note; text of no derived size is 12 pt, black",
    "text: tabs, indents, paragraph spacing, superscripts and the text block's own flips are not applied; a field shows its cached text",
    "pictures other than PNG, JPEG and GIF are embedded in the SVG but not drawn in the PNG",
];

/// view collects one page's scene and notes.
pub(crate) struct View {
    pub(crate) o: Options,
    pub(crate) scene: render::Scene,
    pub(crate) notes: Vec<vsdx_doc::Note>,
    /// the object being drawn's group, moved into the scene when done
    pub(crate) cur: render::Group,
    pub(crate) at: String,
    /// what the patterns drawn so far cost
    pub(crate) spent: render::Budget,
}

/// Build returns the scene of page p (built with model.Options.Draw)
/// and the notes on what it leaves out: the page's own read notes and
/// the drawing's.
pub fn build(p: &vsdx_model::Page, o: &Options) -> (render::Scene, Vec<vsdx_doc::Note>) {
    let ppi = vsdx_vsd::POINTS_PER_INCH as f64;
    let mut v = View {
        o: o.clone(),
        scene: render::Scene {
            w: p.w.get() * ppi,
            h: p.h.get() * ppi,
            background: "#FFFFFF".into(),
            ..render::Scene::default()
        },
        notes: p.notes.borrow().clone(),
        cur: render::Group::default(),
        at: String::new(),
        spent: render::Budget::default(),
    };
    let visible: HashMap<String, bool> = p
        .layers
        .borrow()
        .iter()
        .map(|l| (l.id.clone(), l.visible))
        .collect();
    let objects = p.objects.borrow().clone();
    for ob in &objects {
        if !ob.layers.is_empty()
            && !ob
                .layers
                .iter()
                .any(|id| visible.get(id).is_some_and(|v| *v))
        {
            continue;
        }
        v.object(ob);
    }
    (v.scene, v.notes)
}

impl View {
    /// note records a note on the current object.
    pub(crate) fn note(&mut self, reason: impl Into<String>) {
        self.notes.push(vsdx_doc::Note {
            at: self.at.clone(),
            reason: reason.into(),
        });
    }

    /// add appends an item to the current object's group.
    pub(crate) fn add(&mut self, it: render::Item) {
        self.cur.items.push(it);
    }

    /// object draws one object into its own group.
    pub(crate) fn object(&mut self, ob: &vsdx_model::Object) {
        self.at = ob.id.clone();
        let mut attrs = vec![attr("data-kind", &ob.kind)];
        if !ob.master.is_empty() {
            attrs.push(attr("data-master", &ob.master));
        }
        self.cur = render::Group {
            id: ob.id.clone(),
            attrs,
            items: Vec::new(),
        };
        self.marks(ob);
        let done = std::mem::take(&mut self.cur);
        self.scene.groups.push(done);
    }

    /// marks draws ob's picture or fill, its outline and its text into the
    /// current group.
    fn marks(&mut self, ob: &vsdx_model::Object) {
        let Some(d) = ob.draw.borrow().clone() else {
            self.note("not drawn: no drawing built");
            return;
        };
        let notes = d.notes.borrow().clone();
        for n in notes {
            self.note(n);
        }
        if ob.kind == vsdx_model::OTHER {
            self.note("not drawn: an object of kind other (OLE, ink or a guide)");
            return;
        }
        if ob.kind == vsdx_model::PICTURE {
            self.picture(ob);
        } else {
            self.fills(ob, &d);
        }
        self.strokes(ob, &d);
        let text = d.text.borrow().clone();
        if let Some(text) = text {
            let info = ob.text_block.borrow().clone();
            self.text(&text, info.as_deref());
        }
    }
}

/// pathOf converts a model path to a render path, closing it when it
/// is closed.
pub(crate) fn path_of(p: &vsdx_model::DrawPath) -> render::Path {
    let out = render::Path(
        p.segs
            .iter()
            .map(|s| render::Seg { op: s.op, p: s.p })
            .collect(),
    );
    if p.closed { out.close() } else { out }
}

impl View {
    /// fills draws the shadow, background and fill of the object's closed
    /// paths that are not NoFill.
    pub(crate) fn fills(&mut self, ob: &vsdx_model::Object, d: &vsdx_model::Drawing) {
        let mut area = render::Path::default();
        let paths = d.paths.borrow().clone();
        for p in paths.iter().filter(|p| p.closed && !p.no_fill) {
            area.0.extend(path_of(p).0);
        }
        if area.0.is_empty() {
            return;
        }
        let Some(f) = ob.fill.borrow().clone() else {
            self.note("fill not derived: not drawn");
            return;
        };
        if f.none {
            return;
        }
        let shadow = ob.shadow.borrow().clone();
        if let Some(sh) = shadow
            && sh.has_color
            && sh.has_offset
        {
            let op = if sh.has_trans {
                1.0 - sh.transparency / 100.0
            } else {
                1.0
            };
            if op > 0.0 {
                self.add(render::Item {
                    opacity: op,
                    ..fill_item(
                        offset(&area, sh.offset),
                        &sh.color,
                        vec![attr("data-role", "shadow")],
                    )
                });
            }
        }
        let (pattern, bg_hex) = (f.pattern.borrow().clone(), f.bg_hex.borrow().clone());
        if pattern.is_empty() {
            if f.hex.is_empty() {
                self.note("fill colour not derived: not drawn");
                return;
            }
            self.add(fill_item(area, &f.hex, vec![attr("data-role", "fill")]));
            return;
        }
        if !bg_hex.is_empty() {
            self.add(fill_item(
                area.clone(),
                &bg_hex,
                vec![attr("data-role", "pattern-bg")],
            ));
        } else if !f.bg_none.get() {
            self.note("pattern background not derived: drawn clear");
        }
        let mut fg = f.hex.as_str();
        if fg.is_empty() {
            fg = "#000000";
            self.note("pattern colour not derived: drawn black");
        }
        self.pattern(&pattern, &area, fg);
    }
}

/// offset returns p moved by d.
pub(crate) fn offset(p: &render::Path, d: [f64; 2]) -> render::Path {
    let moved = |pt: geom::Pt| geom::Pt {
        x: pt.x + d[0],
        y: pt.y + d[1],
    };
    render::Path(
        p.0.iter()
            .map(|s| render::Seg {
                op: s.op,
                p: s.p.map(moved),
            })
            .collect(),
    )
}

/// hatchSpec is how a FillPattern is drawn: hatch line angles (degrees
/// clockwise from x, y down) at spacing points, or dots at spacing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HatchSpec {
    pub(crate) angles: Vec<f64>,
    pub(crate) spacing: f64,
    pub(crate) dots: bool,
}

/// coarse and fine are LibreOffice's hatch spacings for Visio's
/// patterns (libvisio): 0.1 in for 2 to 7, 0.05 in for the rest.
pub(crate) const COARSE: f64 = 7.2;

pub(crate) const FINE: f64 = 3.6;

pub(crate) const HATCH_WIDTH: f64 = 0.5;

pub(crate) const DOT_SIZE: f64 = 1.0;

/// patternSpec maps the FillPattern numbers to their drawing, by the
/// contract's names (docs/contract.md §3, Pattern fills): hatch_up
/// rises to the right, hatch_down falls, grid is horizontal and
/// vertical, cross_hatch both diagonals; the _fine siblings at the
/// fine spacing.
pub(crate) fn pattern_spec(n: i64) -> Option<HatchSpec> {
    let (angles, spacing): (&[f64], f64) = match n {
        2 => (&[-45.0], COARSE),
        3 => (&[0.0, 90.0], COARSE),
        4 => (&[-45.0, 45.0], COARSE),
        5 => (&[45.0], COARSE),
        6 => (&[0.0], COARSE),
        7 => (&[90.0], COARSE),
        8 => (&[], FINE),
        19 => (&[0.0], FINE),
        20 => (&[90.0], FINE),
        21 => (&[45.0], FINE),
        22 => (&[-45.0], FINE),
        23 => (&[0.0, 90.0], FINE),
        24 => (&[-45.0, 45.0], FINE),
        _ => return None,
    };
    Some(HatchSpec {
        angles: angles.to_vec(),
        spacing,
        dots: angles.is_empty(),
    })
}

impl View {
    /// pattern draws a pattern fill's foreground over area: hatch lines or
    /// dots computed and clipped here, as plain strokes and fills.
    pub(crate) fn pattern(&mut self, name: &str, area: &render::Path, fg: &str) {
        let n = atoi(
            vsdx_vsd::FILL_PATTERN_INDEX
                .get(name)
                .copied()
                .unwrap_or(name),
        )
        .unwrap_or(0);
        let spec = match pattern_spec(n) {
            Some(spec) => spec,
            None if !(vsdx_vsd::FILL_PATTERN_MIN..=vsdx_vsd::FILL_PATTERN_MAX).contains(&n) => {
                self.note(format!("fill pattern {name} not drawn"));
                return;
            }
            None => {
                self.note(format!("fill pattern {name} drawn as dots (approximate)"));
                HatchSpec {
                    dots: true,
                    spacing: FINE * (1.0 + (n - 9) as f64 / 4.0),
                    ..HatchSpec::default()
                }
            }
        };
        if self.spent.spent() {
            self.note(format!(
                "fill pattern {name} not drawn: the drawing's patterns need too many marks"
            ));
            return;
        }
        let mut polys = render::flatten(area, 0.1);
        for p in &mut polys {
            p.closed = true;
        }
        let attrs = vec![attr("data-role", "pattern"), attr("data-pattern", name)];
        if spec.dots {
            self.spent.filled(&polys, spec.spacing, true);
            let (p, cut) = render::dots(&polys, spec.spacing, DOT_SIZE);
            self.spent.drew(&p);
            if cut {
                self.note("pattern dots cut at the bound");
            }
            self.add(fill_item(p, fg, attrs));
            return;
        }
        let mut all = render::Path::default();
        for a in spec.angles {
            self.spent.filled(&polys, spec.spacing, false);
            let (p, cut) = render::hatch(&polys, a, spec.spacing);
            self.spent.drew(&p);
            if cut {
                self.note("pattern lines cut at the bound");
            }
            all.0.extend(p.0);
        }
        self.add(render::Item {
            kind: render::STROKE_ITEM,
            path: all,
            color: fg.into(),
            width: HATCH_WIDTH,
            attrs,
            ..render::Item::default()
        });
    }
}

/// attr returns one data attribute.
pub(crate) fn attr(name: &str, value: &str) -> [String; 2] {
    [name.into(), value.into()]
}

/// fillItem returns a filled path.
fn fill_item(path: render::Path, color: &str, attrs: Vec<[String; 2]>) -> render::Item {
    render::Item {
        kind: render::FILL_ITEM,
        path,
        color: color.into(),
        attrs,
        ..render::Item::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every pattern number of the contract's names has a drawing;
    /// 9 to 18 have none of their own.
    #[test]
    fn pattern_specs() {
        for ix in vsdx_vsd::FILL_PATTERN_INDEX.values() {
            let n = atoi(ix).unwrap();
            assert!(
                pattern_spec(n).is_some_and(|s| s.dots == s.angles.is_empty()),
                "pattern {n}"
            );
        }
        assert!((9..=18).all(|n| pattern_spec(n).is_none()));
    }
}
