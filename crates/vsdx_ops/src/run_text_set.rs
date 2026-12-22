use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

impl TextSetSpec {
    /// Run implements text.set: it replaces the shape's shown text with the
    /// HTML's body, when the body already shows the HTML (as read renders
    /// it) it writes nothing, when the HTML is what read showed for the
    /// input it puts back the input's own Text and Character and Paragraph
    /// sections (ruling A5), and a shape showing its master's text gains
    /// a local Text with local rows only where the HTML differs from the
    /// inherited ones. The HTML must account for every field of the shown
    /// text (contract section 7, chunk CC11): sent back, or listed in
    /// delete (a listed field is removed from the Text and its Field row
    /// deleted, and is in the result's deleted; a field both sent back and
    /// listed is deleted), else operation_failed at html with the addresses
    /// left out in detail. A field placeholder whose shape is not the target,
    /// or whose number is past the shape's fields, is not_found at html; a
    /// Foreign or guide shape and a master shape are operation_failed at
    /// at; a page whose part cannot be edited is unreadable_target.
    pub fn run(
        &self,
        ws: &Rc<vsdx_edit::Workspace>,
        aliases: &std::collections::BTreeMap<String, String>,
        _arg2: &str,
        _arg3: Rc<dyn ids::Source>,
    ) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        let (resolved, addr) = text_set_address(&self.at, aliases)?;
        let (mut body, mut formats) = vsdx_text::parse_html(&self.html)
            .map_err(|e| cli::err!(cli::CODE_INVALID_OPERATION, "html", "{e}"))?;
        let st = load_text_shape(ws, &addr, &resolved)?;
        shape_refusal(&st.res, Some(&st.shape), &resolved, "at", false)?;
        resolve_text_fields(&mut body, &st.fields, &addr, &resolved)?;
        let deleted = resolve_text_deletes(&self.delete, aliases, &st.fields, &addr, &resolved)?;
        check_text_field_accounting(&body, &st, &deleted, &resolved)?;
        strip_text_deletes(&mut body, &deleted);
        if vsdx_text::render(&st.body, &st.form, &resolved)
            == vsdx_text::render(&body, &formats, &resolved)
        {
            return Ok(Default::default());
        }
        let written = |deleted: Vec<String>| {
            Ok((
                String::new(),
                vec![resolved.clone()],
                deleted,
                String::new(),
            ))
        };
        let not_emitted = |e: gostd::Error| cli::err!(cli::CODE_OPERATION_FAILED, "html", "{e}");
        if deleted.is_empty() {
            // The html read showed for the input puts the input's text back,
            // byte for byte, rather than the canonical text XML.
            if text_restore_input(ws, &st, &body, &formats, &resolved)? {
                return written(Vec::new());
            }
            if let Some(kept) = text_set_keep_rows(&st, &body, &formats) {
                let text_el = vsdx_emit::text_element(&kept).map_err(not_emitted)?;
                ws.replace_text(&resolved, &text_el)?;
                return written(Vec::new());
            }
        }
        (body, formats) = vsdx_text::renumber(&body, &formats);
        let filtered = text_set_filter(&st, &formats)?;
        let base = text_base(&st.res, Some(&st.shape));
        let (sections, text_el) =
            vsdx_emit::canonical_text_xml(&body, &filtered, Some(&base)).map_err(not_emitted)?;
        ws.set_text(&resolved, &sections, &text_el)?;
        if !deleted.is_empty() && !st.master_text {
            let ixs: Vec<i64> = deleted
                .iter()
                .map(|&n| st.fields[n as usize - 1].ix)
                .collect();
            ws.delete_field_rows(&resolved, &ixs)?;
        }
        written(
            deleted
                .iter()
                .map(|&n| vsdx_vsd::field_id(&resolved, n))
                .collect(),
        )
    }
}

/// textSetAddress resolves an `at` of text.set to a shape address and
/// its parsed form: an alias is looked up in aliases (with what may
/// follow it, $p/s5), a master shape and a stencil are refused here
/// (the edit layer would otherwise have no master to check against),
/// and anything else is not_found at at.
pub(crate) fn text_set_address(
    at: &str,
    aliases: &std::collections::BTreeMap<String, String>,
) -> std::result::Result<(String, vsdx_vsd::Address), gostd::Error> {
    let resolved = resolve_alias(at, aliases, "at")?;
    let a = match vsdx_vsd::parse(&resolved) {
        Ok(a) if a.kind == vsdx_vsd::KIND_SHAPE => a,
        _ => {
            return Err(cli::err!(
                cli::CODE_OPERATION_FAILED,
                "at",
                "{resolved} is not a shape address"
            )
            .into());
        }
    };
    if a.in_master {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{resolved} is a master shape: masters cannot be edited"
        )
        .into());
    }
    Ok((resolved, a))
}

