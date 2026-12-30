use crate::*;
use gostd::fmt::q;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::rc::Rc;

/// Runs a parsed command. It writes the result to stdout and returns an
/// error (an Error, Errors, or one write_errors classifies) when it fails,
/// having written nothing to stdout.
pub type Handler = Rc<dyn Fn(&Parsed, &mut dyn Write) -> gostd::Result<()>>;

/// A hidden debug command: the arguments, stdout and stderr; the exit code.
pub type DebugCommand = Rc<dyn Fn(&[String], &mut dyn Write, &mut dyn Write) -> i64>;

/// One format of the program: its commands, help topics and version.
#[derive(Clone, Default)]
pub struct App {
    /// The format's name ("docx").
    pub tool: String,
    /// The name of the program its documents are made with ("word"), taken
    /// for tool on a command line and shown nowhere.
    pub alias: &'static str,
    /// What to use in place of a command the format has not, by the name of
    /// that command: the hint of its error.
    pub instead: Vec<(&'static str, String)>,
    /// The program's release.
    pub version: String,
    /// One line about the tool.
    pub summary: String,
    /// How to work with a document of the format, below the commands.
    pub guide: Guide,
    /// The commands, in help order.
    pub commands: Vec<Command>,
    /// Each command's handler.
    pub handlers: BTreeMap<String, Handler>,
    /// The extra `help <topic>` texts (ops, html, hazards), by name.
    pub topics: BTreeMap<String, Rc<dyn Fn() -> String>>,
    /// When set, answers names topics does not have (one operation's
    /// reference).
    pub topic: Option<Rc<dyn Fn(&str) -> Option<String>>>,
    /// When set, returns the names of the operations, for the hint when a
    /// topic is none of them.
    pub ops: Option<fn() -> Vec<&'static str>>,
    /// When set, returns the reference of the operations, for the hint when
    /// a topic is a field of some.
    pub op_docs: Option<fn() -> Vec<OpDoc>>,
    /// When set, returns the fields of the format's plans besides those
    /// every plan has.
    pub settings: Option<fn() -> Vec<FieldDoc>>,
    /// The other names that the format's plans and command lines take.
    pub aliases: &'static [Alias],
    /// The operations it does not have that people look for.
    pub no_ops: &'static [NoOp],
    /// When set, runs the hidden debug command, whose output is outside the
    /// contract.
    pub debug: Option<DebugCommand>,
}

impl App {
    /// Returns the named command, or None when the app has none.
    pub(crate) fn command(&self, name: &str) -> Option<&Command> {
        let names = self.commands.iter().map(|c| c.name.as_str());
        let name = standard(self.aliases, Of::Command, ("", ""), name, names)?;
        self.commands.iter().find(|c| c.name == name)
    }

    /// The names of the commands that help lists.
    pub(crate) fn command_names(&self) -> Vec<&str> {
        let listed = self.commands.iter().filter(|c| !c.hidden);
        listed.map(|c| c.name.as_str()).collect()
    }

    /// The names of the help topics besides commands and operations, sorted.
    pub fn topic_names(&self) -> Vec<&str> {
        let own = self.topics.keys().map(String::as_str);
        let names: BTreeSet<&str> = own.chain(TOPICS).collect();
        names.into_iter().collect()
    }

    /// The page of a topic of [`App::topic_names`]: the text every format
    /// has, then the format's own.
    pub fn page(&self, topic: &str) -> Option<String> {
        let own = self.topics.get(topic).map(|f| f());
        match (shared(self, topic), own) {
            (Some(shared), Some(own)) => Some(format!("{shared}\n{own}")),
            (shared, own) => shared.or(own),
        }
    }

