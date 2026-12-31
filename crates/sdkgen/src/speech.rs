//! The SDKs' words for what the program's help says in those of its command
//! line: a method for a command, an option for a flag.
use crate::js::camel;
use crate::pytext::ident;
use crate::tables::Format;
use crate::*;
use cli::{Command, FieldDoc, Flag, OpDoc};
use gostd::fmt::q;
use std::rc::Rc;

/// The width paragraphs are filled to.
const WIDTH: usize = 78;

/// The language an SDK's text speaks.
#[derive(Clone, Copy, PartialEq)]
pub enum Lang {
    Js,
    Python,
}

/// What the SDKs say for the program's words, in the order of the file.
fn phrases() -> Result<Vec<(String, String)>> {
    let path = tree::root().join("packaging/sdk-phrases.txt");
    let src = std::fs::read_to_string(&path).map_err(|e| format!("the SDKs' phrases: {e}"))?;
    let mut out: Vec<(String, String)> = Vec::new();
    let mut open = false;
    for line in src.lines() {
        if let Some(from) = line.strip_prefix("- ").filter(|_| !open) {
            out.push((from.to_string(), String::new()));
            open = true;
        } else if let Some(to) = line.strip_prefix('+').filter(|_| open) {
            out.last_mut().unwrap().1 = to.trim().to_string();
            open = false;
        } else if !line.is_empty() && !line.starts_with('#') {
            return Err(format!("the SDKs' phrases: a line of no form: {line:?}"));
        }
    }
    Ok(out)
}

/// Returns the formats with the help of their commands, flags and operations
/// in the words of lang.
pub fn translate(lang: Lang, formats: &[Format]) -> Result<Vec<Format>> {
    let phrases = phrases()?;
    let shown = |c: &&Command| !c.hidden && c.name != "debug";
    let pages = |f: &Format| cli::TOPICS.map(|t| f.app.page(t).unwrap_or_default());
    let pages: Vec<String> = formats.iter().flat_map(pages).collect();
    for (from, _) in &phrases {
        let mut all = formats.iter().flat_map(|f| &f.app.commands);
        if !all.any(|c| {
            let keys = cli::results_help(c.results, &[]);
            shown(&c)
                && [&c.help, &c.summary, &keys]
                    .iter()
                    .any(|t| find(t, from, 0).is_some())
        }) && !pages.iter().any(|p| find(p, from, 0).is_some())
        {
            return Err(format!("the SDKs' phrases: no help says {from:?}"));
        }
    }
    let one = |f: &Format| -> Result<Format> {
        let words = Words { lang, format: f };
        let mut app = (*f.app).clone();
        for c in app.commands.iter_mut().filter(|c| shown(&&**c)) {
            let named = |e| format!("{} {}: {e}", f.name, c.name);
            let own = c.clone();
            let help = words.phrased(&own.help, &phrases);
            c.help = words.prose(&own, &help).map_err(named)?;
            // A method returns the document; it writes no file to name.
            let keys = cli::results_help(own.results, &["saved"]);
            if !keys.is_empty() {
                let keys = words.phrased(&keys, &phrases);
                let keys = words.line(Some(&own), &keys).map_err(named)?;
                c.help = format!("{}\n\n{}", c.help.trim_end(), keys.trim_end());
            }
            c.summary = words.phrased(&own.summary, &phrases);
            for flag in c.flags.iter_mut().filter(|f| !supplied(&f.name)) {
                flag.help = words.line(Some(&own), &flag.help).map_err(named)?;
            }
        }
        for (name, text) in &mut app.instead {
            *text = (words.line(None, text)).map_err(|e| format!("{} {name}: {e}", f.name))?;
        }
        let ops = f.ops.iter().map(|o| words.op(o)).collect::<Result<_>>()?;
        Ok(Format {
            name: f.name,
            app: Rc::new(app),
            ops,
            settings: f.settings.clone(),
        })
    };
    formats.iter().map(one).collect()
}

/// Returns the help of a command without the keys of its result, for a method
/// that returns text.
pub fn without_keys(help: &str) -> &str {
    let heads = ["\n\nresult:\n", "\n\nevery result:\n"];
    let at = heads.iter().filter_map(|h| help.find(h)).min();
    &help[..at.unwrap_or(help.len())]
}

/// Reports whether a flag is one a method supplies or that is a method.
fn supplied(flag: &str) -> bool {
    matches!(flag, "out" | "dry-run" | "empty" | "format")
}

