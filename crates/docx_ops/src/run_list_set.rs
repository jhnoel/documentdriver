use crate::*;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

/// SetList is list.set (docxdriver's set_list).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct SetList {
    #[tag(
        json = "levels",
        default_ = "null",
        doc = "A new list with a format of its own for each level, the first item for level 1; in place of format."
    )]
    pub levels: Option<Vec<ListLevel>>,
    #[tag(
        json = "at",
        doc = "The body paragraphs that become list items, in order: one address or a nonempty list. In a list, $name of a list html stands for all its paragraphs."
    )]
    pub at: ParagraphTargets,
    #[tag(
        json = "num_id",
        default_ = "null",
        doc = "An existing list to join: the number in read's data-list."
    )]
    pub num_id: Option<Whole>,
    #[tag(
        json = "format",
        default_ = "null",
        enum_ = "bullet,decimal,lower_letter=lowerLetter,upper_letter=upperLetter,lower_roman=lowerRoman,upper_roman=upperRoman",
        schema = "w:ST_NumberFormat",
        doc = "A new list: bullets, or numbers of this kind."
    )]
    pub format: Option<ListFormat>,
    #[tag(
        json = "level",
        default_ = "1",
        doc = "The level of the items, 1 to 9."
    )]
    pub level: Whole,
    #[tag(
        json = "start",
        default_ = "null",
        doc = "The number the list starts at."
    )]
    pub start: Option<Whole>,
    #[tag(
        json = "remove",
        default_ = "false",
        doc = "Take the paragraphs out of their list; with at alone."
    )]
    pub remove: bool,
}

impl Spec for SetList {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opListSet is list.set's entry in the operation table.
pub(crate) fn op_list_set() -> OpDef {
    OpDef {
        name: "list.set".into(),
        new: Some(Rc::new(|| {
            Box::new(SetList {
                level: Whole(1),
                ..Default::default()
            })
        })),
        rules: set_list_rules(),
        ..Default::default()
    }
}

impl SetList {
    /// Run sets the list membership of paragraphs of the main document
    /// (lists.rs set_list): into an existing list instance (num_id, at a
    /// level it defines), into a new definition (format or levels), or out of
    /// any list (remove: w:numId 0, which ends inherited membership too).
    /// Definitions are only appended, never changed: a start, or a tracked
    /// change joining an instance nothing refers to yet, gets a clone of the
    /// instance (with a w:startOverride for a start), so rejecting takes back
    /// only what the change added. Each paragraph's change is a tracked
    /// paragraph property change; direct mode accepts it.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let (part, x) = env.main()?;
        let mut targets: Vec<(Node, String)> = Vec::new();
        let mut seen = HashSet::new();
        for (i, at) in self.at.items.iter().enumerate() {
            let field = self.at.field(i);
            let (p, id) = env
                .body_paragraph(at, "list.set")
                .map_err(|err| amend_rejection(err, |r| r.field = field.clone()))?;
            if !seen.insert(p) {
                return Err(reject(
                    "invalid_operation",
                    &field,
                    format!("list.set names paragraph {id} twice"),
                ));
            }
            if docx_model::child_w(p, "pPr")
                .is_some_and(|ppr| docx_model::child_w(ppr, "pPrChange").is_some())
            {
                return Err(reject(
                    "operation_failed",
                    &field,
                    format!(
                        "paragraph {id} has a pending paragraph property revision; settle it first"
                    ),
                ));
            }
            targets.push((p, id));
        }
        let mut assigned = "0".to_string();
        if !self.remove {
            if let (Some(num_id), Ok(None)) = (self.num_id, env.work().numbering_part()) {
                // An instance is looked up, never made: no part to add.
                return Err(reject(
                    "not_found",
                    "num_id",
                    format!(
                        "list.set num_id {} does not exist (the document has no numbering part)",
                        num_id.0
                    ),
                ));
            }
            let (numbering, nh, root) = env.numbering_tree()?;
            assigned = env.list_instance(self, &x, &part, &numbering, &nh, root)?;
        }
        for (p, id) in &targets {
            let h = env
                .work()
                .core()
                .range(&part, &format!("list.set at {id}"), *p, *p)?;
            let ppr = h.ensure_in(*p, &docx_edit::w("pPr"))?;
            env.reviser().property(&h, ppr, &mut || {
                membership(&h, ppr, &assigned, self.level, self.remove)
            })?;
            env.sync_adoption(&part, *p)?;
        }
        Ok(())
    }
}

