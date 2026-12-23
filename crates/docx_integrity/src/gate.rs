use crate::*;
use gostd::{Error, Result};
use std::collections::{BTreeSet, HashMap, HashSet};

/// SCHEMA starts the message of every schema finding.
pub(crate) const SCHEMA: &str = "schema: ";

/// Introduced returns the error kinds of which after has more instances
/// than before: a new kind, or a new instance of a kind the input already
/// had in that part (finding messages carry no positions or counts, so
/// equal instances are equal). A schema finding is known when before had
/// it in any part: the bundled schemas predate markup Word writes
/// (w:hint="cs"), and an edit that carries such existing formatting into
/// another part, as a new comment does, has not damaged anything.
/// Pre-existing faults never count: only what the edit added.
pub fn introduced(before: &Findings, after: &Findings) -> Vec<Finding> {
    let known_schema: HashSet<String> = before
        .messages()
        .into_iter()
        .filter(|m| m.starts_with(SCHEMA))
        .collect();
    let mut out = after.kinds();
    out.retain(|k| after.count(k) > before.count(k) && !known_schema.contains(&k.message));
    out
}

/// GateFailure is a commit-gate refusal: what the edit would have broken.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GateFailure {
    /// Introduced are the error kinds the edit would introduce.
    pub introduced: Vec<Finding>,
    /// Located are the faults one by one, with the element each is at and
    /// the operation that introduced it (GateEdit only).
    pub located: Vec<Introduction>,
}

impl gostd::ErrorValue for GateFailure {
    fn message(&self) -> String {
        self.summary()
    }
}

impl GateFailure {
    /// Op returns the index of the earliest operation that introduced one of
    /// the faults, or -1 when no operation can be named (Gate, or faults
    /// outside anything an operation declared).
    pub fn op(&self) -> i64 {
        self.located
            .iter()
            .map(|i| i.op)
            .filter(|op| *op >= 0)
            .min()
            .unwrap_or(-1)
    }
}

/// GateMessage is the message of a plan the gate refuses, in plan terms;
/// Faults is its detail.
pub const GATE_MESSAGE: &str =
    "the plan would damage the document, so nothing was written; the source is unchanged";

impl GateFailure {
    /// Summary describes the refusal in one line, at most twelve faults:
    /// GateMessage, then Faults.
    pub fn summary(&self) -> String {
        format!("{GATE_MESSAGE}: {}", self.faults())
    }

    /// Faults lists the faults the edit would introduce, at most twelve, each
    /// as Introduction.Detail writes it, separated by semicolons.
    pub fn faults(&self) -> String {
        const SHOWN: usize = 12;
        let mut lines: Vec<String> = if self.located.is_empty() {
            self.introduced
                .iter()
                .map(|k| {
                    Introduction {
                        finding: k.clone(),
                        ..Default::default()
                    }
                    .detail()
                })
                .collect()
        } else {
            self.located.iter().map(Introduction::detail).collect()
        };
        if lines.len() > SHOWN {
            let more = lines.len() - SHOWN;
            lines.truncate(SHOWN);
            lines.push(format!("and {more} more"));
        }
        lines.join("; ")
    }
}

/// Gate is the commit rule: output may not have an error kind input lacks.
/// It returns nil or a *GateFailure.
///
/// It checks only what an edit can have changed: the parts whose bytes
/// differ between the packages and their partners (see check), in both
/// packages, which gives the same answer as comparing Check of both
/// (TestGateMatchesFullCheck). When the content types, the set of part
/// names or a duplicated name differs, or a new schema finding needs the
/// rest of the input's schema findings (Introduced), it checks the whole
/// packages. docxdriver also refused an edit when a rewritten part did not
/// round-trip through its XML writer; the engine's lossless tree, copied
/// untouched spans and the plan's write-set verification make that check
/// unnecessary here (docs/design.md).
pub fn gate(input: &[u8], output: &[u8]) -> Result<()> {
    gate_with_limits(input, output, opc::default_limits())
}

