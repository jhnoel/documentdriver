use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// unsupportedTags are HTML elements whose parsing rules are not ported.
/// docxdriver's lowering rejects every one of them wherever it meets one.
pub(crate) static UNSUPPORTED_TAGS: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("address", true),
    ("applet", true),
    ("area", true),
    ("aside", true),
    ("basefont", true),
    ("bgsound", true),
    ("big", true),
    ("button", true),
    ("caption", true),
    ("center", true),
    ("code", true),
    ("col", true),
    ("colgroup", true),
    ("dd", true),
    ("details", true),
    ("dialog", true),
    ("dir", true),
    ("dl", true),
    ("dt", true),
    ("embed", true),
    ("fieldset", true),
    ("figcaption", true),
    ("figure", true),
    ("font", true),
    ("form", true),
    ("frame", true),
    ("frameset", true),
    ("hgroup", true),
    ("hr", true),
    ("iframe", true),
    ("input", true),
    ("keygen", true),
    ("listing", true),
    ("marquee", true),
    ("math", true),
    ("menu", true),
    ("nav", true),
    ("nobr", true),
    ("noembed", true),
    ("noframes", true),
    ("noscript", true),
    ("object", true),
    ("optgroup", true),
    ("option", true),
    ("param", true),
    ("plaintext", true),
    ("pre", true),
    ("rb", true),
    ("rp", true),
    ("rt", true),
    ("rtc", true),
    ("script", true),
    ("search", true),
    ("select", true),
    ("small", true),
    ("source", true),
    ("summary", true),
    ("svg", true),
    ("template", true),
    ("textarea", true),
    ("track", true),
    ("tt", true),
    ("wbr", true),
    ("xmp", true),
]));

/// special is the WHATWG "special" category restricted to the elements this
/// builder creates; it decides where stray end tags stop.
pub(crate) fn is_special(n: &Node) -> bool {
    todo!()
}

/// isScopeBoundary reports whether n is html, table, td, or th, a scope-stopping element.
pub(crate) fn is_scope_boundary(n: &Node) -> bool {
    todo!()
}

/// isHeading reports whether name is h1 through h6.
pub(crate) fn is_heading(name: &str) -> bool {
    todo!()
}

/// isTableSection reports whether name is table or one of its section and row elements.
pub(crate) fn is_table_section(name: &str) -> bool {
    todo!()
}

/// impliedEnd are the elements the specification closes implicitly before
/// most end tags; of them the builder only ever opens p and li.
pub(crate) fn implied_end(n: &Node) -> bool {
    todo!()
}

impl H5 {
    /// inScope finds the nearest open HTML element matching match, stopping at
    /// a scope boundary (and at ul/ol for list-item scope); it returns -1 when
    /// none is in scope.
    pub(crate) fn in_scope(&self, match_: &mut dyn FnMut(&str) -> bool, list_item: bool) -> i64 {
        todo!()
    }
}

/// named returns a matcher reporting whether a tag equals name.
pub(crate) fn named(name: &str) -> Rc<dyn Fn(&str) -> bool> {
    todo!()
}

/// reason is the tag that closes open elements (closeTo): an end tag
/// </tag> when closes is empty, else a start tag <tag> that closes what
/// closes names. It is spelled out only in the message of a failure.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Reason {
    pub(crate) tag: String,
    pub(crate) closes: String,
}

impl Reason {
    /// String spells the reason out: "</tag>" or "<tag> closes " and closes.
    pub fn string(&self) -> String {
        todo!()
    }
}

impl H5 {
    /// closeTo pops the stack down to and including index i. Implied-end
    /// elements (p, li) may always sit above i. For an end tag (why.closes is
    /// empty) so may other inline elements that the specification closes without
    /// reopening (span, sup, ins and the like), as an unclosed inline at
    /// the end of its block loses nothing. Anything else fails: formatting
    /// elements the specification would reopen in the following content, and
    /// any element a start tag would close, which would move that tag's
    /// content out of an element the author left open around it.
    pub(crate) fn close_to(&mut self, i: i64, why: &Reason) {
        todo!()
    }

    /// closeP closes the open p element, if any, for the given start-tag reason.
    pub(crate) fn close_p(&mut self, why: &Reason) {
        todo!()
    }

    /// inBody handles body tokens, delegating start and end tags and rejecting strict stray end tags.
    pub(crate) fn in_body(&mut self, t: &Token) {
        todo!()
    }

    /// startTag handles a body start tag, applying its element-specific insertion rules.
    pub(crate) fn start_tag(&mut self, t: &Token) {
        todo!()
    }
}

/// isTableStructure reports whether name is tbody, thead, tfoot, tr, td, or th.
pub(crate) fn is_table_structure(name: &str) -> bool {
    todo!()
}

/// isFormatting reports whether name is a, b, i, u, s, strike, strong, or em.
pub(crate) fn is_formatting(name: &str) -> bool {
    todo!()
}

impl H5 {
    /// openFormatting finds an open element named name above the nearest table
    /// cell (the specification's active formatting elements since the last
    /// marker); -1 when there is none.
    pub(crate) fn open_formatting(&self, name: &str) -> i64 {
        todo!()
    }

    /// closeListItem closes an open <li> before a new one, as the specification
    /// does, stopping at special elements other than div and p.
    pub(crate) fn close_list_item(&mut self) {
        todo!()
    }

    /// tableContext is the nearest table-structure element on the stack: the
    /// insertion mode the specification would be in.
    pub(crate) fn table_context(&self) -> (String, i64) {
        todo!()
    }

    /// closeCell closes the open cell; only implied-end elements may be open
    /// inside it.
    pub(crate) fn close_cell(&mut self, why: &Reason) -> bool {
        todo!()
    }

    /// tableStart handles a table-structure start tag, implying sections and rows as needed.
    pub(crate) fn table_start(&mut self, name: &str, attrs: &[Attr]) {
        todo!()
    }

    /// endTag handles a body end tag, closing its element and inserting empty p or br where specified.
    pub(crate) fn end_tag(&mut self, t: &Token) {
        todo!()
    }

    /// inTableScope finds an open element named name before any table or html.
    pub(crate) fn in_table_scope(&self, name: &str) -> i64 {
        todo!()
    }

    /// tableEnd closes table-structure elements up to name, first closing any open cell.
    pub(crate) fn table_end(&mut self, name: &str) {
        todo!()
    }

    /// anyOtherEnd closes the nearest open element named name unless a special
    /// element comes first, in which case the end tag is ignored.
    pub(crate) fn any_other_end(&mut self, name: &str) {
        todo!()
    }
}
