use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Percent shows an ST_Percentage value (1000ths of a percent) as a
/// percentage, exactly: 33333 is 33.333, 8125 is 8.125, -1 is -0.001.
pub fn percent(v: i64) -> String {
    todo!()
}

/// Rect shows a CT_RelativeRect (a picture's crop or fill rectangle) as
/// the view's [l, t, r, b] in percent.
pub fn rect(r: [i64; 4]) -> gostd::json::RawMessage {
    todo!()
}

/// Locks shows the picture locks that are set as the view's "locks"
/// object, {"no_change_aspect": true}; nil when none is set.
pub fn locks(names: &[String]) -> gostd::json::RawMessage {
    todo!()
}

/// Media shows a media part's facts as the view's "media" object: its
/// content type, SHA-256 and pixel size when derived.
pub fn media(content_type: &str, m: &pptx_derive::Media) -> gostd::json::RawMessage {
    todo!()
}