/// textShape holds what text.set reads of its target before writing:
/// the shape and its owner (itself, or its master shape when it shows
/// the master's Text) as resolver shapes, the shown body and formats,
/// masterText whether the shown Text is the master's (its Field rows
/// live on the master shape, so text.set deletes no local row for a
/// field it drops), and the shown fields in text order.
#[derive(Clone)]
pub(crate) struct TextShape {
    pub(crate) res: Rc<vsdx_inherit::Resolver>,
    pub(crate) shape: Rc<vsdx_inherit::Shape>,
    pub(crate) body: vsdx_text::Body,
    pub(crate) form: vsdx_text::Formats,
    pub(crate) master_text: bool,
    /// fields is the shown Text's fld elements in order: the IX of the
    /// n-th field and its cached text.
    pub(crate) fields: Vec<TextField>,
}

/// textField is one fld of a shown Text: its Field row IX and the text
/// stored in the element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextField {
    pub(crate) ix: i64,
    pub(crate) text: String,
}

/// loadTextShape reads the target shape of address a from the working
/// tree of its page: the shape node from the core's tree (so a prior
/// op's text is visible), indexed through inherit against the
/// workspace's document (ws.Doc: pages an earlier op added included;
/// masters and styles as opened, which no op changes). It refuses stencils, Foreign and guide shapes, and
/// reports a missing page or shape as not_found at at and an unreadable
/// page part as unreadable_target.
pub(crate) fn load_text_shape(
    ws: &vsdx_edit::Workspace,
    a: &vsdx_vsd::Address,
    resolved: &str,
) -> std::result::Result<TextShape, gostd::Error> {
    // The workspace's document has the pages earlier operations added; a
    // document opened from the package does not.
    let d = ws.doc();
    if d.kind.get() == vsdx_doc::STENCIL {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{resolved} is in a stencil: stencils cannot be edited"
        )
        .into());
    }
    let (part, root) = page_contents(ws, a)?;
    let Some(node) = ws.shape_in(&part, root, a.shape, a.dup) else {
        return Err(cli::err!(cli::CODE_NOT_FOUND, "at", "no {resolved}: not found").into());
    };
    if let Some(typ) = foreign_or_guide(node) {
        return Err(cli::err!(
            cli::CODE_OPERATION_FAILED,
            "at",
            "{resolved} is a {typ} shape: text cannot be set"
        )
        .into());
    }
    Ok(shown_text(vsdx_inherit::new(&d), text_shape_of(node)))
}

/// foreignOrGuide returns the Type of node when it is a Foreign or
/// guide shape, whose text and style no operation sets.
pub(crate) fn foreign_or_guide(node: Node) -> Option<String> {
    node.attr("Type")
        .filter(|t| *t == vsdx_vsd::SHAPE_TYPE_FOREIGN || *t == vsdx_vsd::SHAPE_TYPE_GUIDE)
        .map(|t| t.into_owned())
}

/// shownText builds the TextShape of shape: its body, formats,
/// masterText and fields from the text the shape shows (its own Text,
/// else its master's).
///
/// (Go: `fillShownText`)
pub(crate) fn shown_text(
    res: Rc<vsdx_inherit::Resolver>,
    shape: Rc<vsdx_inherit::Shape>,
) -> TextShape {
    let (eff, origin) = res.text(Some(&shape));
    let mut st = TextShape {
        res,
        shape,
        body: Default::default(),
        form: Default::default(),
        master_text: false,
        fields: Vec::new(),
    };
    let Some(eff) = eff else { return st };
    st.master_text = origin == vsdx_inherit::MASTER;
    st.body = vsdx_text::parse(eff).0;
    st.form = text_set_formats(&st.res, &st.shape);
    st.fields = text_set_fields(eff);
    st
}

/// textRestoreInput puts back the input's own Text and Character and
/// Paragraph sections of the shape at resolved when body and formats
/// render as the text read showed for the input (ruling A5, R2(b)), and
/// reports whether it did. A shape the plan made, or whose input text
/// the edit layer did not record (edit.ErrNoInputText), is left to the
/// caller's write.
pub(crate) fn text_restore_input(
    ws: &vsdx_edit::Workspace,
    st: &TextShape,
    body: &vsdx_text::Body,
    formats: &vsdx_text::Formats,
    resolved: &str,
) -> std::result::Result<bool, gostd::Error> {
    let Some(orig) = ws.input_shape(resolved)? else {
        return Ok(false);
    };
    let in_ = (*st.shape).clone();
    *in_.sheet.borrow_mut() = Some(vsdx_sheet::index(orig).0);
    let ist = shown_text(st.res.clone(), Rc::new(in_));
    if vsdx_text::render(&ist.body, &ist.form, resolved)
        != vsdx_text::render(body, formats, resolved)
    {
        return Ok(false);
    }
    match ws.restore_text(resolved) {
        Ok(()) => Ok(true),
        Err(e) if e.is(&vsdx_edit::err_no_input_text()) => Ok(false),
        Err(e) => Err(e),
    }
}

/// parseID parses a stored ID attribute: an unsigned 32-bit integer.
fn parse_id(v: &str) -> Option<u32> {
    gostd::strconv::parse_uint(v, 10, 32).ok().map(|u| u as u32)
}

