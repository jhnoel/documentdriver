use crate::suggest::{Suggesting, Suggestion};
use gostd::ErrorValue;
use gostd::errors::PathError;
use gostd::json::{Encoder, ToJson};
use std::io::Write;
use std::ops::{Deref, DerefMut};

// The error codes of the contract (docs/contract.md, section 2).
pub const CODE_USAGE: &str = "usage";
pub const CODE_IO: &str = "io";
pub const CODE_INVALID_JSON: &str = "invalid_json";
pub const CODE_INVALID_PLAN: &str = "invalid_plan";
pub const CODE_INVALID_OPERATION: &str = "invalid_operation";
pub const CODE_INVALID_DOCUMENT: &str = "invalid_document";
pub const CODE_STALE_BASE: &str = "stale_base";
pub const CODE_NOT_FOUND: &str = "not_found";
pub const CODE_AMBIGUOUS: &str = "ambiguous";
pub const CODE_REFUSED_IN_MODE: &str = "refused_in_mode";
pub const CODE_UNREADABLE_TARGET: &str = "unreadable_target";
pub const CODE_OPERATION_FAILED: &str = "operation_failed";
pub const CODE_INVALID_OUTPUT: &str = "invalid_output";
pub const CODE_INTERNAL: &str = "internal";

// Exit codes.
pub const EXIT_OK: i64 = 0;
pub const EXIT_FAILED: i64 = 1;
pub const EXIT_USAGE: i64 = 2;

/// A range of the plan text: 1-based lines and columns, columns counted in
/// characters.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, crate::ToJson)]
pub struct Span {
    #[tag(json = "line")]
    pub line: i64,
    #[tag(json = "column")]
    pub column: i64,
    #[tag(json = "end_line")]
    pub end_line: i64,
    #[tag(json = "end_column")]
    pub end_column: i64,
}

/// One entry of the errors object.
#[derive(Clone, Default, Debug, crate::ToJson)]
pub struct Error {
    /// One of the CODE constants.
    #[tag(json = "code")]
    pub code: String,
    /// Names what is wrong: a plan path or a flag.
    #[tag(json = "path,omitempty")]
    pub path: String,
    /// One sentence for a reader.
    #[tag(json = "message")]
    pub message: String,
    /// The next step that usually fixes it.
    #[tag(json = "hint,omitempty")]
    pub hint: String,
    /// The names of what exists that may have been meant, the nearest first.
    #[tag(json = "suggestions,omitempty")]
    pub suggestions: Vec<Suggestion>,
    /// Where in the plan text.
    #[tag(json = "span,omitempty")]
    pub span: Option<Span>,
    /// The number of matches of an ambiguous selection.
    #[tag(json = "matches,omitempty")]
    pub matches: i64,
    /// What would be introduced, what is wrong with the target, or what was
    /// left out.
    #[tag(json = "detail,omitempty")]
    pub detail: String,
    /// The error this entry reports, for `is`; not printed.
    #[tag(json = "-")]
    pub cause: Option<gostd::Error>,
    /// The operation the entry is about, for what its suggestions say; not
    /// printed.
    #[tag(json = "-")]
    pub op: String,
    /// The hint says of the suggestions what they are; not printed.
    #[tag(json = "-")]
    pub told: bool,
}

impl Error {
    /// Returns an error; [`err!`] formats its message (cli.Errorf).
    pub fn new(code: &str, path: &str, message: impl Into<String>) -> Error {
        Error {
            code: code.into(),
            path: path.into(),
            message: message.into(),
            ..Error::default()
        }
    }

    /// Returns the error with its hint set.
    pub fn with_hint(mut self, hint: impl Into<String>) -> Error {
        self.hint = hint.into();
        self
    }

    /// Returns the error with its suggestions set.
    pub fn with_suggestions(mut self, suggestions: Vec<Suggestion>) -> Error {
        self.suggestions = suggestions;
        self
    }

