use crate::*;
use std::any::TypeId;
use std::collections::{BTreeMap, HashMap};

/// Finds the entries of a format's operation table by name and by the type
/// of their Spec, in constant time. Build it once from the table (for
/// example in a `LazyLock`). On a repeated name or Spec type the first entry
/// wins, as a linear scan would answer; each format's table test forbids
/// repeats.
pub struct OpIndex<'a, D> {
    defs: &'a [D],
    by_name: HashMap<String, usize>,
    by_type: HashMap<TypeId, usize>,
}

impl<'a, D> OpIndex<'a, D> {
    /// Indexes defs: name returns an entry's operation name, spec the
    /// `plan_type_id` of a zero Spec value of the entry (its New).
    pub fn new(
        defs: &'a [D],
        name: impl Fn(&D) -> String,
        spec: impl Fn(&D) -> TypeId,
    ) -> OpIndex<'a, D> {
        let mut x = OpIndex {
            defs,
            by_name: HashMap::new(),
            by_type: HashMap::new(),
        };
        for (i, d) in defs.iter().enumerate() {
            x.by_name.entry(name(d)).or_insert(i);
            x.by_type.entry(spec(d)).or_insert(i);
        }
        x
    }

    /// Returns the entry of the operation named name.
    pub fn lookup(&self, name: &str) -> Option<&'a D> {
        self.by_name.get(name).map(|&i| &self.defs[i])
    }

    /// Returns the entry whose Spec has spec's type.
    pub fn of(&self, spec: &dyn PlanStruct) -> Option<&'a D> {
        self.by_type
            .get(&spec.plan_type_id())
            .map(|&i| &self.defs[i])
    }
}

/// ALIAS_RULE is the rule of `as` in every format (valid_alias).
pub const ALIAS_RULE: &str = "as must be a name of ASCII letters, digits, _ and -";

/// Reports whether name is an alias name a plan's `as` may bind: ASCII
/// letters, digits, _ and -, at least one. An address's / and : are none of
/// them, so what follows $name in one never reads as part of the name.
pub fn valid_alias(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(alias_char)
}

/// Reports whether c may stand in an alias name (valid_alias).
pub fn alias_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

/// Reports whether name is an identifier a document stores for a style or a
/// row: [A-Za-z_][A-Za-z0-9_]*.
pub fn valid_identifier(name: &str) -> bool {
    let b = name.as_bytes();
    !b.is_empty()
        && !b[0].is_ascii_digit()
        && b.iter().all(|c| *c == b'_' || c.is_ascii_alphanumeric())
}

/// Returns s: a list here is never Go's nil, and marshals as [].
pub fn non_nil<T>(s: Vec<T>) -> Vec<T> {
    s
}

/// Returns m: a map here is never Go's nil, and marshals as {}.
pub fn non_nil_map<K, V>(m: BTreeMap<K, V>) -> BTreeMap<K, V> {
    m
}
