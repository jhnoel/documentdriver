use crate::*;
use cli::Encoded;

/// addressNumber parses a number in an address as read shows it: decimal
/// digits with no sign and no leading zero ("0" is the number 0), of at
/// most 32 bits.
pub(crate) fn address_number(s: &str) -> Option<u32> {
    if !canonical_digits(s) {
        return None;
    }
    s.parse().ok()
}

/// canonicalDigits reports whether s is decimal digits with no leading
/// zero, of any length: the form of a file's id in an address.
pub(crate) fn canonical_digits(s: &str) -> bool {
    ascii::digits(s) && (s == "0" || !s.starts_with('0'))
}

/// SectionAddress is a section: "section:<paraId>" (eight hex digits, the
/// w14:paraId of the paragraph that ends it, which carries its w:sectPr),
/// the stable form read shows; "section:final" for the body's last
/// section, which no paragraph ends; "section:N" (N from 1, positional)
/// as a shorthand; or "section:$name" for a section an earlier operation
/// named. A value of eight hex digits (with "~N" for a duplicated id) is
/// always a paragraph id, any other a number.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SectionAddress(pub String);

impl SectionAddress {
    /// rest is the address without its "section:" prefix.
    pub(crate) fn rest(&self) -> Option<&str> {
        self.0.strip_prefix("section:")
    }

    /// ParaID returns the boundary paragraph's id of a "section:<paraId>"
    /// address, upper-cased: eight hex digits, with "~N" (N from 2) for the
    /// Nth paragraph sharing a duplicated id, as read shows it.
    pub fn para_id(&self) -> Option<String> {
        self.rest()
            .filter(|rest| is_para_id_form(rest))
            .map(gostd::strings::to_upper)
    }
}

/// isParaIDForm reports whether s is eight hex digits, optionally followed
/// by "~N" (N from 2, no leading zero).
pub(crate) fn is_para_id_form(s: &str) -> bool {
    let (id, dup) = match s.split_once('~') {
        Some((id, dup)) => (id, Some(dup)),
        None => (s, None),
    };
    if dup.is_some_and(|dup| !valid_duplicate(dup)) {
        return false;
    }
    docx_model::is_stored_para_id(id)
}

impl SectionAddress {
    /// Number returns the section's 1-based number, or final for
    /// "section:final"; ok is false for a paragraph id, an alias or a
    /// malformed address.
    pub fn number(&self) -> Option<(u32, bool)> {
        let rest = self.rest().filter(|rest| !is_para_id_form(rest))?;
        if rest == "final" {
            return Some((0, true));
        }
        address_number(rest).filter(|v| *v > 0).map(|v| (v, false))
    }

    /// Alias returns what a section alias names, a paragraph that ends a
    /// section ("section:$name", "section:$name/paragraph:2").
    pub fn alias(&self) -> Option<String> {
        self.0
            .strip_prefix("section:$")
            .filter(|name| valid_paragraph_alias(name))
            .map(str::to_string)
    }

    /// Valid reports whether the address has one of the four forms.
    pub fn valid(&self) -> bool {
        self.number().is_some() || self.alias().is_some() || self.para_id().is_some()
    }
}

/// CommentAddress is "comment:N", N the comment's id in the file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct CommentAddress(pub String);

impl CommentAddress {
    /// ID returns the comment's id; ok is false for a malformed address.
    pub fn id(&self) -> Option<String> {
        self.0
            .strip_prefix("comment:")
            .filter(|id| canonical_digits(id))
            .map(str::to_string)
    }
}

/// BookmarkAddress is "bookmark:Name".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct BookmarkAddress(pub String);

impl BookmarkAddress {
    /// Name returns the bookmark's name; ok is false for a malformed address
    /// or an empty name.
    pub fn name(&self) -> Option<String> {
        self.0
            .strip_prefix("bookmark:")
            .filter(|name| !name.is_empty())
            .map(str::to_string)
    }
}

/// EquationAddress is an equation of a paragraph: "0A1B2C3D/equation:2"
/// (N from 1, counted in the paragraph), or the paragraph's address alone
/// for its only equation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct EquationAddress {
    /// Paragraph is the paragraph's address.
    #[tag(go = "Paragraph")]
    pub paragraph: ParagraphAddress,
    /// N is the equation's 1-based number, nil when the address names the
    /// paragraph alone.
    #[tag(go = "N")]
    pub n: Option<u32>,
}

pub(crate) const EQUATION_INFIX: &str = "/equation:";

impl EquationAddress {
    /// encodeJSON returns the equation address as a string value.
    pub fn encode_plan(&self) -> Encoded {
        let mut s = self.paragraph.0.clone();
        if let Some(n) = self.n {
            s.push_str(EQUATION_INFIX);
            s.push_str(&n.to_string());
        }
        Encoded::String(s)
    }
}

/// RevisionScope is what a revision operation's `at` names: one revision
/// ("revision:7", "revision:7~2" for the second read lists with id 7), or
/// the paragraphs whose revisions are meant.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RevisionScope {
    /// ID is the revision's number as read shows it (the id in the file,
    /// with "~k" when it repeats), "" when paragraphs are given.
    #[tag(go = "ID")]
    pub id: String,
    /// Paragraphs are the paragraphs whose revisions are meant, empty for
    /// one revision. (Go tells an empty list from nil; here a scope with
    /// neither is an empty list, which only a rule meets.)
    #[tag(go = "Paragraphs")]
    pub paragraphs: Vec<ParagraphAddress>,
}

/// RevisionAuthor is the author whose revisions are meant; not empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RevisionAuthor(pub String);

impl RevisionScope {
    /// encodeJSON returns the scope as a paragraph list or revision address.
    pub fn encode_plan(&self) -> Encoded {
        if self.id.is_empty() {
            return Encoded::Array(
                self.paragraphs
                    .iter()
                    .map(|p| Encoded::String(p.0.clone()))
                    .collect(),
            );
        }
        Encoded::String(format!("revision:{}", self.id))
    }
}
