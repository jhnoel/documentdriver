use crate::*;

/// How many names a hint suggests.
const NEAR_MOST: usize = 6;
/// The longest name a near one is looked for.
const NEAR_LONGEST: usize = 64;

/// Returns the operations of names that someone who wrote name may have
/// meant, the most like it first: those on the same thing (comment.* for
/// comment.resolve, and row.* for rows.insert); or else those spelt almost
/// the same; or else those that do the same to another thing (object.add
/// for shape.add).
pub fn near<'a>(name: &str, names: &[&'a str]) -> Vec<&'a str> {
    if name.len() > NEAR_LONGEST {
        return Vec::new();
    }
    let cut = |n: &str| -> (String, String) {
        let (thing, verb) = n.split_once('.').unwrap_or((n, ""));
        (thing.to_string(), verb.to_string())
    };
    let (thing, verb) = cut(name);
    let thing = thing.strip_suffix('s').unwrap_or(&thing);
    let likes: [&dyn Fn(&str) -> bool; 3] = [
        &|n| cut(n).0 == thing,
        &|n| {
            let most = name.len() / 4;
            name.len().abs_diff(n.len()) <= most && distance(name, n) <= most
        },
        &|n| cut(n).1 == verb,
    ];
    for like in likes {
        let mut found: Vec<&str> = names.iter().copied().filter(|n| like(n)).collect();
        if !found.is_empty() {
            found.sort_by_key(|n| distance(name, n));
            found.truncate(NEAR_MOST);
            return found;
        }
    }
    Vec::new()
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

/// The hint for a name that is no operation of the format tool: the near
/// ones, and where all are listed.
pub(crate) fn ops_hint(tool: &str, name: &str, names: &[&str]) -> String {
    let hint = format!("run `{}` for the list", spell(tool, "help ops"));
    match near(name, names).as_slice() {
        [] => hint,
        [one] => format!("did you mean {one}? {hint}"),
        [rest @ .., last] => format!("did you mean {} or {last}? {hint}", rest.join(", ")),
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
            "comment.add",
            "comment.reply",
            "comment.set_status",
            "text.replace",
        ];
        for (name, want) in [
            (
                "comment.resolve",
                "comment.reply comment.add comment.set_status",
            ),
            ("comments", "comment.add comment.reply comment.set_status"),
            ("rows.insert", "row.insert row.delete"),
            ("txt.replace", "text.replace"),
            ("shape.add", "object.add comment.add"),
            ("glue", ""),
            ("", ""),
        ] {
            assert_eq!(near(name, &names).join(" "), want, "{name}");
        }
        assert!(near(&format!("comment.{}", "x".repeat(99)), &names).is_empty());
        assert_eq!(distance("kitten", "sitting"), 3);
    }
}
