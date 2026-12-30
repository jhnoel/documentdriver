use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// Opt is an optional value, the port of Rust's Option. The zero value is
/// absent. Opt is comparable when T is.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Opt<T> {
    pub v: T,
    pub ok: bool,
}

/// Some returns a present Opt holding v.
pub fn some<T>(v: T) -> Opt<T> {
    Opt { v, ok: true }
}

/// VertAlign is superscript or subscript (w:vertAlign).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VertAlign(pub u8);

/// The vertical alignments.
pub const SUPERSCRIPT: VertAlign = VertAlign(1);

pub const SUBSCRIPT: VertAlign = VertAlign(2);

impl VertAlign {
    /// DialectTag is the dialect tag for the alignment: "sup" or "sub".
    pub fn dialect_tag(self) -> String {
        if self == SUPERSCRIPT { "sup" } else { "sub" }.to_string()
    }

    /// DocxVal is the w:vertAlign value: "superscript" or "subscript".
    pub fn docx_val(self) -> String {
        if self == SUPERSCRIPT {
            "superscript"
        } else {
            "subscript"
        }
        .to_string()
    }
}

/// FontFamily is a validated CSS font family name (see ParseFontFamily).
pub type FontFamily = String;

/// Fmt is the run formatting of one character. Resets holds the explicitly
/// disabled properties as bits: bold 1, italic 2, underline 4, strike 8,
/// baseline 16.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fmt {
    pub character_style: Opt<String>,
    pub resets: u8,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub vert_align: Opt<VertAlign>,
    pub highlight: Opt<HighlightColor>,
    pub color: Opt<u32>,
    /// twips (a stored size read shows may be between half points)
    pub font_size: Opt<u32>,
    pub font_family: Opt<FontFamily>,
}

/// FmtPending is pending run-format revision metadata (w:rPrChange); ID and
/// Author are absent for a newly authored change (the engine assigns them).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FmtPending {
    pub id: Opt<String>,
    pub author: Opt<String>,
}

/// WrapID is a revision-wrap identity: absent means not wrapped, a present
/// absent ID a new agent-authored wrapper, and a present ID an existing
/// revision (Rust's Option<Option<String>>).
pub type WrapID = Opt<Opt<String>>;

/// BrKind is the w:br break type as the dialect surfaces it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum BrKind {
    #[default]
    BrLine = 0,
    BrPage = 1,
    BrColumn = 2,
}

/// BrKindFromDocx maps a w:br w:type value; anything but page and column
/// is a line break.
pub fn br_kind_from_docx(value: &Opt<String>) -> BrKind {
    match value.v.as_str() {
        "page" if value.ok => BrKind::BrPage,
        "column" if value.ok => BrKind::BrColumn,
        _ => BrKind::BrLine,
    }
}

/// BrKindFromDialect maps the dialect's <br type="…"/> value.
pub fn br_kind_from_dialect(value: &Opt<String>) -> gostd::Result<BrKind> {
    if !value.ok {
        return Ok(BrKind::BrLine);
    }
    match value.v.as_str() {
        "page" => Ok(BrKind::BrPage),
        "column" => Ok(BrKind::BrColumn),
        v => Err(gostd::errorf!(
            "unknown break type \"{v}\" (expected page or column)"
        )),
    }
}

impl BrKind {
    /// DialectType is the dialect type attribute value, absent for a line break.
    pub fn dialect_type(self) -> Opt<String> {
        match self {
            BrKind::BrPage => some("page".to_string()),
            BrKind::BrColumn => some("column".to_string()),
            BrKind::BrLine => Opt::default(),
        }
    }
}

/// AtomKind is the variant of an Atom.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum AtomKind {
    #[default]
    AtomChar = 0,
    AtomBr = 1,
    AtomTab = 2,
    AtomMilestone = 3,
    AtomNote = 4,
    AtomEquation = 5,
    AtomImage = 6,
    AtomOpaque = 7,
}

