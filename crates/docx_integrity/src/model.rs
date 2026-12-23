use crate::*;
use gostd::strings::same;
use ooxml_schema as schema;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

// The WordprocessingML content model comes from internal/ooxml/schema
// (schema.ContentModel, schema.RootType, schema.SimpleType), generated
// from the pinned ECMA-376 schemas by the algorithm docxdriver's
// scripts/generate-wml-model.py used. contentModel adapts it to the
// checker: namespaces for prefixes, children and attributes by name.

/// tablePrefixes are the namespaces the model uses and their table prefixes.
pub(crate) const TABLE_PREFIXES: &[(&str, &str)] = &[
    (W_NS, "w"),
    (R_NS, "r"),
    (XML_NS, "xml"),
    (WP_NS, "wp"),
    (
        "http://schemas.openxmlformats.org/officeDocument/2006/math",
        "m",
    ),
    (
        "http://schemas.openxmlformats.org/officeDocument/2006/sharedTypes",
        "s",
    ),
    (
        "http://schemas.openxmlformats.org/schemaLibrary/2006/main",
        "sl",
    ),
    ("http://www.w3.org/2001/XMLSchema", "xsd"),
];

/// namespaceOf returns the namespace URI for prefix, or empty when unknown.
pub(crate) fn namespace_of(prefix: &str) -> &'static str {
    TABLE_PREFIXES
        .iter()
        .find(|(_, p)| *p == prefix)
        .map_or("", |(ns, _)| ns)
}

/// qname is a qualified name, ordered by namespace then local name.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Qname<'a> {
    pub(crate) ns: &'a str,
    pub(crate) local: &'a str,
}

/// ChildModel is what a type says of one child element.
#[derive(Clone, Debug, Default)]
pub(crate) struct ChildModel {
    pub(crate) name: Qname<'static>,
    /// schema.NoRank: none
    pub(crate) rank: i64,
    /// schema.Unbounded or a count
    pub(crate) max: i64,
    pub(crate) kind: &'static str,
    pub(crate) required: bool,
    /// The model of kind (None: the tables have none), once asked for.
    model: Cell<Option<Option<usize>>>,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AttrModel {
    pub(crate) name: Qname<'static>,
    pub(crate) simple: &'static str,
    pub(crate) required: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TypeModel {
    /// the type's position in its content model
    pub(crate) id: usize,
    /// w:CT_RPr or w:CT_ParaRPr
    pub(crate) run_properties: bool,
    /// the children, sorted by name for stable reporting
    pub(crate) children: Vec<ChildModel>,
    /// the positions of the required children, and of the attributes
    pub(crate) required: Vec<usize>,
    pub(crate) required_attrs: Vec<usize>,
    pub(crate) any_ns: &'static [&'static str],
    /// the attributes, sorted by name
    pub(crate) attrs: Vec<AttrModel>,
    pub(crate) any_attr: bool,
}

impl TypeModel {
    /// child is the position of the child ns:local.
    pub(crate) fn child(&self, ns: &str, local: &str) -> Option<usize> {
        self.children
            .iter()
            .position(|c| same(c.name.local, local) && same(c.name.ns, ns))
    }

    /// attr is the attribute ns:local.
    pub(crate) fn attr(&self, ns: &str, local: &str) -> Option<&AttrModel> {
        self.attrs
            .iter()
            .find(|a| same(a.name.local, local) && same(a.name.ns, ns))
    }
}

/// contentModel reads the tables for one check, caching the complex types
/// it adapted and the patterns it compiled.
#[derive(Clone, Default)]
pub(crate) struct ContentModel {
    ids: RefCell<HashMap<&'static str, Option<usize>>>,
    types: RefCell<Vec<Rc<TypeModel>>>,
    pub(crate) patterns: RefCell<HashMap<&'static str, Option<Rc<Pattern>>>>,
    /// the simple types looked up, by where their names are in the tables
    simple: RefCell<HashMap<(usize, usize), Option<&'static schema::Simple>>>,
}

/// newContentModel returns an empty schema content model.
pub(crate) fn new_content_model() -> Rc<ContentModel> {
    Rc::default()
}

impl ContentModel {
    /// type_id is the position of the model of complex type kind ("w:CT_P"),
    /// None when the tables have none.
    pub(crate) fn type_id(&self, kind: &'static str) -> Option<usize> {
        if let Some(&id) = self.ids.borrow().get(kind) {
            return id;
        }
        let id = schema::content_model(kind).map(|sm| {
            let mut types = self.types.borrow_mut();
            let run_properties = matches!(kind, "w:CT_RPr" | "w:CT_ParaRPr");
            let id = types.len();
            types.push(Rc::new(TypeModel {
                id,
                run_properties,
                ..adapt(&sm)
            }));
            id
        });
        self.ids.borrow_mut().insert(kind, id);
        id
    }

