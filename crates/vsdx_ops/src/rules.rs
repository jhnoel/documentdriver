use crate::*;
use gostd::strconv;

/// addressOK reports whether s parses as an address whose kind is one
/// of allowed, or as an alias (bare $name, or $name with a suffix
/// that could follow a page or shape address), which any op may
/// name; the op's resolver refuses a suffix that names a kind it
/// does not take.
pub(crate) fn address_ok(s: &str, allowed: &[vsdx_vsd::Kind]) -> bool {
    if s.is_empty() {
        return false;
    }
    if s.starts_with('$') {
        return split_alias(s).is_some_and(|(_, suffix)| suffix_valid(suffix));
    }
    vsdx_vsd::parse(s).is_ok_and(|a| allowed.contains(&a.kind))
}

/// masterOK reports whether s names a master: a master address, or a
/// master name, which carries no address punctuation.
pub(crate) fn master_ok(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    if let Some(name) = s.strip_prefix('$') {
        return cli::valid_alias(name);
    }
    if let Ok(a) = vsdx_vsd::parse(s) {
        return a.kind == vsdx_vsd::KIND_MASTER;
    }
    !(s.contains('/') || s.starts_with("page") || s.starts_with("master"))
}

/// glueOK reports whether s is a glue reference: a shape (s5, or its
/// address, page0/s5) or an alias (with what may follow a shape, such as
/// a page alias's /s5),
/// with an optional colon and a point number or side, and "none" only
/// on the ops that disconnect.
pub(crate) fn glue_ok(s: &str, allow_none: bool) -> bool {
    if s == "none" {
        return allow_none;
    }
    let cut = |s| match str::split_once(s, ':') {
        Some((head, point)) => (head, Some(point)),
        None => (s, None),
    };
    if s.starts_with('$') {
        let (head, point) = cut(s);
        return point.is_none_or(point_ok)
            && split_alias(head).is_some_and(|(_, suffix)| suffix_shape_valid(suffix));
    }
    if s.starts_with("page") {
        let (head, point) = cut(s);
        return point.is_none_or(point_ok)
            && vsdx_vsd::parse(head).is_ok_and(|a| a.kind == vsdx_vsd::KIND_SHAPE && a.dup == 1);
    }
    if let Some(rest) = s.strip_prefix('s') {
        let (head, point) = cut(rest);
        return id_ok(head) && point.is_none_or(point_ok);
    }
    false
}

/// idOK reports whether s is a canonical stored id, as an address
/// holds it.
pub(crate) fn id_ok(s: &str) -> bool {
    strconv::parse_uint(s, 10, 32).is_ok_and(|n| strconv::format_uint(n, 10) == s)
}

/// pointOK reports whether s is a canonical point number or a side. Point
/// 0, which no shape has, is refused with the points the shape has
/// (resolve_point).
pub(crate) fn point_ok(s: &str) -> bool {
    vsdx_place::is_side(s) || strconv::atoi(s).is_ok_and(|n| n >= 0 && strconv::itoa(n) == s)
}

/// boxRule is the rule a box breaks when it is not [x, y, width,
/// height] with positive width and height: object.add's check, and
/// object.set's (and text_block's) when the box is not the one read
/// shows.
pub(crate) const BOX_RULE: &str = "box must be four numbers with positive width and height";

/// boxSetRule is object.set's document-independent box rule: four
/// numbers. Whether the width and height are positive is checked
/// against the document, as a box read shows (a connector drawn right
/// to left, a shape of zero height) sent back is a no-op.
pub(crate) const BOX_SET_RULE: &str = "box must be four numbers";

/// boxOK reports whether b is [x, y, width, height] with positive
/// width and height.
pub(crate) fn box_ok(b: &[f64]) -> bool {
    b.len() == 4 && b[2] > 0.0 && b[3] > 0.0
}

/// pointOK2 reports whether p is [x, y].
pub(crate) fn point_ok2(p: &[f64]) -> bool {
    p.len() == 2
}

/// sizeOK reports whether s is [width, height] with both positive.
pub(crate) fn size_ok(s: &[f64]) -> bool {
    s.len() == 2 && s[0] > 0.0 && s[1] > 0.0
}

/// orientationOK reports whether s is portrait or landscape.
pub(crate) fn orientation_ok(s: &str) -> bool {
    s == "portrait" || s == "landscape"
}

/// geomOK reports whether s is rect, ellipse, polyline or curve.
pub(crate) fn geom_ok(s: &str) -> bool {
    s == vsdx_path::RECT || s == vsdx_path::ELLIPSE || is_path_geom(s)
}

/// isPathGeom reports whether s is a geom placed by points (polyline or
/// curve) rather than by box or pin.
pub(crate) fn is_path_geom(s: &str) -> bool {
    s == vsdx_path::POLYLINE || s == vsdx_path::CURVE
}

