use crate::*;
use gostd::{Result, errorf};
use ooxml_tree::Node;
use ooxml_xmlscan::escape_attr;
use std::collections::BTreeMap;
use vsdx_vsd as vsd;

/// propTypeNames is the Property Type code table: the Type cell holds
/// one of these codes and the Value cell renders by it. It matches
/// internal/vsdx/model's table (string 0, fixed_list 1, number 2,
/// boolean 3, variable_list 4, date 5, duration 6, currency 7).
pub(crate) static PROP_TYPE_NAMES: &[&str] = &[
    "string",
    "fixed_list",
    "number",
    "boolean",
    "variable_list",
    "date",
    "duration",
    "currency",
];

/// PropTypeCode returns the Type code for a type name ("string",
/// "fixed_list", "number", "boolean", "variable_list", "date",
/// "duration", "currency"), and false when there is none.
pub fn prop_type_code(name: &str) -> Option<i64> {
    PROP_TYPE_NAMES
        .iter()
        .position(|want| *want == name)
        .map(|code| code as i64)
}

/// PropTypeName returns the type name for a Type code, and false when
/// the code is outside the table.
pub fn prop_type_name(code: i64) -> Option<String> {
    usize::try_from(code)
        .ok()
        .and_then(|code| PROP_TYPE_NAMES.get(code))
        .map(|name| name.to_string())
}

/// PropState is the effective shape data row of a shape: whether the
/// row exists, its type, whether it is data-linked (DataLinked 1), the
/// Value cell's unit and its formula.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PropState {
    pub exists: bool,
    pub type_name: String,
    pub type_code: i64,
    pub linked: bool,
    pub unit: String,
    pub formula: String,
    pub has_formula: bool,
}

/// PropAdd is a new shape data row to add: its name, label, format,
/// type code and the Value cell's stored V and U (already encoded by
/// the caller from the plan value).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PropAdd {
    pub name: String,
    pub label: String,
    pub format: String,
    pub type_code: i64,
    pub v: String,
    pub u: String,
    /// overrideOnlyValue marks a row holding only the Value cell (an
    /// instance override), set by SetProp and never by callers.
    pub(crate) override_only_value: bool,
}

impl Workspace {
    /// PropState returns the effective shape data row of the shape at
    /// shape: whether it exists, its type (from the Type cell, string when
    /// absent), whether DataLinked is 1, the Value cell's U and its
    /// formula (absent when no sheet stores the cell). A missing shape is
    /// an ErrNotFound error.
    pub fn prop_state(&self, shape: &str, row: &str) -> Result<PropState> {
        let (_, shape_node) = self.shape_for_prop(shape)?;
        let is = prop_shape(shape_node);
        let r = vsdx_inherit::new(&self.doc);
        let rows = r.rows(Some(&is), vsd::SECTION_PROPERTY);
        let Some(eff) = rows.iter().find(|eff| eff.key.row == row) else {
            return Ok(PropState::default());
        };
        let mut out = PropState {
            exists: true,
            type_name: "string".to_string(),
            ..PropState::default()
        };
        if let Some((c, _)) = r.cell(Some(&is), &eff.key.with_cell("Type"))
            && let Some(f) = vsd::number(&c.v)
        {
            let n = gostd::math::to_int(f);
            if f == n as f64
                && let Some(name) = prop_type_name(n)
            {
                (out.type_name, out.type_code) = (name, n);
            }
        }
        if let Some((c, _)) = r.cell(Some(&is), &eff.key.with_cell("DataLinked")) {
            out.linked = vsd::bool(&c.v).unwrap_or(false);
        }
        if let Some((c, _)) = r.cell(Some(&is), &eff.key.with_cell("Value")) {
            out.unit = c.u.into_owned();
            (out.formula, out.has_formula) = (c.f.into_owned(), c.has_f);
        }
        Ok(out)
    }

