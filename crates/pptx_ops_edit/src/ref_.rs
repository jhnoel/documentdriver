use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Ref addresses one object: its slide part, its cNvPr id as written, and
/// its 1-based ordinal among the slide's objects with that id in document
/// order (counting the projected mc:AlternateContent branch, as the read
/// model does). Its fields are unexported: only a Workspace's resolver
/// builds one, after checking that the object exists.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ref {
    pub(crate) part: String,
    pub(crate) id: String,
    pub(crate) ord: i64,
}

impl Ref {
    /// Part returns the slide part name, such as /ppt/slides/slide3.xml.
    pub fn part(&self) -> String {
        todo!()
    }

    /// ID returns the cNvPr id as written.
    pub fn id(&self) -> String {
        todo!()
    }

    /// Ord returns the 1-based ordinal among objects sharing the id.
    pub fn ord(&self) -> i64 {
        todo!()
    }

    /// IsZero reports whether r is the zero Ref, which addresses nothing.
    pub fn is_zero(&self) -> bool {
        todo!()
    }

    /// Short returns the id as the views show it: s17, or s17~2.
    pub fn short(&self) -> String {
        todo!()
    }

    /// String returns the address as a plan writes it and read shows it:
    /// slide3/s17, or slide3/s17~2. Messages an agent sees name an object
    /// this way.
    pub fn string(&self) -> String {
        todo!()
    }

    /// Key returns the workspace's internal key of the object: slide3#17, or
    /// slide3#17~2, the form Resolve takes. It never reaches a message.
    pub fn key(&self) -> String {
        todo!()
    }
}

/// Alias names an object created earlier in the same plan, written $name.
/// It is a separate type from Ref: an alias resolves to a Ref only after
/// the operation that binds it has run.
pub type Alias = String;

/// ParseAlias returns the alias in s ("$cache") and whether s is one.
pub fn parse_alias(s: &str) -> Option<Alias> {
    todo!()
}

gostd::sentinel! {
    /// ErrBadAddress is returned for an address that does not parse.
    pub fn err_bad_address = "bad address"
}

gostd::sentinel! {
    /// ErrNoObject is returned when an address names no object.
    pub fn err_no_object = "no such object"
}

/// parseID splits an object id as written in a plan or view (s17, 17,
/// s17~2, 17~2) into the cNvPr id and the ordinal. An id never holds an
/// address separator (/, #, :), so a whole address given where an id
/// belongs is refused, never read with its first letter taken for the s.
pub(crate) fn parse_id(s: &str) -> std::result::Result<(String, i64), gostd::Error> {
    todo!()
}

/// ValidObjectID reports whether s is an object id in a plan's grammar
/// (docs/contract.md, section 6): s, then the cNvPr id as read shows it,
/// then ~n (n from 1) for the nth object sharing that id. It checks the
/// form only; whether the slide has the object is known with the deck.
pub fn valid_object_id(s: &str) -> bool {
    todo!()
}
