use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// kind is a canonical JSON value's kind (CanonicalJSON). A number is an
/// unsigned integer, a negative integer or a float.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Kind {
    #[default]
    KNull = 0,
    KBool = 1,
    KU64 = 2,
    KI64 = 3,
    KF64 = 4,
    KString = 5,
    KArray = 6,
    KObject = 7,
}

/// value is one JSON value of a plan's canonical form. Plans are read by
/// the shared parser (internal/cli), never into this type.
#[derive(Clone, Default)]
pub(crate) struct Value {
    pub(crate) kind: Kind,
    pub(crate) b: bool,
    pub(crate) u: u64,
    pub(crate) i: i64,
    pub(crate) f: f64,
    pub(crate) s: String,
    pub(crate) a: Vec<Rc<Value>>,
    pub(crate) m: RefCell<Vec<Member>>,
}

/// member is one object entry.
#[derive(Clone)]
pub(crate) struct Member {
    pub(crate) key: String,
    pub(crate) val: Rc<Value>,
}

/// isHexDigit reports whether byte c is a hex digit.
pub(crate) fn is_hex_digit(c: u8) -> bool {
    todo!()
}