/// textShapeOf builds the resolver shape of a shape node: its sheet,
/// its style attributes and its master, inherited from the nearest
/// enclosing shape that stores one (a group child's master).
pub(crate) fn text_shape_of(node: impl Into<Option<Node>>) -> Rc<vsdx_inherit::Shape> {
    let sh = vsdx_inherit::Shape::default();
    let Some(node) = node.into() else {
        return Rc::new(sh);
    };
    *sh.sheet.borrow_mut() = Some(vsdx_sheet::index(node).0);
    let set_style = |i: usize, u: u32| {
        let (mut styles, mut has) = (sh.styles.get(), sh.has_style.get());
        (styles[i], has[i]) = (u, true);
        sh.styles.set(styles);
        sh.has_style.set(has);
    };
    for (name, value) in node.attrs_seq() {
        if !matches!(
            name,
            "Master" | "MasterShape" | "LineStyle" | "FillStyle" | "TextStyle"
        ) {
            continue;
        }
        let Some(u) = parse_id(&value) else { continue };
        match name {
            "Master" => {
                sh.master.set(u);
                sh.has_master.set(true);
            }
            "MasterShape" => {
                sh.master_shape.set(u);
                sh.has_m_shape.set(true);
            }
            "LineStyle" => set_style(0, u),
            "FillStyle" => set_style(1, u),
            _ => set_style(2, u),
        }
    }
    if sh.has_master.get() {
        return Rc::new(sh);
    }
    let mut parent = node.parent();
    while let Some(p) = parent {
        parent = p.parent();
        if p.kind() != ooxml_tree::Kind::ElementNode || p.local() != vsdx_vsd::ELEM_SHAPE {
            continue;
        }
        if let Some(u) = p.attr("Master").and_then(|v| parse_id(&v)) {
            sh.master.set(u);
            sh.has_master.set(true);
            break;
        }
    }
    Rc::new(sh)
}

/// textSetFields returns the fld elements of a shown Text in text
/// order, with their IX and cached text.
pub(crate) fn text_set_fields(eff: Node) -> Vec<TextField> {
    let mut out = Vec::new();
    for c in eff
        .elements_seq()
        .filter(|c| c.local() == vsdx_vsd::ELEM_FIELD)
    {
        let Some(ix) = c
            .attr("IX")
            .and_then(|v| gostd::strconv::atoi(&v).ok())
            .filter(|&ix| ix >= 0)
        else {
            continue;
        };
        out.push(TextField {
            ix,
            text: c.text().into_owned(),
        });
    }
    out
}

/// fieldOf returns the 1-based number of the field raw names when raw
/// is a field address of the shape at addr.
fn field_of(raw: &str, addr: &vsdx_vsd::Address) -> Option<i64> {
    let r = vsdx_vsd::parse(raw).ok()?;
    let same = r.kind == vsdx_vsd::KIND_FIELD
        && !r.in_master
        && r.container == addr.container
        && r.page_dup == addr.page_dup
        && r.shape == addr.shape
        && r.dup == addr.dup;
    same.then_some(r.n)
}

/// resolveTextFields maps every field placeholder of body to the IX and
/// cached text of the shape's n-th fld, leaving Ref as written: a
/// placeholder whose shape is not the target, or whose number is past
/// the shape's fields, is not_found at html.
pub(crate) fn resolve_text_fields(
    body: &mut vsdx_text::Body,
    fields: &[TextField],
    addr: &vsdx_vsd::Address,
    resolved: &str,
) -> std::result::Result<(), gostd::Error> {
    for run in body.paras.iter_mut().flat_map(|p| p.runs.iter_mut()) {
        if run.ref_.is_empty() {
            continue;
        }
        let Some(field) = field_of(&run.ref_, addr)
            .filter(|&n| n >= 1)
            .and_then(|n| fields.get(n as usize - 1))
        else {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                "html",
                "field {} is not in {resolved}: not found",
                run.ref_
            )
            .into());
        };
        run.field = field.ix;
        run.text = field.text.clone();
    }
    Ok(())
}

/// resolveTextDeletes resolves the delete list to the 1-based field
/// numbers (in text order) of the shape's shown fields it names: a raw
/// is resolved through aliases, and one that is not a field of the
/// target shape (or past its fields) is not_found at delete. Listed
/// twice counts once.
pub(crate) fn resolve_text_deletes(
    list: &[String],
    aliases: &std::collections::BTreeMap<String, String>,
    fields: &[TextField],
    addr: &vsdx_vsd::Address,
    resolved: &str,
) -> std::result::Result<Vec<i64>, gostd::Error> {
    let mut want = std::collections::BTreeSet::new();
    for raw in list {
        let target = resolve_alias(raw, aliases, "delete")?;
        let Some(n) = field_of(&target, addr).filter(|&n| n >= 1 && n <= fields.len() as i64)
        else {
            return Err(cli::err!(
                cli::CODE_NOT_FOUND,
                "delete",
                "field {raw} is not in {resolved}: not found"
            )
            .into());
        };
        want.insert(n);
    }
    Ok(want.into_iter().collect())
}

/// placeholder returns the field number of a run's Ref, and None when
/// the run is no field placeholder.
fn placeholder(run: &vsdx_text::Run) -> Option<i64> {
    if run.ref_.is_empty() {
        return None;
    }
    vsdx_vsd::parse(&run.ref_)
        .ok()
        .filter(|r| r.kind == vsdx_vsd::KIND_FIELD)
        .map(|r| r.n)
}