    /// AddProp adds a new shape data row to the shape at shape: a full
    /// Property row (Value, Prompt, Label, Format, SortKey, Type,
    /// Invisible, Verify, DataLinked, LangID, Calendar in Visio's order)
    /// appended to the shape's Property section, creating the section when
    /// the shape has none. A local row of the same name stored with
    /// Del="1" is removed first, so the new row is the only one of its
    /// name. A missing shape is an ErrNotFound error.
    pub fn add_prop(&self, shape: &str, p: &PropAdd) -> Result<()> {
        let (part, shape_node) = self.shape_for_prop(shape)?;
        if p.name.is_empty() {
            return Err(errorf!("vsdx edit: a prop has no name"));
        }
        let h = self.core.target(&part, shape, &[shape_node]);
        let section = self.ensure_property_section(&part, shape_node)?;
        if let Some(old) = find_child(section, vsd::ELEM_ROW, &p.name) {
            if old.attr("Del").as_deref() != Some("1") {
                return Err(errorf!(
                    "vsdx edit: a row named {} already exists",
                    gostd::fmt::q(&p.name)
                ));
            }
            h.remove_node(old).map_err(wrap_edit)?;
        }
        self.insert_prop_row(&part, section, p, &format!("row {}", p.name))
    }

    /// SetProp sets the Value cell of the shape data row row of the shape
    /// at shape to V and U: it updates the shape's own Value cell in
    /// place (removing any local formula) or, when the shape stores no
    /// such row (the row comes only from its master), creates a local row
    /// holding only the Value cell, as Visio writes instance overrides.
    /// A missing shape is an ErrNotFound error.
    pub fn set_prop(&self, shape: &str, row: &str, v: &str, u: &str) -> Result<()> {
        let (part, shape_node) = self.shape_for_prop(shape)?;
        if row.is_empty() {
            return Err(errorf!("vsdx edit: a prop has no name"));
        }
        let h = self.core.target(&part, shape, &[shape_node]);
        let section = find_child(shape_node, vsd::ELEM_SECTION, vsd::SECTION_PROPERTY);
        let local = section.and_then(|s| find_child(s, vsd::ELEM_ROW, row));
        if let Some(local) = local.filter(|l| l.attr("Del").as_deref() != Some("1")) {
            let Some(cell) = find_cell(local, "Value") else {
                let nodes = self
                    .core
                    .parse(
                        local,
                        prop_cell_fragment("Value", v, u).as_bytes(),
                        &BTreeMap::new(),
                    )
                    .map_err(|err| errorf!(wrap err; "vsdx edit: Value cell: {err}"))?;
                let Some(n) = single_elem(&nodes, vsd::ELEM_CELL) else {
                    return Err(errorf!(
                        "vsdx edit: Value fragment is not a single Cell element"
                    ));
                };
                let pos = self
                    .core
                    .slot_end(
                        local,
                        "v:Row",
                        &vsdx_ns().name(vsd::ELEM_CELL),
                        true,
                        None,
                        None,
                    )
                    .map_err(wrap_edit)?;
                return self.core.insert(&part, pos, n, &[]).map_err(wrap_edit);
            };
            h.set_node_attr(cell, "V", v).map_err(wrap_edit)?;
            set_or_remove(&h, cell, "U", u).map_err(wrap_edit)?;
            if cell.attr_raw("F").is_some() {
                h.remove_node_attr(cell, "F").map_err(wrap_edit)?;
            }
            return Ok(());
        }
        let section = match section {
            Some(section) => section,
            None => self.ensure_property_section(&part, shape_node)?,
        };
        let p = PropAdd {
            name: row.to_string(),
            v: v.to_string(),
            u: u.to_string(),
            override_only_value: true,
            ..PropAdd::default()
        };
        self.insert_prop_row(&part, section, &p, "Value cell")
    }

