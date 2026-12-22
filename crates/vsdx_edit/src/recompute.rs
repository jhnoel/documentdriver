use crate::*;
use gostd::strconv::{atoi, itoa};
use gostd::strings::trim_space;
use gostd::{Result, errorf};
use ooxml_tree::Node;
use ooxml_xmlscan::escape_attr;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use vsdx_sheet::Key;
use vsdx_vsd as vsd;

impl Workspace {
    /// RecomputeShape rewrites, in dependency order, the dependents of the
    /// cells changed on the page shape at shape (decision c-R, chunk RC1).
    /// The dependents are the transitive closure over same-shape references
    /// of the shape's effective cells: its own stored cells plus, for cells
    /// it does not store, its master shape's (an unreadable master
    /// contributes no formulas, as inherit resolves it). A formula that
    /// names a changed cell through a qualified reference (Sheet.5!Width)
    /// also collects its cell: it cannot be evaluated, so it is reported
    /// stale below.
    ///
    /// If every dependent's formula is in the closed grammar of formula,
    /// each dependent's V is rewritten with its recomputed value
    /// (vsd.FormatInches), keeping any local formula. A dependent the
    /// shape does not store is materialised locally as
    /// <Cell N=.. V=.. F="Inh"/> (with its U when it has one), creating the
    /// Section and Row it lives in when the shape stores none. The
    /// result is an empty stale list.
    ///
    /// If any dependent is outside the grammar (a function such as GUARD,
    /// another shape's or the page's reference), evaluation fails or a
    /// dependency cycle is found, nothing is rewritten and stale lists
    /// every dependent, in the shape's stored order then the master's, as
    /// "<shape> <cell reference>" (page0/s2 LocPinX, page0/s2
    /// Geometry1.X2): the caller falls back to S for this shape.
    ///
    /// A missing shape is an ErrNotFound error.
    pub fn recompute_shape(
        self: &Rc<Self>,
        shape: &str,
        changed: &[String],
    ) -> Result<Vec<String>> {
        self.recompute_shape_fixed(shape, changed, &[])
    }

