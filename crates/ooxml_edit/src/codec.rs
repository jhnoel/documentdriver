use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Branched is a write handle over one or more branch elements: a
/// format's handle type, which wraps the core's Handle.
pub trait Branched {
    fn branches(&self) -> i64;
}

impl<T: Branched> Branched for Rc<T> {
    fn branches(&self) -> i64 {
        (**self).branches()
    }
}

/// Reading is a value read from a document: present, or absent with the
/// reason (a format's value-with-origin type).
pub trait Reading<T: Clone + 'static> {
    fn get(&self) -> Option<T>;
    fn reason(&self) -> String;
}

/// Codec reads, writes and shows one property of type T through handles
/// of type H, its reads of type R. A format keeps its table of codecs and
/// fixes H and R with a type alias.
#[derive(Clone)]
pub struct Codec<H, T, R> {
    /// Name is the property's name in plans and views, such as "transform".
    pub name: String,
    /// Read reads the value of branch i of the handle (0 is the projected
    /// branch, the one the views show): present, or absent with the
    /// reason.
    pub read: Rc<dyn Fn(&H, i64) -> R>,
    /// Write stores v in every branch.
    pub write: Rc<dyn Fn(&H, &T) -> std::result::Result<(), gostd::Error>>,
    /// Show formats v exactly as the views show it. Two values that show
    /// the same are the same value to the agent.
    pub show: Rc<dyn Fn(&T) -> String>,
}

/// Set writes want unless the handle already shows it: the round-trip
/// rule. When the current value shows as want, it returns without
/// touching any XML. Otherwise it writes, re-reads every branch and fails
/// unless each shows want; the failure wraps inexpressible, the format's
/// error for a value it cannot store so that it reads back as requested.
pub fn set<H: Clone + 'static + Branched, T: Clone + 'static, R: Clone + 'static + Reading<T>>(h: &H, c: &Codec<H, T, R>, want: &T, inexpressible: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// Check fails, wrapping inexpressible, unless every branch of the handle
/// shows want: the read-back half of Set, for writes made another way
/// (a move relative to the stored value).
pub fn check<H: Clone + 'static + Branched, T: Clone + 'static, R: Clone + 'static + Reading<T>>(h: &H, c: &Codec<H, T, R>, want: &T, inexpressible: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}