/// Returns the command lines and flags in the format's help topics and in
/// that of its operations, each with the words of lang for it, longest first:
/// what the SDK replaces when it shows one.
pub fn pairs(lang: Lang, f: &Format) -> Result<Vec<(String, String)>> {
    let words = Words { lang, format: f };
    let (phrases, mut out) = (phrases()?, Vec::<(String, String)>::new());
    let ops = f.ops.iter().map(|o| o.name.as_str());
    let names = tables::topics(f).into_iter().chain(ops);
    for topic in names {
        let of_op = || f.app.topic.as_ref().and_then(|t| t(topic));
        let text = f.app.page(topic).or_else(of_op);
        let text = text.ok_or_else(|| format!("{}: no help for {topic}", f.name))?;
        // The schema of a plan is JSON, which stays as it is.
        if text.starts_with('{') {
            continue;
        }
        let mut found = Vec::new();
        let text = match cli::shared(&f.app, topic) {
            Some(shared) => {
                found = words.said(&shared, &phrases);
                words.phrased(&text, &phrases)
            }
            None => text,
        };
        let said = words.speak(None, &text, &mut found)?;
        check(&said).map_err(|e| format!("{} help {topic}: {e}", f.name))?;
        for pair in found {
            if !out.contains(&pair) {
                out.push(pair);
            }
        }
    }
    out.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
    Ok(out)
}

/// The words for one format in one language.
struct Words<'a> {
    lang: Lang,
    format: &'a Format,
}

/// A piece of a command line: what it says, and where it ends.
struct Piece {
    text: String,
    end: usize,
}

