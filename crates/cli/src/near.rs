use crate::*;
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// How many names a hint suggests.
const NEAR_MOST: usize = 6;
/// The longest name a near one is looked for.
const NEAR_LONGEST: usize = 64;

/// How alike two words are, in thousandths: the same.
const SAME: usize = 1000;
/// The same thing by another name, or spelt almost the same.
const NEAR: usize = 750;
/// One that may stand for the other.
const WEAK: usize = 500;

/// Words that name the same thing or act in one format or another. They
/// only choose what a hint suggests: no name is taken for another.
const SYNONYMS: &[&[&str]] = &[
    &["add", "insert", "create", "new"],
    &["remove", "delete"],
    &["copy", "clone", "duplicate"],
    &["resolve", "resolved", "done", "status"],
    &["shape", "connector", "picture", "box", "object"],
    &["data", "property", "prop"],
    &["range", "cell"],
    &["size", "resize", "orientation", "setup", "set"],
    &["style", "format"],
    &["move", "reorder", "order"],
    &["change", "replace"],
    &["cf", "cond", "conditional"],
    &["note", "speaker"],
    &["view", "show", "open", "read", "render"],
];
/// Words that may name the same thing.
const RELATED: &[&[&str]] = &[
    &["add", "set"],
    &["style", "format", "set"],
    &["change", "replace", "set"],
];

/// Returns the names that someone who wrote name may have meant, the most
/// like it first, and with the best every one that is about as near. Names
/// are compared word by word: a word counts for more the fewer names have
/// it, and may be part of a longer one.
pub fn near<'a>(name: &str, names: &[&'a str]) -> Vec<&'a str> {
    if name.len() > NEAR_LONGEST {
        return Vec::new();
    }
    let asked = words(name);
    let split: Vec<Vec<String>> = names.iter().map(|n| words(n)).collect();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for w in split.iter().flatten() {
        *count.entry(w).or_default() += 1;
    }
    let weight = |w: &String| 2520 / (count.get(w.as_str()).unwrap_or(&0) + 4);
    let asked_total: usize = asked.iter().map(weight).sum();
    // How much of both names is in the other one, and how much of the name
    // asked for is in this one, in thousandths.
    let mut all: Vec<(usize, usize, &str)> = Vec::new();
    for (n, of_name) in names.iter().zip(&split) {
        let held: usize = of_name
            .iter()
            .map(|w| weight(w) * asked.iter().map(|a| alike(a, w).0).max().unwrap_or(0))
            .sum();
        let covered: usize = asked
            .iter()
            .map(|a| {
                let (mut best, mut parts) = (0, 0);
                for (whole, part) in of_name.iter().map(|w| alike(a, w)) {
                    if part == whole {
                        best = best.max(part);
                    } else {
                        parts += part;
                    }
                }
                weight(a) * best.max(parts.min(SAME))
            })
            .sum();
        if covered > 0 {
            let total = asked_total + of_name.iter().map(weight).sum::<usize>();
            all.push(((held + covered) / total, covered / asked_total, n));
        }
    }
    // About as near are those with almost the best one's score, and those
    // with as much of the name asked for, of which nothing says which was
    // meant.
    if asked.len() == 1 {
        let covered = all.iter().map(|c| c.1).max().unwrap_or(0);
        all.retain(|c| covered >= WEAK && c.1 * 100 >= covered * 85);
    } else {
        let (score, covered) = all.iter().map(|c| (c.0, c.1)).max().unwrap_or_default();
        all.retain(|c| {
            score >= 300 && (c.0 * 100 >= score * 85 || c.0 * 100 >= score * 70 && c.1 >= covered)
        });
    }
    all.sort_by_cached_key(|&(score, _, n)| (Reverse(score), distance(name, n), n));
    all.into_iter().take(NEAR_MOST).map(|c| c.2).collect()
}

/// Returns the words of a name in lower case, without the s of a plural:
/// they end at a dot, a line, a blank or before a capital letter.
fn words(name: &str) -> Vec<String> {
    let mut split = String::new();
    let mut before = ' ';
    for c in name.chars() {
        if c.is_ascii_uppercase() && before.is_ascii_lowercase() {
            split.push(' ');
        }
        split.push(c.to_ascii_lowercase());
        before = c;
    }
    split
        .split(['.', '_', '-', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| match w.strip_suffix('s') {
            Some(one) if w.len() > 3 && !one.ends_with(['s', 'u']) => one.to_string(),
            _ => w.to_string(),
        })
        .collect()
}

/// Says how much a word that was asked for and the word w of a name are
/// the same: of w, and of the word asked for, which may hold more.
fn alike(asked: &str, w: &str) -> (usize, usize) {
    let both = |sets: &[&[&str]]| sets.iter().any(|s| s.contains(&asked) && s.contains(&w));
    if asked == w {
        (SAME, SAME)
    } else if both(SYNONYMS) {
        (NEAR, NEAR)
    } else if both(RELATED) {
        (WEAK, WEAK)
    } else if SYNONYMS.iter().any(|s| s.contains(&asked)) {
        (0, 0)
    } else if w.len() >= 4 && asked.contains(w) {
        (SAME, SAME * w.len() / asked.len())
    } else if asked.len() >= 3 && w.starts_with(asked) {
        (SAME, SAME)
    } else if asked.bytes().next() == w.bytes().next()
        && distance(asked, w) <= asked.len().min(w.len()) / 4
    {
        (NEAR, NEAR)
    } else {
        (0, 0)
    }
}

/// How many bytes to add, remove or change to make b of a.
fn distance(a: &str, b: &str) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.bytes().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.bytes().enumerate() {
            let d = if x == y {
                diagonal
            } else {
                1 + diagonal.min(row[j]).min(row[j + 1])
            };
            diagonal = std::mem::replace(&mut row[j + 1], d);
        }
    }
    row[b.len()]
}

