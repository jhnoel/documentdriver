use crate::*;
use docx_edit::w;
use docx_html::escape_attr;
use docx_model::is_w;
use ooxml_tree::Node;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

/// ListLevel is one level of a new numbering definition, as list.set's
/// levels field gives it; the zero value of a field means "the template's".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ListLevel {
    pub format: String,
    pub label: String,
    pub start: u32,
    /// StartsAtZero tells a level that starts at 0 from one that leaves
    /// its start to the template (Start 0 alone).
    pub starts_at_zero: bool,
    /// RestartAfter is the 0-based level after which numbering restarts,
    /// -1 for none.
    pub restart_after: i64,
    /// Indent: left, right and first-line (negative: hanging) in twips;
    /// nil for none.
    pub indent_left: Option<i64>,
    pub indent_right: Option<i64>,
    pub first_line: Option<i64>,
    /// Marker formatting: nil for none.
    pub marker_bold: Option<bool>,
    pub marker_italic: Option<bool>,
    pub marker_font: String,
    pub marker_color: String,
}

impl ListLevel {
    /// SetStart sets the number the level starts at, 0 included.
    pub fn set_start(&mut self, n: u32) {
        (self.start, self.starts_at_zero) = (n, n == 0);
    }
}

/// TemplateLevels are the nine levels of a new list of format starting at
/// start: those of a list in html, and of list.set with format.
pub fn template_levels(format: &str, start: u32) -> Vec<ListLevel> {
    (0..i64::from(MAX_LEVELS))
        .map(|i| ListLevel {
            format: format.into(),
            label: template_label(format, i),
            start,
            restart_after: -1,
            indent_left: Some((i + 1) * 720),
            first_line: Some(-360),
            ..Default::default()
        })
        .collect()
}

/// templateLabel is the template's level text of level i of format: "•"
/// for bullets, nothing for the none format (whose level text is shown
/// as it is), and "%N." for the others.
pub(crate) fn template_label(format: &str, i: i64) -> String {
    match format {
        "bullet" => "•".into(),
        "none" => String::new(),
        _ => format!("%{}.", i + 1),
    }
}

/// NewList writes a numbering definition with levels into root, the
/// numbering part's root (held by h): a w:abstractNum with id abstractID
/// and a w:num with id numID naming it.
pub fn new_list(
    h: &ooxml_edit::Handle,
    root: Node,
    num_id: &str,
    abstract_id: &str,
    levels: &[ListLevel],
) -> std::result::Result<(), gostd::Error> {
    let (abs, num) = list_nodes(h, root, num_id, abstract_id, levels)?;
    let (first_num, cleanup) = numbering_slots(root);
    place_list(h, root, abs, num, first_num, cleanup)?;
    Ok(())
}

