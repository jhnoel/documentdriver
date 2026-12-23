use crate::*;
use docx_model as model;
use ooxml_tree::Node;
use std::rc::Rc;

/// sectionTarget is the section a section operation edits: its w:sectPr,
/// or none yet when the address names the body's implicit final section
/// (a body without a final w:sectPr), which ensure creates.
#[derive(Clone)]
pub(crate) struct SectionTarget {
    pub(crate) env: Rc<Env>,
    pub(crate) part: String,
    pub(crate) body: Node,
    pub(crate) sect: Option<Node>,
    /// n is the section's 1-based number, as read lists the sections.
    pub(crate) n: i64,
}

impl SectionTarget {
    /// label is the section's name in summaries and errors.
    pub(crate) fn label(&self) -> String {
        format!("section {}", self.n)
    }
}

impl Env {
    /// section resolves a section address of the main document (layout.rs
    /// ensure_sect_pr, sections.rs select): no address is section 1;
    /// section:<paraId> the section that paragraph ends; section:N the Nth w:sectPr in body order, the body's implicit final
    /// section (one more than the w:sectPr there are, when the body has no
    /// final w:sectPr) included, as read lists it; section:final the body's
    /// own; section:$name the section an earlier operation named. docxdriver
    /// counts the implicit final section in set_section_layout only, and
    /// refuses it in set_page_margins and set_first_page_mode unless the
    /// document has no w:sectPr at all; here every section op counts it.
    pub(crate) fn section(
        self: &Rc<Self>,
        at: Option<&SectionAddress>,
    ) -> gostd::Result<SectionTarget> {
        let (main, x) = self.main()?;
        let Some(body) = x.body() else {
            return Err(reject(
                "unreadable_target",
                "at",
                "the document has no body (w:body)",
            ));
        };
        let nodes = docx_view::sect_pr_nodes(&x);
        let final_ = model::child_w(body, "sectPr");
        let mut count = nodes.len() as i64;
        if final_.is_none() {
            count += 1; // the implicit final section
        }
        let mut t = SectionTarget {
            env: self.clone(),
            part: main,
            body,
            sect: None,
            n: 0,
        };
        let n = match at {
            None => 1,
            Some(at) => {
                if let Some(name) = at.alias() {
                    self.section_alias(&mut t, &nodes, final_, &name)?;
                    return Ok(t);
                }
                if let Some(id) = at.para_id() {
                    self.section_by_paragraph(&mut t, &nodes, &id)?;
                    return Ok(t);
                }
                match at.number().unwrap_or_default() {
                    (_, true) => count,
                    (n, _) if i64::from(n) > count => {
                        return Err(reject(
                            "not_found",
                            "at",
                            format!("section {n} not found (document has {count} sections)"),
                        ));
                    }
                    (n, _) => n.into(),
                }
            }
        };
        t.n = n;
        t.sect = usize::try_from(n - 1)
            .ok()
            .and_then(|i| nodes.get(i))
            .copied();
        Ok(t)
    }

    /// sectionByParagraph resolves "section:<paraId>": the section the
    /// paragraph with that id ends (its w:pPr carries the w:sectPr). A
    /// paragraph an earlier operation joined away is followed to the one it
    /// was joined into.
    pub(crate) fn section_by_paragraph(
        &self,
        t: &mut SectionTarget,
        nodes: &[Node],
        id: &str,
    ) -> gostd::Result<()> {
        let reg = self.work().registry();
        let mut id = id.to_string();
        let mut p = reg.paragraph(&id);
        for _ in 0..64 {
            if p.is_some() {
                break;
            }
            let Some(next) = reg.joined(&id) else { break };
            id = next;
            p = reg.paragraph(&id);
        }
        let Some(p) = p else {
            return Err(reject(
                "not_found",
                "at",
                format!("section not found: no paragraph {id} ends a section"),
            ));
        };
        let sect = model::child_w(p, "pPr").and_then(|ppr| model::child_w(ppr, "sectPr"));
        if let Some(i) = nodes.iter().position(|s| Some(*s) == sect) {
            (t.n, t.sect) = (i as i64 + 1, sect);
            return Ok(());
        }
        Err(reject(
            "not_found",
            "at",
            format!("section not found: paragraph {id} does not end a section"),
        ))
    }

    /// sectionAlias resolves a section an earlier operation named: the
    /// alias holds a section handle ("section:<paraId>" of the paragraph that
    /// ends the section, "section:final") or the paraId alone.
    pub(crate) fn section_alias(
        &self,
        t: &mut SectionTarget,
        nodes: &[Node],
        final_: impl Into<Option<Node>>,
        name: &str,
    ) -> gostd::Result<()> {
        let reg = self.work().registry();
        let v = reg
            .alias(name)
            .map_err(|err| reject("not_found", "at", err.to_string()))?;
        let handle = if v.starts_with("section:") {
            v
        } else {
            format!("section:{}", gostd::strings::to_upper(&v))
        };
        if handle == "section:final" && final_.into().is_none() {
            t.n = nodes.len() as i64 + 1;
            return Ok(());
        }
        let sect = reg
            .section(&handle)
            .map_err(|err| reject("not_found", "at", format!("section ${name}: {err}")))?;
        if let Some(i) = nodes.iter().position(|s| *s == sect) {
            (t.n, t.sect) = (i as i64 + 1, Some(sect));
            return Ok(());
        }
        Err(reject(
            "not_found",
            "at",
            format!("section ${name} no longer identifies a section"),
        ))
    }
}

