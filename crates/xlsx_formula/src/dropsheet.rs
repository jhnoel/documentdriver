use crate::*;
use gostd::fmt::q;
use gostd::strings::equal_fold;
use std::borrow::Cow;

/// Drop is what DropSheet found in one formula.
///
/// (Go: `Drop`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormulaDrop {
    /// Text is the formula after the delete (src itself when unchanged).
    pub text: String,
    /// RefError says a reference became #REF!.
    pub ref_error: bool,
    /// Depends says the formula read the deleted sheet: a reference to it
    /// became #REF!, or a 3-D span lost it (its text may stay the same,
    /// but its value changes).
    pub depends: bool,
}

/// Tabs are a workbook's sheets in tab order, for drop_sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tabs {
    /// order is their names.
    pub order: Vec<String>,
    /// no_cells says, at each place of order, that the sheet has no cells
    /// (a chartsheet); empty when every sheet has them.
    pub no_cells: Vec<bool>,
}

impl Tabs {
    /// cells reports whether the sheet at place i has cells.
    fn cells(&self, i: usize) -> bool {
        !self.no_cells.get(i).copied().unwrap_or_default()
    }

    /// left reports whether a sheet with cells is left at the places from lo
    /// to hi without the one at gone; also when gone had none, so that the
    /// span loses nothing.
    fn left(&self, lo: usize, hi: usize, gone: usize) -> bool {
        !self.cells(gone) || (lo..=hi).any(|i| i != gone && self.cells(i))
    }

    /// inward returns the name of the first sheet with cells after from on
    /// the way to to, both ends of a 3-D span; None when none is left.
    fn inward(&self, from: usize, to: usize) -> Option<&str> {
        let i = if from > to {
            (to..from).rev().find(|&i| self.cells(i))
        } else {
            (from + 1..=to).find(|&i| self.cells(i))
        };
        Some(&self.order[i?])
    }
}

/// DropSheet rewrites src for deleting sheet name (ignoring case) from a
/// workbook whose sheets, in tab order before the delete, are tabs.
/// tables are the names of the tables on the deleted sheet. Every other
/// byte is copied verbatim.
///
/// The rules (Excel-authored corpus files store a whole reference to a
/// missing sheet as a bare #REF!, as in OFFSET(#REF!,,,#REF!); the 3-D
/// rule is Excel's documented one; neither is verified in Excel yet):
///   - A reference or a sheet-qualified name on the deleted sheet
///     (Gone!A1, 'Gone'!$A:$B, Gone!Rate, Gone!#REF!) becomes #REF!,
///     prefix and all.
///   - A structured reference to one of its tables (T[Qty], T[#All]) and
///     a table named bare (T) become #REF!.
///   - A 3-D span with the deleted sheet at one end narrows to the next
///     sheet inward that has cells (Jan:Mar!A1 without Jan is
///     Feb:Mar!A1; a span left with one sheet is written as that sheet,
///     Feb!A1); a span that is only the deleted sheet, or holds no other
///     sheet with cells, becomes #REF!; one with the deleted sheet
///     inside keeps its text (Depends is set: its value changes).
///   - References into another workbook ("[1]Gone!A1") and text in string
///     literals are never changed.
///
/// The error is a *Refusal: a function name qualified by the deleted
/// sheet (a macro sheet's function), a 3-D span with the deleted sheet
/// at one end and an end that is not in order, a valid formula that the
/// rewrite would leave invalid (a reference to the sheet that is an
/// operand of the intersection operator: A1 Gone!B1), and a rewrite whose
/// text would lex into other tokens however it is written, so that it
/// reads as another formula (Jan:Gone:Feb!A1 is the name Jan, the range operator and the span
/// Gone:Feb!A1; without Gone it would be Jan:Feb!A1, which reads as the
/// span Jan:Feb, as ECMA-376 Part 1 §18.17.2 lets a sheet prefix name
/// two sheets joined by ":" and Lex reads the longest prefix).
pub fn drop_sheet(
    src: &str,
    tabs: &Tabs,
    name: &str,
    tables: &[String],
) -> gostd::Result<FormulaDrop> {
    let mut d = FormulaDrop {
        text: src.into(),
        ..Default::default()
    };
    // Every sheet reference has "!" (a 3-D span can hold the deleted
    // sheet without naming it); a table reference names its table.
    if !src.contains('!') && !mentions_any(&casefold::simple(src), tables) {
        return Ok(d);
    }
    let toks = lex(src);
    let (mut text, mut changed, mut same) = (String::new(), false, true);
    // The plain form first; when it would read differently, 3-D spans
    // after ":" quoted apart; when that still would, refuse.
    for apart in [false, true] {
        d = FormulaDrop {
            text: src.into(),
            ..Default::default()
        };
        let mut err = None;
        (text, changed, same) = rewrite(&toks, &mut |i, t| {
            if err.is_some() {
                return Cow::Borrowed(t.text);
            }
            match t.kind {
                Kind::Ref | Kind::Name | Kind::Func => {
                    let after_colon = i > 0 && toks[i as usize - 1].text == ":";
                    match drop_token(t, tabs, name, tables, after_colon, apart, &mut d) {
                        Ok(s) => return s,
                        Err(e) => err = Some(e),
                    }
                }
                Kind::StructRef => {
                    if let Some((table, _)) = t.text.split_once('[')
                        && !table.is_empty()
                        && has_fold(tables, table)
                    {
                        (d.ref_error, d.depends) = (true, true);
                        return Cow::Borrowed("#REF!");
                    }
                }
                _ => {}
            }
            Cow::Borrowed(t.text)
        });
        if let Some(err) = err {
            return Err(err.into());
        }
        if same {
            break;
        }
    }
    if !changed {
        return Ok(d);
    }
    if !same {
        return Err(refuse(
            0,
            format!("the formula {} would read differently with its references to sheet {} rewritten ({})", q(src), q(name), q(&text)),
        )
        .into());
    }
    d.text = text;
    // A bare #REF! is not an operand of the intersection operator (a
    // space) for Validate; a rewrite that would leave a valid formula
    // invalid refuses rather than write it.
    if validate(&d.text).is_err() && validate(src).is_ok() {
        return Err(refuse(
            0,
            format!(
                "the formula {} would not be valid with its references to sheet {} as #REF!",
                q(src),
                q(name)
            ),
        )
        .into());
    }
    Ok(d)
}

