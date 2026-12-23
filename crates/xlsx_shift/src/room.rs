use crate::*;
use gostd::{Error, Result};
use xlsx_formula::{Edit, Group, Sheets, shared_size};

/// TooLarge is a structural edit refused because the shared formulas it
/// takes apart would make the worksheet part Part larger than Room bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TooLarge {
    pub part: String,
    pub room: i64,
}

impl gostd::ErrorValue for TooLarge {
    fn message(&self) -> String {
        format!(
            "the edit would make {} larger than {} bytes",
            self.part, self.room
        )
    }
}

/// NoRoom is check_room's refusal, which apply gives as a TooLarge.
pub(crate) struct NoRoom;

impl gostd::ErrorValue for NoRoom {
    fn message(&self) -> String {
        "shift: the formulas take more bytes than a part may hold".into()
    }
}

/// check_room refuses (NoRoom) when the texts e makes plan_shared write
/// for the shared groups of one sheet take more than room bytes together,
/// before any of them is written; room 0 is no bound. Groups that could
/// not come near it are not reckoned.
pub(crate) fn check_room(
    groups: &[SharedGroup],
    sh: &Sheets,
    e: &Edit,
    mut room: i64,
) -> Result<()> {
    let sizes = groups.iter().map(|g| g.members.len() * g.text.len());
    if room <= 0 || sizes.sum::<usize>() as i64 <= room / 4 {
        return Ok(());
    }
    for g in groups {
        let group = Group {
            ref_: g.ref_,
            master: g.master,
            text: g.text.clone(),
            members: Some(g.members.clone()),
        };
        room -= shared_size(&group, sh, e, room);
        if room < 0 {
            return Err(Error::of(NoRoom));
        }
    }
    Ok(())
}

/// room_error is err, with check_room's refusal as a TooLarge of sheet s.
pub(crate) fn room_error(err: Error, s: &xlsx_edit::Sheet, room: i64) -> Error {
    if err.find::<NoRoom>().is_none() {
        return err;
    }
    Error::of(TooLarge {
        part: s.part_name(),
        room,
    })
}