/// checkObjectAdd reports the first rule object.add breaks: its
/// message and its field relative to the operation, or false.
pub(crate) fn check_object_add(s: &ObjectAddSpec) -> Option<(String, String)> {
    if !address_ok(&s.at, &[vsdx_vsd::KIND_PAGE, vsdx_vsd::KIND_SHAPE]) {
        return broken("at must be a page or shape address or $name", "at");
    }
    if !s.as_.is_empty() && !cli::valid_alias(&s.as_) {
        return broken("as must match [A-Za-z_][A-Za-z0-9_]*", "as");
    }
    if !s.kind.is_empty() && s.kind != "connector" && s.kind != "picture" {
        return broken("kind must be connector or picture", "kind");
    }
    if s.kind == "picture" {
        return check_picture_add(s);
    }
    if !s.image.is_empty() || s.crop.is_some() {
        return broken("image and crop go with kind picture", "image");
    }
    if !s.geom.is_empty() && !geom_ok(&s.geom) {
        return broken("geom must be rect, ellipse, polyline or curve", "geom");
    }
    if let Some(bad) = check_path_add(s) {
        return Some(bad);
    }
    if !s.master.is_empty() && !master_ok(&s.master) {
        return broken("master must be a master address or a master name", "master");
    }
    if !s.geom.is_empty() && !s.master.is_empty() {
        return broken("object.add takes master or geom, not both", "geom");
    }
    let connector = s.kind == "connector";
    if connector && !s.master.is_empty() {
        return broken("connector takes no master", "master");
    }
    if connector && !s.geom.is_empty() {
        return broken("connector takes no geom", "geom");
    }
    if !connector && s.master.is_empty() && s.geom.is_empty() {
        return broken("object.add needs master, geom or kind connector", "");
    }
    if connector && s.box_.is_some() {
        return broken("connector takes no box", "box");
    }
    if connector && s.pin.is_some() {
        return broken("connector takes no pin", "pin");
    }
    // A master may be 1-D, whose placement is from/to or glue, or
    // 2-D, whose placement is box or pin; whether it is 1-D is only
    // in the document, so both placements pass here and Run refuses
    // the wrong one operation_failed (chunk CC3). A master-less
    // shape is known 2-D, so it still takes no from/to or glue and
    // still needs box or pin here.
    if !connector && s.master.is_empty() {
        if s.from.is_some() {
            return broken("shape takes no from", "from");
        }
        if s.to.is_some() {
            return broken("shape takes no to", "to");
        }
        if !s.from_glue.is_empty() {
            return broken("shape takes no from_glue", "from_glue");
        }
        if !s.to_glue.is_empty() {
            return broken("shape takes no to_glue", "to_glue");
        }
        if s.box_.is_none() && s.pin.is_none() && !is_path_geom(&s.geom) {
            return broken("shape needs box or pin", "box");
        }
    }
    if !connector && s.box_.is_some() && s.pin.is_some() {
        return broken("shape takes box or pin, not both", "pin");
    }
    if s.box_.as_ref().is_some_and(|b| !box_ok(b)) {
        return broken(BOX_RULE, "box");
    }
    if s.pin.as_ref().is_some_and(|p| !point_ok2(p)) {
        return broken("pin must be two numbers", "pin");
    }
    if s.from.as_ref().is_some_and(|p| !point_ok2(p)) {
        return broken("from must be two numbers", "from");
    }
    if s.to.as_ref().is_some_and(|p| !point_ok2(p)) {
        return broken("to must be two numbers", "to");
    }
    if connector && s.from.is_none() && s.from_glue.is_empty() {
        return broken("connector needs from or from_glue", "from");
    }
    if connector && s.to.is_none() && s.to_glue.is_empty() {
        return broken("connector needs to or to_glue", "to");
    }
    if !s.from_glue.is_empty() && !glue_ok(&s.from_glue, false) {
        return broken(
            "from_glue must be s12:3, s12:top, s12 or $name:3",
            "from_glue",
        );
    }
    if !s.to_glue.is_empty() && !glue_ok(&s.to_glue, false) {
        return broken("to_glue must be s12:3, s12:top, s12 or $name:3", "to_glue");
    }
    None
}

