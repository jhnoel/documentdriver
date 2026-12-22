use crate::*;
use gostd::{Error, Result};
use ooxml_tree::{ScanNode, ScanStack};
use ooxml_xmlscan::{Edit, Kind};
use std::borrow::Cow;

/// RenameElement rewrites one top-level worksheet element for sheet old
/// becoming name (local its local name, xml its bytes): in
/// conditionalFormatting the <formula> texts, in dataValidations the
/// formula1/formula2 texts (RenameChecked; an *InvalidFormula for one it
/// refuses), in hyperlinks each
/// hyperlink@location (RenameText). Any other element is returned as it
/// is. It returns the number of texts changed.
pub fn rename_element<'a>(
    local: &str,
    xml: &'a str,
    old: &str,
    name: &str,
) -> Result<(Cow<'a, str>, i64)> {
    let mut edits = match local {
        "hyperlinks" => {
            let mut v = RenameElementVisitor {
                ns: ScanStack::default(),
                src: xml,
                fn_: &mut |text| xlsx_formula::rename(text, old, name),
                edits: Vec::new(),
            };
            ooxml_tree::scan_borrowed(xml, &mut v)?;
            v.edits
        }
        "conditionalFormatting" | "dataValidations" => {
            element_formula_edits(local, xml, &mut |text| {
                rename_checked(text, old, name).ok_or_else(|| Error::of(InvalidFormula::default()))
            })?
        }
        _ => return Ok((Cow::Borrowed(xml), 0)),
    };
    apply_renames(xml, &mut edits)
}

/// apply_renames returns xml with edits applied, and their number; xml
/// itself when there are none.
pub(crate) fn apply_renames<'a>(xml: &'a str, edits: &mut [Edit]) -> Result<(Cow<'a, str>, i64)> {
    if edits.is_empty() {
        return Ok((Cow::Borrowed(xml), 0));
    }
    Ok((
        Cow::Owned(ooxml_xmlscan::apply(xml, edits)?),
        edits.len() as i64,
    ))
}