/// checkTextFieldAccounting refuses a text.set whose body leaves a
/// shown field out without listing it in delete: every field of the
/// shown text is either sent back (its placeholder is in body) or
/// deleted, and one left out is operation_failed at html with the
/// addresses left out in detail, in text order.
pub(crate) fn check_text_field_accounting(
    body: &vsdx_text::Body,
    st: &TextShape,
    deleted: &[i64],
    resolved: &str,
) -> std::result::Result<(), gostd::Error> {
    let kept: std::collections::HashSet<i64> = body
        .paras
        .iter()
        .flat_map(|p| &p.runs)
        .filter_map(placeholder)
        .collect();
    let gone: std::collections::HashSet<i64> = deleted.iter().copied().collect();
    let left_out: Vec<String> = (1..=st.fields.len() as i64)
        .filter(|n| !kept.contains(n) && !gone.contains(n))
        .map(|n| vsdx_vsd::field_id(resolved, n))
        .collect();
    if left_out.is_empty() {
        return Ok(());
    }
    Err(cli::err!(
        cli::CODE_OPERATION_FAILED,
        "html",
        "html must send back every field of {resolved} or list it in delete"
    )
    .with_detail(left_out.join(", "))
    .into())
}

/// stripTextDeletes removes the placeholders of the deleted fields
/// from body: a field both sent back and listed for deletion is
/// deleted, so its run does not reach the written Text.
pub(crate) fn strip_text_deletes(body: &mut vsdx_text::Body, deleted: &[i64]) {
    if deleted.is_empty() {
        return;
    }
    let gone: std::collections::HashSet<i64> = deleted.iter().copied().collect();
    for p in &mut body.paras {
        p.runs
            .retain(|run| !placeholder(run).is_some_and(|n| gone.contains(&n)));
    }
}

/// textSetFormats builds the formats the HTML shows for the text of
/// shape owner, as read shows them (ruling B78): the rows owner has
/// through its own sheet or its master shape, whichever sheet owns the
/// Text, with their effective cells (textSetPair), each field shown
/// when it differs from the shape's text style chain, as model.formats
/// does (ruling B90); a value the style already shows (12 pt spelled
/// either way) is shown as nothing.
pub(crate) fn text_set_formats(
    r: &vsdx_inherit::Resolver,
    owner: &vsdx_inherit::Shape,
) -> vsdx_text::Formats {
    let below = r.style_base(Some(owner));
    let mut out = vsdx_text::Formats::default();
    for row in r.rows(Some(owner), vsdx_vsd::SECTION_CHARACTER) {
        if row.origin == vsdx_inherit::STYLE || row.key.row_ix < 0 {
            continue;
        }
        out.char
            .insert(row.key.row_ix, text_set_char(r, owner, &below, &row.key));
    }
    for row in r.rows(Some(owner), vsdx_vsd::SECTION_PARAGRAPH) {
        if row.origin == vsdx_inherit::STYLE || row.key.row_ix < 0 {
            continue;
        }
        out.para
            .insert(row.key.row_ix, text_set_para(r, owner, &below, &row.key));
    }
    out
}

/// textSetCellPair is the own and inherited cells of one row cell, as
/// the shown formats read them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct TextSetCellPair {
    pub(crate) own: String,
    pub(crate) inh: Option<String>,
}

/// textSetPair returns the pair of owner and below at key: the own cell
/// when owner holds it through its own sheet or its master shape
/// (inherit.Resolver.ShapeCell), the text style chain's cell at key
/// (below is owner's StyleBase; inherit.Resolver.StyleCell). It is None
/// when owner holds no cell there.
pub(crate) fn text_set_pair(
    r: &vsdx_inherit::Resolver,
    owner: &vsdx_inherit::Shape,
    below: &vsdx_inherit::Shape,
    key: &vsdx_sheet::Key,
) -> Option<TextSetCellPair> {
    let (own, _) = r.shape_cell(Some(owner), key)?;
    Some(TextSetCellPair {
        own: own.v.into_owned(),
        inh: r.style_cell(Some(below), key).map(|c| c.v.into_owned()),
    })
}

