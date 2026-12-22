use crate::*;

/// Particle is one element a WordprocessingML or SpreadsheetML complex
/// type's content model allows (see ContentModel).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Particle {
    /// Prefix and Local name the element; Prefix is a table prefix (w, m,
    /// wp, sl; x, xdr).
    pub prefix: &'static str,
    pub local: &'static str,
    /// Rank is the element's order rank, or NoRank: a child whose rank is
    /// below one already seen is out of order. Ranks are conservative, so
    /// an order the schema allows never is.
    pub rank: i64,
    /// Max is the most times the element may occur, or Unbounded.
    pub max: i64,
    /// Type is the element's complex type ("w:CT_P", "x:CT_Row"), or ""
    /// when it is not a complex type of a vocabulary with a content model.
    pub type_: &'static str,
    /// Required is whether the element must occur.
    pub required: bool,
}

/// ModelAttr is an attribute a WordprocessingML or SpreadsheetML complex
/// type allows.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModelAttr {
    /// Prefix ("w", "r", "xml", or "" for an unqualified attribute) and
    /// Local name the attribute.
    pub prefix: &'static str,
    pub local: &'static str,
    /// Type is the attribute's simple type as SimpleType names it ("w:ST_Jc",
    /// "xsd:string"), or "" when the schema gives none.
    pub type_: &'static str,
    /// Required is whether the attribute must be present.
    pub required: bool,
}

/// Model is the content model of a WordprocessingML or SpreadsheetML
/// complex type, as an integrity check reads it: its children with order
/// ranks, counts and whether they are required; the namespaces its
/// wildcards admit ("##any", "##other" or a list of URIs); and its
/// attributes.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Model {
    pub children: &'static [Particle],
    pub wildcards: &'static [&'static str],
    pub attrs: &'static [ModelAttr],
    pub any_attr: bool,
}

/// Rank and count sentinels of a Particle.
pub const NO_RANK: i64 = -1;

pub const UNBOUNDED: i64 = -1;

/// ContentModel returns the content model of complex type ctype
/// ("w:CT_P", "x:CT_Row"), and whether it is one. Every complex type of
/// wml.xsd and sml.xsd has a model, including those Slots does not
/// tabulate. The slices are the table's own: callers must not modify them.
pub fn content_model(ctype: &str) -> Option<Model> {
    match prefix(ctype) {
        "w" => lookup(WML_MODELS, ctype).copied(),
        "x" => lookup(SML_MODELS, ctype).copied(),
        _ => None,
    }
}

/// RootType returns the complex type of the global element local of the
/// vocabulary with table prefix prefix ("w", "document"; "x",
/// "worksheet"; "v", "PageContents"), and whether there is one.
pub fn root_type(prefix: &str, local: &str) -> Option<&'static str> {
    match prefix {
        "w" => lookup(WML_ROOTS, local).copied(),
        "x" => lookup(SML_ROOTS, local).copied(),
        "v" => v_root_type(local),
        _ => None,
    }
}
