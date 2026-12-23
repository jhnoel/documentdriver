//! Standard output and standard error as Go's os package writes them:
//! unbuffered, so that a command sees every failure, and ending the program
//! when the reader has gone.
use std::fs::File;
use std::io::{self, ErrorKind, Write};

/// The exit code a shell reports for a program SIGPIPE ended (128 + 13).
const EXIT_BROKEN_PIPE: i32 = 141;

/// One of the two standard output streams.
pub(crate) struct Stream {
    to: Box<dyn Write>,
    name: &'static str,
}

/// A second handle on a standard stream, which writes with no buffer.
#[cfg(any(unix, target_os = "wasi"))]
fn unbuffered(s: impl std::os::fd::AsFd) -> io::Result<File> {
    s.as_fd().try_clone_to_owned().map(File::from)
}

/// A second handle on a standard stream, which writes with no buffer.
#[cfg(windows)]
fn unbuffered(s: impl std::os::windows::io::AsHandle) -> io::Result<File> {
    s.as_handle().try_clone_to_owned().map(File::from)
}

/// Returns standard output.
pub(crate) fn stdout() -> Stream {
    let to: Box<dyn Write> = match unbuffered(io::stdout()) {
        Ok(f) => Box::new(f),
        Err(_) => Box::new(io::stdout()),
    };
    Stream {
        to,
        name: "/dev/stdout",
    }
}

/// Returns standard error.
pub(crate) fn stderr() -> Stream {
    let to: Box<dyn Write> = match unbuffered(io::stderr()) {
        Ok(f) => Box::new(f),
        Err(_) => Box::new(io::stderr()),
    };
    Stream {
        to,
        name: "/dev/stderr",
    }
}

impl Stream {
    /// Returns the failure e of an operation on the stream, worded as Go
    /// words it. Go lets SIGPIPE end the program when the reader of a
    /// standard stream has gone; std ignores that signal for the whole
    /// process, so the program ends here, silently, with the exit code a
    /// shell gives that signal.
    fn failed(&self, e: io::Error) -> io::Error {
        match e.kind() {
            ErrorKind::BrokenPipe => std::process::exit(EXIT_BROKEN_PIPE),
            ErrorKind::Interrupted => e,
            kind => io::Error::new(
                kind,
                format!("write {}: {}", self.name, gostd::errors::io_text(&e)),
            ),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.to.write(b).map_err(|e| self.failed(e))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.to.flush().map_err(|e| self.failed(e))
    }
}
