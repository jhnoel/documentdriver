use crate::*;

/// GlueKind is the kind of a glue formula: a point glue, a whole-shape
/// glue or a transform trigger.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum GlueKind {
    #[default]
    GluePoint = 0,
    GlueWhole = 1,
    GlueTrigger = 2,
}

impl GlueKind {
    /// String names the glue kind.
    pub fn string(self) -> String {
        match self {
            GlueKind::GluePoint => "point",
            GlueKind::GlueWhole => "whole",
            GlueKind::GlueTrigger => "trigger",
        }
        .to_string()
    }
}

/// Glue is a glue formula decoded: its kind, the sheet it names (0
/// when it names none or the shape itself) and, for a point glue, the
/// 1-based connection point.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Glue {
    pub kind: GlueKind,
    pub sheet: u32,
    pub point: i64,
}

/// GlueForm decodes f as a glue formula: PAR(PNT(Sheet.N!Connections.Xk,
/// Sheet.N!Connections.Yk)) is GluePoint{Sheet: N, Point: k},
/// _WALKGLUE(BegTrigger,EndTrigger,WalkPreference) (in either trigger
/// order) is GlueWhole, and _XFTRIGGER(Sheet.N!EventXFMod) is
/// GlueTrigger{Sheet: N} while _XFTRIGGER(EventXFMod) is
/// GlueTrigger{Sheet: 0}. Anything else, including PNT(1,2) and
/// PAR(PNT(Sheet.N!Width,1)), is not a glue form: ok is false. Names
/// match case-insensitively, as Visio reads them, and spaces between
/// tokens do not matter. Glue forms are never evaluated: only the
/// glue writes replace them. It is a single forward pass over the
/// tokens, allocating in proportion to the input and never panicking.
pub fn glue_form(f: &str) -> Option<Glue> {
    let toks = lex(f);
    glue_point(&toks)
        .or_else(|| glue_whole(&toks))
        .or_else(|| glue_trigger(&toks))
}

/// gluePoint decodes a PAR(PNT(...)) point glue, requiring the two
/// Sheet.N!Connections refs to name the same sheet and point, with X
/// first and Y second.
pub(crate) fn glue_point(toks: &[Token]) -> Option<Glue> {
    let i = &mut 0;
    if !func_name(toks, i, "PAR")
        || !expect(toks, i, Kind::LParen)
        || !func_name(toks, i, "PNT")
        || !expect(toks, i, Kind::LParen)
    {
        return None;
    }
    let xs = parse_connection_ref(toks, i, "Connections.X")?;
    if !expect(toks, i, Kind::Comma) {
        return None;
    }
    let ys = parse_connection_ref(toks, i, "Connections.Y")?;
    if !expect(toks, i, Kind::RParen) || !expect(toks, i, Kind::RParen) {
        return None;
    }
    if skip_spaces(toks, *i) != toks.len() || xs != ys {
        return None;
    }
    Some(Glue {
        kind: GlueKind::GluePoint,
        sheet: xs.sheet.parse().ok()?,
        point: xs.point.parse().ok()?,
    })
}

/// glueWhole decodes a _WALKGLUE whole-shape glue: BegTrigger and
/// EndTrigger in either order, then WalkPreference.
pub(crate) fn glue_whole(toks: &[Token]) -> Option<Glue> {
    let i = &mut 0;
    if !func_name(toks, i, "_WALKGLUE") || !expect(toks, i, Kind::LParen) {
        return None;
    }
    let first = ref_name(toks, i)?;
    if !expect(toks, i, Kind::Comma) {
        return None;
    }
    let second = ref_name(toks, i)?;
    if !expect(toks, i, Kind::Comma) {
        return None;
    }
    let third = ref_name(toks, i)?;
    if !expect(toks, i, Kind::RParen) || skip_spaces(toks, *i) != toks.len() {
        return None;
    }
    if !ascii::equal_fold(third, "WalkPreference") {
        return None;
    }
    let ends = |a, b| ascii::equal_fold(first, a) && ascii::equal_fold(second, b);
    if !ends("BegTrigger", "EndTrigger") && !ends("EndTrigger", "BegTrigger") {
        return None;
    }
    Some(Glue {
        kind: GlueKind::GlueWhole,
        ..Default::default()
    })
}

/// glueTrigger decodes an _XFTRIGGER trigger: EventXFMod for the shape
/// itself, or Sheet.N!EventXFMod for sheet N.
pub(crate) fn glue_trigger(toks: &[Token]) -> Option<Glue> {
    let i = &mut 0;
    if !func_name(toks, i, "_XFTRIGGER") || !expect(toks, i, Kind::LParen) {
        return None;
    }
    let name = ref_name(toks, i)?;
    if !expect(toks, i, Kind::RParen) || skip_spaces(toks, *i) != toks.len() {
        return None;
    }
    if ascii::equal_fold(name, "EventXFMod") {
        return Some(Glue {
            kind: GlueKind::GlueTrigger,
            ..Default::default()
        });
    }
    let (sheet, cell) = sheet_ref(name)?;
    if !ascii::equal_fold(cell, "EventXFMod") {
        return None;
    }
    Some(Glue {
        kind: GlueKind::GlueTrigger,
        sheet: sheet.parse().ok()?,
        point: 0,
    })
}