    /// Returns the error with its detail set.
    pub fn with_detail(mut self, detail: impl Into<String>) -> Error {
        self.detail = detail.into();
        self
    }
}

/// `err!(CODE, path, "fmt {}", args)` is `cli.Errorf`: a [`Error`].
#[macro_export]
macro_rules! err {
    ($code:expr, $path:expr, $($arg:tt)+) => {
        $crate::Error::new($code, &$path, ::std::format!($($arg)+))
    };
}

/// The code, path and message.
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.path.is_empty() {
            return write!(f, "{}: {}", self.code, self.message);
        }
        write!(f, "{} {}: {}", self.code, self.path, self.message)
    }
}

impl ErrorValue for Error {
    fn message(&self) -> String {
        self.to_string()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        self.cause.iter().cloned().collect()
    }
}

impl From<Error> for gostd::Error {
    fn from(e: Error) -> gostd::Error {
        gostd::Error::of(e)
    }
}

/// The first entry `as_errors` reports, so that `?` in a function that
/// returns a `cli::Error` classifies any error.
impl From<gostd::Error> for Error {
    fn from(e: gostd::Error) -> Error {
        as_errors(&e).0.swap_remove(0)
    }
}

/// Several errors reported together (the document-independent checks of a
/// plan). It is a list: push, iterate and index it as one.
#[derive(Clone, Default, Debug)]
pub struct Errors(pub Vec<Error>);

impl Deref for Errors {
    type Target = Vec<Error>;
    fn deref(&self) -> &Vec<Error> {
        &self.0
    }
}
impl DerefMut for Errors {
    fn deref_mut(&mut self) -> &mut Vec<Error> {
        &mut self.0
    }
}
impl IntoIterator for Errors {
    type Item = Error;
    type IntoIter = std::vec::IntoIter<Error>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
impl<'a> IntoIterator for &'a Errors {
    type Item = &'a Error;
    type IntoIter = std::slice::Iter<'a, Error>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}
impl FromIterator<Error> for Errors {
    fn from_iter<I: IntoIterator<Item = Error>>(it: I) -> Errors {
        Errors(it.into_iter().collect())
    }
}
impl From<Vec<Error>> for Errors {
    fn from(es: Vec<Error>) -> Errors {
        Errors(es)
    }
}
impl From<Error> for Errors {
    fn from(e: Error) -> Errors {
        Errors(vec![e])
    }
}
/// `as_errors`, for `?`.
impl From<gostd::Error> for Errors {
    fn from(e: gostd::Error) -> Errors {
        as_errors(&e)
    }
}
impl From<Errors> for gostd::Error {
    fn from(es: Errors) -> gostd::Error {
        gostd::Error::of(es)
    }
}

/// The messages, joined.
impl std::fmt::Display for Errors {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, e) in self.iter().enumerate() {
            if i > 0 {
                f.write_str("; ")?;
            }
            write!(f, "{e}")?;
        }
        Ok(())
    }
}

impl ErrorValue for Errors {
    fn message(&self) -> String {
        self.to_string()
    }
    /// The entries, so that `is` and `find` see them.
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        self.iter().map(|e| e.clone().into()).collect()
    }
}