/// listNodes parses a definition's abstractNum and num, detached, for
/// placement in root, its level indents named as root's conformance
/// class spells them (model.Side: w:start and w:end in a Strict part).
pub(crate) fn list_nodes(
    h: &ooxml_edit::Handle,
    root: Node,
    num_id: &str,
    abstract_id: &str,
    levels: &[ListLevel],
) -> std::result::Result<(Node, Node), gostd::Error> {
    let mut b = format!(
        r#"<w:abstractNum w:abstractNumId="{abstract_id}"><w:multiLevelType w:val="multilevel"/>"#
    );
    for (i, l) in levels.iter().enumerate() {
        let start = if l.start == 0 && !l.starts_at_zero {
            1
        } else {
            l.start
        };
        b += &format!(
            r#"<w:lvl w:ilvl="{i}"><w:start w:val="{start}"/><w:numFmt w:val="{}"/>"#,
            escape_attr(&l.format)
        );
        if l.restart_after >= 0 {
            b += &format!(r#"<w:lvlRestart w:val="{}"/>"#, l.restart_after + 1);
        }
        b += &format!(r#"<w:lvlText w:val="{}"/>"#, escape_attr(&l.label));
        if l.indent_left.is_some() || l.indent_right.is_some() || l.first_line.is_some() {
            b += "<w:pPr><w:ind";
            for (side, v) in [("left", l.indent_left), ("right", l.indent_right)] {
                if let Some(v) = v {
                    b += &format!(
                        r#" w:{}="{}""#,
                        docx_model::side(root, side),
                        docx_model::new_twips(root, v)
                    );
                }
            }
            if let Some(v) = l.first_line {
                if v < 0 {
                    b += &format!(
                        r#" w:hanging="{}""#,
                        docx_model::new_twips(root, v.wrapping_neg())
                    );
                } else {
                    b += &format!(r#" w:firstLine="{}""#, docx_model::new_twips(root, v));
                }
            }
            b += "/></w:pPr>";
        }
        if l.marker_bold.is_some()
            || l.marker_italic.is_some()
            || !l.marker_font.is_empty()
            || !l.marker_color.is_empty()
        {
            b += "<w:rPr>";
            if !l.marker_font.is_empty() {
                let f = escape_attr(&l.marker_font);
                b += &format!(r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}"/>"#);
            }
            for (local, v) in [("b", l.marker_bold), ("i", l.marker_italic)] {
                if let Some(v) = v {
                    b += &format!(r#"<w:{local} w:val="{}"/>"#, u8::from(v));
                }
            }
            if !l.marker_color.is_empty() {
                b += &format!(r#"<w:color w:val="{}"/>"#, escape_attr(&l.marker_color));
            }
            b += "</w:rPr>";
        }
        b += "</w:lvl>";
    }
    b += "</w:abstractNum>";
    b += &format!(r#"<w:num w:numId="{num_id}"><w:abstractNumId w:val="{abstract_id}"/></w:num>"#);
    let failed = gostd::errors::new("build: a numbering definition did not parse");
    match h.workspace().parse(root, b.as_bytes(), ns_w()) {
        Ok(nodes) => match nodes[..] {
            [abs, num] => Ok((abs, num)),
            _ => Err(failed),
        },
        Err(err) => Err(gostd::errors::join(vec![failed.clone(), err]).unwrap_or(failed)),
    }
}

/// numberingSlots are the places CT_Numbering gives new definitions: every
/// abstractNum before every num (before the first num), numIdMacAtCleanup
/// last (a new num goes before it); nil for none.
pub(crate) fn numbering_slots(root: Node) -> (Option<Node>, Option<Node>) {
    let (mut first_num, mut cleanup) = (None, None);
    for c in root.elements_seq() {
        if first_num.is_none() && is_w(c, "num") {
            first_num = Some(c);
        } else if is_w(c, "numIdMacAtCleanup") {
            cleanup = Some(c);
        }
    }
    (first_num, cleanup)
}

/// placeList places a definition's abstractNum and num in root at the
/// slots numberingSlots found, and returns the first num as it then
/// stands (num, when there was none).
pub(crate) fn place_list(
    h: &ooxml_edit::Handle,
    root: Node,
    abs: Node,
    num: Node,
    first_num: Option<Node>,
    cleanup: Option<Node>,
) -> std::result::Result<Node, gostd::Error> {
    h.place_at(root, abs, first_num.or(cleanup))?;
    h.place_at(root, num, cleanup)?;
    Ok(first_num.unwrap_or(num))
}

/// Membership gives paragraph p (held by h) list membership: w:numPr with
/// w:ilvl level and w:numId numID, where the schema puts them.
pub fn membership(
    h: &ooxml_edit::Handle,
    p: Node,
    num_id: &str,
    level: u32,
) -> std::result::Result<(), gostd::Error> {
    let ppr = h.ensure_in(p, &w("pPr"))?;
    let np = h.ensure_in(ppr, &w("numPr"))?;
    for (local, v) in [("ilvl", &level.to_string()[..]), ("numId", num_id)] {
        let c = h.ensure_in(np, &w(local))?;
        h.set_node_attr(c, &wq(c, "val"), v)?;
    }
    Ok(())
}

/// NewListFn writes a definition of levels into the numbering part, with
/// the w:numId given when it is free, and returns its w:numId (Lists.New).
pub type NewListFn = dyn Fn(&str, &[ListLevel]) -> std::result::Result<String, gostd::Error>;

/// Lists gives the paragraphs of one lowering their numbering. Unplanned,
/// each HTML list (by its id in the parsed items) gets a definition of
/// its own, of the template levels for its format and start, the first
/// time a paragraph of it is built. Planned (Plan, create), the lists of
/// one data-list, and those nested in their items without one, share one
/// definition whose levels are the formats,
/// starts and level texts the plan derived, and whose w:numId is the
/// data-list value where the part can give it; every planned definition
/// is written on the first paragraph, those keeping their data-list
/// first, so a new id never takes one a later data-list names.
#[derive(Clone, Default)]
pub struct Lists {
    /// New writes a definition of levels into the numbering part, with
    /// w:numId numID when that is given and free, and returns its w:numId.
    pub new: Option<Rc<NewListFn>>,
    /// ids are the w:numIds given, by definition key; none before the
    /// first paragraph.
    pub(crate) ids: Option<HashMap<String, String>>,
    /// plan are the levels of each planned definition; none unplanned.
    pub(crate) plan: Option<HashMap<String, Vec<ListLevel>>>,
    pub(crate) order: Vec<String>,
    /// homes are the definition keys of the planned lists, by list id.
    pub(crate) homes: HashMap<u32, String>,
    /// join holds the data-list values that join a list the document
    /// defines (Join): their paragraphs take that w:numId.
    pub(crate) join: BTreeSet<String>,
    /// styled maps a joining paragraph style to the membership it gives
    /// (Join).
    pub(crate) styled: BTreeMap<String, String>,
}

impl Lists {
    /// Apply gives paragraph p the membership a's list asks for; nothing for a
    /// paragraph outside a list.
    pub fn apply(
        &mut self,
        h: &ooxml_edit::Handle,
        p: Node,
        a: &docx_html::ParaAttrs,
    ) -> std::result::Result<(), gostd::Error> {
        if !a.list.ok {
            return Ok(());
        }
        let Some(new) = self.new.clone() else {
            return Err(unsupported("ol"));
        };
        let list = &a.list.v;
        if list.key.ok && self.join.contains(&list.key.v) {
            let s = style_of(a);
            if !s.is_empty()
                && self.styled.get(&s) == Some(&membership_key(&list.key.v, list.level))
            {
                return Ok(()); // the style gives it, as read showed
            }
            return membership(h, p, &list.key.v, list.level);
        }
        if self.ids.is_none() {
            self.ids = Some(HashMap::new());
            self.write_plan(&*new)?;
        }
        let key = if self.plan.is_some() {
            self.homes.get(&list.id).cloned()
        } else {
            None
        };
        let key = key.unwrap_or_else(|| own_key(list));
        let id = match self.ids.as_ref().and_then(|ids| ids.get(&key)) {
            Some(id) => id.clone(),
            None => {
                let mut levels = template_levels(&list.format, list.start);
                if list.level_text.ok
                    && let Some(l) = levels.get_mut(list.level as usize)
                {
                    // A new list takes its data-level-text (ruling B18).
                    l.label = list.level_text.v.clone();
                }
                let id = new("", &levels)?;
                self.ids.get_or_insert_default().insert(key, id.clone());
                id
            }
        };
        membership(h, p, &id, list.level)
    }

    /// writePlan writes every planned definition: first those whose
    /// data-list is a w:numId, with it, then the others.
    pub(crate) fn write_plan(&mut self, new: &NewListFn) -> std::result::Result<(), gostd::Error> {
        for keep in [true, false] {
            for key in &self.order {
                let want = key.strip_prefix('=').unwrap_or_default();
                if num_id_value(want).is_some() != keep {
                    continue;
                }
                let levels = self
                    .plan
                    .as_ref()
                    .and_then(|p| p.get(key))
                    .map_or(&[][..], |l| l);
                let id = new(want, levels)?;
                self.ids.get_or_insert_default().insert(key.clone(), id);
            }
        }
        Ok(())
    }
}
