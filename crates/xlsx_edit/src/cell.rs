use crate::*;
use gostd::bail;
use ooxml_xmlscan::Kind;
use std::borrow::Cow;

/// Formula is a cell's <f> as an edit writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Formula {
    /// Text is the stored form (no "=", prefixes such as _xlfn. written
    /// out); "" for a shared child.
    pub text: String,
    /// Type is t: "" (normal), "shared" or "array".
    pub type_: String,
    /// Ref is ref ("" for none): the cells of a shared group or an array.
    pub ref_: String,
    /// SI is si, when HasSI.
    pub si: i64,
    pub has_si: bool,
}

/// cellParts is one <c> element taken apart: its start tag's attributes
/// (names as written, values decoded) and its element children by local
/// name, in order, as written.
#[derive(Clone, Debug, Default)]
pub(crate) struct CellParts<'a> {
    pub(crate) name: &'a str,
    pub(crate) attrs: Vec<(&'a str, Cow<'a, str>)>,
    pub(crate) children: Vec<CellChild<'a>>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CellChild<'a> {
    pub(crate) local: &'a str,
    pub(crate) xml: Cow<'a, str>,
}

/// splitCell takes the <c> element xml apart. Text between its children
/// (whitespace) is dropped: the cell is being rewritten.
pub(crate) fn split_cell(xml: &str) -> gostd::Result<CellParts<'_>> {
    let n = match ooxml_xmlscan::next(xml, 0) {
        Ok(n) if n.is_element() && n.local(xml) == "c" => n,
        _ => bail!("edit: not a <c> element"),
    };
    let mut out = CellParts {
        name: n.name(xml),
        attrs: tag_attrs(xml, n),
        children: Vec::new(),
    };
    if n.kind == Kind::EmptyTag {
        return Ok(out);
    }
    let mut i = n.end;
    while i < xml.len() as i64 {
        let c = ooxml_xmlscan::next(xml, i).map_err(|_| err_lex())?;
        if c.is_element() {
            let (_, end) = ooxml_xmlscan::element_end(xml, c).map_err(|_| err_lex())?;
            out.children.push(CellChild {
                local: c.local(xml),
                xml: slice(xml, c.start, end).into(),
            });
            i = end;
        } else if c.kind == Kind::EndTag {
            return Ok(out);
        } else {
            i = c.end;
        }
    }
    Ok(out)
}

/// tag_attrs returns the attributes of tag n of xml, values decoded.
fn tag_attrs(xml: &str, n: ooxml_xmlscan::Token) -> Vec<(&str, Cow<'_, str>)> {
    ooxml_xmlscan::attrs(xml, n)
        .map(|a| (a.name(xml), a.value(xml)))
        .collect()
}

impl<'a> CellParts<'a> {
    /// join renders the parts back into a <c> element, children in x:CT_Cell
    /// order (f, v, is, extLst; children the order does not list keep their
    /// place after those it does).
    pub(crate) fn join(&self) -> gostd::Result<String> {
        let mut w = ooxml_splice::Writer::default();
        w.start(self.name);
        for (name, value) in &self.attrs {
            w.attr(name, value);
        }
        w.end();
        let x = w.string()?;
        if self.children.is_empty() {
            return Ok(x);
        }
        let mut kids: Vec<&CellChild> = self.children.iter().collect();
        kids.sort_by_key(|k| match cell_rank(k.local) {
            r if r < 0 => cell_order().len() as i64,
            r => r,
        });
        let mut b = open_tag(x);
        for k in kids {
            b += &k.xml;
        }
        b += "</";
        b += self.name;
        b.push('>');
        Ok(b)
    }

    /// set sets the named attribute of the cell's start tag to value.
    pub(crate) fn set(&mut self, name: &'a str, value: impl Into<Cow<'a, str>>) {
        match self.attrs.iter_mut().find(|a| a.0 == name) {
            Some(a) => a.1 = value.into(),
            None => self.attrs.push((name, value.into())),
        }
    }

    /// remove deletes the named attribute from the cell's start tag.
    pub(crate) fn remove(&mut self, name: &str) {
        if let Some(i) = self.attrs.iter().position(|a| a.0 == name) {
            self.attrs.remove(i);
        }
    }

