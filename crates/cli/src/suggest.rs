use crate::*;
use gostd::fmt::q;

/// How many suggestions an error has when the command line does not say.
const SHOWN: usize = 3;
/// The hidden option, before the format, that says how many instead.
const SHOWN_OPTION: &str = "--suggestions";
/// The longest list of fields a usage has before it says how many more.
const USAGE_LONGEST: usize = 80;

/// A name of something there is, near to one there is not: an operation, a
/// field, a flag, a command or a help topic.
#[derive(Clone, Default, PartialEq, Eq, Debug, crate::ToJson)]
pub struct Suggestion {
    #[tag(json = "name")]
    pub name: String,
    /// How it is written: an operation's fields, the optional ones in
    /// brackets; a field's type; a command line.
    #[tag(json = "usage,omitempty")]
    pub usage: String,
    /// What it is, in one sentence.
    #[tag(json = "caption,omitempty")]
    pub caption: String,
}

impl Suggestion {
    /// A suggestion whose caption is about, made a sentence.
    fn new(name: &str, usage: String, about: &str) -> Suggestion {
        Suggestion {
            name: name.into(),
            usage,
            caption: sentence(about),
        }
    }

    /// The suggestion of an operation.
    pub(crate) fn op(d: &OpDoc) -> Suggestion {
        Suggestion::new(&d.name, signature(&d.fields), &d.summary)
    }

    /// The suggestion of a field, by its own name.
    fn field(f: &FieldDoc) -> Suggestion {
        let name = f.name.rsplit('.').next().unwrap_or(&f.name);
        Suggestion::new(name, f.kind(), &f.doc)
    }

    /// The suggestion of a flag.
    pub(crate) fn flag(f: &Flag) -> Suggestion {
        Suggestion::new(&format!("--{}", f.name), flag_spec(f), &f.help)
    }

    /// The suggestion of a command of a format, or of several as a|b.
    pub(crate) fn command(c: &Command, tool: &str) -> Suggestion {
        Suggestion::new(&c.name, c.usage(tool), &c.summary)
    }

    /// The suggestion of a help topic, whose text says what it is.
    pub(crate) fn topic(name: &str, tool: &str, text: &str) -> Suggestion {
        Suggestion::new(name, spell(tool, &format!("help {name}")), text)
    }
}

/// The fields of an operation on one line: the needed ones, then the others
/// in brackets, of which a long list has the first and how many more.
fn signature(fields: &[FieldDoc]) -> String {
    let names = |needed: bool| {
        let of = fields.iter().filter(|f| f.required == needed);
        of.map(|f| f.name.as_str()).collect::<Vec<_>>()
    };
    let (mut line, may) = (names(true).join(", "), names(false));
    let mut shown = String::new();
    for (i, name) in may.iter().enumerate() {
        if line.len() + shown.len() + name.len() > USAGE_LONGEST {
            shown += &format!(", {} more", may.len() - i);
            break;
        }
        if i > 0 {
            shown += ", ";
        }
        shown += name;
    }
    if !shown.is_empty() {
        line += if line.is_empty() { "[" } else { " [" };
        line += &format!("{shown}]");
    }
    line
}

/// The longest caption, in bytes.
const CAPTION_LONGEST: usize = 80;

/// The first sentence of a text, on one line and without its full stop; of a
/// long one the first clauses, or the first words and "...".
fn sentence(text: &str) -> String {
    let first = text.trim().split("\n\n").next().unwrap_or("");
    let line = first.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = line.find(". ").unwrap_or(line.len());
    let line = line[..end].trim_end_matches(['.', ':']);
    if line.len() <= CAPTION_LONGEST {
        return line.to_string();
    }
    let most = line.floor_char_boundary(CAPTION_LONGEST - "...".len());
    let clause = [": ", "; ", " ("]
        .iter()
        .filter_map(|c| line[..most].rfind(c))
        .filter(|i| *i > CAPTION_LONGEST / 2 && !open(&line[..*i]))
        .max();
    match clause {
        Some(i) => line[..i].to_string(),
        None => format!("{}...", &line[..line[..most].rfind(' ').unwrap_or(most)]),
    }
}

/// Whether a bracket of text is not closed.
fn open(text: &str) -> bool {
    text.matches('(').count() > text.matches(')').count()
}

/// What the suggestions of an error say and how many it has.
#[derive(Clone)]
pub(crate) struct Suggesting<'a> {
    pub(crate) app: Option<&'a App>,
    pub(crate) shown: usize,
}

impl Default for Suggesting<'_> {
    fn default() -> Self {
        Suggesting {
            app: None,
            shown: SHOWN,
        }
    }
}

