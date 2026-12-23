use crate::*;
use ooxml_edit::Handle;
use ooxml_tree::Document;
use ooxml_tree::Node;
use ooxml_xmlscan as xmlscan;
use std::collections::{BTreeMap, HashMap, VecDeque};
use xlsx_sml::main_child;

/// nameKey is what read shows of a definedName: its name, its scope as
/// stored (localSheetId), whether it is hidden, and its formula as read
/// shows it (formula.Display of the stored text). A scope whose place is
/// true in other (otherSheets; empty for the input's names) holds another
/// sheet than the input's there, so its names are not the input's.
pub(crate) fn name_key(e: Node, other: &[bool]) -> String {
    let attr = |q| e.attr(q).unwrap_or_default();
    let hidden = if xlsx_sml::is_true(&attr("hidden")) {
        "1"
    } else {
        "0"
    };
    let mut scope = attr("localSheetId").into_owned();
    if xlsx_sml::parse_index(&scope).is_some_and(|i| other.get(i as usize) == Some(&true)) {
        scope.push('\0');
    }
    [
        &*attr("name"),
        &scope,
        hidden,
        &*xlsx_formula::display(&e.text()),
    ]
    .join("\0")
}

/// definedNameEls returns the definedName children of c (none for nil).
pub(crate) fn defined_name_els(c: impl Into<Option<Node>>) -> Vec<Node> {
    let Some(c) = c.into() else {
        return Vec::new();
    };
    c.elements_seq()
        .filter(|e| e.is(c.space(), "definedName"))
        .collect()
}

impl Workspace {
    /// otherSheets says of each sheet, in tab order, whether it is another
    /// than the input's sheet at its place: neither that sheet, renamed or
    /// not, nor one with its name (ignoring case).
    pub(crate) fn other_sheets(&self) -> Vec<bool> {
        let refs = self.refs_in.borrow();
        let is_in = |s: &SheetRef, r: &SheetRef| {
            s.id == r.id || gostd::strings::equal_fold(&s.name, &r.name)
        };
        let sheets = self.sheets.borrow();
        let other = |(i, s)| !refs.get(i).is_some_and(|r| is_in(s, r));
        sheets.iter().enumerate().map(other).collect()
    }

    /// restoreNames puts the input's bytes back for the defined names the
    /// plan leaves as the input had them (Finish, before the flush). Nothing
    /// is read when the plan did not change the workbook.
    pub(crate) fn restore_names(&self) -> std::result::Result<(), gostd::Error> {
        let doc = self.workbook_tree()?;
        if !doc.modified() {
            return Ok(());
        }
        let root = self.names_root()?;
        let cur = main_child(root, "definedNames");
        if cur.is_none() && self.names_in.is_none() {
            return Ok(());
        }
        let h = self.workbook_handle()?;
        if let Some(cur) = cur.filter(|_| cur == self.names_in)
            && self.restore_kept_names(&h, doc, cur)?
        {
            return Ok(());
        }
        // The input's definedNames, parsed from its bytes, and its names.
        let mut in_ = None;
        if let Some(names_in) = self.names_in {
            let Some(orig) = h.original(names_in) else {
                return Ok(());
            };
            let nodes = self.core.parse(root, orig.as_bytes(), &BTreeMap::new())?;
            let [n] = nodes[..] else {
                return Ok(());
            };
            in_ = Some(n);
        }
        let (was, now) = (defined_name_els(in_), defined_name_els(cur));
        let was_keys: Vec<String> = was.iter().map(|e| name_key(*e, &[])).collect();
        let other = self.other_sheets();
        let now_keys: Vec<String> = now.iter().map(|e| name_key(*e, &other)).collect();
        if let (Some(c), Some(i)) = (cur, in_)
            && same_names(&was_keys, &now_keys)
        {
            if cur == self.names_in {
                h.restore(c)?;
                return Ok(());
            }
            return h.replace_with(c, i);
        }
        self.restore_each_name(&h, cur, &was, &was_keys, &now, &now_keys)
    }
}

