use std::any::Any;
use xlsx_ops::{CellSet, ColumnDelete, ColumnInsert, Op, RowDelete, RowInsert, Spec};

/// onlyGrows is the place of the first of list's operations after which
/// every other one inserts rows or columns: from there on no operation
/// makes a worksheet smaller, so one that is too large stays so.
pub(crate) fn only_grows(list: &[Op]) -> usize {
    let other = |op: &Op| {
        let spec = &*op.spec as &dyn Any;
        !spec.is::<RowInsert>() && !spec.is::<ColumnInsert>()
    };
    list.iter().rposition(other).unwrap_or(0)
}

/// writesOnce reports whether spec is an operation that writes no cell
/// twice, so that every formula it takes out of a shared group stays: a
/// range may go on to write over the cells it did that for.
pub(crate) fn writes_once(spec: &dyn Spec) -> bool {
    let spec = spec as &dyn Any;
    spec.is::<CellSet>()
        || spec.is::<RowInsert>()
        || spec.is::<RowDelete>()
        || spec.is::<ColumnInsert>()
        || spec.is::<ColumnDelete>()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// op is an operation with the empty spec S.
    fn op<S: Spec + Default + 'static>() -> Op {
        Op {
            name: String::new(),
            spec: Box::new(S::default()),
        }
    }

    // The operations from the answer on are followed by inserts alone.
    #[test]
    fn followed_by_inserts() {
        let (insert, column, drop) = (op::<RowInsert>, op::<ColumnInsert>, op::<RowDelete>);
        for (list, want) in [
            (vec![], 0),
            (vec![drop()], 0),
            (vec![insert(), column()], 0),
            (vec![drop(), insert()], 0),
            (vec![insert(), drop()], 1),
            (vec![insert(), drop(), insert(), column()], 1),
        ] {
            assert_eq!(only_grows(&list), want);
        }
    }

    // A sheet an operation would make too large is refused in the words of
    // the save.
    #[test]
    fn too_large_refusal() {
        let part = "/xl/worksheets/sheet2.xml".to_string();
        let err = crate::op_refusal(3, gostd::Error::of(xlsx_shift::TooLarge { part, room: 90 }));
        let got =
            err.with_as(|e: &cli::Error| (e.code.to_string(), e.path.clone(), e.message.clone()));
        let want = "/xl/worksheets/sheet2.xml cannot be read: the package exceeds a safety limit: part decompresses to more than 90 bytes";
        assert_eq!(
            got,
            Some((
                cli::CODE_INVALID_DOCUMENT.to_string(),
                String::new(),
                want.to_string()
            ))
        );
    }
}