    /// simple_type is schema::simple_type, which searches the tables, kept
    /// for the few types the attributes of a document have.
    pub(crate) fn simple_type(&self, name: &'static str) -> Option<&'static schema::Simple> {
        let key = (name.as_ptr() as usize, name.len());
        *self
            .simple
            .borrow_mut()
            .entry(key)
            .or_insert_with(|| schema::simple_type(name))
    }

    /// type_model is the model at position id.
    pub(crate) fn type_model(&self, id: usize) -> Rc<TypeModel> {
        self.types.borrow()[id].clone()
    }

    /// child_type is the position of the model of child c's type.
    pub(crate) fn child_type(&self, c: &ChildModel) -> Option<usize> {
        c.model.get().unwrap_or_else(|| {
            let id = if c.kind.is_empty() {
                None
            } else {
                self.type_id(c.kind)
            };
            c.model.set(Some(id));
            id
        })
    }

    /// pattern returns a compiled pattern facet. The tables hold only
    /// patterns their generator compiled, so the None branch matches what
    /// docxdriver did with a pattern it could not compile: everything.
    pub(crate) fn pattern(&self, p: &'static str) -> Option<Rc<Pattern>> {
        if let Some(re) = self.patterns.borrow().get(p) {
            return re.clone();
        }
        let re = Pattern::new(p).map(Rc::new);
        self.patterns.borrow_mut().insert(p, re.clone());
        re
    }
}

/// adapt returns the checker's form of a table's content model.
fn adapt(sm: &schema::Model) -> TypeModel {
    let children = sm.children.iter().map(|c| ChildModel {
        name: Qname {
            ns: namespace_of(c.prefix),
            local: c.local,
        },
        rank: c.rank,
        max: c.max,
        kind: c.type_,
        required: c.required,
        model: Cell::new(None),
    });
    let attrs = sm.attrs.iter().map(|a| AttrModel {
        name: Qname {
            ns: namespace_of(a.prefix),
            local: a.local,
        },
        simple: a.type_,
        required: a.required,
    });
    let (mut children, mut attrs): (Vec<_>, Vec<_>) = (children.collect(), attrs.collect());
    children.sort_by_key(|c| c.name);
    attrs.sort_by_key(|a| a.name);
    let at = |required: &mut dyn Iterator<Item = bool>| {
        required
            .enumerate()
            .filter(|&(_, r)| r)
            .map(|(i, _)| i)
            .collect()
    };
    TypeModel {
        required: at(&mut children.iter().map(|c| c.required)),
        required_attrs: at(&mut attrs.iter().map(|a| a.required)),
        any_ns: sm.wildcards,
        any_attr: sm.any_attr,
        children,
        attrs,
        ..Default::default()
    }
}

/// rootType returns the complex type of a part's root element.
pub(crate) fn root_type(ns: &str, local: &str) -> Option<&'static str> {
    if ns != W_NS {
        return None;
    }
    schema::root_type("w", local)
}

/// label names an element or attribute by the table prefix of its
/// namespace, or {namespace}local.
pub(crate) fn label(ns: &str, local: &str) -> String {
    match TABLE_PREFIXES.iter().find(|(n, _)| *n == ns) {
        Some((_, p)) => format!("{p}:{local}"),
        None if ns.is_empty() => local.to_string(),
        None => format!("{{{ns}}}{local}"),
    }
}

/// Pattern is a compiled regular expression that matches whole values. It
/// reads the syntax the schema tables use: literals, `\d`, escaped
/// punctuation, character classes, groups, alternation and the quantifiers
/// `?`, `*`, `+` and `{n,m}`. Matching takes time in the pattern's size
/// times the value's, without backtracking.
#[derive(Debug)]
pub(crate) struct Pattern {
    prog: Vec<Inst>,
}

/// Inst is one instruction of a pattern's program.
#[derive(Debug)]
enum Inst {
    /// Consumes a character in one of the ranges and goes on.
    Set(Vec<(char, char)>),
    /// Goes on at both places.
    Split(usize, usize),
    /// Goes on at the place.
    Jump(usize),
    /// The pattern ends here.
    Match,
}

/// Re is a parsed part of a pattern.
enum Re {
    Set(Vec<(char, char)>),
    Cat(Vec<Re>),
    Alt(Vec<Re>),
    Repeat(Box<Re>, usize, Option<usize>),
}

/// MAX_REPEAT bounds a counted repetition, as Go's regexp does.
const MAX_REPEAT: usize = 1000;

impl Pattern {
    /// Pattern::new compiles p, or returns None when it uses other syntax.
    pub(crate) fn new(p: &str) -> Option<Pattern> {
        let mut rest = p;
        let re = parse_alt(&mut rest)?;
        if !rest.is_empty() {
            return None;
        }
        let mut prog = Vec::new();
        emit(&re, &mut prog);
        prog.push(Inst::Match);
        Some(Pattern { prog })
    }

