//! Direct run formatting that says what the text inherits anyway: read's
//! markup leaves it out (docs/contract.md, section 7).

use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// Base is what a paragraph style and the document defaults give a run, and
/// which of it read cannot tell for certain.
#[derive(Clone, Debug, Default)]
pub(crate) struct Base {
    pub(crate) props: RunProps,
    /// The font in effect is a theme's, whose name read does not show.
    pub(crate) theme_font: bool,
    /// The colour in effect is no RRGGBB (automatic).
    pub(crate) other_color: bool,
    /// A layer shades the text or its paragraph.
    pub(crate) shaded: bool,
}

/// has_theme_font reports whether run properties rpr name a theme font for
/// the text read shows the font of.
fn has_theme_font(rpr: Node) -> bool {
    docx_model::child_w(rpr, "rFonts").is_some_and(|f| {
        ["asciiTheme", "hAnsiTheme"]
            .iter()
            .any(|a| docx_model::attr(f, a).is_some())
    })
}

/// shades reports whether property container p (nil for none) holds a w:shd
/// that may put a colour behind the text: anything but a clear one without a
/// fill.
fn shades(p: Option<Node>) -> bool {
    p.and_then(|p| docx_model::child_w(p, "shd"))
        .is_some_and(|shd| {
            let is = |name: &str, plain: &[&str]| plain.contains(&&*docx_model::attr_or(shd, name));
            !(is("val", &["", "clear", "nil"]) && is("fill", &["", "auto"]))
                || docx_model::attr(shd, "themeFill").is_some()
        })
}

impl Base {
    /// add puts run properties rpr over the base.
    fn add(&mut self, rpr: Node) {
        collect_run_props(rpr, &mut self.props);
        // A later layer's font name wins over an earlier one's theme font,
        // and its colour over an automatic one.
        if has_theme_font(rpr) {
            self.theme_font = true;
        } else if docx_model::run_font(docx_model::child_w(rpr, "rFonts")).is_some() {
            self.theme_font = false;
        }
        if let Some(c) = docx_model::child_w(rpr, "color") {
            self.other_color = !all_hex(&docx_model::attr_or(c, "val"));
        }
        self.shaded |= shades(Some(rpr));
    }
}

impl Styles {
    /// paragraph_base is the Base of a run in a paragraph of style id (nil
    /// for none), memoised.
    fn paragraph_base(&self, id: Option<&str>) -> Rc<Base> {
        let key = id.map(str::to_string);
        if let Some(b) = self.bases.borrow().get(&key) {
            return b.clone();
        }
        let mut b = Base::default();
        if let Some(p) = self.r_default.and_then(|d| docx_model::child_w(d, "rPr")) {
            b.add(p);
        }
        for &n in id.map(|id| self.chain(id)).iter().flat_map(|c| c.iter()) {
            if let Some(p) = docx_model::child_w(n, "rPr") {
                b.add(p);
            }
            b.shaded |= shades(docx_model::child_w(n, "pPr"));
        }
        let b = Rc::new(b);
        self.bases.borrow_mut().insert(key, b.clone());
        b
    }

    /// table_base is what table style id (the default one when it is nil)
    /// may set for text in its table, any of its conditional formats
    /// included, memoised. Which of them reaches a cell read does not say.
    fn table_base(&self, id: Option<&str>) -> Rc<Base> {
        let key = id.map(str::to_string);
        if let Some(b) = self.table_bases.borrow().get(&key) {
            return b.clone();
        }
        let mut b = Base::default();
        let default = || {
            let mut styles = self.nodes.iter();
            let is_default = |n: Node| {
                docx_model::attr_or(n, "type") == "table"
                    && docx_model::attr(n, "default").is_some_and(|v| !is_off(&v))
            };
            styles.find(|(_, n)| is_default(**n)).map(|(id, _)| &**id)
        };
        for &n in id
            .or_else(default)
            .map(|id| self.chain(id))
            .iter()
            .flat_map(|c| c.iter())
        {
            n.walk(&mut |n| {
                if docx_model::is_w(n, "rPr") {
                    b.add(n);
                } else if docx_model::is_w(n, "shd") {
                    b.shaded |= n.parent().is_some_and(|p| shades(Some(p)));
                }
                true
            });
        }
        let b = Rc::new(b);
        self.table_bases.borrow_mut().insert(key, b.clone());
        b
    }