    /// RecomputeShapeFixed is RecomputeShape with cells fixed: cells the
    /// caller left as they were and takes as given. A fixed cell is never
    /// a dependent, so a formula of it that names a changed cell (a group
    /// child's Sheet.3!Height*0.5, whose bare Height the qualified
    /// reference also collects) is neither rewritten nor reported stale;
    /// and, not being changed, its own dependents are not recomputed for
    /// it, so a stale cached value of the input that only depends on it
    /// keeps its bytes. A name in both lists counts as changed.
    pub fn recompute_shape_fixed(
        self: &Rc<Self>,
        shape: &str,
        changed: &[String],
        fixed: &[String],
    ) -> Result<Vec<String>> {
        let a = vsd::parse(shape).map_err(wrap_edit)?;
        if a.kind != vsd::KIND_SHAPE || a.in_master {
            return Err(errorf!(
                "vsdx edit: {shape}: want a page shape address (page0/s5)"
            ));
        }
        if changed.iter().any(|name| trim_space(name).is_empty()) {
            return Err(errorf!("vsdx edit: a changed cell has no name"));
        }
        if changed.is_empty() {
            return Ok(Vec::new());
        }
        let (part, root) = self.page_root(&page_of(&a))?;
        let Some(shape_node) = self.shape_in(&part, root, a.shape, a.dup) else {
            return Err(not_found_at(shape));
        };
        let master_sheet = self
            .recompute_master_shape(shape_node)
            .and_then(|ms| ms.sheet.borrow().clone());
        let master_node = master_sheet.and_then(|s| s.node);
        let (local, local_del) = recompute_stored(shape_node);
        let (master, _) = recompute_stored(master_node);
        let cells = recompute_effective(&local, &master, &local_del);
        // The refs are looked up often: spell each lower-case once.
        let low_refs: Vec<String> = cells.iter().map(|c| ascii::lower(&c.ref_)).collect();
        let mut ref_index = BTreeMap::new();
        let mut key_index = BTreeMap::new();
        for (i, c) in cells.iter().enumerate() {
            ref_index.insert(low_refs[i].clone(), i);
            key_index.insert(c.key.clone(), i);
        }
        let mut changed_idx: HashSet<usize> = fixed
            .iter()
            .filter_map(|name| recompute_index(&ref_index, &key_index, trim_space(name)))
            .collect();
        let mut closure: HashSet<String> = HashSet::new();
        let mut queue: VecDeque<String> = VecDeque::with_capacity(changed.len());
        for name in changed {
            let name = trim_space(name);
            let low = ascii::lower(name);
            if closure.insert(low.clone()) {
                queue.push_back(low);
            }
            let Some(i) = recompute_index(&ref_index, &key_index, name) else {
                continue;
            };
            changed_idx.insert(i);
            if closure.insert(low_refs[i].clone()) {
                queue.push_back(low_refs[i].clone());
            }
        }
        // Reverse edges from a formula's own reference tokens (formula.Lex,
        // so a GUARD(Width) or a qualified Sheet.5!Width still collects its
        // cell), and forward edges to the cells a bare reference names.
        let mut rev: HashMap<String, Vec<usize>> = HashMap::new();
        let mut fwd: Vec<Vec<usize>> = vec![Vec::new(); cells.len()];
        for (i, c) in cells.iter().enumerate() {
            if !c.has_formula {
                continue;
            }
            for tok in vsdx_formula::lex(&c.formula) {
                if tok.kind != vsdx_formula::Kind::Ref {
                    continue;
                }
                if let Some(j) = tok.text.rfind('!') {
                    rev.entry(ascii::lower(&tok.text[j + 1..]))
                        .or_default()
                        .push(i);
                    continue;
                }
                let low = ascii::lower(tok.text);
                if let Some(&idx) = ref_index.get(&low) {
                    fwd[i].push(idx);
                }
                rev.entry(low).or_default().push(i);
            }
        }
        let mut dependent = vec![false; cells.len()];
        while let Some(name) = queue.pop_front() {
            for &i in rev.get(&name).map_or(&[][..], Vec::as_slice) {
                if dependent[i] || changed_idx.contains(&i) {
                    continue;
                }
                dependent[i] = true;
                if closure.insert(low_refs[i].clone()) {
                    queue.push_back(low_refs[i].clone());
                }
            }
        }
        let n = cells.len();
        let mut ev = RecomputeEval {
            cells,
            fwd,
            dependent,
            ref_index,
            values: vec![0.0; n],
            done: vec![false; n],
        };
        let evaluated = ev.run();
        let dependents = || {
            ev.cells
                .iter()
                .enumerate()
                .filter(|(i, _)| ev.dependent[*i])
        };
        if !evaluated {
            return Ok(dependents()
                .map(|(_, c)| format!("{shape} {}", c.ref_))
                .collect());
        }
        let mut rw = new_recompute_writer(self, &part, shape, shape_node);
        for (i, c) in dependents() {
            let v = vsd::format_inches(ev.values[i]);
            match &c.local {
                Some(local) => rw.h.set_node_attr(local.node, "V", &v).map_err(wrap_edit)?,
                None => rw.materialise(c, &v)?,
            }
        }
        Ok(Vec::new())
    }
}

/// recomputeIndex returns the index in RecomputeShape's effective
/// cells of the cell name (trimmed): by its reference name (refIndex,
/// lower-cased keys), else by the sheet key it parses to (keyIndex).
/// It reports false for a cell the shape does not have.
pub(crate) fn recompute_index(
    ref_index: &BTreeMap<String, usize>,
    key_index: &BTreeMap<Key, usize>,
    name: &str,
) -> Option<usize> {
    if let Some(&i) = ref_index.get(&ascii::lower(name)) {
        return Some(i);
    }
    key_index.get(&recompute_parse_ref(name)?).copied()
}