/// GateWithLimits is Gate with explicit reading limits.
pub fn gate_with_limits(input: &[u8], output: &[u8], l: opc::Limits) -> Result<()> {
    let l = with_defaults(l);
    let (in_, out) = (unzip(input, l), unzip(output, l));
    // check_ with the parsed parts dropped.
    let check_ = |a, scope| {
        let f = check_(a, scope);
        f.drop_docs();
        f
    };
    let introduced = match changed_scope(&in_, &out) {
        Some(scope) => {
            let mut new = introduced(&check_(&in_, Some(&scope)), &check_(&out, Some(&scope)));
            if new.iter().any(|f| f.message.starts_with(SCHEMA)) {
                let known: HashSet<String> = check_(&in_, None).messages().into_iter().collect();
                new.retain(|f| !(f.message.starts_with(SCHEMA) && known.contains(&f.message)));
            }
            new
        }
        None => introduced(&check_(&in_, None), &check_(&out, None)),
    };
    if introduced.is_empty() {
        return Ok(());
    }
    Err(Error::of(GateFailure {
        introduced,
        located: Vec::new(),
    }))
}

/// GateCreated is the rule for a package built from nothing (create): it
/// must have no fault at all. It returns nil or a *GateFailure.
pub fn gate_created(output: &[u8]) -> Result<()> {
    gate_created_at(output, None)
}

/// GateCreatedAt is GateCreated that calls mark (when not nil) once the
/// check is done, while its view is held: the memory budget's checkpoint.
pub fn gate_created_at(output: &[u8], mark: Option<&mut dyn FnMut(&str)>) -> Result<()> {
    let f = check(output);
    if let Some(mark) = mark {
        mark("create checked");
    }
    f.drop_docs();
    if f.empty() {
        return Ok(());
    }
    Err(Error::of(GateFailure {
        introduced: f.kinds(),
        located: Vec::new(),
    }))
}

/// changedScope returns the parts whose bytes differ between the
/// packages, and false when only a whole-package check is sound: either is
/// not a readable zip, the names or the content types differ, or a name
/// occurs twice.
pub(crate) fn changed_scope(input: &Archive, output: &Archive) -> Option<BTreeSet<String>> {
    let (before, after) = (distinct(input)?, distinct(output)?);
    if before.len() != after.len() {
        return None;
    }
    let mut scope = BTreeSet::new();
    for (name, e) in before {
        if !gostd::strings::bytes::same(&after.get(name)?.data(), &e.data()) {
            scope.insert(name.to_string());
        }
    }
    if scope.contains(CONTENT_TYPES_NAME) {
        return None;
    }
    Some(scope)
}