impl Suggesting<'_> {
    /// Cuts the suggestions of each error to those shown, says of each how
    /// it is used, and asks about the first in the hint.
    pub(crate) fn finish(&self, es: &mut Errors) {
        for e in es.iter_mut() {
            e.suggestions.truncate(self.shown);
        }
        if es.iter().all(|e| e.suggestions.is_empty()) {
            return;
        }
        let docs = self
            .app
            .and_then(|a| a.op_docs)
            .map_or_else(Vec::new, |f| f());
        let mut settings = plan_fields();
        settings.extend(self.app.and_then(|a| a.settings).iter().flat_map(|f| f()));
        for e in es.iter_mut().filter(|e| !e.suggestions.is_empty()) {
            let doc = docs.iter().find(|d| d.name == e.op);
            let (fields, path) = match (doc, e.path.split_once("].")) {
                (Some(d), Some((_, path))) => (&d.fields, path),
                _ => (&settings, e.path.as_str()),
            };
            for s in e.suggestions.iter_mut().filter(|s| s.usage.is_empty()) {
                if let Some(d) = docs.iter().find(|d| d.name == s.name) {
                    *s = Suggestion::op(d);
                } else if let Some(f) = field_at(fields, &beside(path, &s.name)) {
                    *s = Suggestion::field(f);
                }
            }
            if !e.told {
                let ask = format!("did you mean {}?", e.suggestions[0].name);
                e.hint = format!("{ask} {}", e.hint).trim_end().to_string();
            }
        }
    }
}

/// The path of the field name in the object that holds the field at path,
/// as the reference writes it: every index is [].
fn beside(path: &str, name: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in path.chars() {
        inside &= c != ']';
        if !inside {
            out.push(c);
        }
        inside |= c == '[';
    }
    let object = out.rfind('.').map_or("", |i| &out[..=i]);
    format!("{object}{name}")
}

/// The field with that path, at any depth.
fn field_at<'a>(fields: &'a [FieldDoc], path: &str) -> Option<&'a FieldDoc> {
    fields.iter().find_map(|f| {
        if f.name == path {
            return Some(f);
        }
        field_at(&f.fields, path)
    })
}

/// Takes the hidden option off the front of a command line: how many
/// suggestions an error shows at most, and the rest.
pub(crate) fn take_shown(args: &[String]) -> Result<(usize, &[String]), Error> {
    if args.first().is_none_or(|a| a != SHOWN_OPTION) {
        return Ok((SHOWN, args));
    }
    match args.get(1).and_then(|n| n.parse().ok()) {
        Some(n) if n <= NEAR_MOST => Ok((n, &args[2..])),
        _ => Err(err!(
            CODE_USAGE,
            SHOWN_OPTION,
            "{SHOWN_OPTION} takes a number from 0 to {NEAR_MOST}"
        )),
    }
}

impl Decoder {
    /// The suggestions for a name that is none of names. Only the first
    /// faults of a plan have them: it may have any number.
    pub(crate) fn near(&self, name: &str, names: &[&str]) -> Vec<Suggestion> {
        if self.errs.len() >= 100 {
            return Vec::new();
        }
        named(&near(name, names))
    }

    /// Records that the member m at path is no field of an object, which
    /// has those named.
    pub fn unknown_field(&mut self, m: &Member, path: &str, fields: &[&str]) {
        let hint = if fields.is_empty() {
            "this object takes no fields".to_string()
        } else {
            format!("fields: {}", fields.join(", "))
        };
        let e = err!(CODE_INVALID_PLAN, path, "unknown field {}", q(&m.key))
            .with_hint(hint)
            .with_suggestions(self.near(&m.key, fields));
        self.add_key(e, m);
    }
}

/// Suggestions of which only the names are known yet.
pub(crate) fn named(names: &[&str]) -> Vec<Suggestion> {
    let one = |n: &&str| Suggestion {
        name: (*n).into(),
        ..Suggestion::default()
    };
    names.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures() {
        let f = |name: &str, required| FieldDoc {
            name: name.into(),
            required,
            ..FieldDoc::default()
        };
        assert_eq!(signature(&[f("as", false), f("at", true)]), "at [as]");
        assert_eq!(signature(&[f("as", false)]), "[as]");
        assert_eq!(signature(&[]), "");
        let long: Vec<FieldDoc> = (0..30).map(|i| f(&format!("field{i}"), i == 0)).collect();
        assert_eq!(
            signature(&long),
            "field0 [field1, field2, field3, field4, field5, field6, field7, field8, field9, 20 more]"
        );
    }

    #[test]
    fn sentences() {
        assert_eq!(sentence("Inserts a\nrow. More."), "Inserts a row");
        assert_eq!(sentence("Row 1.5 is\n\nnext"), "Row 1.5 is");
        let long = |mark: &str| format!("{}{mark}{}", "é ".repeat(20), "word ".repeat(20));
        assert_eq!(sentence(&long("end; ")), "é ".repeat(20) + "end");
        assert_eq!(sentence(&long("(a; ")), ["é"; 20].join(" "));
        let words = sentence(&long("[a "));
        assert!(
            words.len() <= CAPTION_LONGEST && words.ends_with("word..."),
            "{words}"
        );
        assert_eq!(
            beside("edits[12].line.colour", "color"),
            "edits[].line.color"
        );
        assert_eq!(beside("colour", "color"), "color");
    }
}
