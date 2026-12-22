use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// fontsHelp is `vsdx help fonts`: the fonts the binary embeds for
/// render --renderer svg, their licences, and the licence texts
/// themselves (from the embedded OFL.txt and LICENSE-DejaVu.txt), so
/// the notices travel with the binary when it is copied on its own.
pub(crate) fn fonts_help() -> String {
    todo!()
}
