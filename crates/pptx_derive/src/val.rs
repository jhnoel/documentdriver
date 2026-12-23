/// Origin labels where a value came from.
pub type Origin = String;

/// Origins. A value stored on the object itself is FromSlide.
pub const FROM_SLIDE: &str = "slide";

pub const FROM_LAYOUT: &str = "layout";

pub const FROM_MASTER: &str = "master";

pub const FROM_THEME: &str = "theme";

/// the object's p:style, through the theme's format scheme
pub const FROM_STYLE: &str = "style";

/// presentation defaultTextStyle
pub const FROM_PRES: &str = "presentation";

/// a:grpFill: the enclosing group's fill
pub const FROM_GROUP: &str = "group";

/// the schema default of an attribute (ECMA-376)
pub const FROM_SPEC_DFLT: &str = "spec";

/// Val is a value read from a document: either the value with where it came
/// from, or absent with the reason it could not be derived. Readers return
/// a Val instead of substituting a default; the caller records the reason
/// as an omission. The zero Val is absent.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Val<T> {
    /// None when absent.
    pub(crate) v: Option<T>,
    pub(crate) origin: Origin,
    pub(crate) reason: String,
}

impl<T> Default for Val<T> {
    fn default() -> Self {
        Val {
            v: None,
            origin: Origin::new(),
            reason: String::new(),
        }
    }
}

/// Got returns a present value.
pub fn got<T: Clone + 'static>(v: &T, origin: &str) -> Val<T> {
    Val {
        v: Some(v.clone()),
        origin: origin.to_string(),
        reason: String::new(),
    }
}

/// Missing returns an absent value with the reason.
pub fn missing<T: Clone + 'static>(reason: &str) -> Val<T> {
    Val {
        v: None,
        origin: Origin::new(),
        reason: reason.to_string(),
    }
}

impl<T: Clone + 'static> Val<T> {
    /// OK reports whether the value is present.
    pub fn ok(&self) -> bool {
        self.v.is_some()
    }

    /// Get returns the value and whether it is present. An absent value
    /// returns T's zero value, which must not be shown.
    pub fn get(&self) -> Option<T> {
        self.v.clone()
    }

    /// Origin returns where a present value came from, "" if absent.
    pub fn origin(&self) -> Origin {
        self.origin.clone()
    }

    /// Reason returns why the value is absent, "" if present.
    pub fn reason(&self) -> String {
        if self.v.is_some() {
            return String::new();
        }
        if self.reason.is_empty() {
            return "not derived".to_string();
        }
        self.reason.clone()
    }
}

impl<T: Clone + 'static> ooxml_edit::Reading<T> for Val<T> {
    fn get(&self) -> Option<T> {
        Val::get(self)
    }
    fn reason(&self) -> String {
        Val::reason(self)
    }
}