/// checkObjectSet reports the first rule object.set breaks: its
/// message and its field relative to the operation, or false.
pub(crate) fn check_object_set(s: &ObjectSetSpec) -> Option<(String, String)> {
    if !address_ok(&s.at, &[vsdx_vsd::KIND_SHAPE]) {
        return broken("at must be a shape address or $name", "at");
    }
    if s.box_.as_ref().is_some_and(|b| b.len() != 4) {
        return broken(BOX_SET_RULE, "box");
    }
    if s.from.as_ref().is_some_and(|p| !point_ok2(p)) {
        return broken("from must be two numbers", "from");
    }
    if s.to.as_ref().is_some_and(|p| !point_ok2(p)) {
        return broken("to must be two numbers", "to");
    }
    if s.from_glue.as_ref().is_some_and(|g| !glue_ok(g, true)) {
        return broken(
            "from_glue must be s12:3, s12:top, s12, $name:3 or none",
            "from_glue",
        );
    }
    if s.to_glue.as_ref().is_some_and(|g| !glue_ok(g, true)) {
        return broken(
            "to_glue must be s12:3, s12:top, s12, $name:3 or none",
            "to_glue",
        );
    }
    if s.box_.is_none()
        && s.rot.is_none()
        && s.flip_h.is_none()
        && s.flip_v.is_none()
        && s.name.is_none()
        && s.fill.is_none()
        && s.line.is_none()
        && s.shadow.is_none()
        && s.image.is_none()
        && s.crop.is_none()
        && s.from.is_none()
        && s.to.is_none()
        && s.from_glue.is_none()
        && s.to_glue.is_none()
        && s.text_block.is_none()
        && s.hyperlinks.is_none()
        && s.layers.is_none()
    {
        return broken("object.set needs a field to set", "");
    }
    None
}

/// checkTextSet reports the first rule text.set breaks: its message
/// and its field relative to the operation, or false. Its delete
/// must list field addresses (a $name may name one, as at);
/// whether a listed field is one of the shape's is the op's
/// (not_found, with the document open).
pub(crate) fn check_text_set(s: &TextSetSpec) -> Option<(String, String)> {
    if !address_ok(&s.at, &[vsdx_vsd::KIND_SHAPE]) {
        return broken("at must be a shape address or $name", "at");
    }
    if s.delete
        .iter()
        .any(|del| !address_ok(del, &[vsdx_vsd::KIND_FIELD]))
    {
        return broken("delete must list field addresses or $name", "delete");
    }
    None
}

/// checkPropAdd reports the first rule prop.add breaks: its message
/// and its field relative to the operation, or false.
pub(crate) fn check_prop_add(s: &PropAddSpec) -> Option<(String, String)> {
    if !address_ok(&s.at, &[vsdx_vsd::KIND_SHAPE]) {
        return broken("at must be a shape address or $name", "at");
    }
    if s.name.is_empty() {
        return broken("name must not be empty", "name");
    }
    None
}

/// checkPropSet reports the first rule prop.set breaks: its message
/// and its field relative to the operation, or false.
pub(crate) fn check_prop_set(s: &PropSetSpec) -> Option<(String, String)> {
    if !address_ok(&s.at, &[vsdx_vsd::KIND_PROP]) {
        return broken("at must name a shape data row or $name", "at");
    }
    None
}

/// checkPageAdd reports the first rule page.add breaks: its message
/// and its field relative to the operation, or false.
pub(crate) fn check_page_add(s: &PageAddSpec) -> Option<(String, String)> {
    if s.name.is_empty() {
        return broken("name must not be empty", "name");
    }
    if !s.as_.is_empty() && !cli::valid_alias(&s.as_) {
        return broken("as must match [A-Za-z_][A-Za-z0-9_]*", "as");
    }
    if !s.to.is_empty() && !address_ok(&s.to, &[vsdx_vsd::KIND_PAGE]) {
        return broken("to must be a page address or $name", "to");
    }
    if !s.orientation.is_empty() && !orientation_ok(&s.orientation) {
        return broken("orientation must be portrait or landscape", "orientation");
    }
    if s.size.as_ref().is_some_and(|z| !size_ok(z)) {
        return broken("size must be two positive numbers", "size");
    }
    None
}

/// checkPageRename reports the first rule page.rename breaks: its
/// message and its field relative to the operation, or false.
pub(crate) fn check_page_rename(s: &PageRenameSpec) -> Option<(String, String)> {
    if !address_ok(&s.at, &[vsdx_vsd::KIND_PAGE]) {
        return broken("at must be a page address or $name", "at");
    }
    if s.name.is_empty() {
        return broken("name must not be empty", "name");
    }
    None
}

/// checkPageSet reports the first rule page.set breaks: its message
/// and its field relative to the operation, or false.
pub(crate) fn check_page_set(s: &PageSetSpec) -> Option<(String, String)> {
    if !address_ok(&s.at, &[vsdx_vsd::KIND_PAGE]) {
        return broken("at must be a page address or $name", "at");
    }
    if !s.orientation.is_empty() && !orientation_ok(&s.orientation) {
        return broken("orientation must be portrait or landscape", "orientation");
    }
    if s.size.as_ref().is_some_and(|z| !size_ok(z)) {
        return broken("size must be two positive numbers", "size");
    }
    if s.orientation.is_empty()
        && s.size.is_none()
        && s.background.is_none()
        && s.background_page.is_empty()
        && s.layers.is_none()
    {
        return broken(
            "page.set needs orientation, size, background, background_page or layers",
            "",
        );
    }
    None
}