/// connectionRef is a decoded Sheet.N!Connections.Xk or Yk reference.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ConnectionRef<'a> {
    pub(crate) sheet: &'a str,
    pub(crate) point: &'a str,
}

/// parseConnectionRef consumes a Sheet.N!Connections.Xk or Yk reference
/// at *i, prefix being Connections.X or Connections.Y.
pub(crate) fn parse_connection_ref<'a>(
    toks: &[Token<'a>],
    i: &mut usize,
    prefix: &str,
) -> Option<ConnectionRef<'a>> {
    let (sheet, cell) = sheet_ref(ref_name(toks, i)?)?;
    if !has_prefix_fold(cell, prefix) {
        return None;
    }
    let point = &cell[prefix.len()..];
    if !ascii::digits(point) {
        return None;
    }
    Some(ConnectionRef { sheet, point })
}

/// sheetRef splits a Sheet.N!cell reference into its sheet digits and
/// cell name.
pub(crate) fn sheet_ref(ref_: &str) -> Option<(&str, &str)> {
    let (head, cell) = ref_.split_once('!')?;
    if !has_prefix_fold(head, "Sheet.") || cell.is_empty() {
        return None;
    }
    let sheet = &head["Sheet.".len()..];
    if !ascii::digits(sheet) {
        return None;
    }
    Some((sheet, cell))
}

/// funcName reports whether the next significant token is the Func
/// name want, consuming it and the index past it if so.
pub(crate) fn func_name(toks: &[Token], i: &mut usize, want: &str) -> bool {
    let j = skip_spaces(toks, *i);
    if toks
        .get(j)
        .is_none_or(|t| t.kind != Kind::Func || !ascii::equal_fold(t.text, want))
    {
        return false;
    }
    *i = j + 1;
    true
}

/// expect reports whether the next significant token is kind, consuming
/// it and the index past it if so.
pub(crate) fn expect(toks: &[Token], i: &mut usize, kind: Kind) -> bool {
    let j = skip_spaces(toks, *i);
    if toks.get(j).is_none_or(|t| t.kind != kind) {
        return false;
    }
    *i = j + 1;
    true
}

/// refName returns the next significant token when it is a Ref,
/// consuming it and the index past it, and false otherwise.
pub(crate) fn ref_name<'a>(toks: &[Token<'a>], i: &mut usize) -> Option<&'a str> {
    let j = skip_spaces(toks, *i);
    let t = toks.get(j).filter(|t| t.kind == Kind::Ref)?;
    *i = j + 1;
    Some(t.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three glue forms, and what is none of them.
    #[test]
    fn decodes_glue_forms() {
        let glue = |kind, sheet, point| Some(Glue { kind, sheet, point });
        for (f, want) in [
            (
                "PAR(PNT(Sheet.40!Connections.X2,Sheet.40!Connections.Y2))",
                glue(GlueKind::GluePoint, 40, 2),
            ),
            (
                " par( PNT(sheet.40!connections.x2 , Sheet.40!Connections.Y2))",
                glue(GlueKind::GluePoint, 40, 2),
            ),
            (
                "_WALKGLUE(BegTrigger,EndTrigger,WalkPreference)",
                glue(GlueKind::GlueWhole, 0, 0),
            ),
            (
                "_WALKGLUE(EndTrigger,BegTrigger,WalkPreference)",
                glue(GlueKind::GlueWhole, 0, 0),
            ),
            (
                "_XFTRIGGER(Sheet.41!EventXFMod)",
                glue(GlueKind::GlueTrigger, 41, 0),
            ),
            ("_XFTRIGGER(EventXFMod)", glue(GlueKind::GlueTrigger, 0, 0)),
        ] {
            assert_eq!(glue_form(f), want, "{f}");
        }
        for f in [
            "PNT(1,2)",
            "PAR(PNT(Sheet.40!Width,1))",
            "PAR(PNT(Sheet.40!Connections.X,Sheet.40!Connections.Y))",
            "PAR(PNT(Sheet.40!Connections.X2,Sheet.41!Connections.Y2))",
            "PAR(PNT(Sheet.40!Connections.X2,Sheet.40!Connections.Y3))",
            "PAR(PNT(Sheet.40!Connections.X2,Sheet.40!Connections.Y2)",
            "PAR(PNT(Sheet.40!Connections.X2,Sheet.40!Connections.Y2))x",
            "PAR(PNT(Sheet.4294967296!Connections.X2,Sheet.4294967296!Connections.Y2))",
            "_WALKGLUE(BegTrigger,EndTrigger)",
            "_WALKGLUE(BegTrigger,EndTrigger,Width)",
            "_WALKGLUE(BegTrigger,BegTrigger,WalkPreference)",
            "_XFTRIGGER(Sheet.41!Width)",
            "_XFTRIGGER(Width)",
            "Width*0.5",
            "",
        ] {
            assert_eq!(glue_form(f), None, "{f}");
        }
    }
}
