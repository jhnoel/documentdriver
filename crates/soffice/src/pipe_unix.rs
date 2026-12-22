use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// installFlag is the soffice argument prefix that names the run's user
/// profile; LibreOffice's IPC pipe is named from its value.
pub(crate) const INSTALL_FLAG: &str = "-env:UserInstallation=";

/// pipeDirs are where LibreOffice's osl layer makes its pipe sockets: /tmp,
/// else /var/tmp (osl/unx/pipe.cxx, PIPEDEFAULTPATH and PIPEALTERNATEPATH).
pub(crate) static PIPE_DIRS: &'static [&'static str] = &["/tmp", "/var/tmp"];

/// pipeName returns the name of the single-instance IPC pipe LibreOffice
/// makes for the user installation URL install: OSL_PIPE_<uid>_ then
/// SingleOfficeIPC_ and the MD5 of the URL's UTF-16LE code units, each
/// byte in hex without a leading zero (desktop/source/app/officeipcthread.cxx,
/// CreateMD5FromString). TestPipeName pins it to a name LibreOffice made.
pub(crate) fn pipe_name(install: &str) -> String {
    todo!()
}

/// pipePaths returns the paths the pipe of install may have: for the URL
/// as given and, for a file URL, with its directories' symbolic links
/// resolved (LibreOffice names the pipe after the resolved path: on macOS
/// a profile in the per-user temporary directory, under the /var symbolic
/// link, gets the pipe of its path under /private), each
/// in every directory of pipeDirs.
pub(crate) fn pipe_paths(install: &str) -> Vec<String> {
    todo!()
}

/// resolvedURL returns the file URL install with the symbolic links of its
/// longest existing ancestor resolved, or "" when install is not a file
/// URL or cannot be resolved.
pub(crate) fn resolved_url(install: &str) -> String {
    todo!()
}

/// runPipes returns the pipe paths of the run with args: none when args
/// name no user installation or one whose value LibreOffice would expand
/// first (a $ variable). A path where a live LibreOffice already listens
/// belongs to another process with the same profile and is left out, so
/// the run never removes it; a stale one is removed now.
pub(crate) fn run_pipes(args: &[String]) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}

/// live reports whether path is a socket that accepts a connection.
pub(crate) fn live(path: &str) -> bool {
    todo!()
}

/// removeStale removes path when it is a socket no process listens on.
/// Anything else at path (a file, a directory, a live socket) is left
/// alone.
pub(crate) fn remove_stale(path: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
