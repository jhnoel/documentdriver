use crate::*;
use gostd::{Error, Result};

/// maxGroupText bounds the characters DecideShared reads for one shared
/// group: the length of the master's text times the number of members,
/// each of which reads the whole text.
const MAX_GROUP_TEXT: usize = 50_000_000;

/// shortText is a length whose groups are never refused: such a formula
/// may fill a whole column.
const SHORT_TEXT: usize = 255;

/// checkGroupSize refuses (*Refusal) shared group g when its text over its
/// members cells (at least one) is longer than maxGroupText
/// and more than shortText in each.
pub(crate) fn check_group_size(g: &Group, members: usize) -> Result<()> {
    let n = g.text.chars().count();
    if n <= SHORT_TEXT || n <= MAX_GROUP_TEXT / members.max(1) {
        return Ok(());
    }
    let master = g.master.string();
    let msg = format!(
        "the shared formula at {master} has {n} characters in each of {members} cells, more than 50,000,000 in all"
    );
    Err(Error::of(refuse(0, msg)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // A group may hold 50,000,000 characters over its members,
    // one of a short text more, and decide_shared refuses a longer
    // one.
    #[test]
    fn bounds_a_group() {
        let cell = |row| FormulaCell {
            row,
            col: 2,
            ..Default::default()
        };
        let g = Group {
            master: cell(1),
            text: "é".repeat(5000),
            ref_: Range {
                kind: RangeKind::Cells,
                from: cell(1),
                to: cell(10_001),
                single: false,
            },
            members: None,
        };
        check_group_size(&g, 10_000).unwrap();
        let short = Group {
            text: "1".repeat(255),
            ..g.clone()
        };
        check_group_size(&short, 1 << 20).unwrap();
        let sh = Sheets {
            own: "S".into(),
            ..Default::default()
        };
        let e = Edit {
            sheet: "S".into(),
            kind: EditKind::InsertRows,
            at: 1,
            count: 1,
        };
        for err in [
            check_group_size(&g, 10_001).unwrap_err(),
            decide_shared(&g, &sh, &e).unwrap_err(),
        ] {
            assert_eq!(
                err.with_as(|r: &Refusal| r.reason.clone()).as_deref(),
                Some(
                    "the shared formula at B1 has 5000 characters in each of 10001 cells, more than 50,000,000 in all"
                )
            );
        }
    }
}
