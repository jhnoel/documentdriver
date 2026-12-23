use std::borrow::Cow;
use std::hash::{Hash, Hasher};

/// Text of a key or a cell: borrowed from the document or a constant
/// wherever possible, so that looking a cell up copies nothing.
pub type Text = Cow<'static, str>;

/// Key names one cell of a sheet: a shape-level cell has Section "";
/// a cell of a named row (Property, User, Hyperlink, ...) has Row set; a
/// cell of an indexed row (Geometry, Character, Paragraph, Connection,
/// Layer, Field, Tabs) has RowIX >= 0. SectionIX is the IX of a
/// repeatable section (Geometry), -1 otherwise. Keys compare with ==.
#[derive(Clone, Debug, Default, Eq, PartialOrd, Ord)]
pub struct Key {
    pub section: Text,
    pub section_ix: i64,
    pub row: Text,
    pub row_ix: i64,
    pub cell: Text,
}

/// Field-wise equality that compares the indexes and the lengths before any
/// bytes: most keys of a sheet share their section, so comparing in field
/// order would read the section of every entry a lookup scans.
impl PartialEq for Key {
    #[inline]
    fn eq(&self, o: &Key) -> bool {
        self.row_ix == o.row_ix
            && self.section_ix == o.section_ix
            && self.cell.len() == o.cell.len()
            && self.section.len() == o.section.len()
            && self.row.len() == o.row.len()
            && self.cell == o.cell
            && self.row == o.row
            && self.section == o.section
    }
}

impl Key {
    /// tag is a small digest of the key: equal keys have equal tags, and the
    /// keys of one sheet mostly have different ones. It reads the lengths and
    /// the ends of the names, never all of them.
    #[inline]
    pub(crate) fn tag(&self) -> u32 {
        let ends = |s: &str| {
            let b = s.as_bytes();
            let (first, last) = (
                b.first().copied().unwrap_or(0),
                b.last().copied().unwrap_or(0),
            );
            u32::from_le_bytes([
                first,
                last,
                b.get(b.len() / 2).copied().unwrap_or(0),
                b.len() as u8,
            ])
        };
        let mix = |h: u32, v: u32| (h ^ v).wrapping_mul(0x9e37_79b1).rotate_left(13);
        let h = mix(ends(&self.cell), ends(&self.section));
        mix(
            mix(h, ends(&self.row)),
            (self.row_ix as u32) ^ (self.section_ix as u32).rotate_left(16),
        )
    }
}

/// Lookup is a key to look up in several sheets ([`crate::Sheet::find`]).
#[derive(Clone, Copy)]
pub struct Lookup<'a> {
    pub key: &'a Key,
    pub(crate) tag: u32,
}

impl<'a> From<&'a Key> for Lookup<'a> {
    fn from(key: &'a Key) -> Lookup<'a> {
        Lookup {
            key,
            tag: key.tag(),
        }
    }
}

/// Hashes every field, as equality compares every field.
impl Hash for Key {
    fn hash<H: Hasher>(&self, h: &mut H) {
        (
            self.section_ix,
            self.row_ix,
            &self.section,
            &self.row,
            &self.cell,
        )
            .hash(h);
    }
}

/// ShapeCell returns the key of a shape-level cell.
pub fn shape_cell(name: impl Into<Text>) -> Key {
    Key {
        section_ix: -1,
        row_ix: -1,
        cell: name.into(),
        ..Default::default()
    }
}

/// NamedRowCell returns the key of a cell of a named row (Prop.Cost's
/// Value is NamedRowCell("Property", "Cost", "Value")).
pub fn named_row_cell(
    section: impl Into<Text>,
    row: impl Into<Text>,
    cell: impl Into<Text>,
) -> Key {
    Key {
        section: section.into(),
        section_ix: -1,
        row: row.into(),
        row_ix: -1,
        cell: cell.into(),
    }
}

/// IndexedRowCell returns the key of a cell of an indexed row.
pub fn indexed_row_cell(
    section: impl Into<Text>,
    section_ix: i64,
    row_ix: i64,
    cell: impl Into<Text>,
) -> Key {
    Key {
        section: section.into(),
        section_ix,
        row: Text::default(),
        row_ix,
        cell: cell.into(),
    }
}

impl Key {
    /// WithCell returns k, which names a row, with its cell set to name.
    pub fn with_cell(&self, name: impl Into<Text>) -> Key {
        Key {
            cell: name.into(),
            ..self.clone()
        }
    }
}
