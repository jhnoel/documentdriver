use gostd::Result;
use gostd::json::{ToJson, marshal_with};
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// Hazard is a place where the document, after a plan, contradicts
/// itself: {"kind", "at", "new"}, with a reason where the kind has several
/// causes and a detail for a reader, whose wording may change. Kinds are
/// the format's (pptx: stale_connector, dangling_glue, group_frame,
/// inset_overflow, stale_picture) but for DEFECT. At is an address, a part
/// name with its leading slash, or DOCUMENT. New is set when the output
/// has an occurrence of the fault that the input did not have (mark_new).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Hazard {
    #[tag(json = "kind")]
    pub kind: String,
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "new")]
    pub new: bool,
    #[tag(json = "reason,omitempty")]
    pub reason: String,
    #[tag(json = "detail,omitempty")]
    pub detail: String,
}

/// MarkNew returns after with New set on each hazard the input did not
/// have (ruling C21): one on a unit the plan created (its output address
/// is in created: made fresh or as a copy), whatever the input held at
/// that address, since a created unit can take the address of one the
/// plan deleted; otherwise one whose kind and at are not in before. It
/// never fixes a hazard; it only says which ones the plan introduced.
pub fn mark_new(
    before: &[Hazard],
    after: &[Hazard],
    created: &BTreeMap<String, bool>,
) -> Vec<Hazard> {
    let had: HashSet<(&str, &str)> = before
        .iter()
        .map(|h| (h.kind.as_str(), h.at.as_str()))
        .collect();
    after
        .iter()
        .map(|h| {
            let new = created.get(&h.at).copied().unwrap_or(false)
                || !had.contains(&(h.kind.as_str(), h.at.as_str()));
            Hazard { new, ..h.clone() }
        })
        .collect()
}

/// Result is the engine side of a plan's edit result: what every format
/// returns. A format adds its own leading fields (pptx: the slide and the
/// units) through JSON's head.
///
/// (Go: `Result`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanResult {
    /// Base is the hash of the input document ("sha256:<hex>"); NewBase
    /// the hash of the file written ("" on a dry run). The format's CLI
    /// fills them in; "" leaves the key out.
    pub base: String,
    pub new_base: String,
    pub dry_run: bool,
    /// Saved is the file written ("" for a dry run).
    pub saved: String,
    /// Aliases maps each alias (without $) to the id it names.
    pub aliases: BTreeMap<String, String>,
    /// Changed holds the new and changed units, each as the format's JSON
    /// view shows it. Deleted lists removed units' input ids.
    pub changed: Vec<gostd::json::RawMessage>,
    pub deleted: Vec<String>,
    pub hazards: Vec<Hazard>,
    /// Parts lists the package parts the plan changed.
    pub parts: Vec<String>,
    /// Unchanged counts what the plan left as it was; None (no key) for a
    /// new document, which has no input to compare with.
    pub unchanged: Option<Unchanged>,
}

/// Unchanged counts what a plan left as it was.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::ToJson)]
pub struct Unchanged {
    /// The parts of the output whose bytes are the input's.
    #[tag(json = "parts")]
    pub parts: i64,
}

impl Unchanged {
    /// of counts the parts of pkg, a working copy after its plan, that are
    /// not in changed, the parts whose bytes the plan changed.
    pub fn of(pkg: &opc::Package, changed: &[String]) -> Unchanged {
        let changed: HashSet<String> = changed.iter().map(|p| opc::part_key(p)).collect();
        let kept = |name: &String| !changed.contains(&opc::part_key(name));
        Unchanged {
            parts: pkg.names().iter().filter(|name| kept(name)).count() as i64,
        }
    }
}

/// NewResult returns an empty result: every list empty, not nil, so that
/// the JSON shows [] and {}.
pub fn new_result() -> PlanResult {
    PlanResult::default()
}

/// Field is one leading key of a result's JSON.
#[derive(Clone)]
pub struct Field {
    pub key: String,
    pub value: Rc<dyn ToJson>,
}

impl Field {
    /// Returns the field of key and value.
    pub fn new(key: &str, value: impl ToJson + 'static) -> Field {
        Field {
            key: key.to_string(),
            value: Rc::new(value),
        }
    }
}

/// Writes v as JSON, HTML characters unescaped, as the whole document is.
fn enc<T: ToJson + ?Sized>(b: &mut Vec<u8>, v: &T) -> Result<()> {
    b.extend_from_slice(&marshal_with(v, false)?);
    Ok(())
}

/// Writes items, each already JSON, as a list with one item per line.
fn list<T: AsRef<[u8]>>(b: &mut Vec<u8>, items: impl IntoIterator<Item = T>) {
    b.push(b'[');
    let mut any = false;
    for it in items {
        b.extend_from_slice(if any { b",\n  " } else { b"\n  " });
        b.extend_from_slice(it.as_ref());
        any = true;
    }
    b.extend_from_slice(if any { b"\n ]" } else { b"]" });
}

impl PlanResult {
    /// JSON writes the result with one key per line, head first, and each
    /// changed unit and hazard on its own line.
    pub fn json(&self, head: &[Field]) -> Result<Vec<u8>> {
        let mut b = b"{".to_vec();
        let field = |b: &mut Vec<u8>, key: &str, value: &dyn ToJson| -> Result<()> {
            b.extend_from_slice(b"\n ");
            enc(b, key)?;
            b.extend_from_slice(b": ");
            enc(b, value)?;
            b.push(b',');
            Ok(())
        };
        if !self.base.is_empty() {
            field(&mut b, "base", &self.base)?;
        }
        for f in head {
            field(&mut b, &f.key, &*f.value)?;
        }
        if !self.new_base.is_empty() {
            field(&mut b, "new_base", &self.new_base)?;
        }
        b.extend_from_slice(b"\n \"dry_run\": ");
        enc(&mut b, &self.dry_run)?;
        if !self.saved.is_empty() {
            b.extend_from_slice(b",\n \"saved\": ");
            enc(&mut b, &self.saved)?;
        }
        b.extend_from_slice(b",\n \"aliases\": ");
        enc(&mut b, &self.aliases)?;
        b.extend_from_slice(b",\n \"changed\": ");
        list(&mut b, self.changed.iter().map(|c| &c.0));
        b.extend_from_slice(b",\n \"deleted\": ");
        enc(&mut b, &self.deleted)?;
        b.extend_from_slice(b",\n \"hazards\": ");
        let hazards = self
            .hazards
            .iter()
            .map(|h| marshal_with(h, false))
            .collect::<Result<Vec<_>>>()?;
        list(&mut b, hazards);
        b.extend_from_slice(b",\n \"parts\": ");
        enc(&mut b, &self.parts)?;
        if let Some(unchanged) = &self.unchanged {
            b.extend_from_slice(b",\n \"unchanged\": ");
            enc(&mut b, unchanged)?;
        }
        b.extend_from_slice(b"\n}\n");
        Ok(b)
    }
}