    /// child returns the index of the child with the given local name.
    pub(crate) fn child(&self, local: &str) -> Option<usize> {
        self.children.iter().position(|k| k.local == local)
    }

    /// put replaces child local with xml ("" removes it), or adds it.
    pub(crate) fn put(&mut self, local: &'a str, xml: String) {
        match self.child(local) {
            Some(i) if xml.is_empty() => {
                self.children.remove(i);
            }
            Some(i) => self.children[i].xml = xml.into(),
            None if !xml.is_empty() => self.children.push(CellChild {
                local,
                xml: xml.into(),
            }),
            None => {}
        }
    }
}

/// open_tag turns a rendered empty-element tag into a start tag.
pub(crate) fn open_tag(mut x: String) -> String {
    if x.ends_with("/>") {
        x.truncate(x.len() - 2);
    }
    x.push('>');
    x
}

impl Sheet {
    /// emptyCell is the <c r> of (row, col) in this sheet's prefix.
    pub(crate) fn empty_cell(&self, row: i64, col: i64) -> String {
        format!(
            "<{}c r=\"{}{row}\"/>",
            self.layout().prefix,
            xlsx_formula::column_name(col)
        )
    }

    /// current returns the cell's XML, or an empty <c r> when it does not
    /// exist.
    pub(crate) fn current(&self, row: i64, col: i64) -> gostd::Result<(EditCell, String)> {
        let c = self.cell(row, col)?;
        let xml = if c.exists {
            c.xml.clone()
        } else {
            self.empty_cell(row, col)
        };
        Ok((c, xml))
    }

    /// SetFormula replaces cell (row, col)'s <f> with f, or removes it when f
    /// is nil, keeping every other attribute and child of the cell (its s,
    /// t and <v>: a shifted formula reads the same values) and the <f>'s own
    /// attributes other than t, ref and si. A cell that does not exist is
    /// created when f is not nil. It marks formulas.
    pub fn set_formula(&self, row: i64, col: i64, f: Option<&Formula>) -> gostd::Result<()> {
        let (c, xml) = self.current(row, col)?;
        if !c.exists && f.is_none() {
            return Ok(());
        }
        let mut parts = split_cell(&xml).map_err(|e| self.unreadable(&e))?;
        let mut fx = String::new();
        if let Some(f) = f {
            let mut keep = match parts.child("f") {
                Some(i) => split_attrs(&parts.children[i].xml).map_err(|e| self.unreadable(&e))?,
                None => Vec::new(),
            };
            keep.retain(|a| !matches!(a.0, "t" | "ref" | "si"));
            let mut w = ooxml_splice::Writer::default();
            w.start(&format!("{}f", self.layout().prefix));
            if !f.type_.is_empty() {
                w.attr("t", &f.type_);
            }
            for (name, value) in &keep {
                w.attr(name, value);
            }
            if !f.ref_.is_empty() {
                w.attr("ref", &f.ref_);
            }
            if f.has_si {
                w.attr("si", &f.si.to_string());
            }
            w.text(&f.text);
            w.end();
            fx = w.string()?;
        }
        parts.put("f", fx);
        let out = parts.join()?;
        self.set_cell_over(&c, &out, false)?;
        self.w.mark_formulas();
        Ok(())
    }
}

/// splitAttrs returns the attributes of the start tag that begins xml.
pub(crate) fn split_attrs(xml: &str) -> gostd::Result<Vec<(&str, Cow<'_, str>)>> {
    let n = ooxml_xmlscan::next(xml, 0).map_err(|_| err_lex())?;
    Ok(tag_attrs(xml, n))
}