/// ExtraRule returns the message and field of a rule a spec breaks.
type ExtraRule = fn(&dyn Spec) -> Option<(String, String)>;

/// extraRules are document-independent rules that chunks add in files
/// of their own (rules_<topic>.go, each appending in an init function),
/// checked after the op's own rules in the order they were added: the
/// extension rule for this file (contract-review chunks CC5, CC8, CC10,
/// CC13). A rule returns false for a spec it does not apply to.
static EXTRA_RULES: [ExtraRule; 5] = [
    check_html_,
    check_page_add_together,
    check_place_range,
    check_prop_rules,
    check_set_properties,
];

/// The report of a broken rule: its message and the field it is about.
pub(crate) fn broken(msg: &str, field: &str) -> Option<(String, String)> {
    Some((msg.to_string(), field.to_string()))
}

/// checkSpec reports the first rule s breaks: its message and its
/// field relative to the operation, or false when s breaks none. The
/// op's own rules come first, then extraRules.
pub(crate) fn check_spec(s: &dyn Spec) -> Option<(String, String)> {
    check_own(s).or_else(|| EXTRA_RULES.iter().find_map(|rule| rule(s)))
}

/// checkOwn reports the first of the op's own rules s breaks.
pub(crate) fn check_own(s: &dyn Spec) -> Option<(String, String)> {
    if let Some(v) = spec_as::<ObjectAddSpec>(s) {
        return check_object_add(v);
    }
    if let Some(v) = spec_as::<ObjectSetSpec>(s) {
        return check_object_set(v);
    }
    if let Some(v) = spec_as::<TextSetSpec>(s) {
        return check_text_set(v);
    }
    if let Some(v) = spec_as::<PropAddSpec>(s) {
        return check_prop_add(v);
    }
    if let Some(v) = spec_as::<PropSetSpec>(s) {
        return check_prop_set(v);
    }
    if let Some(v) = spec_as::<PageAddSpec>(s) {
        return check_page_add(v);
    }
    if let Some(v) = spec_as::<PageRenameSpec>(s) {
        return check_page_rename(v);
    }
    if let Some(v) = spec_as::<PageSetSpec>(s) {
        return check_page_set(v);
    }
    s.checker()?.check()
}

/// checker is a spec whose rules live in its own spec_<name>.go file
/// (the extension rule: a new op adds files, it does not extend this
/// switch).
pub trait Checker {
    /// Reports the first rule the spec breaks: its message and its field
    /// relative to the operation.
    fn check(&self) -> Option<(String, String)>;
}

/// needAddress reports the rule "field must be <what> or $name" broken
/// when s is not an address of one of kinds (or an alias), for the
/// spec_<name>.go checks.
pub(crate) fn need_address(
    s: &str,
    field: &str,
    what: &str,
    kinds: &[vsdx_vsd::Kind],
) -> Option<(String, String)> {
    if !address_ok(s, kinds) {
        return Some((
            format!("{field} must be {what} or $name"),
            field.to_string(),
        ));
    }
    None
}

/// checkPictureAdd reports the first rule an object.add of kind
/// picture breaks (docs/contract.md §3, Pictures).
pub(crate) fn check_picture_add(s: &ObjectAddSpec) -> Option<(String, String)> {
    let taken = [
        (!s.master.is_empty(), "master"),
        (!s.geom.is_empty(), "geom"),
        (s.fill.is_some(), "fill"),
        (s.line.is_some(), "line"),
        (s.html.is_some(), "html"),
        (s.shadow.is_some(), "shadow"),
        (s.from.is_some(), "from"),
        (s.to.is_some(), "to"),
        (!s.from_glue.is_empty(), "from_glue"),
        (!s.to_glue.is_empty(), "to_glue"),
        (s.text_block.is_some(), "text_block"),
    ];
    if let Some((_, field)) = taken.iter().find(|f| f.0) {
        return broken(
            "picture takes no master, geom, fill, line, html, shadow, from, to, from_glue, to_glue or text_block",
            field,
        );
    }
    if s.image.is_empty() {
        return broken("picture needs image", "image");
    }
    if s.box_.is_none() && s.pin.is_none() {
        return broken("shape needs box or pin", "box");
    }
    if s.box_.is_some() && s.pin.is_some() {
        return broken("shape takes box or pin, not both", "pin");
    }
    if s.box_.as_ref().is_some_and(|b| !box_ok(b)) {
        return broken(BOX_RULE, "box");
    }
    if s.pin.as_ref().is_some_and(|p| !point_ok2(p)) {
        return broken("pin must be two numbers", "pin");
    }
    None
}
