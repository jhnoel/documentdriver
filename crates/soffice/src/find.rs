use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DefaultPaths are where LibreOffice's soffice is looked for when it is
/// not on PATH: Homebrew, the macOS application bundle, and the usual
/// Linux locations.
pub static DEFAULT_PATHS: &'static [&'static str] = &[
    "/opt/homebrew/bin/soffice",
    "/Applications/LibreOffice.app/Contents/MacOS/soffice",
    "/usr/bin/soffice",
    "/usr/local/bin/soffice",
];

/// Find returns the binary to run: env when it is set (the caller reads
/// the environment variable, such as DD_SOFFICE or PPTX_SOFFICE, and
/// passes its value), else name found on PATH, else the first of extra
/// that is a regular file, else "".
pub fn find(env: &str, name: &str, extra: &[&str]) -> String {
    todo!()
}