/// dropToken returns the text of a Ref, Name or Func token after deleting
/// sheet name, recording in d what changed. afterColon and apart are as
/// for spanPrefix.
pub(crate) fn drop_token<'a>(
    t: &Token<'a>,
    tabs: &Tabs,
    name: &str,
    tables: &[String],
    after_colon: bool,
    apart: bool,
    d: &mut FormulaDrop,
) -> Result<Cow<'a, str>, Refusal> {
    let unchanged = Ok(Cow::Borrowed(t.text));
    let Some((pre, rest)) = split_qualified(t.text) else {
        return unchanged;
    };
    if pre.has_book {
        return unchanged;
    }
    if !pre.has_sheet() {
        // A table named bare is a whole-table reference.
        if t.kind == Kind::Name && has_fold(tables, t.text) {
            (d.ref_error, d.depends) = (true, true);
            return Ok(Cow::Borrowed("#REF!"));
        }
        return unchanged;
    }
    let (mut first, mut last) = (pre.first.as_str(), pre.last.as_str());
    let first_hit = equal_fold(first, name);
    let last_hit = !last.is_empty() && equal_fold(last, name);
    if !pre.three_d() || first_hit && last_hit {
        if !first_hit {
            return unchanged;
        }
        return ref_error_for(t, name, d);
    }
    let (lo, hi, at) = (
        index_fold_in(&tabs.order, first),
        index_fold_in(&tabs.order, last),
        index_fold_in(&tabs.order, name),
    );
    if !first_hit && !last_hit {
        if let (Some(lo), Some(hi), Some(at)) = (lo, hi, at)
            && (lo.min(hi)..=lo.max(hi)).contains(&at)
        {
            if !tabs.left(lo.min(hi), lo.max(hi), at) {
                return ref_error_for(t, name, d);
            }
            d.depends = true;
        }
        return unchanged;
    }
    let (Some(lo), Some(hi)) = (lo, hi) else {
        return Err(refuse(
            t.pos,
            format!(
                "3-D reference {} names a sheet not in the workbook",
                q(t.text)
            ),
        ));
    };
    // Move the deleted end toward the other end, to a sheet with cells.
    let (from, to) = if first_hit { (lo, hi) } else { (hi, lo) };
    let Some(next) = tabs.inward(from, to) else {
        return ref_error_for(t, name, d);
    };
    if first_hit {
        first = next;
    } else {
        last = next;
    }
    d.depends = true;
    if equal_fold(first, last) {
        last = "";
    }
    Ok(Cow::Owned(
        span_prefix(first, last, after_colon, apart) + rest,
    ))
}

