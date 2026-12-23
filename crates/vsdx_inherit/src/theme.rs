use crate::*;
use gostd::fmt::q;
use gostd::{Result, bail, errorf};
use ooxml_tree::{Kind, Node};
use std::rc::Rc;

/// Theme is the origin of a value read derives from the document's
/// theme: the effective cell stores "Themed" and its THEMEVAL() was
/// evaluated (docs/vsdx-design.md, Theme resolution).
pub const THEME: &str = "theme";

/// ThemedNotDerived is the reason, and the prefix of the reason, of a
/// value that stores "Themed" and that Effective could not evaluate.
pub const THEMED_NOT_DERIVED: &str = "themed value not derived";

/// formulaThemeVal is the bare THEMEVAL() a Themed cell holds in the
/// style named Theme (MS-VSDX 2.2.5.4.5).
pub(crate) const FORMULA_THEME_VAL: &str = "THEMEVAL()";

/// styleConnector is the NameU of the style sheet that makes a shape a
/// connector for its theme (MS-VSDX 2.2.7.4.9).
pub(crate) const STYLE_CONNECTOR: &str = "Connector";

/// maxIndex is the largest stored theme index or quick style value;
/// the cells are 16-bit (MS-VSDX 2.4.4.58).
pub(crate) const MAX_INDEX: f64 = 65535.0;

impl Resolver {
    /// Effective returns the effective cell at k for s, as Cell does, and
    /// when that cell stores "Themed" the value its THEMEVAL() evaluates to
    /// (theme.Value), in the cell's V with origin Theme. A Themed cell it
    /// cannot evaluate keeps V "Themed" and its origin, with the reason
    /// ("themed value not derived: ..."); reason is "" otherwise.
    ///
    /// A cell s inherits from its master shape or a style sheet (origin
    /// Master or Style) whose formula, or the formula its F="Inh" chain
    /// reaches, is a THEMEVAL formula is evaluated for s (inheritedThemeVal),
    /// since Visio evaluates an inherited formula in the inheriting shape
    /// and the cached V is the source sheet's own: a theme value has origin
    /// Theme, a default (THEMEVAL's second argument, for a shape with No
    /// Theme) keeps the cell's origin, and a value not derived reports V
    /// "Themed" with the reason, as a Themed cell does.
    pub fn effective(
        &self,
        s: Option<&Shape>,
        k: &vsdx_sheet::Key,
    ) -> (vsdx_sheet::SheetCell, Origin, bool, String) {
        let Some((mut c, o)) = self.cell(s, k) else {
            return (Default::default(), "", false, String::new());
        };
        if c.v == vsdx_vsd::VALUE_THEMED {
            return match self.theme_value_(s, k, &c) {
                Ok(v) => {
                    c.v = v.into();
                    (c, THEME, true, String::new())
                }
                Err(err) => (c, o, true, format!("{THEMED_NOT_DERIVED}: {err}")),
            };
        }
        if o != MASTER && o != STYLE {
            return (c, o, true, String::new());
        }
        let Some(tv) = self.inherited_formula(s, k) else {
            return (c, o, true, String::new());
        };
        match self.inherited_theme_val(s, k, &tv) {
            Ok((v, from_theme)) => {
                c.v = v.into();
                (c, if from_theme { THEME } else { o }, true, String::new())
            }
            Err(err) => {
                c.v = vsdx_vsd::VALUE_THEMED.into();
                (c, o, true, format!("{THEMED_NOT_DERIVED}: {err}"))
            }
        }
    }

    /// themeValue evaluates the Themed cell c at k of s: its formula must
    /// be the bare THEMEVAL() or F="Inh" over one (a Themed cell under any
    /// other formula is not derived), and k must name a property
    /// theme.PropOf knows.
    pub(crate) fn theme_value_(
        &self,
        s: Option<&Shape>,
        k: &vsdx_sheet::Key,
        c: &vsdx_sheet::SheetCell,
    ) -> Result<String> {
        if vsdx_theme::prop_of(&k.section, &k.cell).is_none() {
            bail!("theme property of {} not derived", k.cell);
        }
        self.themed_formula(s, k, c)?;
        self.theme_value(s, k)
    }

