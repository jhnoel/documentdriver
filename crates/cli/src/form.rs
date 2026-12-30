//! The flags that every format's read and find share: the form of the
//! output and the most entries it has.
use crate::*;
use gostd::fmt::q;
use std::io::Write;

/// The most entries printed when --limit does not say.
pub const DEFAULT_LIMIT: i64 = 10000;

/// Where a result stopped that --limit, or the most bytes a format prints,
/// cut: the last address printed or, where a scope names the rest, that
/// scope, in the form the command takes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Truncated {
    #[tag(json = "after,omitempty")]
    pub after: String,
    #[tag(json = "next,omitempty")]
    pub next: String,
}

impl Truncated {
    /// The cut after the last address printed.
    pub fn after(at: &str) -> Self {
        Self {
            after: at.into(),
            ..Self::default()
        }
    }

    /// The cut whose rest is the scope next.
    pub fn next(scope: &str) -> Self {
        Self {
            next: scope.into(),
            ..Self::default()
        }
    }
}

/// What cut a result, as its note says it.
pub const AT_LIMIT: &str = "at --limit";

/// The note of a search cut after n matches: by what is AT_LIMIT, or says
/// which other bound it was.
pub fn cut_note(n: usize, by: &str) -> String {
    format!("search stopped after {n} matches {by}")
}

/// The --format flag with the forms a command has, json first.
pub fn format_flag(forms: &[&str], help: &str) -> Flag {
    Flag {
        name: "format".into(),
        value: forms.join("|"),
        enum_: forms.iter().map(|f| f.to_string()).collect(),
        help: help.into(),
        ..Flag::default()
    }
}

/// The --format flag of find.
pub fn find_format_flag() -> Flag {
    format_flag(
        &["json", "text"],
        r"json (default), or text: a line per match, its at, a tab and its text (\\, \t, \n and \r escaped)",
    )
}

/// The --limit flag of a command that prints a list of what.
pub fn limit_flag(what: &str) -> Flag {
    Flag {
        name: "limit".into(),
        value: "n".into(),
        help: format!("at most n {what} (default {DEFAULT_LIMIT}; 0 is no limit)"),
        ..Flag::default()
    }
}

impl Parsed {
    /// The value of --limit, 0 for no limit. Anything but a whole number
    /// from 0 to 2^31-1 in digits is a wrong command line.
    pub fn limit(&self) -> Result<i64, Error> {
        self.whole("limit", DEFAULT_LIMIT)
    }

    /// The value of flag, a whole number as --limit's, default without it.
    pub fn whole(&self, flag: &str, default: i64) -> Result<i64, Error> {
        if !self.has(flag) {
            return Ok(default);
        }
        const MOST: i64 = i32::MAX as i64;
        let s = self.get(flag);
        let n = s.parse().ok().filter(|n| (0..=MOST).contains(n));
        n.filter(|_| s.bytes().all(|c| c.is_ascii_digit()))
            .ok_or_else(|| {
                err!(
                    CODE_USAGE,
                    &format!("--{flag}"),
                    "--{flag} is a whole number from 0 to {MOST}, not {}",
                    q(s)
                )
            })
    }

    /// Reports whether the output is lines of text, not JSON.
    pub fn is_text(&self) -> bool {
        self.get("format") == "text"
    }

    /// Writes find's matches as --format text prints them: a line each, its
    /// address, a tab and its text. A search that --limit cut ends with a
    /// line that has no tab and says so.
    pub fn write_matches<'a>(
        &self,
        w: &mut dyn Write,
        matches: impl IntoIterator<Item = (&'a str, &'a str)>,
        cut: Option<&Truncated>,
    ) -> gostd::Result<()> {
        let mut b = String::new();
        for (at, text) in matches {
            text_line(&mut b, at, text);
        }
        if let Some(Truncated { after: at, .. }) = cut {
            b += &format!("(more after {at}: --limit cut the search)\n");
        }
        self.write_text(w, &b)
    }

    /// Writes a result that is text.
    pub fn write_text(&self, w: &mut dyn Write, text: &str) -> gostd::Result<()> {
        w.write_all(text.as_bytes()).map_err(|e| {
            let why = gostd::errors::io_text(&e);
            err!(CODE_IO, "", "write the result: {why}").into()
        })
    }
}

/// Appends the line of a match to b, with the backslashes, tabs and line
/// ends of its text written as in a JSON string.
fn text_line(b: &mut String, at: &str, text: &str) {
    b.push_str(at);
    b.push('\t');
    for c in text.chars() {
        match c {
            '\\' => b.push_str(r"\\"),
            '\t' => b.push_str(r"\t"),
            '\n' => b.push_str(r"\n"),
            '\r' => b.push_str(r"\r"),
            c => b.push(c),
        }
    }
    b.push('\n');
}
