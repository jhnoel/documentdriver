//! The affected render's law: rendering only some paragraphs gives what
//! the full render gives them.
use crate::laws_test::view_opt;
use crate::*;
use gostd::Result;

/// same_affected compares the run's markup of the changed paragraphs, and
/// the affected markup of all paragraphs and of a few sets picked by the
/// snapshot's length, with the full render's.
pub(crate) fn same_affected(r: &ApplyResult) -> Result<()> {
    let Some(output) = &r.output else {
        return Ok(());
    };
    let full = docx_view::affected_markup_full(output, &r.changed, &view_opt())?;
    if r.markup != full {
        return Err(gostd::errorf!(
            "markup of the changed paragraphs {:?}, the full render gives {:?}",
            r.markup,
            full
        ));
    }
    let mut all: Vec<String> = output
        .para_ids()
        .ids
        .values()
        .map(|id| id.id.to_string())
        .collect();
    all.sort();
    all.extend(
        docx_view::story_paragraphs(output)
            .iter()
            .map(|p| p.id.to_string()),
    );
    if all.is_empty() {
        return Ok(());
    }
    let mut x =
        (r.snapshot.as_ref().map_or(0, |s| s.len()) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut sets = vec![all.clone()];
    for _ in 0..4 {
        let mut set = Vec::new();
        for _ in 0..1 + x % 4 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            set.push(all[(x % all.len() as u64) as usize].clone());
        }
        sets.push(set);
    }
    for set in sets {
        let got = docx_view::affected_markup(output, &set, &view_opt())?;
        let want = docx_view::affected_markup_full(output, &set, &view_opt())?;
        if got != want {
            return Err(gostd::errorf!(
                "affected markup of {:?} is {:?}, the full render gives {:?}",
                set,
                got,
                want
            ));
        }
    }
    Ok(())
}
