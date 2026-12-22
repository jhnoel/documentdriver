use crate::*;
use gostd::json::RawMessage;

/// Percent shows an ST_Percentage value (1000ths of a percent) as a
/// percentage, exactly: 33333 is 33.333, 8125 is 8.125, -1 is -0.001.
pub fn percent(v: i64) -> String {
    let mut sign = "";
    let mut v = v;
    if v < 0 {
        sign = "-";
        v = v.wrapping_neg();
    }
    let mut s = format!("{sign}{}", v / 1000);
    let f = v % 1000;
    if f != 0 {
        s += format!(".{f:03}").trim_end_matches('0');
    }
    s
}

/// Rect shows a CT_RelativeRect (a picture's crop or fill rectangle) as
/// the view's [l, t, r, b] in percent.
pub fn rect(r: [i64; 4]) -> RawMessage {
    let parts: Vec<String> = r.iter().map(|v| percent(*v)).collect();
    format!("[{}]", parts.join(",")).into()
}

/// Locks shows the picture locks that are set as the view's "locks"
/// object, {"no_change_aspect": true}; nil when none is set.
pub fn locks(names: &[String]) -> RawMessage {
    if names.is_empty() {
        return RawMessage::default();
    }
    let mut j = Obj::default();
    for n in names {
        j.raw(&cli::snake(n), b"true");
    }
    j.done()
}

/// Media shows a media part's facts as the view's "media" object: its
/// content type, SHA-256 and pixel size when derived.
pub fn media(content_type: &str, sha256: &str, m: &pptx_derive::Media) -> RawMessage {
    let mut j = Obj::default();
    j.str("type", content_type);
    j.str("sha256", sha256);
    if m.has_px {
        j.raw("px", format!("[{},{}]", m.w, m.h).as_bytes());
    }
    j.done()
}
