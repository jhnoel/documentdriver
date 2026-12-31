use crate::*;
use gostd::fmt::q;
use std::collections::BTreeMap;

/// One named argument of a command.
#[derive(Clone, Default, Debug)]
pub struct Flag {
    /// The long name without "--".
    pub name: String,
    /// Names the flag's value in help ("slideN"); "" for a boolean flag,
    /// which takes none.
    pub value: String,
    /// The allowed values, when they are enumerated (else empty).
    pub enum_: Vec<String>,
    /// The hint for a value that is none of them; "" is where the command's
    /// help is.
    pub hint: String,
    /// One line for the help text.
    pub help: String,
    /// A hidden flag is not listed.
    pub hidden: bool,
    /// Shows the flag without brackets on the usage line; the command's
    /// handler still checks it (usage, path the flag).
    pub required: bool,
}

/// One command's grammar and help.
#[derive(Clone, Default, Debug)]
pub struct Command {
    pub name: String,
    /// The positional arguments; all are required.
    pub args: Vec<String>,
    /// Positional arguments after args that may be left out (xlsx create's
    /// plan).
    pub optional: Vec<String>,
    /// The hint when an argument after the first is missing; "" is where
    /// the command's help is.
    pub arg_hint: String,
    /// The argument after those that says which part of the document is
    /// meant, None for a command without one.
    pub place: Option<Place>,
    /// The command's own flags. Every command also takes --help; commands
    /// that print JSON or XML take --pretty (json, xml).
    pub flags: Vec<Flag>,
    /// Marks a command whose result is JSON.
    pub json: bool,
    /// Marks a command whose result is XML, written with Parsed::xml, be
    /// it for some arguments only.
    pub xml: bool,
    /// One line.
    pub summary: String,
    /// The text after the usage line.
    pub help: String,
    /// The keys of its JSON result, one entry for each form it has.
    pub results: &'static [ResultForm],
    /// Hidden commands run but are not listed.
    pub hidden: bool,
    /// Marks a command whose first argument is not a document of the format
    /// (create's plan or HTML), so its format must be named.
    pub no_document: bool,
}

/// An argument that is short for a flag: xlsx read's Budget for
/// --sheet Budget.
#[derive(Clone, Debug)]
pub struct Place {
    /// Names the argument in help ("sheet|range").
    pub name: &'static str,
    /// The flags it can stand for.
    pub flags: &'static [&'static str],
    /// Returns the one of flags that an argument stands for.
    pub flag: fn(&str) -> &'static str,
}

/// What a command line held.
#[derive(Clone, Default, Debug)]
pub struct Parsed {
    /// The positional arguments.
    pub args: Vec<String>,
    pub(crate) values: BTreeMap<String, String>,
    /// Set when --help was given; nothing else was checked.
    pub help: bool,
    /// The format the command runs as: its result's format key.
    pub(crate) format: String,
}

impl Parsed {
    /// Reports whether the flag was given.
    pub fn has(&self, name: &str) -> bool {
        self.values.contains_key(name)
    }

    /// Returns the XML of a result as --pretty asks: indented, or with its
    /// very bytes. XML in another encoding than UTF-8 keeps them too.
    pub fn xml(&self, b: Vec<u8>) -> Vec<u8> {
        match std::str::from_utf8(&b) {
            Ok(s) if self.has("pretty") => ooxml_xmlscan::indent(s).into_bytes(),
            _ => b,
        }
    }

    /// Returns the flag's value, "" when it was not given.
    pub fn get(&self, name: &str) -> &str {
        self.values.get(name).map_or("", String::as_str)
    }
}

impl Parsed {
    /// The file that create writes, what it is; it may be left out of a dry
    /// run only. create takes one input, named by its arguments: a plan,
    /// --html where the format takes_html, or --empty. It never looks at stdin to
    /// find out, so what it does depends on its arguments alone.
    pub fn created(&self, what: &str, takes_html: bool) -> Result<&str, Error> {
        let out = self.get("out");
        if out.is_empty() && !self.has("dry-run") {
            return Err(err!(
                CODE_USAGE,
                "-o",
                "create needs -o, the {what} to write"
            ));
        }
        let inputs = [
            (!self.args.is_empty(), "", "a plan"),
            (self.has("html"), "--html", "--html"),
            (self.has("empty"), "--empty", "--empty"),
        ];
        let given: Vec<_> = inputs.iter().filter(|(given, ..)| *given).collect();
        let html = if takes_html {
            ", --html <doc.html|->"
        } else {
            ""
        };
        match given[..] {
            [_] => Ok(out),
            [] => Err(err!(
                CODE_USAGE,
                "",
                "missing input: <plan.json|->{html} or --empty"
            )
            .with_hint(format!(
                "stdin is read only where - names it; --empty makes a blank {what}"
            ))),
            [(_, _, one), .., (_, path, other)] => {
                let err = err!(
                    CODE_USAGE,
                    *path,
                    "{one} and {other} are two inputs: give one"
                );
                Err(if self.has("empty") {
                    err
                } else {
                    err.with_hint("create the document from the HTML, then apply the plan to it")
                })
            }
        }
    }
}

