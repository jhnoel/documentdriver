//! Go's error values: shared, wrapped, compared by identity or type.
use std::any::Any;
use std::fmt;
use std::rc::Rc;

/// Result with a Go-style error.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// What a type implements to be a Go `error`.
pub trait ErrorValue: Any {
    /// The message (Go's `Error()`).
    fn message(&self) -> String;
    /// The errors it wraps (Go's `Unwrap`), in order.
    fn unwrap_errors(&self) -> Vec<Error> {
        Vec::new()
    }
    /// Go's optional `Is(target) bool` method.
    fn is_target(&self, _target: &Error) -> bool {
        false
    }
    /// The text for a person (cli.Explainer), if the type has one.
    fn explain(&self) -> Option<String> {
        None
    }
    /// The detail (cli.Detailer), if the type has one.
    fn explain_detail(&self) -> Option<String> {
        None
    }
}

/// A shared error value. Clones are the same error.
#[derive(Clone)]
pub struct Error(Rc<dyn ErrorValue>);

impl Error {
    /// Wraps a value.
    pub fn of<T: ErrorValue>(v: T) -> Error {
        Error(Rc::new(v))
    }
    /// The value.
    pub fn value(&self) -> &dyn ErrorValue {
        &*self.0
    }
    /// The value as a `T`, not looking through wraps (a Go type assertion).
    pub fn downcast_ref<T: ErrorValue>(&self) -> Option<&T> {
        (&*self.0 as &dyn Any).downcast_ref::<T>()
    }
    /// Reports whether two errors are the same value.
    pub fn same(&self, other: &Error) -> bool {
        std::ptr::addr_eq(Rc::as_ptr(&self.0), Rc::as_ptr(&other.0))
    }
    /// The first wrapped error (Go's `errors.Unwrap`).
    pub fn unwrap_one(&self) -> Option<Error> {
        self.0.unwrap_errors().into_iter().next()
    }
    /// Go's `errors.Is`.
    pub fn is(&self, target: &Error) -> bool {
        self.same(target)
            || self.0.is_target(target)
            || self.0.unwrap_errors().iter().any(|e| e.is(target))
    }
    /// Go's `errors.AsType`: the first `T` in the chain, applied to `f`.
    pub fn with_as<T: ErrorValue, R>(&self, f: impl FnOnce(&T) -> R) -> Option<R> {
        self.find::<T>().and_then(|e| e.downcast_ref::<T>().map(f))
    }
    /// The first error in the chain whose value is a `T`.
    pub fn find<T: ErrorValue>(&self) -> Option<Error> {
        if self.downcast_ref::<T>().is_some() {
            return Some(self.clone());
        }
        self.0.unwrap_errors().iter().find_map(|e| e.find::<T>())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.message())
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

struct Plain {
    msg: String,
    wraps: Vec<Error>,
}

impl ErrorValue for Plain {
    fn message(&self) -> String {
        self.msg.clone()
    }
    fn unwrap_errors(&self) -> Vec<Error> {
        self.wraps.clone()
    }
}

/// Go's `errors.New`.
pub fn new(msg: impl Into<String>) -> Error {
    Error::of(Plain {
        msg: msg.into(),
        wraps: Vec::new(),
    })
}

/// An error with message `msg` that wraps `wraps` (`fmt.Errorf` with `%w`).
pub fn wrapping(msg: impl Into<String>, wraps: Vec<Error>) -> Error {
    Error::of(Plain {
        msg: msg.into(),
        wraps,
    })
}

/// Go's `errors.Join` of the present errors.
pub fn join(errs: Vec<Error>) -> Option<Error> {
    if errs.is_empty() {
        return None;
    }
    let msg = errs
        .iter()
        .map(|e| e.to_string())
        .collect::<Vec<_>>()
        .join("\n");
    Some(wrapping(msg, errs))
}

/// `errorf!("fmt {}", x)` is `fmt.Errorf`; `errorf!(wrap e1, e2; "fmt {e1}")` also wraps.
#[macro_export]
macro_rules! errorf {
    (wrap $($e:expr),+; $($arg:tt)+) => {
        $crate::errors::wrapping(format!($($arg)+), vec![$($crate::Error::clone(&$e)),+])
    };
    ($($arg:tt)+) => { $crate::errors::new(format!($($arg)+)) };
}

/// `bail!(..)` returns `Err(errorf!(..).into())`.
#[macro_export]
macro_rules! bail {
    ($($arg:tt)+) => { return Err($crate::errorf!($($arg)+).into()) };
}

/// `sentinel!(pub fn err_x = "msg");` declares a sentinel error, one value per thread.
#[macro_export]
macro_rules! sentinel {
    ($(#[$m:meta])* $v:vis fn $name:ident = $msg:expr) => {
        $(#[$m])*
        $v fn $name() -> $crate::Error {
            thread_local!(static E: $crate::Error = $crate::errors::new($msg));
            E.with(|e| e.clone())
        }
    };
}

/// A failed file operation (Go's `*fs.PathError`).
pub struct PathError {
    /// The operation, e.g. "open".
    pub op: String,
    /// The path as given.
    pub path: String,
    /// The cause.
    pub err: std::io::Error,
}

impl ErrorValue for PathError {
    fn message(&self) -> String {
        format!("{} {}: {}", self.op, self.path, io_text(&self.err))
    }
}

/// An I/O error as Go words it ("no such file or directory"). Windows words
/// one in the user's language, and Go takes that as it is.
pub fn io_text(e: &std::io::Error) -> String {
    let s = e.to_string();
    let s = match s.find(" (os error") {
        Some(i) => &s[..i],
        None => &s,
    };
    if e.raw_os_error().is_some() && !cfg!(windows) {
        s[..1].to_ascii_lowercase() + &s[1..]
    } else {
        s.to_string()
    }
}

/// Wraps an I/O error of `op` on `path`.
pub fn path_error(op: &str, path: &str, err: std::io::Error) -> Error {
    Error::of(PathError {
        op: op.into(),
        path: path.into(),
        err,
    })
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        new(io_text(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_errors_are_worded_as_gos() {
        let e = std::io::Error::from_raw_os_error(2);
        #[cfg(unix)]
        assert_eq!(io_text(&e), "no such file or directory");
        #[cfg(windows)]
        assert_eq!(
            Some(&*io_text(&e)),
            e.to_string().split(" (os error").next()
        );
        assert_eq!(io_text(&std::io::Error::other("Own words")), "Own words");
    }
}