impl SectionTarget {
    /// ensure returns the section's w:sectPr, creating the body's final one
    /// where the schema puts it when the section is the implicit final
    /// section. It refuses a w:sectPr that stands where the format has none
    /// (in a run): what it may hold there is not known.
    pub(crate) fn ensure(&mut self) -> gostd::Result<Node> {
        if let Some(sect) = self.sect {
            let place = sect.parent();
            if place == Some(self.body) || place.is_some_and(|p| model::is_w(p, "pPr")) {
                return Ok(sect);
            }
            return Err(unreadable(
                "at",
                format!("section {} cannot be changed", self.n),
                format!(
                    "its settings (w:sectPr) stand in {}, where the format has none",
                    place.map_or("no element".into(), |p| p.name().to_string())
                ),
            ));
        }
        let ws = self.env.work();
        ws.core().declare_container(&self.part, self.body);
        let h = ws.target(&self.part, "body", self.body);
        let sect = h.ensure_in(self.body, &docx_edit::w("sectPr"))?;
        self.sect = Some(sect);
        Ok(sect)
    }

    /// handle returns an editor over the section's w:sectPr, creating it
    /// first when needed.
    pub(crate) fn handle(&mut self) -> gostd::Result<(Rc<ooxml_edit::Handle>, Node)> {
        let sect = self.ensure()?;
        Ok((
            self.env.work().target(&self.part, &self.label(), sect),
            sect,
        ))
    }

    /// pendingChange returns the section's w:sectPrChange, or nil.
    pub(crate) fn pending_change(&self) -> Option<Node> {
        self.sect.and_then(|s| model::child_w(s, "sectPrChange"))
    }

    /// guardChange refuses a section with a pending property change the
    /// operation cannot fold into (layout.rs snapshot_section_properties and
    /// its callers): in track mode one by another author (the author's own
    /// keeps its snapshot, as Word folds one author's successive changes into
    /// one record); in direct mode, when anyChange is set, any (docxdriver's
    /// set_section_layout and set_first_page_mode refuse it; set_page_margins
    /// writes the margins beside it).
    pub(crate) fn guard_change(&self, any_change: bool) -> gostd::Result<()> {
        let Some(c) = self.pending_change() else {
            return Ok(());
        };
        if self.env.mode.0 == MODE_DIRECT {
            if any_change {
                return Err(reject(
                    "operation_failed",
                    "at",
                    format!(
                        "blocked in {}: the section already has a pending property change (w:sectPrChange); accept or reject it first",
                        self.label()
                    ),
                ));
            }
            return Ok(());
        }
        if model::attr_or(c, "author") != self.env.author {
            return Err(reject(
                "operation_failed",
                "at",
                format!(
                    "blocked in {}: the section already has a pending property change by another author; accept or reject it first",
                    self.label()
                ),
            ));
        }
        Ok(())
    }

    /// change runs mutate on the section's properties through the Reviser,
    /// which records a w:sectPrChange with the properties before the change
    /// in track mode (direct mode accepts it). It reports whether anything
    /// changed.
    pub(crate) fn change(
        &mut self,
        mutate: &mut dyn FnMut(&ooxml_edit::Handle, Node) -> gostd::Result<()>,
    ) -> gostd::Result<bool> {
        let (h, sect) = self.handle()?;
        self.env
            .reviser()
            .property(&h, sect, &mut || mutate(&h, sect))
    }
}

/// setW sets WordprocessingML attribute local of element n to value,
/// keeping the name the attribute already has (layout.rs set_attr, which
/// replaces an unqualified one too).
pub(crate) fn set_w(
    h: &ooxml_edit::Handle,
    n: Node,
    local: &str,
    value: &str,
) -> gostd::Result<()> {
    let name = qname(n, local);
    for a in n.attrs() {
        if a.name == local && a.name != name {
            h.remove_node_attr(n, a.name)?;
        }
    }
    if n.attr(&name).is_some_and(|v| v == value) {
        return Ok(());
    }
    h.set_node_attr(n, &name, value)
}

/// setTwips sets WordprocessingML length attribute local of element n to
/// v twips (setW) through model.FormatTwips: one already of that length
/// is left as it is stored, a universal measure ("1cm") included (Word
/// reads it rounded to the twip, as read shows it); a changed one is
/// written in the form it holds (a measure in points, a count as a
/// count), and a new one in the form of the part's conformance class
/// (Strict a universal measure in points, Transitional twips).
pub(crate) fn set_twips(h: &ooxml_edit::Handle, n: Node, local: &str, v: i64) -> gostd::Result<()> {
    let cur = model::attr(n, local);
    set_w(
        h,
        n,
        local,
        &model::format_twips(
            cur.as_deref().unwrap_or(""),
            cur.is_some(),
            model::is_strict(n),
            v,
        ),
    )
}

/// removeW removes WordprocessingML attribute local of element n, under
/// either spelling.
pub(crate) fn remove_w(
    h: &ooxml_edit::Handle,
    n: impl Into<Option<Node>>,
    local: &str,
) -> gostd::Result<()> {
    let Some(n) = n.into() else { return Ok(()) };
    for a in n.attrs() {
        if a.name == local || a.name == qname(n, local) {
            h.remove_node_attr(n, a.name)?;
        }
    }
    Ok(())
}

/// sectInt is the integer attribute local of sect's child tag (a twips
/// measure, a universal measure rounded to the twip), or def when sect
/// (nil for a section without one yet), the child or the attribute is
/// missing or not a number.
pub(crate) fn sect_int(sect: impl Into<Option<Node>>, tag: &str, local: &str, def: i64) -> i64 {
    sect.into()
        .and_then(|s| model::child_w(s, tag))
        .and_then(|n| model::attr(n, local))
        .and_then(|v| model::twips_measure(&v))
        .unwrap_or(def)
}
