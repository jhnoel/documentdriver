use crate::*;
use gostd::strconv::{atoi, itoa};
use gostd::{Result, errorf};
use ooxml_ctypes as ctypes;
use ooxml_xmlscan as xmlscan;

/// customPart is the custom properties part a drawing without one gets for
/// RecalcDocument (docs/vsdx-design.md, decision c); custom_part is the
/// one a drawing has.
pub(crate) const CUSTOM_PART: &str = "/docProps/custom.xml";

/// customTarget is customPart relative to the package relationships.
pub(crate) const CUSTOM_TARGET: &str = "docProps/custom.xml";

/// The custom properties vocabulary and its value types (OPC document
/// properties, ECMA-376 Part 1, 22.3).
pub(crate) const CUSTOM_NS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/custom-properties";

pub(crate) const CUSTOM_VTNS: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes";

/// customFMTID is the format id every corpus custom property carries
/// (and the MS how-to's RecalcDocument example).
pub(crate) const CUSTOM_FMTID: &str = "{D5CDD505-2E9C-101B-9397-08002B2CF9AE}";

gostd::sentinel! {
    /// ErrCustomUnreadable is returned by SetRecalcDocument when
    /// CustomPart exists but cannot be read as a Properties part:
    /// the part is left as it is (a defect the input had never blocks the
    /// save) and the caller reports that RecalcDocument was not set.
    pub fn err_custom_unreadable = "vsdx edit: the custom properties cannot be read; RecalcDocument not set"
}

impl Workspace {
    /// SetRecalcDocument asks Visio to recalculate the document on open: it
    /// sets the RecalcDocument custom property true (notes section 2, [C]).
    ///   - No custom.xml: the part is added (one property, pid 2) with its
    ///     Override and its package relationship.
    ///   - A custom.xml with RecalcDocument true: nothing changes.
    ///   - One with RecalcDocument otherwise: that property's value becomes
    ///     <vt:bool>true</vt:bool>, nothing else changes.
    ///   - When the root does not bind the vt prefix, the value element
    ///     written declares it (trueValue).
    ///   - One without it: a property is added before </Properties> with
    ///     pid one more than the largest pid there (at least 2), the other
    ///     bytes kept.
    ///   - A missing relationship or Override for an existing part is added.
    ///
    /// Edits are byte edits of the small part (xmlscan.Apply), declared as a
    /// whole part. It reports whether anything changed.
    pub fn set_recalc_document(&self) -> Result<bool> {
        let part = self.custom_part();
        if !self.pkg.has(&part) {
            let body = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Properties xmlns=\"{CUSTOM_NS}\" xmlns:vt=\"{CUSTOM_VTNS}\">{}</Properties>",
                recalc_property("", 2, "", false)
            );
            self.add_part(CUSTOM_PART, body.as_bytes(), ctypes::CT_CUSTOM_PROPERTIES)?;
            // A package relationship that already names the missing part
            // (a corpus drawing has one) is reused: a second would be a
            // duplicate relationship.
            if !self.has_custom_rel(&part)? {
                self.add_rel("/", ctypes::REL_CUSTOM_PROPERTIES, CUSTOM_TARGET)?;
            }
            return Ok(true);
        }
        let pt = self.pkg.part(&part).map_err(|_| err_custom_unreadable())?;
        let cur = pt.text().map_err(|_| err_custom_unreadable())?;
        // recalc_edit reads tokens: that the tags match is checked here.
        ooxml_tree::check(&cur).map_err(|_| err_custom_unreadable())?;
        let (next, changed) = recalc_edit_bytes(&cur).map_err(|_| err_custom_unreadable())?;
        if changed {
            // The walk above reads no further than it must.
            ooxml_tree::check(&cur).map_err(|_| err_custom_unreadable())?;
            self.core.declare_part(&part);
            pt.set_bytes(&next);
        }
        let fixed = self.ensure_custom_links(&part)?;
        Ok(changed || fixed)
    }

    /// CustomPart returns the name of the custom properties part: the target
    /// of the first custom-properties relationship of the package, whatever it
    /// is called, or docProps/custom.xml when no relationship names a part the
    /// package has.
    pub fn custom_part(&self) -> String {
        let Ok(rels) = self.pkg.rels("/") else {
            return CUSTOM_PART.to_string();
        };
        rels.all()
            .iter()
            .filter(|rel| !rel.external() && ctypes::is(&rel.type_, ctypes::REL_CUSTOM_PROPERTIES))
            .filter_map(|rel| rels.target_part(rel).ok())
            .find(|target| self.pkg.has(target))
            .unwrap_or_else(|| CUSTOM_PART.to_string())
    }

    /// ensureCustomLinks adds the package relationship and the Override of
    /// the existing custom properties part when either is missing, reporting
    /// whether it added one. Content types that cannot be read do not say
    /// whether the Override is missing: they are left as they are.
    pub(crate) fn ensure_custom_links(&self, part: &str) -> Result<bool> {
        let mut added = false;
        if !self.has_custom_rel(part)? {
            self.add_rel("/", ctypes::REL_CUSTOM_PROPERTIES, CUSTOM_TARGET)?;
            added = true;
        }
        if self.pkg.registers_types().is_err() {
            return Ok(added);
        }
        let ct = self.pkg.content_types()?;
        if ct.override_(part).is_none() {
            self.core.declare_part(opc::CONTENT_TYPES_NAME);
            ct.set_override(part, ctypes::CT_CUSTOM_PROPERTIES)?;
            added = true;
        }
        Ok(added)
    }

    /// hasCustomRel reports whether the package has a custom-properties
    /// relationship whose target is part.
    pub(crate) fn has_custom_rel(&self, part: &str) -> Result<bool> {
        let rels = self.pkg.rels("/")?;
        let want = opc::part_key(part);
        Ok(rels
            .all()
            .iter()
            .filter(|rel| !rel.external() && ctypes::is(&rel.type_, ctypes::REL_CUSTOM_PROPERTIES))
            .any(|rel| {
                rels.target_part(rel)
                    .is_ok_and(|target| opc::part_key(&target) == want)
            }))
    }
}

