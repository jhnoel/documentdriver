use std::borrow::Cow;
use std::ops::{Deref, Range};
use std::rc::Rc;

/// Text is a string a patch is made of: its original or a replacement. Go
/// shares strings and frees them when nothing refers to them; here a text is
/// held for the life of the process, owned, or a slice of a shared one,
/// which goes with the last Text that refers to it.
#[derive(Clone)]
pub enum Text {
    Static(&'static str),
    Owned(String),
    Shared(Rc<String>, Range<usize>),
}

impl Text {
    /// shared returns the text as one that clones and slices without a copy.
    pub fn shared(self) -> Text {
        match self {
            Text::Owned(s) => {
                let all = 0..s.len();
                Text::Shared(Rc::new(s), all)
            }
            text => text,
        }
    }

    /// slice returns the bytes [start, end) of the text, sharing them unless
    /// the text is Owned.
    pub fn slice(&self, start: i64, end: i64) -> Text {
        let (start, end) = (start as usize, end as usize);
        match self {
            Text::Static(s) => Text::Static(&s[start..end]),
            Text::Owned(s) => Text::Owned(s[start..end].to_string()),
            Text::Shared(s, at) => Text::Shared(s.clone(), at.start + start..at.start + end),
        }
    }
}

impl Deref for Text {
    type Target = str;

    fn deref(&self) -> &str {
        match self {
            Text::Static(s) => s,
            Text::Owned(s) => s,
            Text::Shared(s, at) => &s[at.clone()],
        }
    }
}

impl Default for Text {
    fn default() -> Text {
        Text::Static("")
    }
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (**self).fmt(f)
    }
}

impl PartialEq for Text {
    fn eq(&self, other: &Text) -> bool {
        **self == **other
    }
}

impl Eq for Text {}

impl From<&'static str> for Text {
    fn from(s: &'static str) -> Text {
        Text::Static(s)
    }
}

impl From<String> for Text {
    fn from(s: String) -> Text {
        Text::Owned(s)
    }
}

impl From<Cow<'static, str>> for Text {
    fn from(s: Cow<'static, str>) -> Text {
        match s {
            Cow::Borrowed(s) => Text::Static(s),
            Cow::Owned(s) => Text::Owned(s),
        }
    }
}