/// sameNames reports whether a and b hold the same keys, in any order.
pub(crate) fn same_names(a: &[String], b: &[String]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let (mut a, mut b): (Vec<&String>, Vec<&String>) = (a.iter().collect(), b.iter().collect());
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

impl Workspace {
    /// restoreEachName gives each name of now (the children of cur) that
    /// reads as an input name the input's bytes: a name of the input the
    /// plan changed and changed back (Restore), and a name the plan made
    /// that reads as an input name it deleted (replaced by a copy of the
    /// input's). The names that stand for input names then follow the
    /// input's order, and the plan's new names follow them in the order the
    /// plan left them. was are the input's names as parsed, now the plan's,
    /// each with their keys.
    pub(crate) fn restore_each_name(
        &self,
        h: &Handle,
        cur: impl Into<Option<Node>>,
        was: &[Node],
        was_keys: &[String],
        now: &[Node],
        now_keys: &[String],
    ) -> std::result::Result<(), gostd::Error> {
        let Some(cur) = cur.into() else {
            return Ok(()); // no names are left
        };
        let mut free: HashMap<&str, VecDeque<usize>> = HashMap::new();
        for (i, k) in was_keys.iter().enumerate() {
            free.entry(k).or_default().push_back(i);
        }
        let mut take = |k: &str| free.get_mut(k).and_then(VecDeque::pop_front);
        let parse_one = |src: &[u8]| {
            let mut errs = vec![err_not_one_name()];
            match self.core.parse(cur, src, &BTreeMap::new()) {
                Ok(nodes) => {
                    if let [n] = nodes[..] {
                        return Ok(n);
                    }
                }
                Err(err) => errs.insert(0, err),
            }
            Err(gostd::errors::join(errs).unwrap_or_else(err_not_one_name))
        };
        // stands[i] is the output name that is input name i.
        let mut stands: Vec<Option<Node>> = vec![None; was.len()];
        let mut made = Vec::new(); // places in now
        for (j, &e) in now.iter().enumerate() {
            let Some(orig) = h.original(e) else {
                made.push(j);
                continue;
            };
            let mut e = e;
            let mut k = name_key(e, &[]);
            if e.modified() {
                let was_key = name_key(parse_one(orig.as_bytes())?, &[]);
                if was_key == now_keys[j] {
                    e = h.restore(e)?;
                }
                k = was_key;
            }
            if let Some(i) = take(&k) {
                stands[i] = Some(e);
            }
        }
        let mut rest = Vec::new();
        for &j in &made {
            let e = now[j];
            let Some(i) = take(&now_keys[j]) else {
                rest.push(e);
                continue;
            };
            let n = parse_one(&was[i].bytes())?;
            h.replace_with(e, n)?;
            stands[i] = Some(n);
        }
        if rest.len() == made.len() {
            return Ok(()); // no name the plan made was an input's: the order is the plan's
        }
        let order: Vec<Node> = stands.into_iter().flatten().chain(rest).collect();
        if let Some(&first) = order.first()
            && elem_prev(first).is_some()
        {
            h.put_before(first, defined_name_els(cur).first().copied())?;
        }
        for pair in order.windows(2) {
            if elem_next(pair[0]) != Some(pair[1]) {
                h.put_after(pair[1], pair[0])?;
            }
        }
        Ok(())
    }
}

gostd::sentinel! {
    /// errNotOneName is a name's input bytes that do not parse as one
    /// element.
    pub(crate) fn err_not_one_name = "edit: a defined name's input bytes are not one element"
}

impl Workspace {
    /// bookValuesChanged reports whether the workbook's defined names or its
    /// sheet entries differ from the input's bytes.
    pub(crate) fn book_values_changed(&self) -> std::result::Result<bool, gostd::Error> {
        let doc = self.workbook_tree()?;
        let root = self.names_root()?;
        for (in_, local) in [(self.names_in, "definedNames"), (self.sheets_in, "sheets")] {
            let (cur, in_) = match (main_child(root, local), in_) {
                (None, None) => continue,
                (Some(cur), Some(in_)) => (cur, in_),
                _ => return Ok(true),
            };
            if cur == in_ && !cur.modified() {
                continue;
            }
            let same = in_.span_in(doc).is_some_and(|(s, e)| {
                cur.bytes() == doc.original_string().as_bytes()[s as usize..e as usize]
            });
            if !same {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// restoreKeptNames is restoreNames when no input name left cur, the
    /// input's own definedNames: no name the plan made can be one it
    /// deleted, and the input's names keep their order, so each name the
    /// plan changed that holds its input attributes and text again gets its
    /// input bytes (Restore), and nothing else is compared or parsed. It
    /// reports false, having changed nothing, when an input name left cur
    /// or one of cur's elements took an input element's place.
    pub(crate) fn restore_kept_names(
        &self,
        h: &Handle,
        doc: Document,
        cur: Node,
    ) -> std::result::Result<bool, gostd::Error> {
        let mut kept = 0;
        let mut back = Vec::new();
        for e in cur.elements_seq() {
            if !e.is(cur.space(), "definedName") {
                continue;
            }
            if e.span_in(doc).is_none() {
                if h.original(e).is_some() {
                    return Ok(false); // it took an input element's place
                }
                continue; // a name the plan made
            }
            kept += 1;
            if e.modified() && same_as_input(h, e) {
                back.push(e);
            }
        }
        if kept != self.names_in_count {
            return Ok(false);
        }
        for e in back {
            h.restore(e)?;
        }
        Ok(true)
    }
}

/// sameAsInput reports whether input element e, a definedName the plan
/// changed, holds again what the input held: the same attributes (by
/// decoded value) and the same decoded text, its only content. The text
/// is compared as stored, so &apos; and ' are the same and a formula
/// written differently is not.
pub(crate) fn same_as_input(h: &Handle, e: Node) -> bool {
    let Some(orig) = h.original(e) else {
        return false;
    };
    let Ok(start) = xmlscan::next(orig, 0) else {
        return false;
    };
    if !start.is_element() || only_text(orig, start).is_none_or(|text| text != e.text()) {
        return false;
    }
    let mut n = 0;
    for (name, v) in e.attrs_seq() {
        if e.original_attr(name).is_none_or(|was| was != v) {
            return false;
        }
        n += 1;
    }
    n == xmlscan::attrs(orig, start).count()
}

/// onlyText returns the decoded text of element src, whose start tag is
/// start, and false when it holds anything but text.
pub(crate) fn only_text(src: &str, start: xmlscan::Token) -> Option<std::borrow::Cow<'_, str>> {
    if start.kind == xmlscan::Kind::EmptyTag {
        return Some("".into());
    }
    let tok = xmlscan::next(src, start.end).ok()?;
    if tok.kind == xmlscan::Kind::EndTag {
        return Some("".into());
    }
    let end = xmlscan::next(src, tok.end).ok()?;
    if tok.kind != xmlscan::Kind::Text || end.kind != xmlscan::Kind::EndTag {
        return None;
    }
    Some(xmlscan::decode_text(
        &src[tok.start as usize..tok.end as usize],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_names_ignores_order_and_counts_repeats() {
        let v = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert!(same_names(&v("a b b"), &v("b a b")));
        assert!(!same_names(&v("a a b"), &v("a b b")));
        assert!(!same_names(&v("a"), &v("a a")));
    }

    #[test]
    fn only_text_refuses_markup() {
        let text =
            |src: &str| only_text(src, xmlscan::next(src, 0).unwrap()).map(|t| t.into_owned());
        assert_eq!(text("<n/>").as_deref(), Some(""));
        assert_eq!(text("<n></n>").as_deref(), Some(""));
        assert_eq!(
            text("<n>&apos;A&apos;!$A$1</n>").as_deref(),
            Some("'A'!$A$1")
        );
        assert_eq!(text("<n>1<!-- c --></n>"), None);
        assert_eq!(text("<n><b/></n>"), None);
    }
}