impl Words<'_> {
    /// What the SDKs say for a phrase: to with the words of the language.
    fn worded(&self, to: &str) -> String {
        let (dry, fails) = match self.lang {
            Lang::Js => ("`applyDryRun()`", "throws"),
            Lang::Python => ("`apply_dry_run()`", "raises"),
        };
        to.replace("{dry run}", dry).replace("{throws}", fails)
    }

    /// Returns the phrases in text, as they stand there, each with what the
    /// SDKs say for it.
    fn said(&self, text: &str, phrases: &[(String, String)]) -> Vec<(String, String)> {
        let one = |(from, to): &(String, String)| {
            let (start, end) = find(text, from, 0)?;
            Some((text[start..end].to_string(), self.worded(to)))
        };
        phrases.iter().filter_map(one).collect()
    }

    /// Returns text with what the SDKs say for its phrases.
    fn phrased(&self, text: &str, phrases: &[(String, String)]) -> String {
        let mut text = text.trim().to_string();
        for (from, to) in phrases {
            let (to, mut at) = (self.worded(to), 0);
            while let Some((start, end)) = find(&text, from, at) {
                text.replace_range(start..end, &to);
                at = start + to.len();
            }
        }
        text
    }

    /// Returns the help of c, with its phrases replaced, in the SDK's words
    /// and in paragraphs filled again.
    fn prose(&self, c: &Command, text: &str) -> Result<String> {
        // A method returns what the command prints.
        let text = replace_word(text, "Prints", "Returns");
        let text = replace_word(&text, "prints", "returns");
        Ok(refill(&self.line(Some(c), &text)?))
    }

    /// Returns text with its command lines and flags in the SDK's words.
    fn line(&self, c: Option<&Command>, text: &str) -> Result<String> {
        let said = self.speak(c, text, &mut Vec::new())?;
        check(&said)?;
        Ok(said)
    }

    /// Returns an operation with its texts in the SDK's words.
    fn op(&self, op: &OpDoc) -> Result<OpDoc> {
        let named = |e| format!("{} {}: {e}", self.format.name, op.name);
        let say = |s: &String| self.line(None, s).map_err(named);
        Ok(OpDoc {
            name: op.name.clone(),
            summary: say(&op.summary)?,
            fields: self.fields(&op.fields).map_err(named)?,
            rules: op.rules.iter().map(say).collect::<Result<_>>()?,
            refuses: op.refuses.iter().map(say).collect::<Result<_>>()?,
            example: op.example.clone(),
        })
    }

    /// Returns fields with their texts in the SDK's words, at every depth.
    fn fields(&self, fields: &[FieldDoc]) -> Result<Vec<FieldDoc>> {
        let one = |f: &FieldDoc| {
            Ok(FieldDoc {
                doc: self.line(None, &f.doc)?,
                fields: self.fields(&f.fields)?,
                ..f.clone()
            })
        };
        fields.iter().map(one).collect()
    }

    /// Returns text with each command line, command with flags and flag in the
    /// SDK's words, and adds each with its words to found. c is the command
    /// whose flags are meant, None for any of the format's.
    fn speak(
        &self,
        c: Option<&Command>,
        text: &str,
        found: &mut Vec<(String, String)>,
    ) -> Result<String> {
        let (mut b, mut copied, mut at) = (String::new(), 0, 0);
        while at < text.len() {
            let starts = text.is_char_boundary(at)
                && !text[..at]
                    .ends_with(|c: char| c == '-' || c == '_' || c.is_ascii_alphanumeric());
            let piece = if starts {
                self.piece(c, text, at)?
            } else {
                None
            };
            let Some(mut piece) = piece else {
                at += 1;
                continue;
            };
            let mut start = at;
            if text[..at].ends_with('`') && text[piece.end..].starts_with('`') {
                (start, piece.end) = (start - 1, piece.end + 1);
            }
            let said = format!("`{}`", piece.text);
            b += &text[copied..start];
            b += &said;
            found.push((text[start..piece.end].to_string(), said));
            (copied, at) = (piece.end, piece.end);
        }
        Ok(b + &text[copied..])
    }

    /// Returns the piece of a command line that starts at at, if one does.
    fn piece(&self, c: Option<&Command>, text: &str, at: usize) -> Result<Option<Piece>> {
        let rest = &text[at..];
        if rest.starts_with("--") {
            return self.flag(c, text, at, false);
        }
        let spelled = format!("documentdriver {} ", self.format.name);
        let start = if rest.starts_with(&spelled) {
            at + spelled.len()
        } else {
            at
        };
        let name = lower(&text[start..]);
        let end = start + name.len();
        if start > at && name == "help" {
            let from = skip_space(text, end);
            let (topic, end) = match placeholder(&text[from..]) {
                Some(p) => (p.to_string(), from + p.len() + 2),
                None => {
                    let word = lower(&text[from..]);
                    (q(word), from + word.len())
                }
            };
            return Ok(Some(Piece {
                text: format!("{}.help({topic})", self.format.name),
                end,
            }));
        }
        let command = self.format.app.commands.iter().find(|c| c.name == name);
        let Some(command) = command else {
            return if start > at {
                Err(format!("no command {name:?}"))
            } else {
                Ok(None)
            };
        };
        self.call(command, text, end, start > at)
    }

    /// Returns the call of a command whose arguments start at at. A command's
    /// name alone is a word like any other, unless it is spelled out.
    fn call(&self, c: &Command, text: &str, at: usize, spelled: bool) -> Result<Option<Piece>> {
        let (mut args, mut flags, mut end) = (Vec::new(), Vec::new(), at);
        let mut name = self.name(&c.name)?;
        loop {
            let from = skip_space(text, end);
            if from == end {
                break;
            }
            if let Some(p) = placeholder(&text[from..]).filter(|_| spelled) {
                // The document is what the method is called on.
                if p != "file" {
                    args.push(p.to_string());
                }
                end = from + p.len() + 2;
                continue;
            }
            if let Some(view) = self.view(text, from) {
                (name, end) = (self.name(&format!("{}-{}", c.name, view.text))?, view.end);
                continue;
            }
            match self.flag(Some(c), text, from, true)? {
                Some(f) => {
                    flags.push(f.text);
                    end = f.end;
                }
                None => break,
            }
        }
        if !spelled && end == at {
            return Ok(None);
        }
        if !flags.is_empty() {
            args.push(match self.lang {
                Lang::Js => format!("{{ {} }}", flags.join(", ")),
                Lang::Python => flags.join(", "),
            });
        }
        let text = format!("{name}({})", args.join(", "));
        Ok(Some(Piece { text, end }))
    }

    /// Returns the view that --format chooses at at, which is a method.
    fn view(&self, text: &str, at: usize) -> Option<Piece> {
        let from = text[at..].strip_prefix("--format ")?;
        let view = lower(from);
        Some(Piece {
            text: view.to_string(),
            end: at + "--format ".len() + view.len(),
        })
    }

    /// Returns the option for the flag at at: with the value it is given there,
    /// or its name; in a call, a flag without a value is true.
    fn flag(
        &self,
        c: Option<&Command>,
        text: &str,
        at: usize,
        call: bool,
    ) -> Result<Option<Piece>> {
        let Some(rest) = text[at..].strip_prefix("--") else {
            return Ok(None);
        };
        let name: &str = &rest[..rest
            .find(|c: char| c != '-' && !c.is_ascii_lowercase())
            .unwrap_or(rest.len())];
        if name.is_empty() || in_css(text, at) {
            return Ok(None);
        }
        let end = at + 2 + name.len();
        if let (Some(c), Some(view)) = (c, self.view(text, at)) {
            return Ok(Some(Piece {
                text: self.name(&format!("{}-{}", c.name, view.text))? + "()",
                end: view.end,
            }));
        }
        let has = |c: &Command| c.flags.iter().find(|f| f.name == name).cloned();
        let flag: Option<Flag> = match c {
            Some(c) => has(c),
            None => self.format.app.commands.iter().find_map(has),
        };
        let Some(flag) = flag.filter(|f| !f.hidden && !supplied(&f.name)) else {
            return Err(format!("the SDKs have no words for --{name}"));
        };
        let option = self.name(name)?;
        let set = |value: &str| match self.lang {
            Lang::Js => format!("{option}: {value}"),
            Lang::Python => format!("{option}={value}"),
        };
        if flag.value.is_empty() {
            let yes = if self.lang == Lang::Js {
                "true"
            } else {
                "True"
            };
            let text = if call { set(yes) } else { option };
            return Ok(Some(Piece { text, end }));
        }
        let from = skip_space(text, end);
        let value = &text[from..];
        let value = &value[..value
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(value.len())];
        // A value is one the flag lists, or an example, which is a name.
        let given = from > end
            && (flag.enum_.iter().any(|e| e == value)
                || flag.enum_.is_empty() && value.starts_with(|c: char| c.is_ascii_uppercase()));
        Ok(Some(if given {
            Piece {
                text: set(&q(value)),
                end: from + value.len(),
            }
        } else {
            Piece { text: option, end }
        }))
    }

    /// Returns the SDK's name of a command or a flag.
    fn name(&self, wire: &str) -> Result<String> {
        match self.lang {
            Lang::Js => camel(wire),
            Lang::Python => ident(wire),
        }
    }
}

