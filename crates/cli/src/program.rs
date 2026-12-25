use crate::*;
use gostd::fmt::q;
use std::io::Write;
use std::rc::Rc;

/// The executable's name. It is spelled here and nowhere else: every text
/// that shows a command builds it with spell.
pub const PROGRAM_NAME: &str = "documentdriver";

/// The program is one of the separate ones, which hold one format and are
/// named after it (docx, pptx, xlsx, vsdx).
const SINGLE: bool = cfg!(feature = "single");

/// Returns the command line of format for rest ("help ops"), as every help
/// text, hint and message shows it: always the named form, `documentdriver
/// docx help ops`, which is valid however the caller started. format is ""
/// for the program's own commands (rest "help"). In the program of one
/// format it is `docx help ops`.
pub fn spell(format: &str, rest: &str) -> String {
    if SINGLE {
        return format!("{format} {rest}");
    }
    if format.is_empty() {
        return format!("{PROGRAM_NAME} {rest}");
    }
    format!("{PROGRAM_NAME} {format} {rest}")
}

/// The one executable: the formats it carries and how the format of a
/// document is recognised when the command line does not name it. Its own
/// file name is not an input.
#[derive(Clone)]
pub struct Program {
    /// The formats' applications, in help order. They share one version.
    pub apps: Vec<App>,
    /// Returns the format (an App's tool) the document at path states it
    /// has, or an error write_errors reports: it never guesses.
    pub recognise: Rc<dyn Fn(&str) -> gostd::Result<String>>,
}

/// A hint to run a command.
fn run_hint(command: &str) -> String {
    format!("run `{command}`")
}

impl Program {
    /// Returns the application of the named format, or None.
    fn app(&self, format: &str) -> Option<&App> {
        let named = |a: &&App| a.tool == format || !a.alias.is_empty() && a.alias == format;
        self.apps.iter().find(named)
    }

    /// Returns the formats, in help order, whose application ok accepts.
    fn having(&self, ok: impl Fn(&App) -> bool) -> Vec<&str> {
        self.apps
            .iter()
            .filter(|a| ok(a))
            .map(|a| a.tool.as_str())
            .collect()
    }

    /// The executable: the first argument is a format's name, and the rest
    /// is that format's command line; or it is a command, whose format is
    /// recognised from the document that must follow it; or it is help or
    /// --version. Anything else is a usage error, before any file is
    /// opened. It returns the exit code; a failure leaves stdout empty and
    /// one errors object on stderr, which holds the format once one is
    /// established.
    pub fn run(&self, args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i64 {
        let (shown, args) = match take_shown(args) {
            Ok(taken) => taken,
            Err(e) => return write_errors(stderr, "", &e.into()),
        };
        if SINGLE && let [a] = self.apps.as_slice() {
            // The format's name may lead, as in the program of all formats.
            let named = args.first().and_then(|name| self.app(name)).is_some();
            return self.named(a, &args[usize::from(named)..], shown, stdout, stderr);
        }
        let mut usage = |hint: String, message: String| {
            write_errors(
                stderr,
                "",
                &Error::new(CODE_USAGE, "", message).with_hint(hint).into(),
            )
        };
        let help = run_hint(&spell("", "help"));
        let Some(name) = args.first() else {
            return usage(help, "no command".to_string());
        };
        if let Some(a) = self.app(name) {
            return self.named(a, &args[1..], shown, stdout, stderr);
        }
        match name.as_str() {
            "-h" | "--help" => return write_text(stdout, stderr, "", &self.overview()),
            "--version" => return self.version(stdout, stderr),
            "help" => return self.help(&args[1..], shown, stdout, stderr),
            _ => {}
        }
        let formats = self.having(|a| a.command(name).is_some());
        let Some(command) = self.apps.iter().rev().find_map(|a| a.command(name)) else {
            let mut names: Vec<&str> = self.apps.iter().flat_map(|a| a.command_names()).collect();
            names.sort_unstable();
            names.dedup();
            let found = near(name, &names).into_iter().filter_map(|n| {
                let having = self.having(|a| a.command(n).is_some()).join("|");
                let c = self.apps.iter().find_map(|a| a.command(n))?;
                let mut s = Suggestion::command(c, &having);
                s.usage = spell(&having, n);
                Some(s)
            });
            let e = err!(CODE_USAGE, "", "unknown command {}", q(name))
                .with_hint(help)
                .with_suggestions(found.collect());
            let how = Suggesting { app: None, shown };
            return write_suggesting(stderr, "", &e.into(), &how);
        };
        if command.no_document {
            return usage(
                run_hint(&spell(formats[0], &format!("help {name}"))),
                format!(
                    "{name} needs a format: `{}`",
                    spell(&formats.join("|"), name)
                ),
            );
        }
        if args.len() == 1 || args[1].starts_with('-') {
            return usage(
                help,
                format!(
                    "{name} has no format and no file to take it from: name the format, or put the file first"
                ),
            );
        }
        let format = match (self.recognise)(&args[1]) {
            Ok(f) => f,
            Err(e) => return write_errors(stderr, "", &e),
        };
        match self.app(&format) {
            Some(a) => self.named(a, args, shown, stdout, stderr),
            None => {
                let e = err!(
                    CODE_USAGE,
                    "",
                    "the document is {format}, which this program was built without; it has {}",
                    self.having(|_| true).join(", ")
                );
                write_errors(stderr, "", &e.into())
            }
        }
    }

    /// Runs a format's command line. The version is the program's,
    /// whichever format is named.
    fn named(
        &self,
        a: &App,
        args: &[String],
        shown: usize,
        stdout: &mut dyn Write,
        stderr: &mut dyn Write,
    ) -> i64 {
        if args.first().is_some_and(|a| a == "--version") {
            return self.version(stdout, stderr);
        }
        a.run_suggesting(args, shown, stdout, stderr)
    }

    /// Writes the --version object.
    fn version(&self, stdout: &mut dyn Write, stderr: &mut dyn Write) -> i64 {
        #[derive(crate::ToJson)]
        struct Version<'a> {
            #[tag(json = "tool")]
            tool: &'a str,
            #[tag(json = "version")]
            version: &'a str,
            #[tag(json = "formats")]
            formats: Vec<&'a str>,
        }
        let mut formats = self.having(|_| true);
        formats.sort_unstable();
        let version = self.apps.first().map_or("", |a| a.version.as_str());
        match marshal(&Version {
            tool: match self.apps.first() {
                Some(a) if SINGLE => &a.tool,
                _ => PROGRAM_NAME,
            },
            version,
            formats,
        }) {
            Ok(b) => write_text(
                stdout,
                stderr,
                "",
                &format!("{}\n", String::from_utf8_lossy(&b)),
            ),
            Err(e) => write_errors(stderr, "", &e),
        }
    }

