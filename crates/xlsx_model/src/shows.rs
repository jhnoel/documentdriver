/// Shows says which facts of a range an edit's result lists, each as read
/// --range shows it: a set of the constants below.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Shows(u16);

impl Shows {
    pub const CELLS: Shows = Shows(1);
    pub const MERGES: Shows = Shows(1 << 1);
    pub const HYPERLINKS: Shows = Shows(1 << 2);
    pub const VALIDATIONS: Shows = Shows(1 << 3);
    pub const CONDITIONAL_FORMATS: Shows = Shows(1 << 4);
    pub const AUTO_FILTER: Shows = Shows(1 << 5);
    pub const STYLES: Shows = Shows(1 << 6);
    /// The sizes set by hand and the hidden lines.
    pub const SIZES: Shows = Shows(1 << 7);
    pub const COMMENTS: Shows = Shows(1 << 8);

    /// or is the facts of either set.
    #[must_use]
    pub const fn or(self, other: Shows) -> Shows {
        Shows(self.0 | other.0)
    }

    /// has reports whether the sets share a fact.
    pub const fn has(self, other: Shows) -> bool {
        self.0 & other.0 != 0
    }

    /// after_rows reports whether a fact of the set is stored after a
    /// sheet's rows.
    pub const fn after_rows(self) -> bool {
        const LISTS: Shows = Shows::MERGES
            .or(Shows::HYPERLINKS)
            .or(Shows::VALIDATIONS)
            .or(Shows::CONDITIONAL_FORMATS)
            .or(Shows::AUTO_FILTER);
        self.has(LISTS)
    }
}