/// recalcProperty returns a RecalcDocument property element, its name
/// under the qualifier ns ("" or a prefix and its colon), with pid and
/// the value element trueValue(vt, declare) gives.
pub(crate) fn recalc_property(ns: &str, pid: i64, vt: &str, declare: bool) -> String {
    format!(
        "<{ns}property fmtid=\"{CUSTOM_FMTID}\" pid=\"{}\" name=\"RecalcDocument\">{}</{ns}property>",
        itoa(pid),
        true_value(vt, declare)
    )
}

/// trueValue returns the value element <vt:bool>true</vt:bool> with the
/// prefix vt ("" for "vt"). With declare, the element binds the prefix
/// to the value types namespace itself: the root of the part does not
/// (Lucidchart writes a bare Properties root, corpus apache-poi
/// github260.vsdx), and the value element is the only element vsdx
/// writes that uses it.
pub(crate) fn true_value(vt: &str, declare: bool) -> String {
    let vt = if vt.is_empty() { "vt" } else { vt };
    let decl = if declare {
        format!(" xmlns:{vt}=\"{CUSTOM_VTNS}\"")
    } else {
        String::new()
    };
    format!("<{vt}:bool{decl}>true</{vt}:bool>")
}

/// recalc_edit_bytes is recalc_edit on the bytes of the part. Bytes that
/// are not UTF-8 are edited too, as Go edits any byte string: each byte
/// becomes the character of its number and goes back after the edit,
/// which compares and writes only ASCII and names taken from src.
fn recalc_edit_bytes(src: &[u8]) -> Result<(Vec<u8>, bool)> {
    if let Ok(s) = std::str::from_utf8(src) {
        return recalc_edit(s).map(|(out, changed)| (out.into_bytes(), changed));
    }
    let wide: String = src.iter().map(|&b| char::from(b)).collect();
    let (out, changed) = recalc_edit(&wide)?;
    Ok((out.chars().map(|c| c as u8).collect(), changed))
}