/// The shared -o/--out flag, for commands that write a file.
pub fn out_flag() -> Flag {
    Flag {
        name: "out".into(),
        value: "file".into(),
        help: "write to this file".into(),
        ..Flag::default()
    }
}

/// The flag of create for a new document with nothing applied to it.
pub fn empty_flag() -> Flag {
    Flag {
        name: "empty".into(),
        help: "make it blank: no plan is applied".into(),
        ..Flag::default()
    }
}

/// What the help of create says of its input, in a format without --html.
pub const CREATE_INPUT: &str = "Takes exactly one input: a plan, as a file or as - for stdin, or --empty for a blank document.";

/// out_flag for a command that always writes a file: the usage line shows
/// -o without brackets.
pub fn required_out_flag() -> Flag {
    Flag {
        required: true,
        ..out_flag()
    }
}

impl Command {
    /// Returns the named flag of the command, including pretty.
    fn flag(&self, name: &str) -> Option<Flag> {
        self.all_flags().into_iter().find(|f| f.name == name)
    }

    /// Returns the command's own flags, then pretty when it prints JSON or
    /// XML.
    fn all_flags(&self) -> Vec<Flag> {
        let mut flags = self.flags.clone();
        if self.json || self.xml {
            let what = if self.xml { "output" } else { "JSON" };
            flags.push(Flag {
                name: "pretty".into(),
                help: format!("indent the {what}"),
                ..Flag::default()
            });
        }
        flags
    }

    /// Builds a usage error for the command, hinting at its help.
    fn usage_err(&self, tool: &str, path: &str, message: String) -> Error {
        Error::new(CODE_USAGE, path, message).with_hint(format!(
            "run `{}`",
            spell(tool, &format!("help {}", self.name))
        ))
    }

    /// The error for a flag the command has not, with those near to it.
    fn unknown_flag(&self, tool: &str, flag: &str) -> Error {
        let shown = self.shown_flags();
        let names: Vec<&str> = shown.iter().map(|f| f.name.as_str()).collect();
        let near = near(flag, &names);
        let found = near.iter().filter_map(|n| self.flag(n));
        self.usage_err(tool, flag, format!("unknown flag {flag}"))
            .with_suggestions(found.map(|f| Suggestion::flag(&f)).collect())
    }

    /// Parses the arguments after the command name: --name value or
    /// --name=value anywhere, -o as --out, -h as --help, "--" ending flags,
    /// and "-" as a positional. Anything else is a usage error.
    pub fn parse(&self, tool: &str, args: &[String]) -> Result<Parsed, Error> {
        self.parse_with(tool, args, &[])
    }

