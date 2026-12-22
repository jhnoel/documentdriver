use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// kinds are the --kind values of the draft contract; A1 implements only
/// workbook and refuses the others as not yet supported (A2).
pub(crate) static KINDS: &'static [&'static str] = &["workbook", "names", "tables", "styles", "comments"];

/// readCommand is the grammar and help of xlsx read.
pub(crate) fn read_command() -> Rc<cli::Command> {
    todo!()
}

/// runRead is the read handler (chunk 7).
///
///   - The input is read once (os.ReadFile; an error is cli.CodeIO), and
///     passed to internal/xlsx/read.
///   - --limit: absent is read.DefaultLimit; a decimal integer >= 0
///     (0 is no limit); anything else is usage, path --limit.
///   - --kind is checked first. Other than workbook: invalid_operation
///     "not yet supported" (path --kind), listing the kinds A1 has
///     (workbook), whatever else is given. --kind workbook with --sheet or
///     --range: usage, path --kind.
///   - --detail styles without --sheet or --range: usage, path --detail.
///   - --group without --view formulas: usage, path --group. --view or
///     --limit without --sheet or --range: usage, path --view or --limit
///     ("goes with --sheet or --range").
///   - --sheet other than sheet:Name, or --range outside the address
///     grammar: usage at the flag (sheetFlag, rangeFlag).
///   - Neither --sheet nor --range: read.Workbook. Otherwise read.Cells
///     with model.ParseView of --view (default cells).
///   - The result is encoded with cli.Marshal and printed with
///     cli.WriteJSON (honouring --pretty); a write error is cli.CodeIO.
pub(crate) fn run_read(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// runReadComments is --kind comments: read.Comments, narrowed to the
/// sheet --sheet names (sheet:Name; anything else is usage at --sheet).
/// --range, --view, --group, --limit and --detail are usage errors at
/// their flag ("does not go with --kind comments").
pub(crate) fn run_read_comments(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// parseLimit reads --limit: read.DefaultLimit when absent; a usage error
/// (path --limit) unless it is a decimal integer from 0 to 1<<31-1 without
/// sign or spaces.
pub(crate) fn parse_limit(p: &cli::Parsed) -> std::result::Result<i64, gostd::Error> {
    todo!()
}
