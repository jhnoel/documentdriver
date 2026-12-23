use crate::*;
use std::rc::Rc;

/// RangeDeleteHyperlink is range.delete_hyperlink.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct RangeDeleteHyperlink {
    #[tag(
        json = "at",
        doc = "The cell or area whose hyperlinks go: Budget!A1:D10."
    )]
    pub at: RangeAddress,
}

/// opRangeDeleteHyperlink is range.delete_hyperlink's entry in the operation table.
pub(crate) fn op_range_delete_hyperlink() -> OpDef {
    OpDef {
        rules: delete_hyperlink_rules(),
        refuses: vec![
            no("a range that cuts a hyperlink (one that covers cells inside and outside it)")
                .detail("the link's range"),
            no("hyperlinks that cannot be read").unreadable(),
        ],
        ..new_op::<RangeDeleteHyperlink>(
            "range.delete_hyperlink",
            "Removes the hyperlinks of a cell or area. The cells' values and formats are not changed; a range without hyperlinks is left as it is.",
        )
    }
}

impl Spec for RangeDeleteHyperlink {
    /// Run removes every hyperlink whose range lies inside at; one whose
    /// range crosses at is operation_failed (LinksInside), and a range with
    /// none inside is a no-op. An emptied hyperlinks element is removed. A
    /// relationship a removed link named that nothing else in the sheet
    /// names any more is removed. Changed: the range.
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let a = &self.at;
        let s = env.sheet(&a.sheet, "at")?;
        let (xml, list) = sheet_links(&s)?;
        let inside = links_inside(&list.links, &s.name(), a.r1, a.c1, a.r2, a.c2)?;
        if inside.is_empty() {
            return Ok(());
        }
        let out = splice_links(&xml, &list, &inside, "", "")?;
        s.set_element("hyperlinks", &out)?;
        drop_unused_link_rels(&s, &list, &inside, "")?;
        env.changed_facts(
            &a.sheet,
            [a.r1, a.c1, a.r2, a.c2],
            xlsx_model::Shows::HYPERLINKS,
        );
        Ok(())
    }
}