    /// The top-level help.
    pub fn usage(&self) -> String {
        let mut b = format!(
            "{}\n\nusage: {}\n\ncommands:\n",
            self.summary,
            spell(&self.tool, "<command> [arguments]")
        );
        for c in self.commands.iter().filter(|c| !c.hidden) {
            b += &format!("  {:<8} {}\n", c.name, c.summary);
        }
        let topics = self.topic_names();
        b += &format!(
            "  {:<8} help [<command>{}]...\n",
            "help",
            prefixed_bar(&topics)
        );
        let ops = match self.guide.common {
            [] => Vec::new(),
            _ => self.op_docs.map_or_else(Vec::new, |f| f()),
        };
        b += &self.guide.text(&self.tool, &ops);
        b += &format!(
            "\n{} prints the tool, its release and the formats.\nA command prints one JSON result on stdout; on failure one errors object\non stderr and exit 1 (2 for a wrong command line).\n",
            spell(&self.tool, "--version")
        );
        b
    }

    /// Answers `help [topic]`.
    pub(crate) fn help(&self, topic: &str) -> Result<String, Error> {
        if topic.is_empty() {
            return Ok(self.usage());
        }
        if let Some(c) = self.command(topic) {
            return Ok(c.help_text(&self.tool));
        }
        if let Some(text) = self.page(topic) {
            return Ok(text);
        }
        let named = |op: &str| self.topic.as_ref().and_then(|f| f(op));
        if let Some(text) = named(topic).or_else(|| named(&standard_op(self.aliases, topic))) {
            return Ok(text);
        }
        Err(self.no_help(topic))
    }

    /// The error for a help topic there is none of: the operations that
    /// have it as a field, unless it is what some are named by (footer.set),
    /// else the near operations, else the near commands
    /// and topics, else the operations with a field near to it.
    fn no_help(&self, topic: &str) -> Error {
        let e = err!(CODE_USAGE, "", "no help for {}", q(topic));
        if let Some(e) = answer_no_op(&e, self.no_ops, topic) {
            return e;
        }
        let docs = self.op_docs.map_or_else(Vec::new, |f| f());
        let names = self.ops.map_or_else(Vec::new, |f| f());
        let noun = |n: &&str| n.split_once('.').is_some_and(|(noun, _)| noun == topic);
        if !names.iter().any(noun)
            && let Some(e) = field_hint(&e, &self.tool, topic, &docs)
        {
            return e;
        }
        let ops = near(topic, &names);
        if !ops.is_empty() {
            return e
                .with_hint(list_hint(&self.tool))
                .with_suggestions(named(&ops));
        }
        let mut names = self.command_names();
        names.extend(self.topic_names());
        let found: Vec<Suggestion> = near(topic, &names)
            .into_iter()
            .map(|n| match self.command(n) {
                Some(c) => Suggestion::command(c, &self.tool),
                None => Suggestion::topic(n, &self.tool, &self.page(n).unwrap_or_default()),
            })
            .collect();
        let field = near_field(topic, &docs).filter(|_| found.is_empty());
        field
            .and_then(|name| field_hint(&e, &self.tool, name, &docs))
            .unwrap_or_else(|| {
                e.with_hint(format!("run `{}`", spell(&self.tool, "help")))
                    .with_suggestions(found)
            })
    }

    /// Answers `help` with topics: their pages in order with an empty line
    /// between two, or an error for each one there is none of.
    pub(crate) fn help_on(&self, topics: &[String]) -> Result<String, Errors> {
        let (mut pages, mut missing) = (Vec::new(), Vec::new());
        for topic in topics {
            match self.help(topic) {
                Ok(page) => pages.push(page),
                Err(e) => missing.push(e),
            }
        }
        if missing.is_empty() {
            return Ok(pages.join("\n"));
        }
        Err(missing.into())
    }