/// membership replaces only the list membership in w:pPr ppr: w:ilvl and
/// w:numId (no w:ilvl when the paragraph leaves its list); its other
/// properties stay.
pub(crate) fn membership(
    h: &ooxml_edit::Handle,
    ppr: Node,
    num_id: &str,
    level: Whole,
    remove: bool,
) -> std::result::Result<(), gostd::Error> {
    let np = h.ensure_in(ppr, &docx_edit::w("numPr"))?;
    if remove {
        if let Some(l) = docx_model::child_w(np, "ilvl") {
            h.remove_node(l)?;
        }
    } else {
        set_val(h, np, "ilvl", &stored_level(level))?;
    }
    set_val(h, np, "numId", num_id)
}

/// stored_level is the w:ilvl of a level a plan counts from 1.
fn stored_level(level: Whole) -> String {
    level.0.saturating_sub(1).to_string()
}

/// setVal gives element e's child w:local the w:val value.
pub(crate) fn set_val(
    h: &ooxml_edit::Handle,
    e: impl Into<Option<Node>>,
    local: &str,
    value: &str,
) -> std::result::Result<(), gostd::Error> {
    let c = h.ensure_in(e, &docx_edit::w(local.to_string()))?;
    h.set_node_attr(c, &qname(c, "val"), value)
}

impl Env {
    /// numberingTree is the numbering part, added empty when there is none; a
    /// part that cannot be read is the op's unreadable target (W10).
    pub(crate) fn numbering_tree(
        &self,
    ) -> std::result::Result<(String, Rc<ooxml_edit::Handle>, Node), gostd::Error> {
        let msg = "the document's list definitions (numbering) cannot be read";
        match docx_build::numbering(self.work()) {
            Ok((part, h, Some(root))) => Ok((part, h, root)),
            Ok((part, _, None)) => {
                Err(unreadable("", msg, root_fault(&part, None, "root element")))
            }
            Err(err) if is_rejection(&err) => Err(err),
            Err(err) => Err(unreadable("", msg, fault_text(&err))),
        }
    }