/// Atom is one unit of paragraph content (Rust's Atom enum, flattened):
/// which fields are meaningful depends on Kind.
///
///   - AtomChar: Text (one or more characters, never a tab or a line
///     end, that share the rest), Fmt, FmtPending, Ins, Del, Link,
///     Field. Rust has one atom per character; a run of them is one atom
///     here, so the items stay proportional to the markup, not to its
///     characters times the atom's size.
///   - AtomBr: Br, Fmt, Ins, Del, Link, Field.
///   - AtomTab: Fmt, Ins, Del, Link, Field.
///   - AtomMilestone: Start, ID (a comment range start or end).
///   - AtomNote: Endnote, NoteID, Inner, Body, Ins, Del.
///   - AtomEquation: Text (the LaTeX), OMML, Ref, InLink, Display (block), Ins, Del.
///   - AtomImage: Src, RID, Width, Height, Alt, Ins, Del, Link, Field.
///   - AtomOpaque: Ref (its address, the paragraph part upper-cased),
///     PlaceholderKind (data-kind, derived), Text (the element's text
///     content, which must be the content's), Src (an <img>'s src, which
///     must name the image read shows there), Image (written as an <img>), Ins, Del, Link, Field.
#[derive(Clone, Default)]
pub struct Atom {
    pub kind: AtomKind,
    pub fmt: Fmt,
    pub fmt_pending: Opt<FmtPending>,
    pub br: BrKind,
    pub ins: Opt<Opt<String>>,
    pub del: Opt<Opt<String>>,
    pub link: Opt<String>,
    pub field: Opt<String>,
    pub text: String,
    /// Seed is the existing run whose properties a new run of this
    /// content starts from (a replaced paragraph's run at its place), nil
    /// for none. Parsing never sets it.
    pub seed: Option<Rc<RunSeed>>,
    /// AtomObject holds the fields of milestones, notes, equations and
    /// images (nil for the other kinds), so that a run of characters,
    /// the common atom, does not carry them.
    pub atom_object: Option<Rc<AtomObject>>,
}

/// RunSeed is an existing run a new run's properties start from: a copy
/// of its w:rPr, changed only where the new formatting differs from what
/// the run shows, so properties the HTML does not carry (complex-script
/// fonts and sizes, language, proofing) stay and inherited ones stay
/// inherited.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct RunSeed {
    /// RPr is the run's w:rPr, nil when it has none.
    pub r_pr: Option<Node>,
    /// Direct is the formatting RPr sets; Resolved what the run resolves
    /// to through the styles. A property of the new formatting equal to
    /// either is the run's own and is left as it is.
    pub direct: Fmt,
    pub resolved: Fmt,
    /// Shown is the formatting read's markup gives the run where its
    /// paragraph names a style: Direct without what the text has anyway.
    /// A property the html leaves out as read does is the run's own too.
    pub shown: Fmt,
    /// Changed marks a seed for content the html changes (not the same
    /// unit at the same place): the copy keeps, of what read does not
    /// show, only the properties every text of the run's script and
    /// language shares (build.KeptForNewText), and a character style
    /// only where the html names it.
    pub changed: bool,
}

/// AtomObject is the part of an Atom only milestones, notes, equations
/// and images have.
#[derive(Clone, Default)]
pub struct AtomObject {
    pub start: bool,
    pub id: String,
    pub endnote: bool,
    /// NoteID is set on a reference to a note read showed (<sup
    /// data-note data-note-id> in document HTML): the id of its note in
    /// the document's <aside data-notes>. Body and Inner are then empty.
    pub note_id: Opt<String>,
    pub inner: String,
    /// Body is a note's content as the atoms of one paragraph (Inner is
    /// the same content as canonical dialect markup).
    pub body: Vec<Atom>,
    pub omml: String,
    /// Ref is an equation's or a placeholder's data-ref: the address of
    /// the existing content it stands for ("" for a new equation).
    pub ref_: String,
    /// InLink is the link read's markup has around an equation sent back
    /// (Ref), unset for none. The Link of an equation stays unset: new
    /// content builds it outside a link.
    pub in_link: Opt<String>,
    /// PlaceholderKind is a placeholder's data-kind as sent (derived:
    /// never checked against the content).
    pub placeholder_kind: String,
    pub display: bool,
    pub src: String,
    pub rid: String,
    /// Image is set on a placeholder written as an <img> (or <image>):
    /// read shows an image that way, and its Src must be read's.
    pub image: bool,
    pub width: Opt<u32>,
    pub height: Opt<u32>,
    pub alt: Opt<String>,
}