/// textSetChar builds the shown character format of one local row.
pub(crate) fn text_set_char(
    r: &vsdx_inherit::Resolver,
    owner: &vsdx_inherit::Shape,
    below: &vsdx_inherit::Shape,
    row: &vsdx_sheet::Key,
) -> vsdx_text::CharFormat {
    let mut f = vsdx_text::CharFormat::default();
    let pair = |cell: &str| text_set_pair(r, owner, below, &row.with_cell(cell.to_string()));
    let color = |v: &str| r.doc().and_then(|d| d.color(v));
    if let Some(p) = pair("Style")
        && let Some(n) = vsdx_vsd::number(&p.own)
    {
        let own = gostd::math::to_int(n);
        let inh = p
            .inh
            .as_deref()
            .and_then(vsdx_vsd::number)
            .map_or(0, gostd::math::to_int);
        f.bold = text_set_on_off(own & 1 != 0, inh & 1 != 0);
        f.italic = text_set_on_off(own & 2 != 0, inh & 2 != 0);
        f.underline = text_set_on_off(own & 4 != 0, inh & 4 != 0);
    }
    if let Some(p) = pair("Strikethru")
        && let Some(on) = text_set_bool(&p.own)
    {
        f.strike = text_set_on_off(on, p.inh.as_deref().is_some_and(text_set_is_on));
    }
    if let Some(p) = pair("Size") {
        f.size = text_set_shown(&p, text_set_points);
    }
    if let Some(p) = pair("Color")
        && let Some(hex) = color(&p.own)
        && p.inh.as_deref().and_then(color).as_ref() != Some(&hex)
    {
        f.color = hex;
    }
    if let Some(p) = pair("Font")
        && !p.own.is_empty()
        && p.own != vsdx_vsd::VALUE_THEMED
        && !p.own.contains(';')
        && p.inh.as_ref() != Some(&p.own)
    {
        f.font = p.own;
    }
    f
}

/// textSetPara builds the shown paragraph format of one local row.
pub(crate) fn text_set_para(
    r: &vsdx_inherit::Resolver,
    owner: &vsdx_inherit::Shape,
    below: &vsdx_inherit::Shape,
    row: &vsdx_sheet::Key,
) -> vsdx_text::ParaFormat {
    let mut f = vsdx_text::ParaFormat::default();
    let pair = |cell: &str| text_set_pair(r, owner, below, &row.with_cell(cell.to_string()));
    if let Some(p) = pair("HorzAlign") {
        f.align = text_set_align(&p);
    }
    if let Some(p) = pair("Bullet") {
        f.bullet = text_set_is_on(&p.own) && !p.inh.as_deref().is_some_and(text_set_is_on);
    }
    if let Some(p) = pair("BulletStr")
        && p.inh.as_ref() != Some(&p.own)
    {
        f.bullet_char = p.own;
    }
    for (cell, set) in [
        ("IndLeft", &mut f.margin_left),
        ("IndRight", &mut f.margin_right),
        ("IndFirst", &mut f.indent),
        ("SpBefore", &mut f.space_before),
        ("SpAfter", &mut f.space_after),
    ] {
        if let Some(p) = pair(cell) {
            *set = text_set_shown(&p, text_set_length);
        }
    }
    if let Some(p) = pair("SpLine") {
        f.line_height = text_set_shown(&p, text_set_line_height);
    }
    f
}

/// textSetOnOff returns the shown form of a bit: "on" only locally, "off"
/// only when the inherited one sets it, "" when they agree.
pub(crate) fn text_set_on_off(own: bool, inh: bool) -> String {
    match (own, inh) {
        (true, false) => "on",
        (false, true) => "off",
        _ => "",
    }
    .to_string()
}

/// textSetBool parses a stored boolean V: a Visio boolean spelling, or
/// a number other than zero.
pub(crate) fn text_set_bool(v: &str) -> Option<bool> {
    vsdx_vsd::bool(v).or_else(|| vsdx_vsd::number(v).map(|n| n != 0.0))
}

/// textSetIsOn reports whether a stored V is set.
pub(crate) fn text_set_is_on(v: &str) -> bool {
    text_set_bool(v) == Some(true)
}

/// textSetShown returns own's value as show spells it, or "" when own
/// is not a number or shows as the inherited one does.
pub(crate) fn text_set_shown(p: &TextSetCellPair, show: fn(f64) -> String) -> String {
    let Some(own) = vsdx_vsd::number(&p.own) else {
        return String::new();
    };
    let shown = show(own);
    match p.inh.as_deref().and_then(vsdx_vsd::number) {
        Some(inh) if show(inh) == shown => String::new(),
        _ => shown,
    }
}

/// textSetAlign returns own's HorzAlign as shown, or "" when it is not
/// 0 to 3 or stores the inherited number.
pub(crate) fn text_set_align(p: &TextSetCellPair) -> String {
    let Some(n) = vsdx_vsd::number(&p.own) else {
        return String::new();
    };
    if p.inh.as_deref().and_then(vsdx_vsd::number) == Some(n) {
        return String::new();
    }
    if n == 0.0 {
        "left"
    } else if n == 1.0 {
        "center"
    } else if n == 2.0 {
        "right"
    } else if n == 3.0 {
        "justify"
    } else {
        ""
    }
    .to_string()
}

/// textSetPoints returns inches in points, as Size shows it.
pub(crate) fn text_set_points(n: f64) -> String {
    geom::format_num(n * vsdx_vsd::POINTS_PER_INCH as f64)
}

/// textSetLength returns inches in points with the unit, as indents
/// and spacings show it.
pub(crate) fn text_set_length(n: f64) -> String {
    geom::format_num(n * vsdx_vsd::POINTS_PER_INCH as f64) + "pt"
}

/// textSetLineHeight returns a SpLine value as shown: a negative value
/// as a percentage, otherwise in points.
pub(crate) fn text_set_line_height(n: f64) -> String {
    if n >= 0.0 {
        return text_set_length(n);
    }
    geom::format_num(-n * 100.0) + "%"
}

