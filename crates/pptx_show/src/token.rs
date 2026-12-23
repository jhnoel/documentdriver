/// The simple types whose values the views show by name.
pub const SHAPE: &str = "a:ST_ShapeType";
pub const DASH: &str = "a:ST_PresetLineDashVal";
pub const CAP: &str = "a:ST_LineCap";
pub const ARROW: &str = "a:ST_LineEndType";
pub const SCHEME_COLOR: &str = "a:ST_SchemeColorVal";
pub const SYSTEM_COLOR: &str = "a:ST_SystemColorVal";
pub const PRESET_COLOR: &str = "a:ST_PresetColorVal";
pub const PATH_FILL: &str = "a:ST_PathFillMode";

/// The elements a fill or a line's paint is stored as, for the type shown
/// of one that is no single colour.
pub const FILL_TYPES: [&str; 6] = [
    "solid", "noFill", "gradFill", "blipFill", "pattFill", "grpFill",
];

/// mod_names are the colour modifiers, as the file stores them.
pub fn mod_names() -> Vec<&'static str> {
    let slots = ooxml_schema::slots("a:CT_SRgbColor").unwrap_or_default();
    slots
        .iter()
        .flat_map(|s| s.names)
        .map(|n| n.local)
        .collect()
}

/// mod_name shows a colour modifier's name, as token shows a value.
pub fn mod_name(name: &str) -> String {
    if mod_names().contains(&name) {
        cli::snake(name)
    } else {
        name.to_string()
    }
}

/// token shows an enumerated value of simple type typ: snake_case for a
/// value the type has, and as the file stores it for any other, so that it
/// is known again when a plan sends it back.
pub fn token(typ: &str, v: &str) -> String {
    if ooxml_schema::enum_(typ).contains(&v) {
        cli::snake(v)
    } else {
        v.to_string()
    }
}