/// recalcEdit returns src with RecalcDocument true, and whether it
/// changed, by one token walk (xmlscan) and xmlscan.Apply. src that is
/// not a Properties part, or that does not lex, is an error.
pub(crate) fn recalc_edit(src: &str) -> Result<(String, bool)> {
    use xmlscan::Kind;
    let (mut depth, mut max_pid) = (0i64, 1i64);
    let mut in_recalc = false;
    let mut root_end = -1;
    let mut saw_root = false;
    let (mut val_start, mut val_end) = (-1, -1);
    let mut val_text = String::new();
    let mut ns = "";
    let (mut in_value, mut found_prop) = (false, false);
    let mut i = 0;
    while i < src.len() as i64 {
        let t = xmlscan::next(src, i)?;
        match t.kind {
            Kind::StartTag | Kind::EmptyTag => {
                let local = t.local(src);
                if depth == 0 {
                    if local != "Properties" {
                        return Err(errorf!("not a Properties part"));
                    }
                    saw_root = true;
                    let name = t.name(src);
                    ns = &name[..name.len() - local.len()];
                }
                if depth == 1 && local == "property" {
                    if let Some(a) = xmlscan::find_attr(src, t, "pid")
                        && let Ok(n) = atoi(&a.value(src))
                    {
                        max_pid = max_pid.max(n);
                    }
                    let recalc = xmlscan::find_attr(src, t, "name")
                        .is_some_and(|a| a.value(src) == "RecalcDocument");
                    in_recalc = recalc && t.kind == Kind::StartTag;
                    if in_recalc {
                        found_prop = true;
                    }
                }
                if depth == 2 && in_recalc && t.kind == Kind::StartTag {
                    in_value = true;
                    (val_start, val_end) = (t.start, -1);
                }
                if t.kind == Kind::StartTag {
                    depth += 1;
                }
            }
            Kind::EndTag => {
                depth -= 1;
                if depth == 2 && in_value {
                    val_end = t.end;
                    in_value = false;
                }
                if depth == 1 {
                    in_recalc = false;
                }
                if depth == 0 {
                    root_end = t.start;
                }
            }
            Kind::Text if in_value => val_text.push_str(&src[t.start as usize..t.end as usize]),
            _ => {}
        }
        i = t.end;
    }
    if !saw_root || root_end < 0 {
        return Err(errorf!("no Properties element"));
    }
    let (prefix, bound) = vt_prefix(src);
    if found_prop {
        if val_start >= 0
            && val_end > val_start
            && xmlscan::decode_text(&val_text) == "true"
            && is_bool_element(src, val_start, &prefix)
        {
            return Ok((src.to_string(), false));
        }
        if val_start < 0 || val_end < 0 {
            return Err(errorf!("RecalcDocument has no value element"));
        }
        let edit = xmlscan::Edit {
            start: val_start,
            end: val_end,
            text: true_value(&prefix, !bound),
        };
        return Ok((xmlscan::apply(src, &mut [edit])?, true));
    }
    let edit = xmlscan::Edit {
        start: root_end,
        end: root_end,
        text: recalc_property(ns, max_pid.wrapping_add(1), &prefix, !bound),
    };
    Ok((xmlscan::apply(src, &mut [edit])?, true))
}

/// vtPrefix returns the prefix the root element binds to the value types
/// namespace and true, or "vt" and false when the root binds none (most
/// corpus parts bind vt; Lucidchart's do not).
pub(crate) fn vt_prefix(src: &str) -> (String, bool) {
    let mut i = 0;
    while i < src.len() as i64 {
        let Ok(t) = xmlscan::next(src, i) else { break };
        if t.is_element() {
            for a in xmlscan::attrs(src, t) {
                if let Some(name) = a.name(src).strip_prefix("xmlns:")
                    && a.value(src) == CUSTOM_VTNS
                {
                    return (name.to_string(), true);
                }
            }
            break;
        }
        i = t.end;
    }
    ("vt".to_string(), false)
}

/// isBoolElement reports whether the element starting at start is
/// <prefix:bool>.
pub(crate) fn is_bool_element(src: &str, start: i64, prefix: &str) -> bool {
    xmlscan::next(src, start).is_ok_and(|t| t.name(src).strip_prefix(prefix) == Some(":bool"))
}

#[cfg(test)]
#[path = "recalc_test.rs"]
mod tests;