/// textSetKeepRows returns body with each run and paragraph pointed at
/// a Character or Paragraph row the shape already shows with the
/// html's format for it (st.form, the lowest such IX), and true when
/// every one has such a row: text.set then writes only the Text and
/// every row and cell stays as stored (a words-only change keeps the
/// format; ruling B90). A plain run or paragraph may also take no
/// marker when the shape shows nothing for row 0. It reports false when
/// some format has no such row, and the caller writes the rows.
pub(crate) fn text_set_keep_rows(
    st: &TextShape,
    body: &vsdx_text::Body,
    formats: &vsdx_text::Formats,
) -> Option<vsdx_text::Body> {
    /// rowOf returns the lowest row of shown with format want, -1 (no
    /// marker) for a plain want when shown has no row 0, else None.
    fn row_of<F: PartialEq + Default>(
        shown: &std::collections::BTreeMap<i64, F>,
        want: &F,
    ) -> Option<i64> {
        let row = shown.iter().find(|(_, f)| *f == want).map(|(&ix, _)| ix);
        row.or_else(|| (!shown.contains_key(&0) && *want == F::default()).then_some(-1))
    }
    let mut out = body.clone();
    for p in &mut out.paras {
        p.pp = row_of(
            &st.form.para,
            formats
                .para
                .get(&p.pp.max(0))
                .unwrap_or(&Default::default()),
        )?;
        for r in &mut p.runs {
            r.cp = row_of(
                &st.form.char,
                formats
                    .char
                    .get(&r.cp.max(0))
                    .unwrap_or(&Default::default()),
            )?;
        }
    }
    Some(out)
}

/// textSetFilter returns the formats text.set writes for the html's
/// formats in (renumbered): the effective format is what the html says,
/// a field it leaves out meaning the text style's value (ruling B90;
/// Visio unconfirmed). For each field of each row the wanted value is
/// compared with what the shape shows there without a local cell
/// (textBase: its master shape's row, then the styles): equal, the
/// field is cleared and the writer keeps the cell in its inherited
/// form; different, the field holds the wanted value, the html's form
/// for a stated field and the style's stored value (emit.Stored) for an
/// unstated one. Style is written as the value without a local cell
/// with bits 1, 2 and 4 as wanted. A field the html leaves out that the
/// style chain has no value for while the shape has one from its master
/// is an error naming the field.
pub(crate) fn text_set_filter(
    st: &TextShape,
    in_: &vsdx_text::Formats,
) -> std::result::Result<vsdx_text::Formats, gostd::Error> {
    let w = TextSetWriter {
        st,
        base: text_base(&st.res, Some(&st.shape)),
        style: st.res.style_base(Some(&st.shape)),
    };
    let mut out = vsdx_text::Formats::default();
    for (&ix, cf) in &in_.char {
        out.char.insert(ix, w.char(ix, cf)?);
    }
    for (&ix, pf) in &in_.para {
        out.para.insert(ix, w.para(ix, pf)?);
    }
    Ok(out)
}

/// textSetWriter holds what textSetFilter compares a row's fields with:
/// the values without a local cell (base) and the shape's text style
/// chain (style, its inherit.Resolver.StyleBase).
#[derive(Clone)]
pub(crate) struct TextSetWriter<'a> {
    pub(crate) st: &'a TextShape,
    pub(crate) base: vsdx_emit::Base,
    pub(crate) style: vsdx_inherit::Shape,
}

/// textSetNoStyle is the error for a field the html leaves out whose
/// text style has no value: name is the field as the detail names it.
pub(crate) fn text_set_no_style(name: &str) -> gostd::Error {
    cli::err!(
        cli::CODE_INVALID_OPERATION,
        "html",
        "a format the html leaves out is the text style's, and the text's style gives no {name}"
    )
    .with_detail(format!("the text's style gives no {name}; state one"))
    .into()
}

impl TextSetWriter<'_> {
    /// styleValue returns the text style chain's stored value of cell in
    /// row ix of section (inherit.Resolver.StyleCell).
    pub(crate) fn style_value(&self, section: &str, ix: i64, cell: &str) -> Option<String> {
        let key = vsdx_sheet::indexed_row_cell(section.to_string(), -1, ix, cell.to_string());
        self.st
            .res
            .style_cell(Some(&self.style), &key)
            .map(|c| c.v.into_owned())
    }

    /// decide returns the value field holds for cell of row ix: stated is
    /// the html's value ("" when left out) and statedNorm its normal form;
    /// norm puts a stored value in the same form. It returns "" when the
    /// wanted value equals the one without a local cell, stated when a
    /// stated value differs, and the style's value as emit.Stored when an
    /// unstated one does; name is the field for textSetNoStyle.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn decide(
        &self,
        section: &str,
        ix: i64,
        cell: &str,
        name: &str,
        stated: &str,
        stated_norm: &str,
        norm: &dyn Fn(&str) -> String,
    ) -> std::result::Result<String, gostd::Error> {
        let base = (self.base)(section, ix, cell);
        let (want, out) = if stated.is_empty() {
            match (self.style_value(section, ix, cell), &base) {
                (Some(v), _) => (norm(&v), vsdx_emit::stored(&v)),
                (None, Some(_)) => return Err(text_set_no_style(name)),
                (None, None) => return Ok(String::new()),
            }
        } else {
            (stated_norm.to_string(), stated.to_string())
        };
        if base.is_some_and(|b| norm(&b) == want) {
            return Ok(String::new());
        }
        Ok(out)
    }
}

