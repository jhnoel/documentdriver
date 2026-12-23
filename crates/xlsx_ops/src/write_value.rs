use crate::*;
use xlsx_sheet::FormulaType;

impl Env {
    /// facts reads what PlanCell needs about (row, col) of s. A styles part
    /// that cannot be read (*edit.Unreadable) is not an error here: the
    /// facts say no style can be added (HasStyles false, the format General)
    /// and stylesErr is that fault, which only a write that needs a style
    /// reports (contract §10: a defect elsewhere never blocks a write).
    pub(crate) fn facts(
        &self,
        s: &xlsx_edit::Sheet,
        row: i64,
        col: i64,
    ) -> std::result::Result<(CellFacts, Option<gostd::Error>), gostd::Error> {
        let mut f = self.cell_facts(s, row, col)?;
        let mut styles_err = None;
        match self.ws.styles() {
            Ok(st) => {
                f.has_styles = true;
                if !f.exists && f.style >= st.count() {
                    f.style = 0;
                }
                if let Some((_, code)) = st.num_fmt(f.style) {
                    f.num_fmt = xlsx_numfmt::classify(&code);
                }
            }
            Err(e) if e.is(&xlsx_edit::err_no_styles()) => {}
            Err(e) if e.find::<xlsx_edit::Unreadable>().is_some() => styles_err = Some(e),
            Err(e) => return Err(e),
        }
        Ok((f, styles_err))
    }

    /// cellFacts reads the facts of (row, col) of s that need no styles. A new
    /// cell takes style 0 where its row or column names a negative style, and
    /// in facts where it names one cellXfs does not have.
    pub(crate) fn cell_facts(
        &self,
        s: &xlsx_edit::Sheet,
        row: i64,
        col: i64,
    ) -> std::result::Result<CellFacts, gostd::Error> {
        let c = s.cell(row, col)?;
        let tables = self.ws.tables(&s.name())?;
        let style = if c.exists {
            c.raw.s
        } else {
            s.default_style(row, col)?
        };
        Ok(CellFacts {
            row,
            col,
            exists: c.exists,
            raw: c.raw,
            style: style.max(0),
            date1904: self.ws.date1904(),
            anchors: s.anchors(),
            tables,
            ..CellFacts::default()
        })
    }

    /// writeValue writes v into (row, col) of s: nothing when v is what read
    /// shows for the cell (unchanged: wrote false, no bytes touched, no
    /// refusal), else facts, PlanCell, then the plan (unshare, date style,
    /// ClearCell or RenderCell and SetCell). Refusals name field.
    pub(crate) fn write_value(
        &self,
        s: &xlsx_edit::Sheet,
        row: i64,
        col: i64,
        v: &CellValue,
        field: &str,
    ) -> std::result::Result<bool, gostd::Error> {
        let edit = |e| from_edit(e, field);
        let c = s.cell(row, col).map_err(edit)?;
        if self.unchanged(s, &c, v) {
            return Ok(false);
        }
        let (f, styles_err) = self.facts(s, row, col).map_err(edit)?;
        let w = plan_cell(&f, v).map_err(|e| match styles_err {
            // The write needs a style and the styles part is the fault.
            Some(fault)
                if e.with_as(|r: &Rejection| r.code == cli::CODE_UNREADABLE_TARGET)
                    == Some(true) =>
            {
                edit(fault)
            }
            _ => self.qualify(e, &s.name(), field),
        })?;
        // The edit below changes the sheet's anchors: do not hold them.
        drop(f);
        if w.unshare {
            self.unshare(s, row, col).map_err(edit)?;
        }
        if w.clear {
            s.clear_cell(row, col).map_err(edit)?;
            return Ok(true);
        }
        let mut style = w.style;
        if w.date_format != 0 {
            style = self
                .ws
                .styles()
                .and_then(|st| st.with_num_fmt(style, w.date_format))
                .map_err(edit)?;
        }
        let x = xlsx_edit::render_cell(&s.prefix(), row, col, style, &w.content)?;
        s.set_cell(row, col, &x).map_err(edit)?;
        Ok(true)
    }