    /// insert_prop_row inserts the Row of p at the end of section's rows;
    /// what names the row in a parse error.
    fn insert_prop_row(&self, part: &str, section: Node, p: &PropAdd, what: &str) -> Result<()> {
        let nodes = self
            .core
            .parse(section, &prop_row_fragment(p), &BTreeMap::new())
            .map_err(|err| errorf!(wrap err; "vsdx edit: {what}: {err}"))?;
        let Some(n) = single_elem(&nodes, vsd::ELEM_ROW) else {
            return Err(errorf!(
                "vsdx edit: row fragment is not a single Row element"
            ));
        };
        let pos = self
            .core
            .slot_end(
                section,
                "v:Section",
                &vsdx_ns().name(vsd::ELEM_ROW),
                true,
                None,
                None,
            )
            .map_err(wrap_edit)?;
        self.core.insert(part, pos, n, &[]).map_err(wrap_edit)
    }

    /// shapeForProp resolves a shape address to its page part and its
    /// working Shape element, as SetCells does for a shape.
    pub(crate) fn shape_for_prop(&self, shape: &str) -> Result<(String, Node)> {
        let a = vsd::parse(shape).map_err(wrap_edit)?;
        if a.kind != vsd::KIND_SHAPE || a.in_master {
            return Err(errorf!(
                "vsdx edit: {shape}: want a page shape address (page0/s5)"
            ));
        }
        let (part, root) = self.page_root(&page_of(&a))?;
        match self.shape_in(&part, root, a.shape, a.dup) {
            Some(node) => Ok((part, node)),
            None => Err(not_found_at(shape)),
        }
    }
}

/// findChild returns the direct child of parent of local name elem
/// with N equal to name, or nil.
pub(crate) fn find_child(parent: Node, elem: &str, name: &str) -> Option<Node> {
    parent
        .elements_seq()
        .find(|c| is_elem(*c, elem) && c.attr("N").unwrap_or_default() == name)
}

impl Workspace {
    /// ensurePropertySection returns the shape's Property Section,
    /// creating it in schema order when the shape has none
    /// (ensureSection).
    pub(crate) fn ensure_property_section(&self, part: &str, shape_node: Node) -> Result<Node> {
        self.ensure_section(part, shape_node, vsd::SECTION_PROPERTY)
    }

    /// ensureSection returns the shape's Section named name, creating it in
    /// schema order when the shape has none: the existing section when
    /// there is one, else a new Section created by a Parse and a SlotEnd
    /// insert, as SetText does for sections.
    pub(crate) fn ensure_section(&self, part: &str, shape_node: Node, name: &str) -> Result<Node> {
        self.ensure_section_in(part, shape_node, "v:Shape", name)
    }
}

/// propRowFragment returns the Row element of p as XML: the full row
/// of AddProp (Value, Prompt, Label, Format, SortKey, Type, Invisible,
/// Verify, DataLinked, LangID, Calendar), or, when p carries only
/// a value, the instance override row holding only the Value cell.
pub(crate) fn prop_row_fragment(p: &PropAdd) -> Vec<u8> {
    let mut b = format!("<Row N='{}'>", escape_attr(&p.name, b'\''));
    b.push_str(&prop_cell_fragment("Value", &p.v, &p.u));
    if !p.override_only_value {
        let code = gostd::strconv::itoa(p.type_code);
        for (name, v) in [
            ("Prompt", ""),
            ("Label", p.label.as_str()),
            ("Format", p.format.as_str()),
            ("SortKey", ""),
            ("Type", code.as_str()),
            ("Invisible", "0"),
            ("Verify", "0"),
            ("DataLinked", "0"),
            ("LangID", "en-US"),
            ("Calendar", "0"),
        ] {
            b.push_str(&prop_cell_fragment(name, v, ""));
        }
    }
    b.push_str("</Row>");
    b.into_bytes()
}

/// propCellFragment returns one Cell with N name, V v and U u (when u
/// is not empty) as XML.
pub(crate) fn prop_cell_fragment(name: &str, v: &str, u: &str) -> String {
    let mut b = format!("<Cell N='{name}' V='{}'", escape_attr(v, b'\''));
    if !u.is_empty() {
        b.push_str(&format!(" U='{}'", escape_attr(u, b'\'')));
    }
    b.push_str("/>");
    b
}

#[cfg(test)]
#[path = "props_test.rs"]
mod tests;
