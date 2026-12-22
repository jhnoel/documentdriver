use crate::*;
use std::collections::BTreeMap;

/// RenumberSheets returns f with every Sheet.N! reference prefix whose
/// N is a key of ids rewritten to Sheet.ids[N]!, and whether it
/// rewrote any (object.duplicate: references inside a copy follow the
/// copy's new shape IDs). Text the lexer classifies as a string
/// literal is never touched, and every other byte is kept, so a
/// formula with no such reference comes back unchanged. foreign is
/// the first reference f makes to another sheet in a form other than
/// Sheet.N!, ThePage! or TheDoc! (a shape named by its name, such as
/// Rectangle!Width, or a stray "!", as in Pages[Page-2]!Width), or ""
/// when there is none: such a reference cannot be followed to a
/// shape ID, so the caller must not copy it blindly. It never panics.
pub fn renumber_sheets(f: &str, ids: &BTreeMap<u32, u32>) -> (String, bool, String) {
    if !f.contains('!') {
        return (f.to_string(), false, String::new());
    }
    let mut b = String::with_capacity(f.len());
    let mut changed = false;
    let mut foreign = String::new();
    for tok in lex(f) {
        match (tok.kind, tok.text.split_once('!')) {
            (Kind::Ref, Some((prefix, rest))) => {
                if let Some(id) = sheet_prefix_id(prefix) {
                    if let Some(&to) = ids.get(&id)
                        && to != id
                    {
                        b.push_str(&format!("Sheet.{to}!{rest}"));
                        changed = true;
                        continue;
                    }
                } else if !ascii::equal_fold(prefix, "ThePage")
                    && !ascii::equal_fold(prefix, "TheDoc")
                    && foreign.is_empty()
                {
                    foreign = format!("{prefix}!");
                }
            }
            (Kind::Invalid, Some(_)) if foreign.is_empty() => foreign = tok.text.to_string(),
            _ => {}
        }
        b.push_str(tok.text);
    }
    (b, changed, foreign)
}

/// MaxSheetRef returns the largest N of f's Sheet.N! reference
/// prefixes, the ones RenumberSheets rewrites (text the lexer classifies
/// as a string literal is not a reference; N past 32 bits is not a
/// shape ID), and whether f has one: the highest shape ID a formula
/// names (D11: a new shape's ID is above every ID its page names). It
/// never panics.
pub fn max_sheet_ref(f: &str) -> Option<u32> {
    if !digit_bang(f) {
        return None;
    }
    let mut top = None;
    // Lex's own step, token by token, without building the token
    // list: the scan is the one renumber_sheets reads.
    let mut i = 0;
    while i < f.len() {
        let (kind, end) = next(f, i);
        let text = &f[i..end];
        i = end;
        if kind != Kind::Ref {
            continue;
        }
        if let Some((prefix, _)) = text.split_once('!') {
            top = top.max(sheet_prefix_id(prefix));
        }
    }
    top
}

/// digitBang reports whether f has a "!" right after a digit, which
/// every Sheet.N! prefix has: formulas without one (most, and those
/// naming only ThePage! or TheDoc!) are not lexed.
pub(crate) fn digit_bang(f: &str) -> bool {
    f.as_bytes()
        .windows(2)
        .any(|w| w[1] == b'!' && w[0].is_ascii_digit())
}

/// sheetPrefixID returns N of a reference prefix Sheet.N (the text
/// before "!", "Sheet" in any case, N decimal digits that fit in 32
/// bits), and whether prefix has that form.
pub(crate) fn sheet_prefix_id(prefix: &str) -> Option<u32> {
    let (name, num) = prefix.split_once('.')?;
    if !ascii::equal_fold(name, "Sheet") || !num.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    num.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mapped Sheet.N! prefixes follow the map, all else stays, and a
    /// name prefix or a stray "!" is reported foreign.
    #[test]
    fn renumbers_sheets() {
        let ids = BTreeMap::from([(5, 12), (7, 13)]);
        for (f, want, foreign) in [
            ("Width*0.5", "Width*0.5", ""),
            (
                "GUARD(Sheet.5!Width*0.25)",
                "GUARD(Sheet.12!Width*0.25)",
                "",
            ),
            (
                "PAR(PNT(Sheet.7!Connections.X1,Sheet.7!Connections.Y1))",
                "PAR(PNT(Sheet.13!Connections.X1,Sheet.13!Connections.Y1))",
                "",
            ),
            (
                "_XFTRIGGER(Sheet.9!EventXFMod)",
                "_XFTRIGGER(Sheet.9!EventXFMod)",
                "",
            ),
            (
                "sheet.5!Height+Sheet.9!Height",
                "Sheet.12!Height+Sheet.9!Height",
                "",
            ),
            (
                "\"Sheet.5!Width\"&Sheet.5!Width",
                "\"Sheet.5!Width\"&Sheet.12!Width",
                "",
            ),
            (
                "ThePage!PageHeight*Sheet.5!Width",
                "ThePage!PageHeight*Sheet.12!Width",
                "",
            ),
            ("TheDoc!User.x", "TheDoc!User.x", ""),
            ("Rectangle!Width", "Rectangle!Width", "Rectangle!"),
            (
                "Rectangle.12!Width+Sheet.5!Width",
                "Rectangle.12!Width+Sheet.12!Width",
                "Rectangle.12!",
            ),
            ("Pages[Page-2]!Width", "Pages[Page-2]!Width", "!"),
            (
                "Sheet.99999999999!Width",
                "Sheet.99999999999!Width",
                "Sheet.99999999999!",
            ),
            ("Sheet.5!", "Sheet.12!", ""),
            ("", "", ""),
        ] {
            assert_eq!(
                renumber_sheets(f, &ids),
                (want.to_string(), want != f, foreign.to_string()),
                "{f}"
            );
        }
    }

    /// The largest N of the Sheet.N! references.
    #[test]
    fn finds_the_largest_sheet() {
        for (f, want) in [
            ("Width*0.5", None),
            (
                "PAR(PNT(Sheet.7!Connections.X1,Sheet.12!Connections.Y1))",
                Some(12),
            ),
            ("sheet.30!Height+Sheet.9!Height", Some(30)),
            ("\"Sheet.50!Width\"&Sheet.5!Width", Some(5)),
            ("LEN(\"Sheet.50!Width\")", None),
            ("Rectangle.12!Width", None),
            ("Pages[Page-2]!Sheet.4!Width", Some(4)),
            ("Sheet.4294967295!Width", Some(4294967295)),
            ("Sheet.4294967296!Width", None),
            ("Sheet.0!Width", Some(0)),
        ] {
            assert_eq!(max_sheet_ref(f), want, "{f}");
        }
    }
}
