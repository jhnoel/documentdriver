use crate::*;

/// Ref addresses one object: its slide part, its cNvPr id as written, and
/// its 1-based ordinal among the slide's objects with that id in document
/// order (counting the projected mc:AlternateContent branch, as the read
/// model does). Its fields are unexported: only a Workspace's resolver
/// builds one, after checking that the object exists.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ref {
    pub(crate) part: String,
    pub(crate) id: String,
    pub(crate) ord: i64,
}

impl Ref {
    /// Part returns the slide part name, such as /ppt/slides/slide3.xml.
    pub fn part(&self) -> String {
        self.part.clone()
    }

    /// ID returns the cNvPr id as written.
    pub fn id(&self) -> String {
        self.id.clone()
    }

    /// Ord returns the 1-based ordinal among objects sharing the id.
    pub fn ord(&self) -> i64 {
        self.ord
    }

    /// IsZero reports whether r is the zero Ref, which addresses nothing.
    pub fn is_zero(&self) -> bool {
        self.part.is_empty()
    }

    /// Short returns the id as the views show it: s17, or s17~2.
    pub fn short(&self) -> String {
        if self.ord > 1 {
            return format!("s{}~{}", self.id, self.ord);
        }
        format!("s{}", self.id)
    }

    /// String returns the address as a plan writes it and read shows it:
    /// slide3/s17, or slide3/s17~2. Messages an agent sees name an object
    /// this way.
    pub fn string(&self) -> String {
        format!("{}/{}", slide_name(&self.part), self.short())
    }

    /// Key returns the workspace's internal key of the object: slide3#17, or
    /// slide3#17~2, the form Resolve takes. It never reaches a message.
    pub fn key(&self) -> String {
        let short = self.short();
        format!(
            "{}#{}",
            slide_name(&self.part),
            short.strip_prefix('s').unwrap_or(&short)
        )
    }
}

impl std::fmt::Display for Ref {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.string())
    }
}

/// Alias names an object created earlier in the same plan, written $name.
/// It is a separate type from Ref: an alias resolves to a Ref only after
/// the operation that binds it has run.
pub type Alias = String;

/// ParseAlias returns the alias in s ("$cache") and whether s is one.
pub fn parse_alias(s: &str) -> Option<Alias> {
    let name = s.strip_prefix('$').filter(|n| !n.is_empty())?;
    if !name
        .chars()
        .all(|r| r == '_' || r == '-' || r.is_ascii_alphanumeric())
    {
        return None;
    }
    Some(name.to_string())
}

gostd::sentinel! {
    /// ErrBadAddress is returned for an address that does not parse.
    pub fn err_bad_address = "bad address"
}

gostd::sentinel! {
    /// ErrNoObject is returned when an address names no object.
    pub fn err_no_object = "no such object"
}

/// parseID splits an object id as written in a plan or view (s17, 17,
/// s17~2, 17~2) into the cNvPr id and the ordinal. An id never holds an
/// address separator (/, #, :), so a whole address given where an id
/// belongs is refused, never read with its first letter taken for the s.
pub(crate) fn parse_id(s: &str) -> std::result::Result<(String, i64), gostd::Error> {
    if s.contains(['/', '#', ':']) {
        gostd::bail!(wrap err_bad_address(); "{}: {} is not an object id such as s17", err_bad_address(), gostd::fmt::q(s));
    }
    let s = s.strip_prefix('s').unwrap_or(s);
    let (mut id, mut ord) = (s, 1);
    if let Some((before, n)) = s.split_once('~') {
        id = before;
        ord = match gostd::strconv::atoi(n) {
            Ok(v) if v >= 1 && n.bytes().all(|c| c.is_ascii_digit()) => v,
            _ => {
                gostd::bail!(wrap err_bad_address(); "{}: ordinal {}", err_bad_address(), gostd::fmt::q(n))
            }
        };
    }
    if id.is_empty() {
        gostd::bail!(wrap err_bad_address(); "{}: empty id", err_bad_address());
    }
    Ok((id.to_string(), ord))
}

/// ValidObjectID reports whether s is an object id in a plan's grammar
/// (docs/contract.md, section 6): s, then the cNvPr id as read shows it,
/// then ~n (n from 1) for the nth object sharing that id. It checks the
/// form only; whether the slide has the object is known with the deck.
pub fn valid_object_id(s: &str) -> bool {
    s.starts_with('s') && parse_id(s).is_ok()
}