    /// parse for a format with a table of aliases.
    pub(crate) fn parse_with(
        &self,
        tool: &str,
        args: &[String],
        aliases: &[Alias],
    ) -> Result<Parsed, Error> {
        let flags = self.all_flags();
        let mut p = Parsed {
            format: tool.to_string(),
            ..Parsed::default()
        };
        let mut only_args = false;
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if only_args || a == "-" || !a.starts_with('-') {
                p.args.push(a.clone());
                continue;
            }
            if a == "--" {
                only_args = true;
                continue;
            }
            if a == "-h" || a == "--help" {
                p.help = true;
                return Ok(p);
            }
            let (written, mut val) = match a.strip_prefix("--") {
                Some(rest) => match rest.split_once('=') {
                    Some((name, val)) => (name, Some(val.to_string())),
                    None => (rest, None),
                },
                None if a == "-o" => ("out", None),
                None => return Err(self.unknown_flag(tool, a)),
            };
            let (mut name, mut given) = (written, None);
            if let Some((flag, value)) =
                alias(aliases, Of::Flag, ("", &self.name), written).and_then(|s| s.split_once('='))
            {
                (name, given) = (flag, Some(value.to_string()));
            }
            let names = flags.iter().map(|f| f.name.as_str());
            let Some(f) = standard(aliases, Of::Flag, ("", &self.name), name, names)
                .and_then(|name| flags.iter().find(|f| f.name == name))
                .cloned()
            else {
                return Err(self.unknown_flag(tool, &format!("--{written}")));
            };
            let name = f.name.as_str();
            let at = format!("--{name}");
            let bad = |msg: String| Err(self.usage_err(tool, &at, msg));
            if given.is_some() {
                if val.is_some() {
                    return bad(format!("--{written} takes no value"));
                }
                val = given.take();
            }
            if p.has(&f.name) {
                return bad(format!("--{name} is given twice"));
            }
            if f.value.is_empty() {
                if val.is_some() {
                    return bad(format!("--{name} takes no value"));
                }
                p.values.insert(f.name.clone(), "true".to_string());
                continue;
            }
            let Some(val) = val.or_else(|| it.next().cloned()) else {
                return bad(format!("--{name} needs a value ({})", f.value));
            };
            let values = f.enum_.iter().map(String::as_str);
            let val = standard(aliases, Of::Value, ("", &at), &val, values)
                .map_or(val.clone(), Into::into);
            if !f.enum_.is_empty() && !f.enum_.contains(&val) {
                let known = f.enum_.join(" or ");
                let message = format!("--{name} is {known}, not {}", q(&val));
                let err = self.usage_err(tool, &format!("--{name}"), message);
                return Err(match f.hint.as_str() {
                    "" => err,
                    hint => err.with_hint(hint),
                });
            }
            p.values.insert(f.name.clone(), val);
        }
        if p.is_text() && p.has("pretty") {
            let message = "--pretty does not go with --format text: its output is not JSON";
            return Err(self.usage_err(tool, "--pretty", message.into()));
        }
        if p.is_text() && p.has("pretty") {
            let message = "--pretty does not go with --format text: its output is not JSON";
            return Err(self.usage_err(tool, "--pretty", message.into()));
        }
        let n = self.args.len() + self.optional.len();
        if let Some(place) = self.place.as_ref().filter(|_| p.args.len() > n) {
            let arg = p.args.remove(n);
            let name = (place.flag)(&arg);
            if p.has(name) {
                return Err(self.usage_err(
                    tool,
                    &format!("--{name}"),
                    format!(
                        "--{name} is given twice: the argument {} is short for it",
                        q(&arg)
                    ),
                ));
            }
            p.values.insert(name.to_string(), arg);
        }
        if p.args.len() < self.args.len() {
            let message = format!("missing argument <{}>", self.args[p.args.len()]);
            let mut err = self.usage_err(tool, "", message);
            if !p.args.is_empty() && !self.arg_hint.is_empty() {
                err = err.with_hint(self.arg_hint.clone());
            }
            return Err(err);
        }
        if let Some(extra) = p.args.get(n) {
            if extra == "-" && n > 0 {
                let message = format!(
                    "unexpected argument \"-\": {} is the input already, leave the \"-\" out",
                    q(&p.args[n - 1])
                );
                let err = self.usage_err(tool, "", message);
                let last = self.args.iter().chain(&self.optional).next_back();
                return Err(match last.and_then(|a| a.strip_suffix("|-")) {
                    Some(name) => {
                        let what = if name.ends_with(".html") {
                            "HTML"
                        } else {
                            "plan"
                        };
                        err.with_hint(format!("give the {what} as a file or as -, not both"))
                    }
                    None => err,
                });
            }
            return Err(self.usage_err(tool, "", format!("unexpected argument {}", q(extra))));
        }
        Ok(p)
    }

    /// The flags that help shows.
    fn shown_flags(&self) -> Vec<Flag> {
        let mut flags = self.all_flags();
        flags.retain(|f| !f.hidden);
        flags
    }

    /// The command's usage line, for the format tool.
    pub fn usage(&self, tool: &str) -> String {
        let mut b = spell(tool, &self.name);
        for a in &self.args {
            b += &format!(" <{a}>");
        }
        for a in &self.optional {
            b += &format!(" [<{a}>]");
        }
        // The place of a required flag it stands for: the usage line shows
        // the two as alternatives.
        let needed = |f: &Flag| {
            (self.place.as_ref()).filter(|p| f.required && p.flags.contains(&f.name.as_str()))
        };
        if let Some(p) = &self.place
            && !self.flags.iter().any(|f| needed(f).is_some())
        {
            b += &format!(" [<{}>]", p.name);
        }
        for f in self.shown_flags() {
            b += &if let Some(p) = needed(&f) {
                format!(" (<{}> | {})", p.name, flag_spec(&f))
            } else if f.required {
                format!(" {}", flag_spec(&f))
            } else {
                format!(" [{}]", flag_spec(&f))
            };
        }
        b
    }

    /// The command's help: usage, the help body and the flags.
    pub fn help_text(&self, tool: &str) -> String {
        let mut b = format!("usage: {}\n", self.usage(tool));
        if !self.help.is_empty() {
            b += &format!("\n{}\n", gostd::strings::trim_space(&self.help));
        }
        let flags = self.shown_flags();
        let place = self.place.iter().map(|p| {
            format!(
                "  {:<28} after the file: short for --{}",
                format!("<{}>", p.name),
                p.flags.join(" or --")
            )
        });
        let lines = flags
            .iter()
            .filter(|f| !f.help.is_empty())
            .map(|f| format!("  {:<28} {}", flag_spec(f), f.help));
        let lines: Vec<String> = place.chain(lines).collect();
        if !lines.is_empty() {
            b += &format!("\nflags:\n{}\n", lines.join("\n"));
        }
        b + &results_help(self.results, &[])
    }
}

/// Formats one flag for the usage line.
pub(crate) fn flag_spec(f: &Flag) -> String {
    let name = if f.name == "out" {
        "-o".to_string()
    } else {
        format!("--{}", f.name)
    };
    if f.value.is_empty() {
        name
    } else if !f.enum_.is_empty() {
        format!("{name} {}", f.enum_.join("|"))
    } else {
        format!("{name} <{}>", f.value)
    }
}
