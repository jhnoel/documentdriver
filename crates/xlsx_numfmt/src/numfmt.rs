use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Kind classifies a number format by the data it renders.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(i64)]
pub enum Kind {
    #[default]
    General = 0,
    Number = 1,
    Text = 2,
    Date = 3,
    DateTime = 4,
    Time = 5,
    Duration = 6,
}

pub(crate) static KIND_NAMES: [&'static str; 7] = ["General", "Number", "Text", "Date", "DateTime", "Time", "Duration"];

impl Kind {
    /// String returns the name of the format kind, or "Kind(n)" if unknown.
    pub fn string(self) -> String {
        todo!()
    }
}

/// builtins are the built-in number formats of ECMA-376 Part 1 §18.8.30
/// (numFmt) for the ids 0-22, 37-40 and 45-49. The spec's table gives 14 as
/// "mm-dd-yy", 22 as "m/d/yy h:mm" and 47 as "mmss.0"; Excel renders them
/// by locale (en-US m/d/yyyy), and only their Kind matters here. Ids 5-8
/// are locale currency formats the spec leaves to the application; the
/// en-US forms are given.
pub(crate) static BUILTINS: LazyLock<std::collections::BTreeMap<i64, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([
    (0, "General"),
    (1, "0"),
    (2, "0.00"),
    (3, "#,##0"),
    (4, "#,##0.00"),
    (5, "$#,##0_);($#,##0)"),
    (6, "$#,##0_);[Red]($#,##0)"),
    (7, "$#,##0.00_);($#,##0.00)"),
    (8, "$#,##0.00_);[Red]($#,##0.00)"),
    (9, "0%"),
    (10, "0.00%"),
    (11, "0.00E+00"),
    (12, "# ?/?"),
    (13, "# ??/??"),
    (14, "mm-dd-yy"),
    (15, "d-mmm-yy"),
    (16, "d-mmm"),
    (17, "mmm-yy"),
    (18, "h:mm AM/PM"),
    (19, "h:mm:ss AM/PM"),
    (20, "h:mm"),
    (21, "h:mm:ss"),
    (22, "m/d/yy h:mm"),
    (37, "#,##0_);(#,##0)"),
    (38, "#,##0_);[Red](#,##0)"),
    (39, "#,##0.00_);(#,##0.00)"),
    (40, "#,##0.00_);[Red](#,##0.00)"),
    (45, "mm:ss"),
    (46, "[h]:mm:ss"),
    (47, "mm:ss.0"),
    (48, "##0.0E+0"),
    (49, "@"),
]));

/// BuiltIn returns the built-in number format with the given id, in its
/// en-US form as ECMA-376 Part 1 §18.8.30 (numFmt) lists it. It reports
/// false for an id the spec assigns no format to.
pub fn built_in(id: i64) -> Option<String> {
    todo!()
}

/// Classify reports the kind of data a number format renders. It follows
/// the behaviour of Apache POI's DateUtil.isADateFormat
/// (https://poi.apache.org/apidocs/dev/org/apache/poi/ss/usermodel/DateUtil.html),
/// written independently, and reports a finer-grained kind than POI's
/// boolean. Only the first section counts: sections after a ';' hold the
/// negative, zero and text forms, which never change the kind.
pub fn classify(format: &str) -> Kind {
    todo!()
}

/// firstSection returns the part of a format before its first ';' that is
/// outside a quoted literal or a bracket group and not backslash-escaped.
pub(crate) fn first_section(format: &str) -> String {
    todo!()
}

/// scanSection reduces a format section to its significant characters:
/// quoted literals, backslash escapes, _x and *x padding and bracket
/// groups are dropped. An elapsed-time bracket ([h], [hh], [m], [mm],
/// [s], [ss], in any case) instead reports elapsed. Letters are lowercased;
/// every other significant byte is kept, so '@' survives for the text check.
pub(crate) fn scan_section(sec: &str) -> (Vec<u8>, bool, bool) {
    todo!()
}

/// runeLen returns the width in bytes of the first rune of s, and 0 for an
/// empty string: how far an escape or padding mark skips.
pub(crate) fn rune_len(s: &str) -> i64 {
    todo!()
}

/// elapsedGroup reports whether a bracket group names an elapsed-time unit:
/// [h], [hh], [m], [mm], [s] or [ss], in any case.
pub(crate) fn elapsed_group(g: &str) -> bool {
    todo!()
}

/// detect scans the significant characters for date and time tokens. y and
/// d are dates; h and s are times; AM/PM and A/P are times; a run of one or
/// two m is minutes when it sits directly after an h or directly before an
/// s (ignoring separators), else it is a month (three or more are always
/// month names).
pub(crate) fn detect(toks: &[u8]) -> (bool, bool) {
    todo!()
}

/// minutes reports whether the m run s[i:j] is a minute token: it is
/// directly after an h or directly before an s, with only separators
/// (non-letters) between.
pub(crate) fn minutes(s: &str, i: i64, j: i64) -> bool {
    todo!()
}

/// isLetter reports whether byte c is an ASCII letter.
pub(crate) fn is_letter(c: u8) -> bool {
    todo!()
}