/// Reports whether the dashes at at start a CSS variable, var(--accent1),
/// not a flag.
fn in_css(text: &str, at: usize) -> bool {
    text[..at].ends_with("var(")
}

/// Refuses text that still speaks of the command line.
fn check(text: &str) -> Result<()> {
    let words = [
        "documentdriver ",
        "stdin",
        " -o ",
        " -o)",
        "in place, atomically",
    ];
    let left = words.iter().find_map(|w| text.find(w)).or_else(|| {
        text.match_indices("--").map(|(at, _)| at).find(|&at| {
            !in_css(text, at) && text[at + 2..].starts_with(|c: char| c.is_ascii_lowercase())
        })
    });
    match left {
        None => Ok(()),
        Some(at) => Err(format!(
            "the SDKs have no words for {:?}: add a phrase to packaging/sdk-phrases.txt",
            text[at..].chars().take(60).collect::<String>()
        )),
    }
}

/// Returns the lower-case word text starts with.
fn lower(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_ascii_lowercase());
    &text[..end.unwrap_or(text.len())]
}

/// Returns the name in <name>, when text starts with one.
fn placeholder(text: &str) -> Option<&str> {
    let name = lower(text.strip_prefix('<')?);
    (!name.is_empty() && text[1 + name.len()..].starts_with('>')).then_some(name)
}

/// Returns where the spaces and line ends at at end.
fn skip_space(text: &str, at: usize) -> usize {
    text.len() - text[at..].trim_start_matches([' ', '\n']).len()
}

/// Finds phrase in text from at on, whatever the spaces and line ends between
/// its words.
fn find(text: &str, phrase: &str, at: usize) -> Option<(usize, usize)> {
    let mut words = phrase.split(' ');
    let first = words.next()?;
    let rest: Vec<&str> = words.collect();
    text[at..].match_indices(first).find_map(|(i, _)| {
        let mut end = at + i + first.len();
        for w in &rest {
            let from = skip_space(text, end);
            if from == end || !text[from..].starts_with(w) {
                return None;
            }
            end = from + w.len();
        }
        Some((at + i, end))
    })
}

/// Replaces from, as a whole word, by to.
fn replace_word(text: &str, from: &str, to: &str) -> String {
    let (mut b, mut copied) = (String::new(), 0);
    for (at, _) in text.match_indices(from) {
        let end = at + from.len();
        let letter = |c: char| c.is_ascii_alphanumeric();
        if !text[..at].ends_with(letter) && !text[end..].starts_with(letter) {
            b += &text[copied..at];
            b += to;
            copied = end;
        }
    }
    b + &text[copied..]
}

