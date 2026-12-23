use crate::*;
use gostd::{bail, errorf};
use ooxml_splice::Writer;
use ooxml_tree::Node;
use xlsx_sml::main_child;

impl Workspace {
    /// sheetEntry returns the workbook's index-th <sheet> element (tab
    /// order) through the workbook handle.
    pub(crate) fn sheet_entry(&self, index: i64) -> std::result::Result<Node, gostd::Error> {
        let h = self.workbook_handle()?;
        let Some(sheets) = main_child(h.elem(0), "sheets") else {
            bail!("edit: the workbook has no sheets element");
        };
        // As xlsx_sml::sheet_entries counts.
        usize::try_from(index)
            .ok()
            .and_then(|i| {
                sheets
                    .elements_seq()
                    .filter(|e| e.is(sheets.space(), "sheet"))
                    .nth(i)
            })
            .ok_or_else(|| errorf!("edit: sheet entry {index} is gone"))
    }

    /// SetSheetState sets the index-th sheet's sheet@state to state as
    /// stored ("hidden", "veryHidden"), or removes the attribute for
    /// "visible" (its default, as Excel writes a visible sheet), then
    /// ReloadBook. A sheet already in that state is left alone. The caller
    /// keeps one sheet visible.
    pub fn set_sheet_state(
        &self,
        index: i64,
        state: &str,
    ) -> std::result::Result<(), gostd::Error> {
        let e = self.sheet_entry(index)?;
        if e.attr("state").unwrap_or("visible".into()) == state {
            return Ok(());
        }
        let h = self.workbook_handle()?;
        if state == "visible" {
            h.remove_node_attr(e, "state")?;
        } else {
            h.set_node_attr(e, "state", state)?;
        }
        self.reload_book()
    }

    /// ActiveTabs returns each bookViews/workbookView's activeTab, in
    /// document order (0, the schema default, when absent or not an index);
    /// a workbook with no bookViews has one view, on sheet 0.
    pub fn active_tabs(&self) -> std::result::Result<Vec<i64>, gostd::Error> {
        let h = self.workbook_handle()?;
        let Some(views) = main_child(h.elem(0), "bookViews") else {
            return Ok(vec![0]);
        };
        Ok(views
            .elements_seq()
            .filter(|e| e.is(views.space(), "workbookView"))
            .map(|e| {
                e.attr("activeTab")
                    .and_then(|v| xlsx_sml::parse_index(&v))
                    .unwrap_or(0)
            })
            .collect())
    }

    /// SetActiveTab sets the view-th workbookView's activeTab to tab, or
    /// removes the attribute for 0, its default, as Excel writes it. A
    /// workbook with no bookViews gets <bookViews><workbookView/> for a tab
    /// other than 0 (ensureBookView).
    pub fn set_active_tab(&self, view: i64, tab: i64) -> std::result::Result<(), gostd::Error> {
        let h = self.workbook_handle()?;
        let mut views = main_child(h.elem(0), "bookViews");
        if views.is_none() {
            if tab == 0 {
                return Ok(());
            }
            views = self.ensure_book_view()?;
        }
        let e = views.and_then(|views| {
            let i = usize::try_from(view).ok()?;
            views
                .elements_seq()
                .filter(|e| e.is(views.space(), "workbookView"))
                .nth(i)
        });
        let Some(e) = e else {
            bail!("edit: workbookView {view} is gone");
        };
        if tab == 0 {
            // 0 is the default, which Excel leaves unwritten.
            return h.remove_node_attr(e, "activeTab");
        }
        h.set_node_attr(e, "activeTab", &tab.to_string())
    }

    /// ensureBookView returns the workbook's bookViews, first adding
    /// <bookViews><workbookView/></bookViews> where the schema puts it when
    /// there is none (every workbookView attribute is optional).
    pub(crate) fn ensure_book_view(&self) -> std::result::Result<Option<Node>, gostd::Error> {
        let h = self.workbook_handle()?;
        let root = h.elem(0);
        if let Some(v) = main_child(root, "bookViews") {
            return Ok(Some(v));
        }
        let mut wr = Writer::default();
        wr.start("bookViews");
        wr.start("workbookView");
        wr.end();
        wr.end();
        let frag = wr.string()?;
        self.insert_small(&self.wb, root, "x:CT_Workbook", "bookViews", &frag)?;
        Ok(main_child(root, "bookViews"))
    }
}