/// textSetStyleBits returns a stored Style value's bits, 0 when absent
/// or not a number (Visio's default).
pub(crate) fn text_set_style_bits(v: Option<String>) -> i64 {
    v.and_then(|v| vsdx_vsd::number(&v))
        .map_or(0, gostd::math::to_int)
}

/// textSetOn returns "on" when bit is set in bits, else "off".
pub(crate) fn text_set_on(bits: i64, bit: i64) -> String {
    if bits & bit != 0 { "on" } else { "off" }.to_string()
}

impl TextSetWriter<'_> {
    /// char decides the cells of Character row ix for the html's cf.
    pub(crate) fn char(
        &self,
        ix: i64,
        cf: &vsdx_text::CharFormat,
    ) -> std::result::Result<vsdx_text::CharFormat, gostd::Error> {
        let sec = vsdx_vsd::SECTION_CHARACTER;
        let mut out = vsdx_text::CharFormat::default();
        let without = text_set_style_bits((self.base)(sec, ix, "Style"));
        let style_bits = text_set_style_bits(self.style_value(sec, ix, "Style"));
        let mut want = without;
        for (v, bit) in [(&cf.bold, 1), (&cf.italic, 2), (&cf.underline, 4)] {
            let on = if v.is_empty() {
                style_bits & bit != 0
            } else {
                v == "on"
            };
            want = text_set_bit(want, bit, on);
        }
        if want != without {
            (out.bold, out.italic, out.underline) = (
                text_set_on(want, 1),
                text_set_on(want, 2),
                text_set_on(want, 4),
            );
        }
        out.size = self.decide(
            sec,
            ix,
            "Size",
            "font size",
            &cf.size,
            &text_set_size_norm(&cf.size),
            &text_set_stored_points,
        )?;
        let color_norm = |v: &str| {
            self.st
                .res
                .doc()
                .and_then(|d| d.color(v))
                .unwrap_or_else(|| v.to_string())
        };
        let stated_color = vsdx_vsd::color(&cf.color).unwrap_or_default();
        out.color = self.decide(
            sec,
            ix,
            "Color",
            "font colour",
            &cf.color,
            &stated_color,
            &color_norm,
        )?;
        out.font = self.decide(sec, ix, "Font", "font", &cf.font, &cf.font, &str::to_string)?;
        out.strike = self.flag(sec, ix, "Strikethru", &cf.strike);
        Ok(out)
    }

    /// flag decides a cell that is 0 when no sheet stores it (Strikethru):
    /// stated "on" or "off", else the style's; it returns the wanted
    /// "on"/"off" where it differs from the value without a local cell,
    /// else "".
    pub(crate) fn flag(&self, section: &str, ix: i64, cell: &str, stated: &str) -> String {
        let have = (self.base)(section, ix, cell).is_some_and(|v| text_set_is_on(&v));
        let want = if stated.is_empty() {
            self.style_value(section, ix, cell)
                .is_some_and(|v| text_set_is_on(&v))
        } else {
            stated == "on"
        };
        if want == have {
            return String::new();
        }
        if want { "on" } else { "off" }.to_string()
    }

    /// para decides the cells of Paragraph row ix for the html's pf.
    pub(crate) fn para(
        &self,
        ix: i64,
        pf: &vsdx_text::ParaFormat,
    ) -> std::result::Result<vsdx_text::ParaFormat, gostd::Error> {
        let sec = vsdx_vsd::SECTION_PARAGRAPH;
        let mut out = vsdx_text::ParaFormat {
            align: self.decide(
                sec,
                ix,
                "HorzAlign",
                "alignment",
                &pf.align,
                &text_set_align_code(&pf.align),
                &text_set_stored_number,
            )?,
            ..Default::default()
        };
        match self
            .flag(sec, ix, "Bullet", if pf.bullet { "on" } else { "" })
            .as_str()
        {
            "on" => out.bullet = true,
            "off" => out.bullet_off = true,
            _ => {}
        }
        out.bullet_char = self.decide(
            sec,
            ix,
            "BulletStr",
            "bullet character",
            &pf.bullet_char,
            &pf.bullet_char,
            &str::to_string,
        )?;
        for (cell, name, stated, set) in [
            (
                "IndLeft",
                "left margin",
                &pf.margin_left,
                &mut out.margin_left,
            ),
            (
                "IndRight",
                "right margin",
                &pf.margin_right,
                &mut out.margin_right,
            ),
            ("IndFirst", "first-line indent", &pf.indent, &mut out.indent),
            (
                "SpBefore",
                "space before",
                &pf.space_before,
                &mut out.space_before,
            ),
            (
                "SpAfter",
                "space after",
                &pf.space_after,
                &mut out.space_after,
            ),
        ] {
            let norm = if stated.is_empty() {
                String::new()
            } else {
                text_set_length_points(stated)
            };
            *set = self.decide(sec, ix, cell, name, stated, &norm, &text_set_stored_length)?;
        }
        let line_norm = if pf.line_height.is_empty() {
            String::new()
        } else {
            text_set_line_height_points(&pf.line_height)
        };
        out.line_height = self.decide(
            sec,
            ix,
            "SpLine",
            "line height",
            &pf.line_height,
            &line_norm,
            &text_set_stored_line_height,
        )?;
        Ok(out)
    }
}