    /// Runs a format's command line: it parses it, runs the command and
    /// returns the exit code. On failure stderr holds one errors object,
    /// which names the format, and stdout is empty.
    pub fn run(&self, args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i64 {
        let how = Suggesting::default();
        self.run_suggesting(args, how.shown, stdout, stderr)
    }

    /// `run` whose errors have at most so many suggestions.
    pub(crate) fn run_suggesting(
        &self,
        args: &[String],
        shown: usize,
        stdout: &mut dyn Write,
        stderr: &mut dyn Write,
    ) -> i64 {
        let app = Some(self);
        match self.answer(args) {
            Ok(Answer::Text(s)) => write_text(stdout, stderr, &self.tool, &s),
            Ok(Answer::Result(b)) => match stdout.write_all(&b) {
                Ok(()) => EXIT_OK,
                Err(e) => {
                    let e = err!(
                        CODE_IO,
                        "",
                        "write the result: {}",
                        gostd::errors::io_text(&e)
                    );
                    write_errors(stderr, &self.tool, &e.into())
                }
            },
            Ok(Answer::Debug(f)) => f(&args[1..], stdout, stderr),
            Err(e) => write_suggesting(stderr, &self.tool, &e, &Suggesting { app, shown }),
        }
    }

    /// What `run` writes to stdout, or the failure.
    fn answer(&self, args: &[String]) -> gostd::Result<Answer> {
        let hint = format!("run `{}`", spell(&self.tool, "help"));
        let Some(first) = args.first() else {
            return Err(err!(CODE_USAGE, "", "no command").with_hint(hint).into());
        };
        match first.as_str() {
            "-h" | "--help" => return Ok(Answer::Text(self.help("")?)),
            "help" => {
                if args.len() == 1 {
                    return Ok(Answer::Text(self.help("")?));
                }
                return Ok(Answer::Text(self.help_on(&args[1..])?));
            }
            "debug" => {
                if let Some(f) = &self.debug {
                    return Ok(Answer::Debug(f.clone()));
                }
            }
            _ => {}
        }
        let Some(c) = self.command(first) else {
            let use_ = self.instead.iter().find(|(name, _)| name == first);
            let e = err!(CODE_USAGE, "", "{} has no command {first}", self.tool);
            return Err(match use_ {
                Some((_, text)) => e.with_hint(text.clone()),
                None => {
                    let near = near(first, &self.command_names());
                    let found = near.iter().filter_map(|n| self.command(n));
                    e.with_hint(hint).with_suggestions(
                        found.map(|c| Suggestion::command(c, &self.tool)).collect(),
                    )
                }
            }
            .into());
        };
        let p = c
            .parse_with(&self.tool, &args[1..], self.aliases)
            .map_err(|e| self.naming(c, &e.into()))?;
        if p.help {
            return Ok(Answer::Text(self.help(&c.name)?));
        }
        // The result is buffered so that a failure leaves stdout empty.
        let mut out = Vec::new();
        let Some(handler) = self.handlers.get(&c.name) else {
            return Err(err!(
                CODE_INTERNAL,
                "",
                "{} has no handler for {}",
                self.tool,
                c.name
            )
            .into());
        };
        handler(&p, &mut out).map_err(|e| self.naming(c, &e))?;
        Ok(Answer::Result(out))
    }

    /// Returns err with the command in front of the message of each entry
    /// about the command line (usage): "xlsx read: unknown flag --view".
    /// Which grammar applied is not plain from a command line that leaves
    /// the format out.
    fn naming(&self, c: &Command, err: &gostd::Error) -> gostd::Error {
        let mut es = as_errors(err);
        for e in es.iter_mut().filter(|e| e.code == CODE_USAGE) {
            e.message = format!("{} {}: {}", self.tool, c.name, e.message);
        }
        es.into()
    }
}

/// What a format's command line gives.
enum Answer {
    Text(String),
    Result(Vec<u8>),
    Debug(DebugCommand),
}

/// Formats names as a bar-separated help suffix, or empty when none.
fn prefixed_bar(names: &[&str]) -> String {
    if names.is_empty() {
        return String::new();
    }
    format!("|{}|<op>", names.join("|"))
}

/// Writes a text answer (help, --version) and returns the exit code; format
/// is the format it is about, or "".
pub(crate) fn write_text(
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    format: &str,
    s: &str,
) -> i64 {
    match stdout.write_all(s.as_bytes()) {
        Ok(()) => EXIT_OK,
        Err(e) => {
            let e = err!(
                CODE_IO,
                "",
                "write the help: {}",
                gostd::errors::io_text(&e)
            );
            write_errors(stderr, format, &e.into())
        }
    }
}