impl Workspace {
    /// recomputeMasterShape returns the master shape of shapeNode, through
    /// inherit: its own Master and MasterShape, and for a group child the
    /// Master of the nearest ancestor shape that stores one. It returns
    /// nil when the shape has no master or the master cannot be read.
    pub(crate) fn recompute_master_shape(
        &self,
        shape_node: Node,
    ) -> Option<Rc<vsdx_inherit::Shape>> {
        let is = vsdx_inherit::Shape::default();
        set_master_ids(&is, shape_node);
        if !is.has_master.get() {
            return None;
        }
        vsdx_inherit::new(&self.doc).master_shape(Some(&is))
    }
}

/// recomputeStoredCell is one cell as one sheet stores it: its key and
/// its node and attributes. The stored cells of a sheet are read by
/// recomputeStored, which mirrors sheet.Index's keys and first-wins
/// duplicates; the merge with a master is recomputeEffective's.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RecomputeStoredCell {
    pub(crate) key: vsdx_sheet::Key,
    pub(crate) node: Node,
    pub(crate) v: String,
    pub(crate) has_v: bool,
    pub(crate) u: String,
    pub(crate) f: String,
    pub(crate) has_f: bool,
}

/// recomputeCell is one effective cell of a shape: the merged local and
/// master stored cells, its reference name, its effective formula, its
/// display unit and its numeric value when its stored V is one.
#[derive(Clone, Default)]
pub(crate) struct RecomputeCell {
    pub(crate) key: vsdx_sheet::Key,
    pub(crate) ref_: String,
    pub(crate) local: Option<Rc<RecomputeStoredCell>>,
    pub(crate) master: Option<Rc<RecomputeStoredCell>>,
    pub(crate) formula: String,
    pub(crate) has_formula: bool,
    pub(crate) u: String,
    pub(crate) value: f64,
    pub(crate) has_value: bool,
}