    /// ThemeValue evaluates the bare THEMEVAL() of the cell at k for s
    /// (theme.Value with s's theme index and quick style cells), whatever
    /// the cell stores: the value a Themed cell at k stands for. An error
    /// says why it is not derived.
    pub fn theme_value(&self, s: Option<&Shape>, k: &vsdx_sheet::Key) -> Result<String> {
        let Some(doc) = &self.doc else {
            bail!("no document")
        };
        let Some(prop) = vsdx_theme::prop_of(&k.section, &k.cell) else {
            bail!("theme property of {} not derived", k.cell)
        };
        let t = doc.theme()?;
        let ctx = vsdx_theme::Context {
            index: &|name| self.theme_index(s, name),
            root: &|_| self.root_value(k),
            connector: self.is_connector(s),
        };
        vsdx_theme::value(t.as_deref(), prop, &ctx)
    }

    /// themedFormula reports an error unless the Themed cell c at k holds
    /// the bare THEMEVAL(), or F="Inh" and the cell it inherits (the
    /// master's or the style chain's, found with s's own sheet left out)
    /// is Themed under THEMEVAL() or F="Inh" too. A style's Inh is taken
    /// as inherited from its parent chain, which ends at the style named
    /// Theme in the corpus (docs/vsdx-design.md, Theme resolution).
    pub(crate) fn themed_formula(
        &self,
        s: Option<&Shape>,
        k: &vsdx_sheet::Key,
        c: &vsdx_sheet::SheetCell,
    ) -> Result<()> {
        if c.has_f && c.f == FORMULA_THEME_VAL {
            return Ok(());
        }
        if !c.inherited() {
            bail!("themed value with formula {} not derived", q(&c.f));
        }
        let Some(s) = s.filter(|s| s.sheet.borrow().is_some()) else {
            return Ok(());
        };
        let Some((inh, _)) = self.cell(Some(&s.without_sheet()), k) else {
            bail!("themed value inherits no cell")
        };
        if inh.v != vsdx_vsd::VALUE_THEMED {
            bail!("themed value inherits {}", q(&inh.v));
        }
        if (inh.has_f && inh.f == FORMULA_THEME_VAL) || inh.inherited() {
            return Ok(());
        }
        bail!("themed value with formula {} not derived", q(&inh.f))
    }

    /// themeIndex returns the effective integer of theme index or quick
    /// style cell name for s: the shape's sheet, its master shape's, then
    /// its three style chains, which must agree (the cells belong to no
    /// style category). A cell no sheet stores is 0 (MS-VSDX 2.2.5.3.3.1);
    /// 65534 is the page sheet's value of the cell (MS-VSDX 2.4.4.58).
    pub(crate) fn theme_index(&self, s: Option<&Shape>, name: &'static str) -> Result<i64> {
        let v = self.index_cell(s, name)?;
        if v != vsdx_theme::PAGE_INDEX {
            return Ok(v);
        }
        if let Some(gv) = group_index_cell(s, name)? {
            return Ok(gv);
        }
        let Some(page) = s.and_then(|s| s.page.borrow().clone()) else {
            bail!("{name} 65534: the page sheet is not known")
        };
        let pv = self
            .index_cell(Some(&page), name)
            .map_err(|err| errorf!(wrap err; "page sheet: {err}"))?;
        if pv == vsdx_theme::PAGE_INDEX {
            bail!("page sheet {name} 65534 not derived");
        }
        Ok(pv)
    }

    /// indexCell returns the stored integer of cell name for s without the
    /// page step: the shape's, the master shape's, or the value its style
    /// chains agree on, 0 when none stores it.
    pub(crate) fn index_cell(&self, s: Option<&Shape>, name: &'static str) -> Result<i64> {
        let k = vsdx_sheet::shape_cell(name);
        if let Some((c, _)) = self.cell(s, &k) {
            return index_value(name, &c.v);
        }
        let master = self.master_shape(s);
        let mut found: Option<vsdx_sheet::Text> = None;
        for cat in STYLE_CATEGORIES {
            let Some(c) = style_start(s, master.as_deref(), cat)
                .and_then(|id| self.style_cell_(cat, id, &(&k).into()))
            else {
                continue;
            };
            if found.as_ref().is_some_and(|v| *v != c.v) {
                bail!("{name} differs between the line, fill and text style chains");
            }
            found = Some(c.v);
        }
        match found {
            None => Ok(0),
            Some(v) => index_value(name, &v),
        }
    }
}

