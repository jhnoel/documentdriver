/// Key names one cell of a sheet: a shape-level cell has Section "";
/// a cell of a named row (Property, User, Hyperlink, ...) has Row set; a
/// cell of an indexed row (Geometry, Character, Paragraph, Connection,
/// Layer, Field, Tabs) has RowIX >= 0. SectionIX is the IX of a
/// repeatable section (Geometry), -1 otherwise. Keys compare with ==.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub section: String,
    pub section_ix: i64,
    pub row: String,
    pub row_ix: i64,
    pub cell: String,
}

/// ShapeCell returns the key of a shape-level cell.
pub fn shape_cell(name: &str) -> Key {
    Key { section_ix: -1, row_ix: -1, cell: name.to_string(), ..Default::default() }
}

/// NamedRowCell returns the key of a cell of a named row (Prop.Cost's
/// Value is NamedRowCell("Property", "Cost", "Value")).
pub fn named_row_cell(section: &str, row: &str, cell: &str) -> Key {
    Key { section: section.to_string(), section_ix: -1, row: row.to_string(), row_ix: -1, cell: cell.to_string() }
}

/// IndexedRowCell returns the key of a cell of an indexed row.
pub fn indexed_row_cell(section: &str, section_ix: i64, row_ix: i64, cell: &str) -> Key {
    Key { section: section.to_string(), section_ix, row: String::new(), row_ix, cell: cell.to_string() }
}

impl Key {
    /// WithCell returns k, which names a row, with its cell set to name.
    pub fn with_cell(&self, name: &str) -> Key {
        Key { cell: name.to_string(), ..self.clone() }
    }
}