/// Fills the paragraphs of text again. A line that is indented or is an
/// example stays as it is.
fn refill(text: &str) -> String {
    let mut out = Vec::new();
    for block in text.split("\n\n") {
        let (mut lines, mut run) = (Vec::new(), Vec::new());
        for line in block.lines() {
            let example = line.starts_with(['"', '{', ']'])
                && line.trim_end_matches(',').ends_with(['}', ']', '[']);
            if example || line.starts_with(' ') || line.starts_with("plan: {") {
                lines.extend(fill(&run.join(" "), WIDTH));
                run.clear();
                lines.push(line.to_string());
            } else {
                run.push(line);
            }
        }
        lines.extend(fill(&run.join(" "), WIDTH));
        if !lines.is_empty() {
            out.push(lines.join("\n"));
        }
    }
    out.join("\n\n")
}

/// Breaks text at spaces into lines of at most width, but not inside
/// backticks.
pub fn fill(text: &str, width: usize) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match words.last_mut() {
            Some(w) if w.matches('`').count() % 2 == 1 => *w += &format!(" {word}"),
            _ => words.push(word.into()),
        }
    }
    let mut lines: Vec<String> = Vec::new();
    for word in words {
        match lines.last_mut() {
            Some(l) if l.chars().count() + 1 + word.chars().count() <= width => {
                *l += &format!(" {word}");
            }
            _ => lines.push(word),
        }
    }
    lines
}

/// Returns the options of a method as help lists them, each a name, a type and
/// what it does.
pub fn options<'a>(options: impl Iterator<Item = (&'a str, String, &'a str)>) -> String {
    options
        .map(|(name, typ, doc)| {
            let lines = fill(&format!("{name}: {typ} - {doc}"), WIDTH - 6);
            format!("  {}\n", lines.join("\n      "))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Returns what lang says for text in a command of a format.
    fn say(lang: Lang, format: &str, command: &str, text: &str) -> Result<String> {
        let formats = tables::formats();
        let format = formats.iter().find(|f| f.name == format).unwrap();
        let commands = &format.app.commands;
        let c = commands.iter().find(|c| c.name == command);
        Words { lang, format }.line(c, text)
    }

    /// Command lines and flags become calls and options; what has no words is
    /// an error.
    #[test]
    fn test_words() {
        for (format, command, text, js, python) in [
            (
                "docx",
                "read",
                "as documentdriver docx read shows",
                "as `read()` shows",
                "as `read()` shows",
            ),
            (
                "docx",
                "read",
                "documentdriver docx xml <file> <id> gives",
                "`xml(id)` gives",
                "`xml(id)` gives",
            ),
            (
                "docx",
                "",
                "read --kind comments shows",
                "`read({ kind: \"comments\" })` shows",
                "`read(kind=\"comments\")` shows",
            ),
            (
                "docx",
                "",
                "`read --kind\nrevisions` lists",
                "`read({ kind: \"revisions\" })` lists",
                "`read(kind=\"revisions\")` lists",
            ),
            (
                "docx",
                "",
                "`documentdriver docx help <op>` or read",
                "`docx.help(op)` or read",
                "`docx.help(op)` or read",
            ),
            (
                "xlsx",
                "read",
                "With --sheet Budget or --range: x",
                "With `sheet: \"Budget\"` or `range`: x",
                "With `sheet=\"Budget\"` or `range`: x",
            ),
            (
                "xlsx",
                "find",
                "--ignore-case",
                "`ignoreCase`",
                "`ignore_case`",
            ),
            (
                "xlsx",
                "create",
                "as apply --recalc",
                "as `apply({ recalc: true })`",
                "as `apply(recalc=True)`",
            ),
            (
                "vsdx",
                "read",
                "With --format svg, --units\nin.",
                "With `readSvg()`, `units: \"in\"`.",
                "With `read_svg()`, `units=\"in\"`.",
            ),
            (
                "vsdx",
                "render",
                "the read --format svg drawing",
                "the `readSvg()` drawing",
                "the `read_svg()` drawing",
            ),
        ] {
            assert_eq!(say(Lang::Js, format, command, text).unwrap(), js);
            assert_eq!(say(Lang::Python, format, command, text).unwrap(), python);
        }
        for text in [
            "--pretty",
            "--dry-run",
            "with -o it",
            "from stdin",
            "documentdriver docx fly",
            "--colour",
        ] {
            assert!(say(Lang::Js, "docx", "read", text).is_err(), "{text}");
        }
    }

    /// Every text of both SDKs' generated files is free of the command line.
    #[test]
    fn test_nothing_left() {
        for lang in [Lang::Js, Lang::Python] {
            for f in translate(lang, &tables::formats()).unwrap() {
                for c in f
                    .app
                    .commands
                    .iter()
                    .filter(|c| !c.hidden && c.name != "debug")
                {
                    check(&c.help).unwrap();
                }
            }
            for f in tables::formats() {
                pairs(lang, &f).unwrap();
            }
        }
    }
}