/// groupIndexCell returns the value of theme index cell name that a
/// 65534 of s stands for when s's shape element is inside a group: the
/// value stored on the nearest enclosing group shape (a Shape ancestor
/// in the tree) that stores the cell as other than 65534, and false
/// when none does (the page sheet's value then applies). The evidence
/// is the corpus's cached values (60489.vsdx and tika's copy): group
/// 111 stores ThemeIndex, ColorSchemeIndex and FontSchemeIndex 40, its
/// members store none and reach 65534 through style Theme, the page
/// sheet stores none (0, No Theme), and their cached THEMEVAL values
/// are the theme's (TestThemeCorpus). It reads the ancestors' own Cell
/// children only, walking up the tree the tokenizer built.
pub(crate) fn group_index_cell(s: Option<&Shape>, name: &str) -> Result<Option<i64>> {
    let Some(node) = s.and_then(|s| s.sheet.borrow().as_ref()?.node) else {
        return Ok(None);
    };
    let mut up = node.parent();
    while let Some(p) = up {
        up = p.parent();
        if p.kind() != Kind::ElementNode || p.local() != vsdx_vsd::ELEM_SHAPE {
            continue;
        }
        let stored = p
            .elements_seq()
            .find(|c| c.local() == vsdx_vsd::ELEM_CELL && c.attr("N").is_some_and(|n| n == name));
        if let Some(c) = stored {
            let iv = index_value(name, &c.attr("V").unwrap_or_default())
                .map_err(|err| errorf!(wrap err; "enclosing group: {err}"))?;
            if iv != vsdx_theme::PAGE_INDEX {
                return Ok(Some(iv));
            }
        }
    }
    Ok(None)
}

/// indexValue parses stored value v of index cell name: an integer from
/// 0 to 65535.
pub(crate) fn index_value(name: &str, v: &str) -> Result<i64> {
    match vsdx_vsd::number(v) {
        Some(n) if n == n.trunc() && (0.0..=MAX_INDEX).contains(&n) => Ok(n as i64),
        _ => bail!("{name} {} not derived", q(v)),
    }
}

impl Resolver {
    /// rootValue returns the root style sheet's (ID 0) value of the cell
    /// at k, the Character row 0's for a Character cell.
    pub(crate) fn root_value(&self, k: &vsdx_sheet::Key) -> Result<String> {
        let mut k = k.clone();
        if k.section == vsdx_vsd::SECTION_CHARACTER {
            k.row_ix = 0;
        }
        let Some((c, _)) = self.cell(None, &k) else {
            bail!("{} not stored", k.cell)
        };
        if c.v == vsdx_vsd::VALUE_THEMED {
            bail!("{} is themed", k.cell);
        }
        Ok(c.v.into_owned())
    }

    /// isConnector reports whether s inherits from the style sheet named
    /// Connector through any of its line, fill and text style chains
    /// (MS-VSDX 2.2.7.4.9).
    pub(crate) fn is_connector(&self, s: Option<&Shape>) -> bool {
        let Some(doc) = self.doc.as_ref().filter(|_| s.is_some()) else {
            return false;
        };
        let master = self.master_shape(s);
        STYLE_CATEGORIES.into_iter().any(|cat| {
            let Some(id) = style_start(s, master.as_deref(), cat) else {
                return false;
            };
            let mut cur = id;
            self.style_walk(cat, id, &mut |_| {
                let ss = doc.styles.borrow().get(&cur).cloned();
                if let Some(ss) = ss {
                    if ss.name_u == STYLE_CONNECTOR {
                        return true;
                    }
                    if let Some(parent) = style_parent(&ss, cat) {
                        cur = parent;
                    }
                }
                false
            })
        })
    }
}

/// PageShape builds the resolver shape of a PageSheet node (a page's or
/// a master's): its indexed sheet and its LineStyle, FillStyle and
/// TextStyle attributes as stored. A nil node gives an empty shape with
/// no sheet.
pub fn page_shape(node: impl Into<Option<Node>>) -> Rc<Shape> {
    let shape = Shape::default();
    if let Some(node) = node.into() {
        shape.sheet.replace(Some(vsdx_sheet::index(node).0));
        let ids = ["LineStyle", "FillStyle", "TextStyle"]
            .map(|name| node.attr(name).and_then(|v| parse_style_id(&v)));
        shape.styles.set(ids.map(Option::unwrap_or_default));
        shape.has_style.set(ids.map(|id| id.is_some()));
    }
    Rc::new(shape)
}

/// parseStyleID parses a stored style attribute: an unsigned 32-bit
/// integer.
pub(crate) fn parse_style_id(v: &str) -> Option<u32> {
    gostd::strconv::parse_uint(v, 10, 32).ok().map(|u| u as u32)
}
