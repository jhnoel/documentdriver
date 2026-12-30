use crate::*;
use gostd::strconv::quote;
use gostd::unicode;
use std::rc::Rc;

/// bookmarkNameRule is docxdriver's bookmark name rule as its messages
/// state it.
pub(crate) const BOOKMARK_NAME_RULE: &str = "a bookmark name starts with a letter, continues with letters, digits or underscores, and has at most 40 characters (for example \"Clause_4_2\")";

/// alphabetic is Rust's char::is_alphabetic (the Alphabetic property).
pub(crate) fn alphabetic(r: char) -> bool {
    unicode::is_letter(r) || unicode::in_(r, &[unicode::NL, unicode::OTHER_ALPHABETIC])
}

/// newBookmarkName is bookmarks::validate_new_name: the message for a name
/// an operation would create, or "".
pub(crate) fn new_bookmark_name(name: &str, field: &str) -> String {
    if name.starts_with('_') {
        return format!(
            r#"{field} {} starts with "_", which marks a hidden or reserved bookmark (_GoBack, _Toc…); choose a name that starts with a letter"#,
            quote(name)
        );
    }
    let valid = !name.is_empty()
        && name
            .char_indices()
            .all(|(i, r)| alphabetic(r) || i > 0 && (unicode::is_number(r) || r == '_'));
    if !valid {
        let hint = if name.is_empty() {
            "it is empty".to_string()
        } else if name.contains(' ') {
            format!(
                "use underscores instead of spaces, e.g. {}",
                quote(&name.replace(' ', "_"))
            )
        } else if name.as_bytes()[0].is_ascii_digit() {
            "it starts with a digit".to_string()
        } else {
            "it contains a character other than a letter, digit or underscore".to_string()
        };
        return format!(
            "{field} {} is not a valid bookmark name: {hint}; {BOOKMARK_NAME_RULE}",
            quote(name)
        );
    }
    let n = name.chars().count();
    if n > 40 {
        return format!(
            "{field} {} has {n} characters; {BOOKMARK_NAME_RULE}",
            quote(name)
        );
    }
    String::new()
}

pub(crate) const EXISTING_BOOKMARK_MSG: &str =
    "at must name an existing bookmark as bookmark:Name; read --kind bookmarks lists them";

/// newNameRule returns the rule checking a new bookmark name field.
pub(crate) fn new_name_rule<T: 'static>(
    field: &str,
    name: impl Fn(&T) -> String + 'static,
    example: &str,
) -> Rule {
    let at = field.to_string();
    rule_x(
        format!("{field}: {BOOKMARK_NAME_RULE}"),
        move |t: &T| {
            let msg = new_bookmark_name(&name(t), &at);
            (!msg.is_empty()).then(|| (msg, at.clone()))
        },
        example,
    )
}

/// existingNameRule returns the rule checking an existing bookmark address.
pub(crate) fn existing_name_rule<T: 'static>(
    at: impl Fn(&T) -> BookmarkAddress + 'static,
    example: &str,
) -> Rule {
    rule(
        EXISTING_BOOKMARK_MSG,
        "at",
        move |t: &T| at(t).name().is_none(),
        example,
    )
}

