use crate::*;
use docx_model as model;
use gostd::fmt::q;
use ooxml_tree::Node;

// The paragraph a plan's address names, wherever one is taken: a paragraph's
// id, an alias of one, a member of the list an alias names, or a table cell
// that holds one paragraph.

/// MEMBER_INFIX goes between the alias of a list paragraph.insert made and
/// the number, from 1, of one of its paragraphs.
pub const MEMBER_INFIX: &str = "/paragraph:";

/// CELL_ADDRESS are the components of a cell's address.
pub(crate) static CELL_ADDRESS: &[&str] = &["table:", "row:", "cell:"];

/// valid_paragraph_alias reports whether s is what follows $ in an alias of
/// a paragraph: a name, or the name of a list and the number of a member.
pub(crate) fn valid_paragraph_alias(s: &str) -> bool {
    let (name, member) = s
        .split_once(MEMBER_INFIX)
        .map_or((s, None), |(name, n)| (name, Some(n)));
    cli::valid_alias(name) && member.is_none_or(|n| address_number(n).is_some_and(|n| n > 0))
}

/// is_cell_address reports whether at has a cell's form: table:1/row:2/cell:3
/// or $name/row:2/cell:3.
pub(crate) fn is_cell_address(at: &str) -> bool {
    table_address_as(at, CELL_ADDRESS).is_none()
}

/// names_several refuses at field the address at, which names the
/// paragraphs ids where one is taken; what says in words what it is, and
/// how one is addressed.
fn names_several(at: &str, field: &str, ids: &[String], what: &str, how: &str) -> gostd::Error {
    /// LISTED is how many of the paragraphs the message names.
    const LISTED: usize = 5;
    let mut list = ids[..ids.len().min(LISTED)].join(", ");
    if ids.len() > LISTED {
        list.push_str(", ...");
    }
    Rejection {
        code: "ambiguous".into(),
        field: field.into(),
        msg: format!("{at} is {what} {} paragraphs ({list}); {how}", ids.len()),
        matches: ids.len() as i64,
        ..Default::default()
    }
    .into()
}

/// refused_at is err with its field, "at" for the resolvers, replaced by the
/// field the address was given in.
fn refused_at(err: gostd::Error, field: &str) -> gostd::Error {
    match rejection(&err) {
        Some(r) => Rejection {
            field: field.into(),
            ..r
        }
        .into(),
        None => err,
    }
}

/// cell_paragraphs are the paragraphs cell holds, those of the tables in it
/// included and those of text boxes not.
fn cell_paragraphs(cell: Node) -> Vec<Node> {
    let mut out = Vec::new();
    cell.walk(&mut |n| {
        if model::is_w(n, "p") {
            out.push(n);
            return false;
        }
        // Of content stored in two forms, one counts.
        n.local() != "Choice"
    });
    out
}

impl Env {
    /// paragraph_id is the id of the one paragraph a names, given in field:
    /// an id is returned as it stands, found or not (the operation looks it
    /// up); an alias, a member of a list or a cell is resolved. What names
    /// nothing is not_found, what names several paragraphs ambiguous.
    pub fn paragraph_id(&self, a: &str, field: &str) -> gostd::Result<String> {
        if is_cell_address(a) {
            return self.cell_paragraph(a).map_err(|err| refused_at(err, field));
        }
        let Some(name) = a.strip_prefix('$') else {
            return Ok(a.to_string());
        };
        let reg = self.work().registry();
        if let Some(ids) = reg.group(name) {
            let how = format!("address one as {a}{MEMBER_INFIX}N");
            return Err(names_several(a, field, &ids, "a list of", &how));
        }
        if let Ok(id) = reg.alias(name) {
            if !id.starts_with('$') {
                return Ok(id);
            }
            return Err(reject(
                "not_found",
                field,
                format!(
                    "{a} names a table, or rows or columns of one, not a paragraph; a cell that holds one paragraph is addressed as {a}/row:1/cell:1"
                ),
            ));
        }
        let list = name.split_once(MEMBER_INFIX).map(|(list, _)| list);
        let msg = match list.map(|l| (l, reg.group(l), reg.taken(l))) {
            Some((l, Some(ids), _)) => {
                format!("{a} is out of range: ${l} names {} paragraphs", ids.len())
            }
            Some((l, None, true)) => format!("{a}: ${l} is not a list of paragraphs"),
            _ => format!("unknown plan-local alias {a}"),
        };
        Err(reject("not_found", field, msg))
    }

    /// cell_paragraph is the id of the one paragraph the cell at holds.
    fn cell_paragraph(&self, at: &str) -> gostd::Result<String> {
        let target = self.resolve_table(at)?;
        let cell = target.cell.expect("a cell address names a cell");
        let ids = cell_paragraphs(cell)
            .into_iter()
            .map(|p| self.work().paragraph_id(p))
            .collect::<gostd::Result<Vec<_>>>()?;
        match ids.as_slice() {
            [id] => Ok(id.clone()),
            [] => Err(reject(
                "not_found",
                "at",
                format!("{} holds no paragraph", q(at)),
            )),
            _ => Err(names_several(
                at,
                "at",
                &ids,
                "a cell that holds",
                "address one by its id",
            )),
        }
    }
}
