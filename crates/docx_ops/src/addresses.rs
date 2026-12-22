use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// addressNumber parses a number in an address as read shows it: decimal
/// digits with no sign and no leading zero ("0" is the number 0), of at
/// most 32 bits.
pub(crate) fn address_number(s: &str) -> Option<u32> {
    todo!()
}

/// canonicalDigits reports whether s is decimal digits with no leading
/// zero, of any length: the form of a file's id in an address.
pub(crate) fn canonical_digits(s: &str) -> bool {
    todo!()
}

/// SectionAddress is a section: "section:<paraId>" (eight hex digits, the
/// w14:paraId of the paragraph that ends it, which carries its w:sectPr),
/// the stable form read shows; "section:final" for the body's last
/// section, which no paragraph ends; "section:N" (N from 1, positional)
/// as a shorthand; or "section:$name" for a section an earlier operation
/// named. A value of eight hex digits (with "~N" for a duplicated id) is
/// always a paragraph id, any other a number.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SectionAddress(pub String);

impl SectionAddress {
    /// rest is the address without its "section:" prefix.
    pub(crate) fn rest(&self) -> Option<String> {
        todo!()
    }

    /// ParaID returns the boundary paragraph's id of a "section:<paraId>"
    /// address, upper-cased: eight hex digits, with "~N" (N from 2) for the
    /// Nth paragraph sharing a duplicated id, as read shows it.
    pub fn para_id(&self) -> Option<String> {
        todo!()
    }
}

/// isParaIDForm reports whether s is eight hex digits, optionally followed
/// by "~N" (N from 2, no leading zero).
pub(crate) fn is_para_id_form(s: &str) -> bool {
    todo!()
}

impl SectionAddress {
    /// Number returns the section's 1-based number, or final for
    /// "section:final"; ok is false for a paragraph id, an alias or a
    /// malformed address.
    pub fn number(&self) -> Option<(u32, bool)> {
        todo!()
    }

    /// Alias returns the name of a section alias ("section:$name").
    pub fn alias(&self) -> Option<String> {
        todo!()
    }

    /// Valid reports whether the address has one of the four forms.
    pub fn valid(&self) -> bool {
        todo!()
    }
}

/// CommentAddress is "comment:N", N the comment's id in the file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CommentAddress(pub String);

impl CommentAddress {
    /// ID returns the comment's id; ok is false for a malformed address.
    pub fn id(&self) -> Option<String> {
        todo!()
    }
}

/// BookmarkAddress is "bookmark:Name".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct BookmarkAddress(pub String);

impl BookmarkAddress {
    /// Name returns the bookmark's name; ok is false for a malformed address
    /// or an empty name.
    pub fn name(&self) -> Option<String> {
        todo!()
    }
}

/// EquationAddress is an equation of a paragraph: "0A1B2C3D/equation:2"
/// (N from 1, counted in the paragraph), or the paragraph's address alone
/// for its only equation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct EquationAddress {
    /// Paragraph is the paragraph's address.
    #[tag(go = "Paragraph")]
    pub paragraph: ParagraphAddress,
    /// N is the equation's 1-based number, nil when the address names the
    /// paragraph alone.
    #[tag(go = "N")]
    pub n: Option<u32>,
}

impl Encoder for EquationAddress {
    fn encode_json(&self) -> Rc<Value> {
        todo!() // PORT: call the method of the same name
    }
}

pub(crate) const EQUATION_INFIX: &str = "/equation:";

impl EquationAddress {
    /// encodeJSON returns the equation address as a string value.
    pub(crate) fn encode_json(&self) -> Rc<Value> {
        todo!()
    }
}

/// RevisionScope is what a revision operation's `at` names: one revision
/// ("revision:7", "revision:7~2" for the second read lists with id 7), or
/// the paragraphs whose revisions are meant.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RevisionScope {
    /// ID is the revision's number as read shows it (the id in the file,
    /// with "~k" when it repeats), "" when paragraphs are given.
    #[tag(go = "ID")]
    pub id: String,
    /// Paragraphs are the paragraphs whose revisions are meant.
    #[tag(go = "Paragraphs")]
    pub paragraphs: Vec<ParagraphAddress>,
}

impl Encoder for RevisionScope {
    fn encode_json(&self) -> Rc<Value> {
        todo!() // PORT: call the method of the same name
    }
}

/// RevisionAuthor is the author whose revisions are meant; not empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RevisionAuthor(pub String);

impl RevisionScope {
    /// encodeJSON returns the scope as a paragraph list or revision address.
    pub(crate) fn encode_json(&self) -> Rc<Value> {
        todo!()
    }
}