/// selectRules is validate_bookmark_select.
pub(crate) fn select_rules<T: 'static>(
    sel: impl Fn(&T) -> (Option<String>, Option<Whole>) + 'static,
    op: &str,
    head: &str,
) -> Vec<Rule> {
    let sel = Rc::new(sel);
    let (empty, zero, alone) = (sel.clone(), sel.clone(), sel);
    let op = quote(op);
    vec![
        rule(
            "select must be non-empty; omit it to bookmark the whole paragraph",
            "select",
            move |t: &T| empty(t).0.is_some_and(|s| s.is_empty()),
            &format!(r#"{{"op":{},{},"select":""}}"#, op, head),
        ),
        rule(
            "occurrence must be positive",
            "occurrence",
            move |t: &T| is_zero(zero(t).1.as_ref()),
            &format!(r#"{{"op":{},{},"select":"x","occurrence":0}}"#, op, head),
        ),
        rule(
            "occurrence requires select",
            "occurrence",
            move |t: &T| {
                let (s, o) = alone(t);
                o.is_some() && s.is_none()
            },
            &format!(r#"{{"op":{},{},"occurrence":1}}"#, op, head),
        ),
    ]
}

pub(crate) fn bookmark_add_rules() -> Vec<Rule> {
    let mut rules = vec![new_name_rule(
        "name",
        |b: &BookmarkAdd| b.name.clone(),
        r#"{"op":"bookmark.add","at":"0000000A","name":"Clause 4"}"#,
    )];
    rules.extend(select_rules(
        |b: &BookmarkAdd| (b.select.clone(), b.occurrence),
        "bookmark.add",
        r#""at":"0000000A","name":"Mark""#,
    ));
    rules
}

pub(crate) fn bookmark_move_rules() -> Vec<Rule> {
    let mut rules = vec![existing_name_rule(
        |b: &BookmarkMove| b.at.clone(),
        r#"{"op":"bookmark.move","at":"bookmark:","to":"0000000A"}"#,
    )];
    rules.extend(select_rules(
        |b: &BookmarkMove| (b.select.clone(), b.occurrence),
        "bookmark.move",
        r#""at":"bookmark:Mark","to":"0000000A""#,
    ));
    rules
}

pub(crate) fn bookmark_rename_rules() -> Vec<Rule> {
    vec![
        existing_name_rule(
            |b: &BookmarkRename| b.at.clone(),
            r#"{"op":"bookmark.rename","at":"bookmark:","name":"Mark"}"#,
        ),
        new_name_rule(
            "name",
            |b: &BookmarkRename| b.name.clone(),
            r#"{"op":"bookmark.rename","at":"bookmark:Old","name":"_Hidden"}"#,
        ),
    ]
}

pub(crate) fn bookmark_delete_rules() -> Vec<Rule> {
    vec![existing_name_rule(
        |b: &BookmarkDelete| b.at.clone(),
        r#"{"op":"bookmark.delete","at":"Mark"}"#,
    )]
}

pub(crate) const COMMENT_TEXT_MSG: &str = "comment text must be non-empty";

pub(crate) fn comment_add_rules() -> Vec<Rule> {
    vec![
        missing(rule(
            "give at (a paragraph) or select (a text the document has once)",
            "",
            |c: &CommentAdd| c.at.is_none() && c.select.is_none(),
            r#"{"op":"comment.add","text":"t"}"#,
        )),
        rule(
            COMMENT_TEXT_MSG,
            "text",
            |c: &CommentAdd| c.text.is_empty(),
            r#"{"op":"comment.add","at":"0000000A","text":""}"#,
        ),
        rule(
            "occurrence must be positive",
            "occurrence",
            |c: &CommentAdd| is_zero(c.occurrence.as_ref()),
            r#"{"op":"comment.add","at":"0000000A","select":"x","occurrence":0,"text":"t"}"#,
        ),
        rule(
            "occurrence requires select",
            "occurrence",
            |c: &CommentAdd| c.occurrence.is_some() && c.select.is_none(),
            r#"{"op":"comment.add","at":"0000000A","occurrence":1,"text":"t"}"#,
        ),
        rule(
            "to_select must be non-empty; omit it to end with the paragraph to names",
            "to_select",
            |c: &CommentAdd| c.to_select.as_ref().is_some_and(|s| s.is_empty()),
            r#"{"op":"comment.add","at":"0000000A","to":"0000000B","to_select":"","text":"t"}"#,
        ),
        rule(
            "to_select requires to",
            "to_select",
            |c: &CommentAdd| c.to_select.is_some() && c.to.is_none(),
            r#"{"op":"comment.add","at":"0000000A","to_select":"x","text":"t"}"#,
        ),
        rule(
            "to_occurrence must be positive",
            "to_occurrence",
            |c: &CommentAdd| is_zero(c.to_occurrence.as_ref()),
            r#"{"op":"comment.add","at":"0000000A","to":"0000000B","to_select":"x","to_occurrence":0,"text":"t"}"#,
        ),
        rule(
            "to_occurrence requires to_select",
            "to_occurrence",
            |c: &CommentAdd| c.to_occurrence.is_some() && c.to_select.is_none(),
            r#"{"op":"comment.add","at":"0000000A","to":"0000000B","to_occurrence":1,"text":"t"}"#,
        ),
    ]
}

/// commented is an op that names an existing comment.
pub(crate) trait Commented {}

impl<T: Commented> Commented for Rc<T> {}

/// commentAtOf returns comment specs' address, or empty for others.
pub(crate) fn comment_at_of(s: &dyn std::any::Any) -> CommentAddress {
    if let Some(x) = s.downcast_ref::<CommentReply>() {
        return x.at.clone();
    }
    if let Some(x) = s.downcast_ref::<CommentSetStatus>() {
        return x.at.clone();
    }
    s.downcast_ref::<CommentDelete>()
        .map(|x| x.at.clone())
        .unwrap_or_default()
}

/// commentAtRules returns the rule checking a comment address field.
pub(crate) fn comment_at_rules<T: 'static + Commented>(example: &str) -> Vec<Rule> {
    vec![rule(
        "at must be a comment address: comment:N, N the comment's decimal id",
        "at",
        |t: &T| comment_at_of(t).id().is_none(),
        example,
    )]
}

pub(crate) fn comment_reply_rules() -> Vec<Rule> {
    let mut rules =
        comment_at_rules::<CommentReply>(r#"{"op":"comment.reply","at":"comment:c1","text":"t"}"#);
    rules.push(rule(
        COMMENT_TEXT_MSG,
        "text",
        |c: &CommentReply| c.text.is_empty(),
        r#"{"op":"comment.reply","at":"comment:1","text":""}"#,
    ));
    rules
}

/// revisionRules are the checks of revision.accept and revision.reject,
/// whose selection is revision.convert_to_formatting's: one revision, all
/// of them or the revisions of some paragraphs, the last two narrowed to
/// one author's by author.
pub(crate) fn revision_rules<T: 'static>(
    get: impl Fn(&T) -> (Option<RevisionScope>, bool, Option<RevisionAuthor>) + 'static,
    op: &str,
) -> Vec<Rule> {
    let get = Rc::new(get);
    let (neither, both, none, one) = (get.clone(), get.clone(), get.clone(), get);
    let op = quote(op);
    vec![
        rule(
            "give at (a revision or paragraphs) or all: true; author narrows either",
            "at",
            move |t: &T| {
                let (at, all, _) = neither(t);
                at.is_none() && !all
            },
            &format!(r#"{{"op":{},"author":"Ann"}}"#, op),
        ),
        rule(
            "at and all exclude each other",
            "all",
            move |t: &T| {
                let (at, all, _) = both(t);
                at.is_some() && all
            },
            &format!(r#"{{"op":{},"at":"revision:1","all":true}}"#, op),
        ),
        rule(
            "at must name at least one paragraph when given",
            "at",
            move |t: &T| {
                none(t)
                    .0
                    .is_some_and(|at| at.id.is_empty() && at.paragraphs.is_empty())
            },
            &format!(r#"{{"op":{},"at":[]}}"#, op),
        ),
        rule(
            "author narrows all or a list of paragraphs, not one revision",
            "author",
            move |t: &T| {
                let (at, _, author) = one(t);
                author.is_some() && at.is_some_and(|at| !at.id.is_empty())
            },
            &format!(r#"{{"op":{},"at":"revision:1","author":"Ann"}}"#, op),
        ),
    ]
}

pub(crate) fn convert_rules() -> Vec<Rule> {
    vec![
        rule(
            "give at (a revision or paragraphs) or all: true; author narrows either",
            "",
            |c: &ConvertRevisionsToFormatting| c.at.is_none() && !c.all,
            r#"{"op":"revision.convert_to_formatting","author":"Ann"}"#,
        ),
        rule(
            "at and all exclude each other",
            "all",
            |c: &ConvertRevisionsToFormatting| c.all && c.at.is_some(),
            r#"{"op":"revision.convert_to_formatting","all":true,"at":["0000000A"]}"#,
        ),
        rule(
            "at must name at least one paragraph when given",
            "at",
            |c: &ConvertRevisionsToFormatting| {
                c.at.as_ref()
                    .is_some_and(|at| at.id.is_empty() && at.paragraphs.is_empty())
            },
            r#"{"op":"revision.convert_to_formatting","at":[]}"#,
        ),
        rule(
            "author narrows all or a list of paragraphs, not one revision",
            "author",
            |c: &ConvertRevisionsToFormatting| {
                c.author.is_some() && c.at.as_ref().is_some_and(|at| !at.id.is_empty())
            },
            r#"{"op":"revision.convert_to_formatting","at":"revision:1","author":"Ann"}"#,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_bookmark_names() {
        let long = "a".repeat(41);
        let accents = format!("a{}", "é".repeat(39));
        for (name, want) in [
            ("Clause_4_2", ""),
            ("Ünïcode", ""),
            ("_Toc1", r#"name "_Toc1" starts with "_""#),
            (
                "Clause 4",
                r#"name "Clause 4" is not a valid bookmark name: use underscores instead of spaces, e.g. "Clause_4""#,
            ),
            ("4x", "it starts with a digit"),
            ("a-b", "it contains a character other than"),
            ("", "it is empty"),
            (&long, "has 41 characters"),
            (&accents, ""),
        ] {
            let got = new_bookmark_name(name, "name");
            assert!(
                got.contains(want) && (!want.is_empty() || got.is_empty()),
                "{name}: {got}"
            );
        }
    }
}