/// textSetBit returns style with bit set or cleared.
pub(crate) fn text_set_bit(style: i64, bit: i64, on: bool) -> i64 {
    if on { style | bit } else { style & !bit }
}

/// textSetSizeNorm returns an html font size ("12pt" or "12") in the
/// form textSetStoredPoints gives a stored Size, or the value itself
/// when it is not a number ("" stays "").
pub(crate) fn text_set_size_norm(v: &str) -> String {
    if v.is_empty() {
        return String::new();
    }
    match gostd::strconv::parse_float(gostd::strings::trim_suffix(v, "pt"), 64) {
        Ok(n) => geom::format_num(n),
        Err(_) => v.to_string(),
    }
}

/// textSetStoredPoints returns a stored Size (inches) in points as
/// read shows it, or the value itself when it is not a number.
pub(crate) fn text_set_stored_points(v: &str) -> String {
    vsdx_vsd::number(v).map_or_else(|| v.to_string(), text_set_points)
}

/// textSetStoredLength returns a stored indent or spacing (inches) as
/// read shows it, or the value itself when it is not a number.
pub(crate) fn text_set_stored_length(v: &str) -> String {
    vsdx_vsd::number(v).map_or_else(|| v.to_string(), text_set_length)
}

/// textSetStoredLineHeight returns a stored SpLine as read shows it, or
/// the value itself when it is not a number.
pub(crate) fn text_set_stored_line_height(v: &str) -> String {
    vsdx_vsd::number(v).map_or_else(|| v.to_string(), text_set_line_height)
}

/// textSetStoredNumber returns a stored number in canonical form, or
/// the value itself when it is not a number.
pub(crate) fn text_set_stored_number(v: &str) -> String {
    vsdx_vsd::number(v).map_or_else(|| v.to_string(), geom::format_num)
}

/// textSetAlignCode returns the HorzAlign number of an html alignment
/// ("" for none or an unknown one).
pub(crate) fn text_set_align_code(align: &str) -> String {
    match align {
        "left" => "0",
        "center" => "1",
        "right" => "2",
        "justify" => "3",
        _ => "",
    }
    .to_string()
}

/// textSetLengthPoints returns a point length as textSetLength spells
/// it, or the value itself when it is not a number.
pub(crate) fn text_set_length_points(value: &str) -> String {
    match gostd::strconv::parse_float(gostd::strings::trim_suffix(value, "pt"), 64) {
        Ok(n) => geom::format_num(n) + "pt",
        Err(_) => value.to_string(),
    }
}

/// textSetLineHeightPoints returns a line height as textSetLineHeight
/// spells it, or the value itself when it is not a number.
pub(crate) fn text_set_line_height_points(value: &str) -> String {
    let Some(before) = value.strip_suffix('%') else {
        return text_set_length_points(value);
    };
    match gostd::strconv::parse_float(before, 64) {
        Ok(n) => geom::format_num(n) + "%",
        Err(_) => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_show_in_points() {
        assert_eq!(text_set_stored_points("0.1666666666666667"), "12");
        assert_eq!(text_set_size_norm("12.0pt"), "12");
        assert_eq!(text_set_size_norm("big"), "big");
        assert_eq!(text_set_stored_length("0.25"), "18pt");
        assert_eq!(text_set_length_points("18.0"), "18pt");
        assert_eq!(text_set_stored_line_height("-1.2"), "120%");
        assert_eq!(text_set_line_height_points("120.0%"), "120%");
        assert_eq!(text_set_line_height_points("x%"), "x%");
    }

    #[test]
    fn style_bits_of_a_huge_value_are_clear() {
        assert_eq!(text_set_style_bits(Some("1e300".to_string())) & 7, 0);
        assert_eq!(text_set_style_bits(None), 0);
        assert_eq!(text_set_bit(5, 1, false), 4);
    }

    #[test]
    fn shown_leaves_out_the_inherited_value() {
        let p = |own: &str, inh: Option<&str>| TextSetCellPair {
            own: own.to_string(),
            inh: inh.map(str::to_string),
        };
        assert_eq!(
            text_set_shown(&p("0.1666667", Some("0.16666666666")), text_set_points),
            ""
        );
        assert_eq!(
            text_set_shown(&p("0.25", Some("Themed")), text_set_points),
            "18"
        );
        assert_eq!(text_set_align(&p("2", Some("2"))), "");
        assert_eq!(text_set_align(&p("1.5", None)), "");
        assert_eq!(text_set_align(&p("3", Some("0"))), "justify");
    }
}