/// distinct returns the entries of a readable package without faults by
/// name, and none when a name occurs twice.
fn distinct(a: &Archive) -> Option<HashMap<&str, &Entry>> {
    if !a.ok || !a.faults.is_empty() {
        return None;
    }
    let mut m = HashMap::with_capacity(a.entries.len());
    for e in &a.entries {
        if m.insert(e.name.as_str(), e).is_some() {
            return None;
        }
    }
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(part: &str, message: &str) -> Finding {
        Finding {
            part: part.to_string(),
            message: message.to_string(),
        }
    }

    fn package(parts: &[(&str, &'static str)]) -> Archive {
        let entry = |(name, data): &(&str, &'static str)| {
            Entry::new(name.to_string(), data.as_bytes().to_vec(), 0)
        };
        Archive {
            entries: parts.iter().map(entry).collect(),
            ok: true,
            faults: Vec::new(),
        }
    }

    #[test]
    fn introduced_counts_and_known_schema_messages() {
        let (before, after) = (Findings::default(), Findings::default());
        before.add("a", "schema: x", &[]);
        before.add("a", "integrity: y", &[]);
        for (part, message) in [
            ("b", "schema: x"),
            ("b", "integrity: y"),
            ("a", "integrity: y"),
            ("a", "integrity: z"),
        ] {
            after.add(part, message, &[]);
        }
        after.add("a", "integrity: z", &[]);
        assert_eq!(
            introduced(&before, &after),
            [finding("a", "integrity: z"), finding("b", "integrity: y")]
        );
    }

    #[test]
    fn findings_are_located_once_per_element() {
        let f = Findings::default();
        f.add("b", "m", &[3, 1, 3]);
        f.add("a", "m", &[]);
        assert_eq!(f.instances()[0].nodes, [1, 3]);
        assert_eq!(f.kinds(), [finding("a", "m"), finding("b", "m")]);
        assert_eq!(f.messages(), ["m", "m"]);
    }

    #[test]
    fn failures_list_at_most_twelve_faults() {
        let mut g = GateFailure::default();
        assert_eq!(g.op(), -1);
        g.introduced = (0..12)
            .map(|i| finding("/p", &format!("xml: {i}")))
            .collect();
        assert!(
            g.faults().starts_with("/p: 0 (xml); /p: 1 (xml)")
                && g.faults().ends_with("; /p: 11 (xml)")
        );
        g.introduced.push(finding("", "plain"));
        assert!(g.summary().starts_with(GATE_MESSAGE) && g.faults().ends_with("; and 1 more"));
        g.located = [-1, 4, 2]
            .map(|op| Introduction {
                finding: finding("", "plain"),
                op,
                ..Default::default()
            })
            .to_vec();
        assert_eq!(g.op(), 2);
        assert_eq!(
            g.faults(),
            "the package: plain; the package: plain; the package: plain"
        );
    }

    #[test]
    fn scope_is_the_changed_parts() {
        let ct = (CONTENT_TYPES_NAME, "t");
        let scope = |a: &[(&str, &'static str)], b: &[(&str, &'static str)]| {
            changed_scope(&package(a), &package(b))
        };
        assert_eq!(
            scope(&[ct, ("a", "1"), ("b", "2")], &[("b", "3"), ct, ("a", "1")]),
            Some(BTreeSet::from(["b".to_string()]))
        );
        assert_eq!(scope(&[ct, ("a", "1")], &[ct, ("b", "1")]), None);
        assert_eq!(scope(&[ct, ("a", "1")], &[ct]), None);
        assert_eq!(scope(&[ct], &[(CONTENT_TYPES_NAME, "u")]), None);
        assert_eq!(
            scope(&[ct, ("a", "1"), ("a", "1")], &[ct, ("a", "1"), ("a", "1")]),
            None
        );
    }

    /// docx is a minimal package around body.
    fn docx(body: &str) -> Vec<u8> {
        let member = |name: &str, body: String| opc::ZipMember {
            name: name.to_string(),
            body,
        };
        let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
        let rels = format!(
            r#"<Relationships xmlns="{PKG_RELS_NS}"><Relationship Id="rId1" Type="{OFFICE_REL}officeDocument" Target="word/document.xml"/></Relationships>"#
        );
        let document = format!(
            r#"<w:document xmlns:w="{W_NS}" xmlns:w14="{W14_NS}"><w:body>{body}</w:body></w:document>"#
        );
        let members = [
            member(CONTENT_TYPES_NAME, types.to_string()),
            member("_rels/.rels", rels),
            member("word/document.xml", document),
        ];
        opc::build_zip(&members).unwrap()
    }

    #[test]
    fn gate_refuses_only_an_introduced_fault() {
        let clean = docx("<w:p><w:r><w:t>Rent is due.</w:t></w:r></w:p>");
        let broken =
            docx(r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/><w:t>x</w:t></w:r></w:p>"#);
        assert!(gate_created(&clean).is_ok());
        assert!(gate(&clean, &clean).is_ok());
        assert!(gate(&broken, &broken).is_ok());
        let err = gate(&clean, &broken).unwrap_err();
        let introduced = &err.downcast_ref::<GateFailure>().unwrap().introduced;
        assert_eq!(
            *introduced,
            [finding(
                "word/document.xml",
                "integrity: fldChar begin without an end"
            )]
        );
    }
}