impl ToJson for Errors {
    fn to_json(&self, e: &mut Encoder) {
        self.0.to_json(e);
    }
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Turns any error into the entries to report. An error that is neither an
/// Error nor an Errors is a file error when the file system says so (its
/// message explain's, which names no temporary file) and an internal error
/// otherwise: callers classify what they know with err! or wrap.
pub fn as_errors(err: &gostd::Error) -> Errors {
    if let Some(es) = err.with_as::<Errors, _>(Errors::clone)
        && !es.is_empty()
    {
        return es;
    }
    if let Some(e) = err.with_as::<Error, _>(Error::clone) {
        return e.into();
    }
    if err.find::<PathError>().is_some() {
        return Error::new(CODE_IO, "", explain(err)).into();
    }
    Error::new(CODE_INTERNAL, "", err.to_string()).into()
}

/// Classifies err under code, keeping an error that already is one. The
/// message is explain's (an Explainer in err's chain) or else err's text.
pub fn wrap(code: &str, path: &str, err: gostd::Error) -> gostd::Error {
    if err.find::<Errors>().is_some() || err.find::<Error>().is_some() {
        return err;
    }
    Error {
        cause: Some(err.clone()),
        ..Error::new(code, path, explain(&err))
    }
    .into()
}

/// The first text `f` gives in err's chain.
fn in_chain(err: &gostd::Error, f: &dyn Fn(&dyn ErrorValue) -> Option<String>) -> Option<String> {
    f(err.value()).or_else(|| {
        err.value()
            .unwrap_errors()
            .iter()
            .find_map(|e| in_chain(e, f))
    })
}

/// Returns the detail of the first error in err's chain that has one
/// (Go's Detailer: `ErrorValue::explain_detail`), or "": for a caller that
/// turns err into a message of its own.
pub fn explain_detail(err: &gostd::Error) -> String {
    in_chain(err, &|e| e.explain_detail()).unwrap_or_default()
}

/// Returns an Error with code, path and message msg, whose detail is what
/// err says is wrong (explain).
pub fn because(code: &str, path: &str, msg: &str, err: &gostd::Error) -> Error {
    Error {
        detail: explain(err),
        cause: Some(err.clone()),
        ..Error::new(code, path, msg)
    }
}

/// Returns the explanation of the first error in err's chain that has one
/// (Go's `errors.AsType[Explainer]`: `ErrorValue::explain`).
pub fn explained(err: &gostd::Error) -> Option<String> {
    in_chain(err, &|e| e.explain())
}

/// Returns explained's text, or err's own when there is none.
pub fn explain(err: &gostd::Error) -> String {
    explained(err).unwrap_or_else(|| err.to_string())
}

impl Errors {
    /// The exit code for the entries: 2 when the command line is wrong, 1
    /// otherwise.
    pub fn exit_code(&self) -> i64 {
        if self.iter().all(|e| e.code == CODE_USAGE) {
            EXIT_USAGE
        } else {
            EXIT_FAILED
        }
    }
}

/// The errors object.
#[derive(crate::ToJson)]
struct ErrorsObject<'a> {
    #[tag(json = "format,omitempty")]
    format: &'a str,
    #[tag(json = "errors")]
    errors: &'a Errors,
}

/// Writes the errors object, the only thing a failed command puts on
/// stderr, and returns the exit code. format is the format the command ran
/// as, or "" when none was established: the object then has no format key.
pub fn write_errors(stderr: &mut dyn Write, format: &str, err: &gostd::Error) -> i64 {
    write_suggesting(stderr, format, err, &Suggesting::default())
}

/// [`write_errors`] with the suggestions that `how` asks for.
pub(crate) fn write_suggesting(
    stderr: &mut dyn Write,
    format: &str,
    err: &gostd::Error,
    how: &Suggesting<'_>,
) -> i64 {
    let mut es = as_errors(err);
    how.finish(&mut es);
    for e in es.iter_mut() {
        if e.detail.is_empty()
            && let Some(cause) = &e.cause
        {
            e.detail = explain_detail(cause);
        }
    }
    let mut b = marshal(&ErrorsObject {
        format,
        errors: &es,
    })
    .unwrap_or_else(|_| {
        br#"{"errors":[{"code":"internal","message":"cannot encode the errors"}]}"#.to_vec()
    });
    b.push(b'\n');
    // Nothing to do when stderr is gone.
    drop(stderr.write_all(&b));
    es.exit_code()
}

/// The JSON of v without HTML escaping, for results built from Rust values.
pub fn marshal<T: ToJson + ?Sized>(v: &T) -> gostd::Result<Vec<u8>> {
    gostd::json::marshal_with(v, false)
}
