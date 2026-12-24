use crate::*;
use std::rc::Rc;

/// NameAdd is name.add.
#[derive(Clone, Default, godrive::Plan)]
pub struct NameAdd {
    #[tag(
        json = "name",
        doc = "The name: starts with a letter, _ or \\; letters, digits, _ and . after; not a cell reference such as A1 or R1C1, TRUE or FALSE, nor the name of a table; at most 255 characters."
    )]
    pub name: String,
    #[tag(
        json = "refers_to",
        doc = "What it refers to, as a formula: =Budget!$A$1:$B$10, =0.2. The = may be left out.",
        chars = "xml"
    )]
    pub refers_to: String,
    #[tag(
        json = "scope",
        doc = "\"document\" (default), the whole workbook, or a sheet: sheet:Budget."
    )]
    pub scope: Option<NameScope>,
}

impl Spec for NameAdd {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        NameAdd::run(self, env)
    }

    fn respell(&mut self) {
        respell_formula(&mut self.refers_to);
    }
}

/// opNameAdd is name.add's entry in the operation table.
pub(crate) fn op_name_add() -> OpDef {
    let op = new_op::<NameAdd>(
        "name.add",
        "Adds a defined name that refers to a range, a constant or a formula.",
    );
    OpDef {
        rules: name_add_rules(),
        refuses: vec![
            no("a name the workbook has in the same scope, or a table has, ignoring case")
                .at("name")
                .detail("for a table, table Sales"),
            no("a scope naming no sheet")
                .code(cli::CODE_NOT_FOUND)
                .at("scope"),
        ],
        ..op
    }
}

impl NameAdd {
    /// Run (chunk G13): a name that exists in the same scope (ignoring case),
    /// or that a table of the workbook has (table.add's rule), is
    /// operation_failed (path name); a scope sheet that does not exist is
    /// not_found (path scope). It appends <definedName name localSheetId?>
    /// with the stored formula (formula.Store, no "=") to definedNames
    /// (created in x:CT_Workbook order), and marks values (MarkValues).
    /// Changed: the name.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        let scope = self.scope.as_ref().map_or("", |s| s.sheet.as_str());
        let no_scope = || {
            refuse(
                cli::CODE_NOT_FOUND,
                "scope",
                format!("the workbook has no sheet {scope}"),
            )
        };
        let stored_sheet = if scope.is_empty() {
            String::new()
        } else {
            env.ws.sheet_ref(scope).ok_or_else(no_scope)?.name
        };
        let same = gostd::strings::equal_fold;
        for n in env
            .ws
            .defined_names()
            .map_err(|e| from_edit(e, "name"))?
            .iter()
        {
            if same(&n.name, &self.name)
                && same(&n.sheet, scope)
                && (!scope.is_empty() || n.local_id < 0)
            {
                return Err(refuse(
                    cli::CODE_OPERATION_FAILED,
                    "name",
                    format!("the name {} already exists", self.name),
                )
                .into());
            }
        }
        if let Some(table) = env.ws.table_named(&self.name) {
            let msg = format!(
                "the table {table} has the name; a defined name is unique among table names, ignoring case"
            );
            return Err(Rejection {
                detail: format!("table {table}"),
                ..refuse(cli::CODE_OPERATION_FAILED, "name", msg)
            }
            .into());
        }
        let refers_to = |msg| refuse(cli::CODE_INVALID_OPERATION, "refers_to", msg);
        let Some(body) = self.refers_to.strip_prefix('=').filter(|b| !b.is_empty()) else {
            return Err(refers_to(format!(
                "refers_to {} must be a formula starting with =",
                gostd::fmt::q(&self.refers_to)
            ))
            .into());
        };
        let stored = xlsx_formula::store(body)
            .map_err(|e| refers_to(format!("refers_to cannot be stored: {e}")))?;
        env.ws
            .add_defined_name(&self.name, scope, &stored)
            .map_err(|e| {
                if e.is(&xlsx_edit::err_not_found()) {
                    no_scope().into()
                } else {
                    from_edit(e, "name")
                }
            })?;
        env.ws.mark_values();
        env.changed_name(&xlsx_model::name_id(&stored_sheet, &self.name));
        Ok(())
    }
}