    /// tables_of are the Bases of the tables run is in.
    fn tables_of(&self, run: Node) -> Vec<Rc<Base>> {
        std::iter::successors(run.parent(), |n| n.parent())
            .filter(|&n| docx_model::is_w(n, "tbl"))
            .map(|t| {
                let style = docx_model::child_w(t, "tblPr")
                    .and_then(|p| docx_model::child_w(p, "tblStyle"))
                    .and_then(|s| docx_model::attr(s, "val"));
                self.table_base(style.as_deref())
            })
            .collect()
    }

    /// drop_redundant unsets in props, the direct properties rpr of run, each
    /// one that gives the text what it has without it: the value the
    /// document defaults and the paragraph's style set or, where they set
    /// none, a toggle that is off or black for automatic text on no
    /// colour. A property the run's character style or a table's style sets
    /// stays, and so does every one of a run with a tracked formatting
    /// change, and a font or colour read cannot compare (a theme font, an
    /// automatic colour).
    pub(crate) fn drop_redundant(
        &self,
        run: Node,
        rpr: Node,
        original: bool,
        character_style: &str,
        props: &mut RunProps,
    ) {
        let tracked =
            docx_model::child_w(run, "rPr").and_then(|p| docx_model::child_w(p, "rPrChange"));
        if *props == RunProps::default() || tracked.is_some() {
            return;
        }
        let key = self.paragraph_key(run, original);
        let base = self.paragraph_base(key.has_p_style.then_some(&*key.p_style));
        let tables = self.tables_of(run);
        // What is left in rest is redundant.
        let mut rest = props.clone();
        if !character_style.is_empty() {
            rest.clear_set_by(&self.character_props(character_style));
        }
        for t in &tables {
            rest.clear_set_by(&t.props);
        }
        let b = &base.props;
        rest.weight_set &= rest.weight_normal != (b.weight_set && !b.weight_normal);
        rest.style_set &= rest.style_normal != (b.style_set && !b.style_normal);
        let given = |local| docx_model::child_w(rpr, local).is_some();
        rest.deco_set &= (!given("u") || rest.underline == b.underline)
            && (!given("strike") || rest.strike == b.strike);
        rest.vert_set &= rest.vert == b.vert;
        if rest.highlight != b.highlight {
            rest.highlight.clear();
        }
        rest.size_set &= b.size_set && rest.size == b.size;
        let theme_font =
            base.theme_font || has_theme_font(rpr) || tables.iter().any(|t| t.theme_font);
        rest.font_set &= !theme_font && b.font_set && rest.font == b.font;
        rest.color_set &= !base.other_color
            && !tables.iter().any(|t| t.other_color)
            && if b.color_set {
                rest.color.eq_ignore_ascii_case(&b.color)
            } else {
                rest.color == "000000"
                    && !base.shaded
                    && !tables.iter().any(|t| t.shaded)
                    && !on_colour(run, rpr)
            };
        props.clear_set_by(&rest);
    }

    /// shown_run is the direct formatting read shows on run where the markup
    /// names its paragraph's style: project_run's, as resolved_run gives the
    /// resolved one.
    pub fn shown_run(&self, run: Node) -> RunFormat {
        let f = self.project_run(run, false, true);
        let style = f.character_style.clone();
        run_format_of(f, style.into())
    }
}

/// on_colour reports whether the text of run, whose properties are rpr, may
/// stand on a colour: shaded or highlighted itself, in a shaded paragraph,
/// cell or table, in a text box (whose fill read does not know) or in a
/// document with a background. Automatic text is white on a dark one.
fn on_colour(run: Node, rpr: Node) -> bool {
    let highlighted = docx_model::child_w(rpr, "highlight");
    if highlighted.is_some() || shades(Some(rpr)) {
        return true;
    }
    std::iter::successors(run.parent(), |n| n.parent()).any(|n| match n.local() {
        "p" => shades(docx_model::child_w(n, "pPr")),
        "tc" => shades(docx_model::child_w(n, "tcPr")),
        "tbl" => shades(docx_model::child_w(n, "tblPr")),
        "txbxContent" => true,
        "document" => docx_model::child_w(n, "background").is_some(),
        _ => false,
    })
}