/// recomputeStored returns the stored cells of the sheet at el in
/// document order and the keys of the sections and rows it deletes
/// with Del="1" (keyed as sheet.Sheet keys them, with Cell ""). Cells
/// of a deleted section or row are not returned, and a repeated key
/// keeps its first cell, as sheet.Index does.
pub(crate) fn recompute_stored(
    el: impl Into<Option<Node>>,
) -> (Vec<Rc<RecomputeStoredCell>>, BTreeMap<Key, bool>) {
    let mut out = Vec::new();
    let mut del = BTreeMap::new();
    let Some(el) = el.into() else {
        return (out, del);
    };
    let mut seen: HashSet<Key> = HashSet::new();
    let mut add = |node: Node, key: Key| {
        if !seen.insert(key.clone()) {
            return;
        }
        let (v, f) = (node.attr("V"), node.attr("F"));
        out.push(Rc::new(RecomputeStoredCell {
            key,
            node,
            has_v: v.is_some(),
            v: v.unwrap_or_default().into_owned(),
            u: node.attr("U").unwrap_or_default().into_owned(),
            has_f: f.is_some(),
            f: f.unwrap_or_default().into_owned(),
        }));
    };
    let name_of = |n: Node| n.attr("N").filter(|n| !n.is_empty());
    let deleted = |n: Node| n.attr("Del").as_deref() == Some("1");
    for c in el.elements_seq() {
        match c.local() {
            vsd::ELEM_CELL => {
                if let Some(name) = name_of(c) {
                    add(c, vsdx_sheet::shape_cell(name.clone()));
                }
            }
            vsd::ELEM_SECTION => {
                let Some(name) = name_of(c) else { continue };
                let section_ix = recompute_ix(c);
                if section_ix == -2 {
                    continue;
                }
                let sec_key = Key {
                    section: name,
                    section_ix,
                    row_ix: -1,
                    ..Key::default()
                };
                if deleted(c) {
                    del.insert(sec_key, true);
                    continue;
                }
                for sub in c.elements_seq() {
                    match sub.local() {
                        vsd::ELEM_CELL => {
                            if let Some(name) = name_of(sub) {
                                add(sub, sec_key.with_cell(name.clone()));
                            }
                        }
                        vsd::ELEM_ROW => {
                            let Some((row, row_ix)) = recompute_row_id(sub) else {
                                continue;
                            };
                            let row_key = Key {
                                row,
                                row_ix,
                                ..sec_key.clone()
                            };
                            if deleted(sub) {
                                del.insert(row_key, true);
                                continue;
                            }
                            for cell in sub.elements_seq().filter(|c| c.local() == vsd::ELEM_CELL) {
                                if let Some(name) = name_of(cell) {
                                    add(cell, row_key.with_cell(name.clone()));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    (out, del)
}

/// recomputeIX returns the IX attribute of el as an index: -1 when it
/// has none, -2 when it does not parse (a key that matches nothing).
pub(crate) fn recompute_ix(el: Node) -> i64 {
    match el.attr("IX") {
        None => -1,
        Some(v) => atoi(&v).ok().filter(|n| *n >= 0).unwrap_or(-2),
    }
}

/// recomputeRowID returns the name and index of a Row element: a named
/// row has its name and index -1, an indexed row an empty name and
/// its index. It reports false when the row has neither.
pub(crate) fn recompute_row_id(row: Node) -> Option<(vsdx_sheet::Text, i64)> {
    if let Some(n) = row.attr("N").filter(|n| !n.is_empty()) {
        return Some((n, -1));
    }
    let ix = recompute_ix(row);
    (ix >= 0).then(|| (Default::default(), ix))
}

/// recomputeDeleted reports whether the section or row of k is deleted
/// in del (the deleted keys of recomputeStored).
pub(crate) fn recompute_deleted(
    del: &std::collections::BTreeMap<vsdx_sheet::Key, bool>,
    k: &vsdx_sheet::Key,
) -> bool {
    if del.is_empty() {
        return false;
    }
    let row = k.with_cell("");
    del.contains_key(&Key {
        row: Default::default(),
        row_ix: -1,
        ..row.clone()
    }) || del.contains_key(&row)
}

/// recomputeEffective merges the local and master stored cells of a
/// shape into its effective cells, in local document order then master
/// document order: a master cell the local sheet deletes is left out,
/// and a key both store is one cell, the local one winning. A cell
/// stored locally with F="Inh" takes its master's formula; a master
/// cell takes its own formula.
pub(crate) fn recompute_effective(
    local: &[Rc<RecomputeStoredCell>],
    master: &[Rc<RecomputeStoredCell>],
    local_del: &BTreeMap<Key, bool>,
) -> Vec<RecomputeCell> {
    let mut cells: Vec<RecomputeCell> = Vec::with_capacity(local.len() + master.len());
    let mut index: HashMap<&Key, usize> = HashMap::with_capacity(local.len() + master.len());
    for l in local {
        index.insert(&l.key, cells.len());
        cells.push(RecomputeCell {
            key: l.key.clone(),
            local: Some(l.clone()),
            ..RecomputeCell::default()
        });
    }
    for m in master {
        if recompute_deleted(local_del, &m.key) {
            continue;
        }
        if let Some(&j) = index.get(&m.key) {
            cells[j].master = Some(m.clone());
            continue;
        }
        index.insert(&m.key, cells.len());
        cells.push(RecomputeCell {
            key: m.key.clone(),
            master: Some(m.clone()),
            ..RecomputeCell::default()
        });
    }
    for c in &mut cells {
        recompute_finish(c);
    }
    cells
}

/// recomputeFinish settles one merged cell: its reference name, its
/// effective formula (the local formula, or the master's when the
/// local one is F="Inh" or absent) and its numeric value and unit
/// (the local stored ones, or the master's when it stores none). The
/// formulas Inh and No Formula are markers, never evaluated.
pub(crate) fn recompute_finish(c: &mut RecomputeCell) {
    c.ref_ = recompute_ref_name(&c.key);
    let real = |s: &Option<Rc<RecomputeStoredCell>>| {
        s.as_ref()
            .filter(|s| s.has_f && recompute_real_formula(&s.f))
            .map(|s| s.f.clone())
    };
    let formula = match &c.local {
        Some(l) if l.has_f && l.f == vsd::FORMULA_INHERITED => real(&c.master),
        Some(_) => real(&c.local),
        None => real(&c.master),
    };
    c.formula = formula.unwrap_or_default();
    c.has_formula = !c.formula.is_empty();
    let Some(src) = c.local.as_ref().or(c.master.as_ref()) else {
        return;
    };
    c.u = src.u.clone();
    if !src.has_v {
        return;
    }
    if let Some(v) = vsd::number(&src.v) {
        (c.value, c.has_value) = (v, true);
    } else if let Some(b) = vsd::bool(&src.v) {
        (c.value, c.has_value) = (if b { 1.0 } else { 0.0 }, true);
    }
}

/// recomputeRealFormula reports whether f is a formula to evaluate,
/// as opposed to Inh, No Formula or empty.
pub(crate) fn recompute_real_formula(f: &str) -> bool {
    !f.is_empty() && f != vsd::FORMULA_INHERITED && f != vsd::FORMULA_NONE
}

/// recomputeRefName spells a sheet key as the ShapeSheet reference a
/// formula names it by (the spelling model.CellKey shows in read):
/// PinX, Geometry1.X2, Connections.X1, Prop.Cost.Value, Char.Size[1].
/// It is written here rather than imported because model imports edit
/// in its tests, so edit cannot import model.
pub(crate) fn recompute_ref_name(k: &vsdx_sheet::Key) -> String {
    let (section, cell) = (&*k.section, &*k.cell);
    if section.is_empty() {
        return cell.to_string();
    }
    if !k.row.is_empty() {
        let prefix = match section {
            vsd::SECTION_PROPERTY => "Prop",
            "Control" => "Controls",
            _ => section,
        };
        return format!("{prefix}.{}.{cell}", k.row);
    }
    let section_n = k.section_ix.wrapping_add(1);
    if k.row_ix >= 0 {
        let n = k.row_ix.wrapping_add(1);
        return match section {
            vsd::SECTION_GEOMETRY => format!("Geometry{section_n}.{cell}{}", k.row_ix),
            vsd::SECTION_CONNECTION => format!("Connections.{cell}{n}"),
            vsd::SECTION_LAYER => format!("Layer[{n}].{cell}"),
            vsd::SECTION_CHARACTER => format!("Char.{cell}[{n}]"),
            vsd::SECTION_PARAGRAPH => format!("Para.{cell}[{n}]"),
            vsd::SECTION_FIELD => format!("Fields.{cell}[{n}]"),
            "Scratch" => format!("Scratch.{cell}{n}"),
            _ => format!("{section}.{cell}[{n}]"),
        };
    }
    if section == vsd::SECTION_GEOMETRY {
        return format!("Geometry{section_n}.{cell}");
    }
    format!("{section}.{cell}")
}

/// RefKey parses a cell reference as RecomputeShape's stale list
/// spells it after the shape's address (LocPinX, Geometry1.X2,
/// Connections.X1) to its sheet key. It reports false for a qualified
/// (Sheet.5!Width) or malformed name.
pub fn ref_key(ref_: &str) -> Option<vsdx_sheet::Key> {
    recompute_parse_ref(ref_)
}

/// recomputeParseRef parses a ShapeSheet reference name back to its
/// sheet key, for a changed cell the shape stores under another
/// spelling. It reports false for a qualified (Sheet.5!Width) or
/// malformed name.
pub(crate) fn recompute_parse_ref(s: &str) -> Option<vsdx_sheet::Key> {
    if s.is_empty() || s.contains('!') {
        return None;
    }
    if !s.contains(['.', '[']) {
        return Some(vsdx_sheet::shape_cell(s.to_string()));
    }
    let index = |n: &str| atoi(n).ok().filter(|n| *n >= 1);
    if let Some(rest) = s.strip_prefix("Layer[") {
        let (n, cell) = rest.split_once(']')?;
        return Some(vsdx_sheet::indexed_row_cell(
            vsd::SECTION_LAYER,
            -1,
            index(n)? - 1,
            cell.strip_prefix('.').unwrap_or(cell).to_string(),
        ));
    }
    if let Some(rest) = s.strip_suffix(']') {
        let (name, n) = rest.split_once('[')?;
        let n = index(n)?;
        let parts: Vec<&str> = name.split('.').collect();
        let [sec, cell] = parts[..] else {
            return None;
        };
        let sec = match sec {
            "Char" => vsd::SECTION_CHARACTER,
            "Para" => vsd::SECTION_PARAGRAPH,
            "Fields" => vsd::SECTION_FIELD,
            _ => sec,
        };
        return Some(vsdx_sheet::indexed_row_cell(
            sec.to_string(),
            -1,
            n - 1,
            cell.to_string(),
        ));
    }
    let parts: Vec<&str> = s.split('.').collect();
    match parts[..] {
        [sec, name] => {
            if let Some(n) = sec.strip_prefix(vsd::SECTION_GEOMETRY).and_then(index) {
                if let Some((cell, row)) = recompute_split_num(name) {
                    return Some(vsdx_sheet::indexed_row_cell(
                        vsd::SECTION_GEOMETRY,
                        n - 1,
                        row,
                        cell,
                    ));
                }
                return Some(Key {
                    section: vsd::SECTION_GEOMETRY.into(),
                    section_ix: n - 1,
                    row_ix: -1,
                    cell: name.to_string().into(),
                    ..Key::default()
                });
            }
            if (sec == "Connections" || sec == "Scratch")
                && let Some((cell, row)) = recompute_split_num(name)
            {
                let sec = if sec == "Connections" {
                    vsd::SECTION_CONNECTION
                } else {
                    "Scratch"
                };
                return Some(vsdx_sheet::indexed_row_cell(sec, -1, row - 1, cell));
            }
            Some(Key {
                section: sec.to_string().into(),
                section_ix: -1,
                row_ix: -1,
                cell: name.to_string().into(),
                ..Key::default()
            })
        }
        [sec, row, cell] => {
            let sec = match sec {
                "Prop" => vsd::SECTION_PROPERTY,
                "Controls" => "Control",
                _ => sec,
            };
            Some(vsdx_sheet::named_row_cell(
                sec.to_string(),
                row.to_string(),
                cell.to_string(),
            ))
        }
        _ => None,
    }
}

/// recomputeSplitNum splits a trailing number off s: the letters and
/// the number (X2 gives X and 2), reporting false when s has none.
pub(crate) fn recompute_split_num(s: &str) -> Option<(String, i64)> {
    let name = s.trim_end_matches(|c: char| c.is_ascii_digit());
    if name.is_empty() || name.len() == s.len() {
        return None;
    }
    Some((name.to_string(), atoi(&s[name.len()..]).ok()?))
}

/// recomputeEval evaluates the dependents of one shape in dependency
/// order: values holds the computed values of the dependents done so
/// far, and a reference to a dependent not yet done is unknown (so an
/// order that misses one fails rather than reads a stale cached V).
#[derive(Default)]
pub(crate) struct RecomputeEval {
    pub(crate) cells: Vec<RecomputeCell>,
    pub(crate) fwd: Vec<Vec<usize>>,
    pub(crate) dependent: Vec<bool>,
    pub(crate) ref_index: BTreeMap<String, usize>,
    pub(crate) values: Vec<f64>,
    pub(crate) done: Vec<bool>,
}

impl RecomputeEval {
    /// run evaluates every dependent, returning false on the first one
    /// that cannot be evaluated (outside the closed grammar, an unknown
    /// or non-finite input, or a dependency cycle).
    pub(crate) fn run(&mut self) -> bool {
        (0..self.cells.len()).all(|i| !self.dependent[i] || self.done[i] || self.eval_one(i))
    }

    /// evalOne evaluates the dependent at root and, first, the dependents
    /// it references, with an explicit stack so a long chain recurses
    /// nowhere. It reports false for a cycle or a failed evaluation.
    pub(crate) fn eval_one(&mut self, root: usize) -> bool {
        let mut visiting = HashSet::from([root]);
        // Each frame is a dependent and its next forward edge.
        let mut stack: Vec<(usize, usize)> = vec![(root, 0)];
        while let Some(top) = stack.last_mut() {
            let idx = top.0;
            if let Some(&dep) = self.fwd[idx].get(top.1) {
                top.1 += 1;
                if !self.dependent[dep] || self.done[dep] {
                    continue;
                }
                if !visiting.insert(dep) {
                    return false;
                }
                stack.push((dep, 0));
                continue;
            }
            let Ok(v) = vsdx_formula::eval(
                &self.cells[idx].formula,
                Some(&|ref_: &str| self.cell_value(ref_)),
            ) else {
                return false;
            };
            self.values[idx] = v;
            self.done[idx] = true;
            visiting.remove(&idx);
            stack.pop();
        }
        true
    }

    /// cellValue is the formula.Eval cell callback: a reference resolves
    /// to the computed value of a dependent already done, or to the stored
    /// value of any other effective cell.
    pub(crate) fn cell_value(&self, ref_: &str) -> Option<f64> {
        let &i = self.ref_index.get(&ascii::lower(ref_))?;
        if self.done[i] {
            return Some(self.values[i]);
        }
        if self.dependent[i] {
            return None;
        }
        self.cells[i].has_value.then_some(self.cells[i].value)
    }
}

/// recomputeSection names one Section of a shape: its name and index.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RecomputeSection {
    pub(crate) name: String,
    pub(crate) ix: i64,
}

/// recomputeRow names one Row of a shape: its Section, its name or
/// its index.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RecomputeRow {
    pub(crate) section: RecomputeSection,
    pub(crate) row: String,
    pub(crate) row_ix: i64,
}

/// recomputeWriter materialises master-held dependents in the working
/// page part, creating the Sections, Rows and Cells locally. The
/// Sections, Rows and Cells it finds or creates are cached, and each
/// container's next insert chains after the previous one, so N
/// dependents on one shape cost one walk per container, not one per
/// dependent.
#[derive(Clone)]
pub(crate) struct RecomputeWriter {
    pub(crate) w: Rc<Workspace>,
    pub(crate) part: String,
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) shape: Node,
    pub(crate) sections: std::collections::BTreeMap<RecomputeSection, Node>,
    pub(crate) rows: std::collections::BTreeMap<RecomputeRow, Node>,
    pub(crate) last: std::collections::HashMap<Node, Node>,
}

/// newRecomputeWriter returns the writer for the shape at label in
/// part, with its write handle.
pub(crate) fn new_recompute_writer(
    w: &Rc<Workspace>,
    part: &str,
    label: &str,
    shape: Node,
) -> RecomputeWriter {
    RecomputeWriter {
        w: w.clone(),
        part: part.to_string(),
        h: w.cell_target(part, label, shape),
        shape,
        sections: BTreeMap::new(),
        rows: BTreeMap::new(),
        last: HashMap::new(),
    }
}

impl RecomputeWriter {
    /// materialise writes the dependent c, which the shape does not store,
    /// as a local <Cell N=.. V=v F="Inh"/> in its Section and Row.
    pub(crate) fn materialise(&mut self, c: &RecomputeCell, v: &str) -> Result<()> {
        let mut container = self.shape;
        let mut typ = "v:Shape";
        if !c.key.section.is_empty() {
            let sec = self.section_for(&c.key)?;
            (container, typ) = (sec, "v:Section");
            if !c.key.row.is_empty() || c.key.row_ix >= 0 {
                let row_type = c
                    .master
                    .as_ref()
                    .and_then(|m| m.node.parent())
                    .and_then(|row| row.attr("T"))
                    .unwrap_or_default();
                (container, typ) = (self.row_for(sec, &c.key, &row_type)?, "v:Row");
            }
        }
        let frag = recompute_cell_fragment(&c.key.cell, v, &c.u);
        self.insert(container, typ, vsd::ELEM_CELL, &frag)
            .map_err(|err| errorf!(wrap err; "vsdx edit: cell {}: {err}", c.ref_))?;
        Ok(())
    }

    /// sectionFor returns the shape's Section of the cell's key, creating
    /// it in child order when the shape stores none.
    pub(crate) fn section_for(&mut self, k: &vsdx_sheet::Key) -> Result<Node> {
        let sk = RecomputeSection {
            name: k.section.clone().into_owned(),
            ix: k.section_ix,
        };
        if let Some(&sec) = self.sections.get(&sk) {
            return Ok(sec);
        }
        let stored = self.shape.elements_seq().find(|c| {
            is_elem(*c, vsd::ELEM_SECTION)
                && c.attr("N").unwrap_or_default() == k.section
                && recompute_ix(*c) == k.section_ix
        });
        if let Some(c) = stored {
            self.sections.insert(sk, c);
            return Ok(c);
        }
        let mut frag = format!("<Section N='{}", escape_attr(&k.section, b'\''));
        if k.section_ix >= 0 {
            frag.push_str("' IX='");
            frag.push_str(&itoa(k.section_ix));
        }
        frag.push_str("'/>");
        let sec = self.insert(self.shape, "v:Shape", vsd::ELEM_SECTION, &frag)?;
        self.sections.insert(sk, sec);
        Ok(sec)
    }

    /// rowFor returns the section's Row of the cell's key, creating it
    /// when the section stores none, with the master's row type typ.
    pub(crate) fn row_for(&mut self, sec: Node, k: &vsdx_sheet::Key, typ: &str) -> Result<Node> {
        let rk = RecomputeRow {
            section: RecomputeSection {
                name: k.section.clone().into_owned(),
                ix: k.section_ix,
            },
            row: k.row.clone().into_owned(),
            row_ix: k.row_ix,
        };
        if let Some(&row) = self.rows.get(&rk) {
            return Ok(row);
        }
        let stored = sec.elements_seq().find(|c| {
            is_elem(*c, vsd::ELEM_ROW)
                && recompute_row_id(*c).is_some_and(|(name, ix)| name == k.row && ix == k.row_ix)
        });
        if let Some(c) = stored {
            self.rows.insert(rk, c);
            return Ok(c);
        }
        let frag = if !k.row.is_empty() {
            format!("<Row N='{}'/>", escape_attr(&k.row, b'\''))
        } else if !typ.is_empty() {
            format!("<Row IX='{}' T='{}'/>", k.row_ix, escape_attr(typ, b'\''))
        } else {
            format!("<Row IX='{}'/>", k.row_ix)
        };
        let row = self.insert(sec, "v:Section", vsd::ELEM_ROW, &frag)?;
        self.rows.insert(rk, row);
        Ok(row)
    }

    /// insert parses frag under container and inserts the element at the
    /// end of its slot in container (chaining after the previous insert
    /// into the same container), returning the inserted element.
    pub(crate) fn insert(
        &mut self,
        container: Node,
        typ: &str,
        local: &str,
        frag: &str,
    ) -> Result<Node> {
        let core = &self.w.core;
        let nodes = core
            .parse(container, frag.as_bytes(), &BTreeMap::new())
            .map_err(|err| errorf!(wrap err; "vsdx edit: {local}: {err}"))?;
        let Some(n) = single_elem(&nodes, local) else {
            return Err(errorf!(
                "vsdx edit: {local} fragment is not a single {local} element"
            ));
        };
        let pos = match self.last.get(&container) {
            Some(&last) => ooxml_edit::after(last, None),
            None => core
                .slot_end(
                    container,
                    typ,
                    &vsdx_ns().name(local.to_string()),
                    true,
                    None,
                    None,
                )
                .map_err(wrap_edit)?,
        };
        core.insert(&self.part, pos, n, &[]).map_err(wrap_edit)?;
        self.last.insert(container, n);
        Ok(n)
    }
}

/// recomputeCellFragment returns the materialised Cell of name with
/// value v, its unit u (when it has one) and F="Inh" as XML.
pub(crate) fn recompute_cell_fragment(name: &str, v: &str, u: &str) -> String {
    let mut b = format!(
        "<Cell N='{}' V='{}'",
        escape_attr(name, b'\''),
        escape_attr(v, b'\'')
    );
    if !u.is_empty() {
        b.push_str(&format!(" U='{}'", escape_attr(u, b'\'')));
    }
    b.push_str(" F='Inh'/>");
    b
}

#[cfg(test)]
#[path = "recompute_test.rs"]
mod tests;