/// Asks about the names near to name, "" when there are none.
pub(crate) fn did_you_mean(name: &str, names: &[&str]) -> String {
    match near(name, names).as_slice() {
        [] => String::new(),
        [one] => format!("did you mean {one}? "),
        [rest @ .., last] => format!("did you mean {} or {last}? ", rest.join(", ")),
    }
}

/// The hint for a name that is no operation of the format tool: the near
/// ones, and where all are listed.
pub(crate) fn ops_hint(tool: &str, name: &str, names: &[&str]) -> String {
    did_you_mean(name, names) + &list_hint(tool)
}

/// Says where the operations of the format tool are listed.
pub(crate) fn list_hint(tool: &str) -> String {
    format!("run `{}` for the list", spell(tool, "help ops"))
}

/// The hint for a help topic that is a field of a plan: the first
/// operations that have it and how many more, None when none has.
pub(crate) fn field_hint(tool: &str, name: &str, docs: &[OpDoc]) -> Option<String> {
    let with = docs.iter().filter(|d| has_field(&d.fields, name));
    let with: Vec<&str> = with.map(|d| d.name.as_str()).collect();
    let mut of = with[..with.len().min(3)].join(", ");
    if with.len() > 3 {
        of += &format!(" and {} more", with.len() - 3);
    }
    let run = spell(tool, "help <operation>");
    (!with.is_empty()).then(|| format!("{name} is a field of {of}: run `{run}`"))
}

/// The first field of an operation whose name has the words of name
/// (`from_glue` for glue or fromGlue).
pub(crate) fn near_field<'a>(name: &str, docs: &'a [OpDoc]) -> Option<&'a str> {
    let asked = words(name);
    let fields = docs.iter().flat_map(|d| &d.fields);
    let mut names = fields.map(|f| f.name.as_str());
    names.find(|n| {
        let of = words(n);
        !asked.is_empty() && asked.iter().all(|w| of.contains(w))
            || of.concat() == name.to_ascii_lowercase()
    })
}

/// Reports whether name is one of the fields or a field of their objects,
/// by its path (`line.color`) or by its own name (`color`).
fn has_field(fields: &[FieldDoc], name: &str) -> bool {
    fields.iter().any(|f| {
        f.name == name || f.name.rsplit('.').next() == Some(name) || has_field(&f.fields, name)
    })
}

impl Decoder {
    /// did_you_mean for a fault of a plan. Only the first ones ask: a plan
    /// may have any number of them.
    pub(crate) fn near(&self, name: &str, names: &[&str]) -> String {
        if self.errs.len() >= 100 {
            return String::new();
        }
        did_you_mean(name, names)
    }

    /// The hint for a name that is no field of an object: the near ones,
    /// and all that the object has.
    pub fn fields_hint(&self, name: &str, fields: &[&str]) -> String {
        format!("{}fields: {}", self.near(name, fields), fields.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_names() {
        let names = [
            "object.add",
            "object.set",
            "row.insert",
            "row.delete",
            "table.insert",
            "table.format",
            "range.format",
            "range.set_validation",
            "range.delete_validation",
            "range.set_conditional_format",
            "comment.add",
            "comment.reply",
            "comment.set_status",
            "revision.accept",
            "revision.reject",
            "text.replace",
            "paragraph.replace",
        ];
        for (name, want) in [
            ("comment.resolve", "comment.set_status"),
            ("comments", "comment.add comment.reply comment.set_status"),
            ("rows.insert", "row.insert"),
            ("insertRow", "row.insert"),
            ("table.insert_row", "table.insert row.insert"),
            ("txt.replace", "text.replace paragraph.replace"),
            ("shape.add", "object.add"),
            (
                "shape.remove",
                "object.set row.delete object.add range.delete_validation",
            ),
            ("format_table", "table.format"),
            ("cell.format", "range.format range.set_conditional_format"),
            (
                "format.set",
                "range.format range.set_conditional_format table.format object.set",
            ),
            ("validation", "range.set_validation range.delete_validation"),
            ("conditionalformatting", "range.set_conditional_format"),
            ("accept", "revision.accept"),
            ("reject_change", "revision.reject"),
            ("replace", "text.replace paragraph.replace"),
            ("glue", ""),
            ("", ""),
            ("...", ""),
        ] {
            assert_eq!(near(name, &names).join(" "), want, "{name}");
        }
        assert_eq!(
            Decoder::new(b"").fields_hint("colour", &["w", "color"]),
            "did you mean color? fields: w, color"
        );
        assert!(near(&format!("comment.{}", "x".repeat(99)), &names).is_empty());
        assert_eq!(distance("kitten", "sitting"), 3);
    }
}