/// elementFormulaEdits returns the byte edits that fn (a formula text in,
/// its rewrite out) makes to the formula texts of xml's
/// conditionalFormatting or dataValidations elements. xml is either a
/// run of sibling elements that starts with such an element (what
/// Sheet.Element returns), or a wrapper (the caller's renameRoot) whose
/// top-level children are such elements. FormulaTexts matches by local
/// name, so namespace declarations do not matter; each element is
/// walked with xmlscan and passed to it as its own substring, with its
/// start offset added to the spans it yields. The rule index restarts
/// per element and the rewrites do not use it.
pub(crate) fn element_formula_edits(
    local: &str,
    xml: &str,
    fn_: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<Vec<Edit>> {
    let len = xml.len() as i64;
    let root = ooxml_xmlscan::next(xml, 0)?;
    if !root.is_element() {
        gostd::bail!("rename element: not an element");
    }
    if root.local(xml) == local {
        return sibling_formula_edits(local, xml, 0, len, fn_);
    }
    let (content_end, end) = if root.kind == Kind::EmptyTag {
        (root.end, root.end)
    } else {
        ooxml_xmlscan::element_end(xml, root)?
    };
    if end != len {
        gostd::bail!("rename element: trailing content after root element");
    }
    sibling_formula_edits(local, xml, root.end, content_end, fn_)
}

/// siblingFormulaEdits returns fn's byte edits to the formula texts of
/// the local elements among the sibling nodes of xml[from:to]: text,
/// comments and other elements between them are skipped.
pub(crate) fn sibling_formula_edits(
    local: &str,
    xml: &str,
    from: i64,
    to: i64,
    fn_: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<Vec<Edit>> {
    let mut edits = Vec::new();
    let mut i = from;
    while i < to {
        let t = ooxml_xmlscan::next(xml, i)?;
        i = match t.kind {
            Kind::Comment | Kind::PI | Kind::CData | Kind::Text => t.end,
            Kind::StartTag | Kind::EmptyTag => {
                let end = if t.kind == Kind::StartTag {
                    ooxml_xmlscan::element_end(xml, t)?.1
                } else {
                    t.end
                };
                if end > to {
                    gostd::bail!("rename element: element runs past its parent");
                }
                if t.local(xml) == local {
                    edits.extend(formula_edits(
                        local,
                        &xml[t.start as usize..end as usize],
                        t.start,
                        fn_,
                    )?);
                }
                end
            }
            _ => gostd::bail!("rename element: unexpected markup"),
        };
    }
    Ok(edits)
}

/// formulaEdits returns the byte edits fn makes to the formula texts
/// sheet.FormulaTexts yields for one conditionalFormatting or
/// dataValidations element child's bytes, offset by base.
pub(crate) fn formula_edits(
    local: &str,
    child: &str,
    base: i64,
    fn_: &mut dyn FnMut(&str) -> Result<String>,
) -> Result<Vec<Edit>> {
    let mut edits = Vec::new();
    xlsx_sheet::formula_texts(local, child, &mut |_, start, end, text| {
        let changed = fn_(text)?;
        if changed != text {
            edits.push(Edit {
                start: base + start,
                end: base + end,
                text: xlsx_sheet::escape_formula(child, start, &changed),
            });
        }
        Ok(())
    })?;
    Ok(edits)
}

/// renameElementVisitor collects the rewrites of a hyperlinks element
/// scan: the hyperlink locations fn changes, as byte edits for
/// xmlscan.Apply.
pub(crate) struct RenameElementVisitor<'a> {
    pub(crate) ns: ScanStack<'a>,
    pub(crate) src: &'a str,
    /// a location in, its rewrite out (formula.Rename).
    pub(crate) fn_: &'a mut dyn FnMut(&str) -> String,
    pub(crate) edits: Vec<Edit>,
}

impl<'n> ooxml_tree::ScanVisitor<'n> for RenameElementVisitor<'n> {
    /// Start records the edit for a hyperlink node's location attribute
    /// whose decoded value fn changes, keeping the attribute's
    /// quote (a hyperlink with a relationship keeps its location, a place
    /// in the relationship's target): the replacement is xmlscan.EscapeAttr of the changed decoded
    /// value, at the span of the attribute's raw one.
    fn start(&mut self, n: ScanNode<'n>) -> Result<()> {
        self.ns.push(n);
        if n.local() != "hyperlink" || !link_rid(&self.ns, n).is_empty() {
            return Ok(());
        }
        let Some(value) = n.attr("location") else {
            return Ok(());
        };
        let changed = (self.fn_)(&value);
        if changed == value {
            return Ok(());
        }
        let tag = ooxml_xmlscan::next(self.src, n.span().0)?;
        let Some(at) = ooxml_xmlscan::find_attr(self.src, tag, "location") else {
            gostd::bail!("rename element: missing location attribute");
        };
        let text = ooxml_xmlscan::escape_attr(&changed, at.quote(self.src)).into_owned();
        self.edits.push(Edit {
            start: at.value_start,
            end: at.value_end,
            text,
        });
        Ok(())
    }

    /// End drops the element's namespace scope.
    fn end(&mut self, _: ScanNode<'n>) -> Result<()> {
        self.ns.pop();
        Ok(())
    }

    /// Leaf does nothing: hyperlink locations are read in Start.
    fn leaf(&mut self, _: ScanNode<'n>) -> Result<()> {
        Ok(())
    }
}

/// link_rid returns the relationship id (r:id) of element n, its namespace
/// scope pushed on ns; "" for none (a hyperlink inside the workbook).
pub(crate) fn link_rid<'n>(ns: &ScanStack, n: ScanNode<'n>) -> Cow<'n, str> {
    ns.attr_ns(n, xlsx_sml::NS_REL, "id")
        .or_else(|| ns.attr_ns(n, xlsx_sml::NS_REL_STRICT, "id"))
        .unwrap_or_default()
}