    /// Answers `help [<format> [<topic>...]]`. Topics with no format are a
    /// usage error that names the formats having them all: there is no
    /// merged help.
    fn help(
        &self,
        args: &[String],
        shown: usize,
        stdout: &mut dyn Write,
        stderr: &mut dyn Write,
    ) -> i64 {
        let Some(topic) = args.first() else {
            return write_text(stdout, stderr, "", &self.overview());
        };
        if let Some(a) = self.app(topic) {
            let args: Vec<String> = std::iter::once("help".to_string())
                .chain(args[1..].iter().cloned())
                .collect();
            return a.run_suggesting(&args, shown, stdout, stderr);
        }
        let having = |topics: &[String]| self.having(|a| a.help_on(topics).is_ok());
        let formats = having(args);
        let topic = args.join(" ");
        let e = match formats.first() {
            None => {
                let nowhere = args
                    .iter()
                    .find(|t| having(std::slice::from_ref(t)).is_empty());
                let message = match nowhere {
                    Some(t) => format!("no help for {}", q(t)),
                    None => format!("no format has help on all of {topic}"),
                };
                Error::new(CODE_USAGE, "", message).with_hint(run_hint(&spell("", "help")))
            }
            Some(f) => err!(
                CODE_USAGE,
                "",
                "help {topic} needs a format; formats that have {}: {}",
                if args.len() == 1 { "it" } else { "them" },
                formats.join(", ")
            )
            .with_hint(run_hint(&spell(f, &format!("help {topic}")))),
        };
        write_errors(stderr, "", &e.into())
    }

    /// The program's own help: the formats, the commands each has, the two
    /// forms of a command line, and the recognition rule.
    fn overview(&self) -> String {
        let mut b = format!(
            "{PROGRAM_NAME} reads, edits and creates Word, PowerPoint, Excel and Visio
documents. It leaves everything it did not target untouched.

usage: {}

formats and their commands:
",
            spell("", "[<format>] <command> [arguments]")
        );
        for a in &self.apps {
            let names: Vec<&str> = a
                .commands
                .iter()
                .filter(|c| !c.hidden)
                .map(|c| c.name.as_str())
                .collect();
            b += &format!("  {}  {}\n", a.tool, names.join(" "));
        }
        let creators = self.having(|a| a.command("create").is_some());
        let others = self.having(|a| a.command("create").is_none());
        let from_existing = if others.is_empty() {
            String::new()
        } else {
            format!(
                "\nThere is no create for {}: start from an existing document and write the\nresult to another file with -o.",
                others.join(", ")
            )
        };
        b += &format!(
            "
Name the format:       {}
or put the file first: {}
Without a name, the format is the one the package itself states: the content
type of its main part. The file's name is not looked at and nothing is
guessed: a file that states no known format is refused. A format that is
named is never overridden. Every result and errors object says in format
which one was used. create has no document to look at, so it always names the
format ({}).{from_existing}

{} prints a format's help, or that of the commands,
topics and operations named. {} prints the version and the formats.
A command prints one JSON result on stdout; on failure one
errors object on stderr and exit 1 (2 for a wrong command line).
",
            spell("docx", "read in.docx"),
            spell("", "read in.docx"),
            creators.join(", "),
            spell("", "help <format> [<command>|<topic>|<op>]..."),
            spell("", "--version")
        );
        b
    }
}