/// ref_error_for returns the text of t, all of whose sheets go with sheet
/// name: #REF!, recorded in d, and a refusal for a function name.
fn ref_error_for<'a>(t: &Token, name: &str, d: &mut FormulaDrop) -> Result<Cow<'a, str>, Refusal> {
    if t.kind == Kind::Func {
        return Err(refuse(
            t.pos,
            format!(
                "function {} is qualified by the deleted sheet {}",
                q(t.text),
                q(name)
            ),
        ));
    }
    (d.ref_error, d.depends) = (true, true);
    Ok(Cow::Borrowed("#REF!"))
}

/// hasFold reports whether list holds s ignoring case.
pub(crate) fn has_fold(list: &[String], s: &str) -> bool {
    index_fold_in(list, s).is_some()
}

/// mentionsAny reports whether folded (a casefold.Simple text) holds any
/// of names, ignoring case: the byte prefilter for table names.
pub(crate) fn mentions_any(folded: &str, names: &[String]) -> bool {
    names
        .iter()
        .any(|n| folded.contains(casefold::simple(n).as_str()))
}

/// index_fold_in is the position of s in list, ignoring case.
fn index_fold_in(list: &[String], s: &str) -> Option<usize> {
    list.iter().position(|n| equal_fold(n, s))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    /// Each drop_sheet rule on a workbook whose tabs are Jan, Feb, Mar, Gone
    /// and My Sheet, with table Sales on Gone.
    #[test]
    fn drops() {
        let tabs = Tabs {
            order: names(&["Jan", "Feb", "Mar", "Gone", "My Sheet"]),
            ..Tabs::default()
        };
        let tables = names(&["Sales"]);
        for (src, name, want, ref_error, depends) in [
            ("SUM(A1:B2)", "Gone", "SUM(A1:B2)", false, false),
            ("Gone!A1+1", "Gone", "#REF!+1", true, true),
            ("gone!$A$1:$B$2", "Gone", "#REF!", true, true),
            ("SUM('Gone'!A:A)", "Gone", "SUM(#REF!)", true, true),
            ("Gone!#REF!", "Gone", "#REF!", true, true),
            ("Gone!Rate*2", "Gone", "#REF!*2", true, true),
            (
                "OFFSET(Gone!A1,,,Gone!B1)",
                "Gone",
                "OFFSET(#REF!,,,#REF!)",
                true,
                true,
            ),
            ("Feb!A1+Gone!A1", "Gone", "Feb!A1+#REF!", true, true),
            ("[1]Gone!A1", "Gone", "[1]Gone!A1", false, false),
            (
                "INDIRECT(\"Gone!A1\")",
                "Gone",
                "INDIRECT(\"Gone!A1\")",
                false,
                false,
            ),
            ("GoneX!A1", "Gone", "GoneX!A1", false, false),
            ("SUM(Sales[Qty])", "Gone", "SUM(#REF!)", true, true),
            (
                "ROWS(sales[#All])+Sales",
                "Gone",
                "ROWS(#REF!)+#REF!",
                true,
                true,
            ),
            ("Other[Qty]", "Gone", "Other[Qty]", false, false),
            // 3-D spans.
            ("SUM(Jan:Mar!A1)", "Jan", "SUM(Feb:Mar!A1)", false, true),
            ("SUM(Jan:Mar!A1)", "Mar", "SUM(Jan:Feb!A1)", false, true),
            ("SUM(Jan:Mar!A1)", "Feb", "SUM(Jan:Mar!A1)", false, true),
            ("SUM(Mar:Jan!A1)", "Mar", "SUM(Feb:Jan!A1)", false, true),
            ("SUM(Jan:Feb!A1)", "Jan", "SUM(Feb!A1)", false, true),
            ("SUM(Gone:Gone!A1)", "Gone", "SUM(#REF!)", true, true),
            (
                "SUM(Mar:'My Sheet'!A1)",
                "Mar",
                "SUM('Gone:My Sheet'!A1)",
                false,
                true,
            ),
            ("SUM(Jan:Feb!A1)", "Gone", "SUM(Jan:Feb!A1)", false, false),
            // A narrowed span whose first end would join the token before it
            // (A:Mar reads as the columns A:MAR) is written quoted apart.
            ("A:Gone:Jan!A1", "Gone", "A:'Mar':'Jan'!A1", false, true),
            ("x1:Gone:Jan!A1", "Gone", "x1:Mar:Jan!A1", false, true),
        ] {
            let d = drop_sheet(src, &tabs, name, &tables).unwrap();
            assert_eq!(
                d,
                FormulaDrop {
                    text: want.into(),
                    ref_error,
                    depends
                },
                "drop_sheet({src:?}, {name})"
            );
            assert!(validate(&d.text).is_ok(), "{src:?} gives {:?}", d.text);
        }
    }

    /// The refusals: a function qualified by the deleted sheet, a span end
    /// that is not a sheet of the workbook, an intersection whose operand
    /// would become a bare #REF!, and a span after the range operator that
    /// narrows to one sheet and would join the name before it into a new span
    /// (Jan:Gone:Feb!A1 would be Jan:Feb!A1, the span Jan:Feb, not Jan range
    /// Feb!A1).
    #[test]
    fn refuses_drops() {
        let tabs = Tabs {
            order: names(&["Jan", "Feb", "Gone"]),
            ..Tabs::default()
        };
        for src in [
            "Gone!MyMacro(1)",
            "SUM(Gone:Nowhere!A1)",
            "A1 Gone!B1:C2",
            "Jan:Gone:Feb!A1",
            "SUM(Jan:'Gone':Feb!A)",
        ] {
            let err = drop_sheet(src, &tabs, "Gone", &[]).expect_err(src);
            assert!(err.downcast_ref::<Refusal>().is_some(), "{src:?}: {err}");
        }
    }

    /// On a formula that validates, the output validates and a second pass
    /// changes nothing (the seeds of FuzzDropSheet).
    #[test]
    fn stable_on_seeds() {
        let tabs = Tabs {
            order: names(&["Jan", "Gone", "Mar", "My Sheet"]),
            ..Tabs::default()
        };
        let tables = names(&["Sales"]);
        for s in [
            "JAn MAr!A",
            "Gone:Gone:MAr!A",
            "Gone!A1+1",
            "SUM(Jan:Gone!A1)",
            "SUM(Gone:Mar!A1,'Gone'!B:B)",
            "Sales[Qty]+Gone!Rate",
            "Gone!f(1)",
            "SUM(A1:B2)",
            "'It''s'!$A$1:B2+Jan:Mar!C3",
            "[1]Sheet1!A1+[1]!Rate",
            "Sales[[#This Row],[Qty]]",
            "\"open",
            "'a':'b'!A1",
            "Sheet・1!A1",
            "A:Gone:A!A",
            "'S'!A1+S!B2",
            "SUM('S':'Mar'!A1)+'Jan:S'!B2",
            "A:'S':'Mar'!A1",
        ] {
            for name in &tabs.order {
                let Ok(d) = drop_sheet(s, &tabs, name, &tables) else {
                    continue;
                };
                if validate(s).is_err() {
                    continue;
                }
                assert!(
                    validate(&d.text).is_ok(),
                    "{s:?} without {name}: {:?}",
                    d.text
                );
                assert_eq!(
                    drop_sheet(&d.text, &tabs, name, &tables).unwrap().text,
                    d.text,
                    "{s:?} without {name}"
                );
            }
        }
    }

    /// A span narrows past sheets without cells, and is #REF! when only
    /// those are left in it.
    #[test]
    fn spans_over_sheets_without_cells() {
        let tabs = Tabs {
            order: names(&["Jan", "Plot", "Feb", "Chart"]),
            no_cells: vec![false, true, false, true],
        };
        for (src, name, want, ref_error) in [
            ("SUM(Jan:Feb!A1)", "Jan", "SUM(Feb!A1)", false),
            ("SUM(Feb:Jan!A1)", "Jan", "SUM(Feb!A1)", false),
            ("SUM(Jan:Feb!A1)", "Feb", "SUM(Jan!A1)", false),
            ("SUM(Jan:Plot!A1)", "Jan", "SUM(#REF!)", true),
            ("SUM(Jan:Chart!A1)", "Jan", "SUM(Feb:Chart!A1)", false),
            ("SUM(Plot:Chart!A1)", "Feb", "SUM(#REF!)", true),
            ("SUM(Chart:Plot!A1)", "Feb", "SUM(#REF!)", true),
            ("SUM(Jan:Chart!A1)", "Feb", "SUM(Jan:Chart!A1)", false),
            ("SUM(Jan:Chart!A1)", "Chart", "SUM(Jan:Feb!A1)", false),
        ] {
            let d = drop_sheet(src, &tabs, name, &[]).unwrap();
            assert_eq!(
                (d.text.as_str(), d.ref_error, d.depends),
                (want, ref_error, true),
                "{src} without {name}"
            );
        }
        assert!(drop_sheet("Jan:Plot!f(1)", &tabs, "Jan", &[]).is_err());
    }
}