    /// listInstance returns the w:numId the paragraphs join, writing what it
    /// needs into the numbering part.
    pub(crate) fn list_instance(
        &self,
        o: &SetList,
        x: &docx_model::XML,
        main_part: &str,
        numbering: &str,
        h: &ooxml_edit::Handle,
        root: Node,
    ) -> std::result::Result<String, gostd::Error> {
        let mut nums: HashMap<String, Node> = HashMap::new();
        let mut abstracts: HashMap<String, Node> = HashMap::new();
        for c in root.elements() {
            if docx_model::is_w(c, "num") {
                nums.insert(docx_model::attr_or(c, "numId").into_owned(), c);
            } else if docx_model::is_w(c, "abstractNum") {
                abstracts.insert(docx_model::attr_or(c, "abstractNumId").into_owned(), c);
            }
        }
        let level = stored_level(o.level);
        let Some(num_id) = o.num_id else {
            let num = self.work().num_id(numbering)?;
            let abs = self.work().abstract_num_id(numbering)?;
            docx_build::new_list(h, root, &num, &abs, &o.new_levels())?;
            return Ok(num);
        };
        let id = num_id.0.to_string();
        let Some(&existing) = nums.get(&id) else {
            return Err(reject(
                "not_found",
                "num_id",
                format!("list.set num_id {id} does not exist"),
            ));
        };
        let definition = docx_model::child_w(existing, "abstractNumId")
            .and_then(|a| abstracts.get(&*docx_model::attr_or(a, "val")).copied());
        let defined = definition.is_some_and(|def| {
            def.elements()
                .into_iter()
                .any(|l| docx_model::is_w(l, "lvl") && docx_model::attr_or(l, "ilvl") == level)
        }) || existing.elements().into_iter().any(|ov| {
            docx_model::is_w(ov, "lvlOverride")
                && docx_model::attr_or(ov, "ilvl") == level
                && docx_model::child_w(ov, "lvl").is_some()
        });
        if !defined {
            return Err(reject(
                "operation_failed",
                "level",
                format!("level {} is not defined by list {id}", o.level.0),
            ));
        }
        let mut own_instance = false;
        if self.mode.0 == MODE_TRACK && o.start.is_none() {
            // A tracked change joining an instance nothing refers to yet gets
            // its own clone: rejecting takes back only what the change added.
            let mut roots: Vec<Node> = x.root().into_iter().collect();
            roots.extend(self.word_parts(main_part, numbering));
            let refs = docx_revise::referenced_num_ids(&roots);
            own_instance = !refs.get(&id).copied().unwrap_or(false);
        }
        if o.start.is_none() && !own_instance {
            return Ok(id);
        }
        // Clone the instance, never change a shared definition.
        let num = self.work().num_id(numbering)?;
        let clone = h.workspace().copy(existing)?;
        let cleanup = root
            .elements()
            .into_iter()
            .rfind(|c| docx_model::is_w(*c, "numIdMacAtCleanup"));
        h.place_at(root, clone, cleanup)?;
        h.set_node_attr(clone, &qname(clone, "numId"), &num)?;
        let Some(start) = o.start else { return Ok(num) };
        let over = clone.elements().into_iter().rfind(|c| {
            docx_model::is_w(*c, "lvlOverride") && docx_model::attr_or(*c, "ilvl") == level
        });
        let over = match over {
            Some(over) => over,
            None => {
                let frag = format!(r#"<w:lvlOverride w:ilvl="{level}"/>"#);
                let ns = BTreeMap::from([("w".to_string(), docx_model::NSW.to_string())]);
                let msg = "ops: a level override did not parse";
                let nodes = h
                    .workspace()
                    .parse(clone, frag.as_bytes(), &ns)
                    .map_err(|err| gostd::errorf!(wrap err; "{msg}\n{err}"))?;
                let [node] = nodes[..] else {
                    return Err(gostd::errors::new(msg));
                };
                h.place_at(clone, node, None)?;
                node
            }
        };
        set_val(h, over, "startOverride", &start.0.to_string())?;
        Ok(num)
    }
}

impl SetList {
    /// newLevels are the levels of a new definition (lists.rs): levels as
    /// given, or nine of format (decimal by default) labelled "•" or "%N.",
    /// the selected level starting at start.
    pub(crate) fn new_levels(&self) -> Vec<docx_build::ListLevel> {
        let selected = |i: usize| self.start.filter(|_| i as i64 + 1 == self.level.int());
        if let Some(levels) = &self.levels {
            return levels
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let mut b = docx_build::ListLevel {
                        format: l.format.0.clone(),
                        label: l.label.clone(),
                        restart_after: l.restart_after.map_or(-1, |r| r.int() - 1),
                        indent_left: l.indent_left.map(|v| v.0),
                        indent_right: l.indent_right.map(|v| v.0),
                        first_line: l.first_line_indent.map(|v| v.0),
                        marker_bold: l.marker_bold,
                        marker_italic: l.marker_italic,
                        marker_font: l.marker_font.clone().unwrap_or_default(),
                        marker_color: l.marker_color.as_ref().map_or("", cli::Rgb::digits).into(),
                        ..Default::default()
                    };
                    if let Some(start) = l.start.or_else(|| selected(i)) {
                        b.set_start(start.0 as u32);
                    }
                    b
                })
                .collect();
        }
        let format = self.format.as_ref().map_or("decimal", |f| &f.0);
        (0..9)
            .map(|i| {
                let label = if format == "bullet" {
                    "•".to_string()
                } else {
                    format!("%{}.", i + 1)
                };
                let mut b = docx_build::ListLevel {
                    format: format.to_string(),
                    label,
                    restart_after: -1,
                    ..Default::default()
                };
                if let Some(start) = selected(i) {
                    b.set_start(start.0 as u32);
                }
                b
            })
            .collect()
    }
}