    /// matches reports whether the pattern matches all of s.
    pub(crate) fn matches(&self, s: &str) -> bool {
        // seen holds the step an instruction was last reached at.
        let mut seen = vec![0; self.prog.len()];
        let (mut now, mut next) = (Vec::new(), Vec::new());
        let mut done = self.reach(0, 1, &mut seen, &mut now);
        for (i, c) in s.chars().enumerate() {
            if now.is_empty() {
                return false;
            }
            done = false;
            for &at in &now {
                if let Inst::Set(ranges) = &self.prog[at]
                    && ranges.iter().any(|&(lo, hi)| lo <= c && c <= hi)
                {
                    done |= self.reach(at + 1, i + 2, &mut seen, &mut next);
                }
            }
            std::mem::swap(&mut now, &mut next);
            next.clear();
        }
        done
    }

    /// reach adds the consuming instructions reachable from start without
    /// a character to list, and reports whether the end is.
    fn reach(&self, start: usize, step: usize, seen: &mut [usize], list: &mut Vec<usize>) -> bool {
        let mut done = false;
        let mut todo = vec![start];
        while let Some(at) = todo.pop() {
            if std::mem::replace(&mut seen[at], step) == step {
                continue;
            }
            match &self.prog[at] {
                Inst::Set(_) => list.push(at),
                Inst::Split(a, b) => todo.extend([*a, *b]),
                Inst::Jump(to) => todo.push(*to),
                Inst::Match => done = true,
            }
        }
        done
    }
}

/// parse_alt parses alternatives, up to a closing parenthesis or the end.
/// Its recursion is as deep as the groups of a table's pattern.
fn parse_alt(rest: &mut &str) -> Option<Re> {
    let mut alts = vec![parse_cat(rest)?];
    while eat(rest, "|") {
        alts.push(parse_cat(rest)?);
    }
    Some(Re::Alt(alts))
}

/// eat drops prefix from the start of rest and reports whether it was there.
fn eat(rest: &mut &str, prefix: &str) -> bool {
    match rest.strip_prefix(prefix) {
        Some(r) => {
            *rest = r;
            true
        }
        None => false,
    }
}

/// parse_cat parses a sequence of quantified atoms.
fn parse_cat(rest: &mut &str) -> Option<Re> {
    let mut parts = Vec::new();
    while let Some(c) = rest.chars().next().filter(|&c| c != '|' && c != ')') {
        *rest = &rest[c.len_utf8()..];
        let atom = match c {
            '(' => {
                let re = parse_alt(rest)?;
                if !eat(rest, ")") {
                    return None;
                }
                re
            }
            '[' => parse_class(rest)?,
            '\\' => Re::Set(vec![parse_escape(rest)?]),
            '*' | '+' | '?' | '{' | '}' | ']' | '.' | '^' | '$' => return None,
            c => Re::Set(vec![(c, c)]),
        };
        parts.push(match parse_quantifier(rest)? {
            (1, Some(1)) => atom,
            (min, max) => Re::Repeat(Box::new(atom), min, max),
        });
    }
    Some(Re::Cat(parts))
}

/// parse_quantifier parses the least and most repetitions of an atom, 1 and
/// 1 when nothing says otherwise.
fn parse_quantifier(rest: &mut &str) -> Option<(usize, Option<usize>)> {
    if eat(rest, "?") {
        Some((0, Some(1)))
    } else if eat(rest, "*") {
        Some((0, None))
    } else if eat(rest, "+") {
        Some((1, None))
    } else if eat(rest, "{") {
        let (count, after) = rest.split_once('}')?;
        *rest = after;
        let number = |s: &str| s.parse::<usize>().ok().filter(|&n| n <= MAX_REPEAT);
        let (min, max) = match count.split_once(',') {
            None => (number(count)?, Some(number(count)?)),
            Some((min, "")) => (number(min)?, None),
            Some((min, max)) => (number(min)?, Some(number(max)?)),
        };
        if max.is_some_and(|max| max < min) {
            None
        } else {
            Some((min, max))
        }
    } else {
        Some((1, Some(1)))
    }
}

/// parse_escape parses what follows a backslash.
fn parse_escape(rest: &mut &str) -> Option<(char, char)> {
    let c = rest.chars().next()?;
    *rest = &rest[c.len_utf8()..];
    match c {
        'd' => Some(('0', '9')),
        c if c.is_ascii_punctuation() => Some((c, c)),
        _ => None,
    }
}

/// parse_class parses a character class after its opening bracket.
fn parse_class(rest: &mut &str) -> Option<Re> {
    let (class, after) = rest.split_once(']')?;
    if class.is_empty() || class.starts_with('^') || class.contains(['\\', '[']) {
        return None;
    }
    *rest = after;
    let mut chars = class.chars().peekable();
    let mut ranges = Vec::new();
    while let Some(lo) = chars.next() {
        let mut hi = lo;
        if chars.peek() == Some(&'-') {
            chars.next();
            match chars.next() {
                Some(c) => hi = c,
                None => ranges.push(('-', '-')),
            }
        }
        if hi < lo {
            return None;
        }
        ranges.push((lo, hi));
    }
    Some(Re::Set(ranges))
}

/// emit appends re's instructions to prog.
fn emit(re: &Re, prog: &mut Vec<Inst>) {
    match re {
        Re::Set(ranges) => prog.push(Inst::Set(ranges.clone())),
        Re::Cat(parts) => parts.iter().for_each(|p| emit(p, prog)),
        Re::Alt(alts) => {
            let mut ends = Vec::new();
            for (i, alt) in alts.iter().enumerate() {
                if i + 1 == alts.len() {
                    emit(alt, prog);
                    continue;
                }
                let split = prog.len();
                prog.push(Inst::Match);
                emit(alt, prog);
                ends.push(prog.len());
                prog.push(Inst::Match);
                prog[split] = Inst::Split(split + 1, prog.len());
            }
            for end in ends {
                prog[end] = Inst::Jump(prog.len());
            }
        }
        Re::Repeat(re, min, max) => {
            for _ in 0..*min {
                emit(re, prog);
            }
            let start = prog.len();
            match max {
                None => {
                    prog.push(Inst::Match);
                    emit(re, prog);
                    prog.push(Inst::Jump(start));
                    prog[start] = Inst::Split(start + 1, prog.len());
                }
                Some(max) => {
                    let mut splits = Vec::new();
                    for _ in *min..*max {
                        splits.push(prog.len());
                        prog.push(Inst::Match);
                        emit(re, prog);
                    }
                    for split in splits {
                        prog[split] = Inst::Split(split + 1, prog.len());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(label(W_NS, "p"), "w:p");
        assert_eq!(label("", "p"), "p");
        assert_eq!(label("urn:x", "p"), "{urn:x}p");
        assert_eq!(
            namespace_of("m"),
            "http://schemas.openxmlformats.org/officeDocument/2006/math"
        );
        assert_eq!(namespace_of("zz"), "");
    }

    // Every pattern facet of the WordprocessingML and shared tables.
    #[test]
    fn table_patterns() {
        for (p, yes, no) in [
            (
                r"-?[0-9]+(\.[0-9]+)?%",
                &["5%", "-12.5%"][..],
                &["", "5", "%", "1.%", "5%%", "٣%"][..],
            ),
            (r"[0-9]+(\.[0-9]+)?%", &["0%"], &["-1%"]),
            (
                r"-?((100)|([0-9][0-9]?))(\.[0-9][0-9]?)?%",
                &["100%", "-99.25%", "7%"],
                &["101%", "1.234%"],
            ),
            (
                r"((100)|([0-9][0-9]?))(\.[0-9][0-9]?)?%",
                &["10%"],
                &["-1%"],
            ),
            (
                r"-?[0-9]+(\.[0-9]+)?(mm|cm|in|pt|pc|pi)",
                &["1in", "-2.5pt"],
                &["1", "1 in", "1inch", "1p"],
            ),
            (
                r"[0-9]+(\.[0-9]+)?(mm|cm|in|pt|pc|pi)",
                &["12pc"],
                &["-1in"],
            ),
            (r"[01]*", &["", "010101"], &["2", "01a"]),
            (
                r"0*(600|([0-5]?[0-9]?[0-9]))%",
                &["600%", "0050%", "599%", "7%"],
                &["601%", "%"],
            ),
            (
                r"\{[0-9A-F]{8}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{4}-[0-9A-F]{12}\}",
                &["{01234567-89AB-CDEF-0123-456789ABCDEF}"],
                &[
                    "{01234567-89AB-CDEF-0123-456789ABCDE}",
                    "{01234567-89ab-CDEF-0123-456789ABCDEF}",
                ],
            ),
        ] {
            let re = Pattern::new(p).unwrap();
            for v in yes {
                assert!(re.matches(v), "{p} {v:?}");
            }
            for v in no {
                assert!(!re.matches(v), "{p} {v:?}");
            }
        }
    }

    #[test]
    fn pattern_syntax() {
        assert!(Pattern::new("(a|b){2,}").unwrap().matches("aba"));
        assert!(!Pattern::new("(a|b){2,}").unwrap().matches("a"));
        assert!(Pattern::new("a{1,3}|").unwrap().matches(""));
        assert!(!Pattern::new("a{1,3}").unwrap().matches("aaaa"));
        assert!(Pattern::new("(a*)*").unwrap().matches("aaa"));
        assert!(Pattern::new("[+-]").unwrap().matches("-"));
        for p in [
            "(", ")", "*", "[a", "[^a]", r"\w", ".", "a{2,1}", "a**", "a{1001}",
        ] {
            assert!(Pattern::new(p).is_none(), "{p}");
        }
    }

    // The tables give the content model of every root element a
    // WordprocessingML part can have.
    #[test]
    fn model_covers_every_root() {
        for root in [
            "comments",
            "document",
            "endnotes",
            "fonts",
            "footnotes",
            "ftr",
            "glossaryDocument",
            "hdr",
            "numbering",
            "recipients",
            "settings",
            "styles",
            "txbxContent",
            "webSettings",
        ] {
            let kind = root_type(W_NS, root).unwrap_or_else(|| panic!("no root type for w:{root}"));
            assert!(
                new_content_model().type_id(kind).is_some(),
                "no model for {kind}"
            );
        }
    }

    // A name stands for one child or attribute: the checker finds the first.
    #[test]
    fn names_are_unique() {
        let m = new_content_model();
        let mut todo = vec![
            m.type_id("w:CT_Document").unwrap(),
            m.type_id("w:CT_Styles").unwrap(),
        ];
        let mut seen = std::collections::HashSet::new();
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            let tm = m.type_model(id);
            assert!(tm.children.windows(2).all(|w| w[0].name < w[1].name));
            assert!(tm.attrs.windows(2).all(|w| w[0].name < w[1].name));
            todo.extend(tm.children.iter().filter_map(|c| m.child_type(c)));
        }
        assert!(seen.len() > 100, "{}", seen.len());
    }
}
