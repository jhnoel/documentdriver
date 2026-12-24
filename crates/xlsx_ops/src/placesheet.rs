use crate::*;
use gostd::Result;

/// Place is where a new sheet's tab goes: next to the sheet at an index,
/// after it or before it.
pub(crate) struct Place {
    index: i64,
    after: bool,
}

/// placeOf is the place an operation's to and position name; None without
/// to. not_found at to when there is no such sheet.
pub(crate) fn place_of(
    env: &Env,
    to: &Option<SheetAddress>,
    position: &Option<Position>,
) -> Result<Option<Place>> {
    let Some(to) = to else {
        return Ok(None);
    };
    let Some(found) = env.ws.sheet_ref(&to.name) else {
        let msg = format!("sheet {} not found", to.name);
        return Err(refuse(cli::CODE_NOT_FOUND, "to", msg).into());
    };
    Ok(Some(Place {
        index: found.index,
        after: position.as_ref().is_some_and(|p| p.0 == AFTER),
    }))
}

impl Place {
    /// after is the place right after the sheet at index.
    pub(crate) fn after(index: i64) -> Place {
        Place { index, after: true }
    }

    /// put moves the sheet at index new, the last, to the place. When a 3-D
    /// span of the order before now covers other sheets, the save asks for
    /// recalculation (MarkValues).
    pub(crate) fn put(&self, env: &Env, new: i64, before: &[String], field: &str) -> Result<()> {
        let ws = &env.ws;
        let perm = ws
            .move_sheet(new, self.index, self.after)
            .map_err(|e| from_edit(e, field))?;
        if perm[new as usize] != new && spans_moved(env, before, &ws.order())? {
            ws.mark_values();
        }
        Ok(())
    }
}