impl Sheet {
    /// SetCachedValue sets the cached value of an existing formula cell: its
    /// <v> to v and its t to t ("" removes t: a number), keeping its <f> and
    /// everything else. It is the --recalc step's splice of a computed value
    /// and does not mark the recalculation state. A cell without a formula is
    /// refused: the tool never writes a value it computed into a value cell.
    pub fn set_cached_value(&self, row: i64, col: i64, t: &str, v: &str) -> gostd::Result<()> {
        let c = self.cell(row, col)?;
        if !c.exists || !c.raw.f.present {
            bail!(
                "edit: {}{row} holds no formula",
                xlsx_formula::column_name(col)
            );
        }
        let mut parts = split_cell(&c.xml).map_err(|e| self.unreadable(&e))?;
        if t.is_empty() {
            parts.remove("t");
        } else {
            parts.set("t", t);
        }
        let mut w = ooxml_splice::Writer::default();
        w.start(&format!("{}v", self.layout().prefix));
        w.text(v);
        w.end();
        parts.put("v", w.string()?);
        parts.put("is", String::new());
        let out = parts.join()?;
        self.set_cell_over(&c, &out, false)
    }

    /// SetCellStyle sets cell (row, col)'s s to style (0 removes the
    /// attribute, Excel's default), creating a style-only cell when it does
    /// not exist (and doing nothing for style 0 then). Content is kept. It
    /// does not mark the recalculation state.
    pub fn set_cell_style(&self, row: i64, col: i64, style: i64) -> gostd::Result<()> {
        if style < 0 {
            bail!("edit: style {style}");
        }
        // The old cell is not parsed (lookup): only its bytes are rewritten,
        // and the new ones are parsed by set_cell_over.
        let c = self.lookup(row, col)?;
        if !c.exists && style == 0 {
            return Ok(());
        }
        let made;
        let xml = if c.exists {
            &c.xml
        } else {
            made = self.empty_cell(row, col);
            &made
        };
        let mut parts = split_cell(xml).map_err(|e| self.unreadable(&e))?;
        if style == 0 {
            parts.remove("s");
        } else {
            parts.set("s", style.to_string());
        }
        let out = parts.join()?;
        self.set_cell_over(&c, &out, false)
    }

    /// ClearCell empties cell (row, col)'s content (range.clear): its <f>,
    /// <v>, <is> and t, cm and vm go; its s and other attributes stay. A cell
    /// left with nothing but r (and s 0) is deleted. It marks values (and
    /// formulas when the cell had one).
    pub fn clear_cell(&self, row: i64, col: i64) -> gostd::Result<()> {
        let c = self.cell(row, col)?;
        if !c.exists {
            return Ok(());
        }
        let mut parts = split_cell(&c.xml).map_err(|e| self.unreadable(&e))?;
        for a in ["t", "cm", "vm"] {
            parts.remove(a);
        }
        for k in ["f", "v", "is"] {
            parts.put(k, String::new());
        }
        let keep = !parts.children.is_empty()
            || parts
                .attrs
                .iter()
                .any(|(name, value)| *name != "r" && !(*name == "s" && value == "0"));
        let out = if keep { parts.join()? } else { String::new() };
        self.set_cell_over(&c, &out, true)
    }

    /// SetFormulaText replaces the text of cell (row, col)'s existing <f>,
    /// keeping every attribute of the <f> (t, ref, si, ca, ...) and the rest
    /// of the cell: how a shift or a rename rewrites a formula on another
    /// sheet without unsharing its group (a shared master keeps t="shared",
    /// its ref and si). A cell without an <f> is an error. It marks values
    /// (the formula cell neither appears nor goes).
    pub fn set_formula_text(&self, row: i64, col: i64, text: &str) -> gostd::Result<()> {
        let c = self.cell(row, col)?;
        if !c.exists || !c.raw.f.present {
            bail!(
                "edit: {}{row} holds no formula",
                xlsx_formula::column_name(col)
            );
        }
        let mut parts = split_cell(&c.xml).map_err(|e| self.unreadable(&e))?;
        let Some(i) = parts.child("f") else {
            return Err(self.unreadable(&err_lex()));
        };
        let mut w = ooxml_splice::Writer::default();
        w.start(&format!("{}f", self.layout().prefix));
        for (name, value) in split_attrs(&parts.children[i].xml).map_err(|e| self.unreadable(&e))? {
            w.attr(name, &value);
        }
        w.text(text);
        w.end();
        parts.children[i].xml = w.string()?.into();
        let out = parts.join()?;
        self.set_cell_over(&c, &out, false)?;
        self.w.mark_values();
        Ok(())
    }
}
