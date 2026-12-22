use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// debugUsage returns the usage text of the hidden debug commands.
pub(crate) fn debug_usage() -> String {
    todo!()
}

/// runDebug dispatches a hidden debug command and returns its exit code.
pub(crate) fn run_debug(args: &[String], stdout: &mut dyn std::io::Write, stderr: &mut dyn std::io::Write) -> i64 {
    todo!()
}

/// debugRoundTrip reports XML parts whose reserialisation differs from their stored bytes.
pub(crate) fn debug_round_trip(args: &[String], stdout: &mut dyn std::io::Write, stderr: &mut dyn std::io::Write) -> i64 {
    todo!()
}

/// firstDiff returns the index of the first byte where two slices differ.
pub(crate) fn first_diff(a: &[u8], b: &[u8]) -> i64 {
    todo!()
}

/// debugSetAttr sets one attribute on every element a selector matches in a deck.
pub(crate) fn debug_set_attr(args: &[String], stdout: &mut dyn std::io::Write, stderr: &mut dyn std::io::Write) -> i64 {
    todo!()
}