    /// qualify sets a kernel refusal's field and puts the sheet in its detail.
    pub(crate) fn qualify(&self, err: gostd::Error, sheet_name: &str, field: &str) -> gostd::Error {
        let Some(mut out) = err.with_as(Rejection::clone) else {
            return err;
        };
        out.field = field.into();
        if !out.detail.is_empty() && !out.detail.contains('!') {
            out.detail = out.detail.replacen(
                " at ",
                &format!(" at {}!", xlsx_formula::quote_sheet(sheet_name)),
                1,
            );
        }
        if out.code.is_empty() {
            out.code = cli::CODE_OPERATION_FAILED.into();
        }
        out.into()
    }

    /// unshare turns the shared group whose master is (row, col) into plain
    /// formulas: every other member gets formula.Translate of the text the
    /// master has now (an earlier op may have rewritten it) through Sheet.SetFormula, so that the master can be overwritten
    /// without orphaning a child (E5). Members are the cells inside the
    /// master's ref carrying its si without text. A master whose ref does not
    /// parse is refused (operation_failed): its children cannot be found. A
    /// cell that earlier ops left without a shared master formula has no
    /// group. It is a TooLarge, before any member is written, when they take
    /// more than the operation has room for (Workspace::room).
    pub(crate) fn unshare(
        &self,
        s: &xlsx_edit::Sheet,
        row: i64,
        col: i64,
    ) -> std::result::Result<(), gostd::Error> {
        let master = s.index().and_then(|ix| {
            ix.with_masters(|ms| ms.iter().rfind(|m| m.row == row && m.col == col).cloned())
        });
        let Some(m) = master else {
            return Ok(());
        };
        let mf = s.cell(row, col)?.raw.f;
        if !mf.present || mf.type_ != FormulaType::Shared || !mf.siok || mf.text.is_empty() {
            return Ok(());
        }
        if !m.ref_ok {
            // Its children cannot be found without a ref: writing over it
            // would orphan them (E5).
            let msg = "the cell is the master of a shared formula whose ref does not parse; its other cells cannot be written out";
            let detail = format!(
                "a shared formula at {}",
                xlsx_model::cell(&s.name(), row, col)
            );
            return Err(Rejection {
                detail,
                ..refuse(cli::CODE_OPERATION_FAILED, "", msg)
            }
            .into());
        }
        let (r1, c1, r2, c2) = m.ref_.bounds();
        let mut members = Vec::new();
        s.each(r1, c1, r2, c2, &mut |c| {
            let f = &c.raw.f;
            if f.present
                && f.type_ == FormulaType::Shared
                && f.siok
                && f.si == mf.si
                && f.text.is_empty()
            {
                members.push((c.row, c.col));
            }
            Ok(())
        })?;
        let at = |row, col| xlsx_formula::FormulaCell {
            row,
            col,
            ..Default::default()
        };
        let room = self.ws.room();
        if room > 0 && (members.len() * mf.text.len()) as i64 > room / 4 {
            let cells: Vec<_> = members.iter().map(|&(r, c)| at(r, c)).collect();
            if xlsx_formula::translated_size(&mf.text, at(row, col), &cells, room) > room {
                let part = s.part_name();
                return Err(gostd::Error::of(xlsx_shift::TooLarge { part, room }));
            }
        }
        for (r, c) in members {
            let text = xlsx_formula::translate(&mf.text, at(row, col), at(r, c)).map_err(|e| {
                let cell = xlsx_model::cell(&s.name(), r, c);
                refuse(
                    cli::CODE_OPERATION_FAILED,
                    "",
                    format!("the shared formula of {cell} cannot be written out: {e}"),
                )
            })?;
            s.set_formula(
                r,
                c,
                Some(&xlsx_edit::Formula {
                    text,
                    ..Default::default()
                }),
            )?;
        }
        Ok(())
    }
}