/// ListAttrs is the list membership of a paragraph.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ListAttrs {
    pub continuation: bool,
    /// ID is the paragraph's <ol> or <ul>, one per list element.
    pub id: u32,
    /// Parent is the ID of the list whose item holds this one, 0 for none.
    pub parent: u32,
    /// Level is the w:ilvl, from 0: one less than data-level, or one below its enclosing list's
    /// level (0 at the top).
    pub level: u32,
    /// Format is the list's number format (w:numFmt): its data-format, or
    /// what its type or <ul> says.
    pub format: String,
    pub start: u32,
    /// StartSet: the list's start attribute was given.
    pub start_set: bool,
    /// Key is the list's data-list: lists of one key are one numbering
    /// definition. Absent, the list is the next level of its parent's
    /// definition where that can be, else a definition of its own.
    pub key: Opt<String>,
    /// LevelText is the list's data-level-text: its level's number text
    /// (w:lvlText), %n standing for level n's number. Absent, the level
    /// text is the template's, or another list's of the definition at
    /// this level.
    pub level_text: Opt<String>,
}

/// ParaAttrs is paragraph open-tag data. Tag is "p" or "h1".."h6".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ParaAttrs {
    pub tag: String,
    pub class: Opt<String>,
    /// ClassAttr is the attribute Class came from, "data-style" or
    /// "class" (a <blockquote> lowers to class Quote), for a refusal to
    /// name what the input wrote.
    pub class_attr: String,
    pub break_ins: Opt<Opt<String>>,
    pub break_del: Opt<Opt<String>>,
    pub num: Opt<String>,
    pub list: Opt<ListAttrs>,
    pub css: Opt<String>,
    /// IndentChars are the character-unit indents of data-indent-chars,
    /// checked against CSS (no indent both ways).
    pub indent_chars: Opt<IndentChars>,
}

impl ParaAttrs {
    /// StyleAttr is the attribute that named the paragraph's style in the
    /// input, data-style or class, as a refusal names it.
    pub fn style_attr(&self) -> String {
        if self.class_attr.is_empty() {
            "class".to_string()
        } else {
            self.class_attr.clone()
        }
    }
}

/// ItemKind is the variant of an Item.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum ItemKind {
    #[default]
    ItemParaOpen = 0,
    ItemParaClose = 1,
    ItemAtom = 2,
    ItemStruct = 3,
}

/// Item is a parsed fragment item: a paragraph open (Para), a paragraph
/// close, an atom (Atom), or a table-structure token carried verbatim
/// (Struct: "table", "/table", "tr", "/tr", "td …", "/td").
#[derive(Clone, Default)]
pub struct Item {
    pub kind: ItemKind,
    /// Para is an ItemParaOpen's attributes (nil otherwise): by pointer,
    /// since every character run is an Item too.
    pub para: Option<Rc<ParaAttrs>>,
    pub atom: Atom,
    pub struct_: String,
    /// Table is an opening table, row or cell token's attributes (nil
    /// otherwise).
    pub table: Option<Rc<TableAttrs>>,
}

/// TableAttrs are the attributes of a table, row or cell as written:
/// a cell's colspan and rowspan, and the style document HTML may give
/// any of them (the lowering checks the values).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableAttrs {
    pub colspan: Opt<String>,
    pub rowspan: Opt<String>,
    pub css: Opt<String>,
}

/// EscapeText escapes &, < and > for element content.
pub fn escape_text(text: &str) -> String {
    if !text.contains(['&', '<', '>']) {
        return text.to_string();
    }
    let mut b = String::with_capacity(text.len() + 8);
    for r in text.chars() {
        match r {
            '&' => b.push_str("&amp;"),
            '<' => b.push_str("&lt;"),
            '>' => b.push_str("&gt;"),
            _ => b.push(r),
        }
    }
    b
}

/// EscapeAttr escapes &, <, > and " for a double-quoted attribute value.
pub fn escape_attr(text: &str) -> String {
    if !text.contains(['&', '<', '>', '"']) {
        return text.to_string();
    }
    let mut b = String::with_capacity(text.len() + 8);
    for r in text.chars() {
        match r {
            '&' => b.push_str("&amp;"),
            '<' => b.push_str("&lt;"),
            '>' => b.push_str("&gt;"),
            '"' => b.push_str("&quot;"),
            _ => b.push(r),
        }
    }
    b
}