/// linkRenames is what a rename did to one sheet's hyperlinks: the
/// ranges (hyperlink@ref, parsed and normalised) of the links whose
/// location it rewrote, in document order, and whether it rewrote the
/// location of a link whose ref does not parse (read leaves that link
/// out, so its sheet stands for it).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LinkRenames {
    pub(crate) areas: Vec<xlsx_formula::Range>,
    pub(crate) unparsed: bool,
}

/// renamedLinks returns the linkRenames of xml, a worksheet's
/// <hyperlinks> element as Sheet.Element gives it (decls the
/// worksheet root's namespace declarations), for sheet old becoming
/// name: the links whose location formula.Rename rewrites, as
/// RenameElement's visitor decides. An element that ReadHyperlinks cannot
/// read as one hyperlinks element (RenameElement has rewritten it all
/// the same) is unparsed: its sheet stands for its links.
pub(crate) fn renamed_links(xml: &str, decls: &str, old: &str, name: &str) -> LinkRenames {
    let Ok(list) = xlsx_sheet::read_hyperlinks(xml, decls) else {
        return LinkRenames {
            unparsed: true,
            ..Default::default()
        };
    };
    let mut out = LinkRenames::default();
    for h in &list.links {
        if !h.rid.is_empty()
            || h.location.is_empty()
            || xlsx_formula::rename(&h.location, old, name) == h.location
        {
            continue;
        }
        if h.area_ok {
            out.areas.push(h.area);
        } else {
            out.unparsed = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_references() {
        for (local, src, want, count) in [
            (
                "hyperlinks",
                r#"<hyperlinks><hyperlink location="Budget!A1"/><hyperlink location='Other!A1'/></hyperlinks>"#,
                r#"<hyperlinks><hyperlink location="'Q1 Budget'!A1"/><hyperlink location='Other!A1'/></hyperlinks>"#,
                1,
            ),
            (
                "dataValidations",
                "<dataValidations><dataValidation><formula1>Budget!A1</formula1><formula2>Budget!B1</formula2></dataValidation></dataValidations>",
                "<dataValidations><dataValidation><formula1>'Q1 Budget'!A1</formula1><formula2>'Q1 Budget'!B1</formula2></dataValidation></dataValidations>",
                2,
            ),
            // A run of siblings, bare and in a wrapper.
            (
                "conditionalFormatting",
                "<conditionalFormatting><cfRule><formula>Budget!A1&gt;0</formula></cfRule></conditionalFormatting><conditionalFormatting><cfRule><formula>Budget!A2</formula></cfRule></conditionalFormatting>",
                "<conditionalFormatting><cfRule><formula>'Q1 Budget'!A1&gt;0</formula></cfRule></conditionalFormatting><conditionalFormatting><cfRule><formula>'Q1 Budget'!A2</formula></cfRule></conditionalFormatting>",
                2,
            ),
            (
                "conditionalFormatting",
                "<w><!--c--><conditionalFormatting><cfRule><formula>Budget!A1</formula></cfRule></conditionalFormatting></w>",
                "<w><!--c--><conditionalFormatting><cfRule><formula>'Q1 Budget'!A1</formula></cfRule></conditionalFormatting></w>",
                1,
            ),
            ("dataValidations", "<w/>", "<w/>", 0),
            ("other", "not xml", "not xml", 0),
        ] {
            let (got, n) = rename_element(local, src, "Budget", "Q1 Budget").unwrap();
            assert_eq!((&*got, n), (want, count), "{local}");
        }
        assert!(rename_element("hyperlinks", "<hyperlinks>", "x", "y").is_err());
        assert!(rename_element("dataValidations", "<w/><w/>", "x", "y").is_err());
    }
}
