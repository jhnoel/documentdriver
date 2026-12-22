use crate::*;

/// Entry is a content type or relationship type with its evidence.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Entry {
    /// Name is the Go constant's name.
    pub name: &'static str,
    /// Value is the content type or relationship type URI.
    pub value: &'static str,
    /// Files counts the Office-authored files using it; Word, PowerPoint,
    /// Excel and Visio split the count by product.
    pub files: i64,
    pub word: i64,
    pub power_point: i64,
    pub excel: i64,
    pub visio: i64,
    /// External counts files where a relationship of this type was
    /// TargetMode="External" (relationship types only).
    pub external: i64,
    /// Source is the first file it was seen in, as corpus-label/path, and
    /// SHA256 that file's digest.
    pub source: &'static str,
    pub sha256: &'static str,
}

/// Target says a relationship type pointed at parts of a content type.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Target {
    pub rel: &'static str,
    pub content_type: &'static str,
    /// Files counts the Office-authored files with such a relationship;
    /// Word, PowerPoint, Excel and Visio split it by product.
    pub files: i64,
    pub word: i64,
    pub power_point: i64,
    pub excel: i64,
    pub visio: i64,
    pub source: &'static str,
}

/// ContentTypes returns a copy of the content-type table.
pub fn content_types() -> &'static [Entry] {
    CONTENT_TYPES
}

/// RelTypes returns a copy of the relationship-type table.
pub fn rel_types() -> &'static [Entry] {
    REL_TYPES
}

/// Targets returns a copy of the relationship-target table.
pub fn targets() -> &'static [Target] {
    REL_TARGETS
}

/// ExpectedContentTypes returns the content types parts targeted by a
/// relationship of type rel have in Word- and PowerPoint-authored files
/// (pairs seen in at least MIN_FILES of them).
/// Pairs only Excel files show are left out, so the workbook corpus never
/// widens what docx and pptx accept.
pub fn expected_content_types(rel: &str) -> Vec<&'static str> {
    REL_TARGETS
        .iter()
        .filter(|t| t.rel == rel && t.word + t.power_point >= MIN_FILES)
        .map(|t| t.content_type)
        .collect()
}

/// MainFormat says which format a main part's content type is: the one
/// table a file's format is recognised from.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MainFormat {
    /// ContentType is the content type of the part a package relationship
    /// of type RelOfficeDocument or RelDocument targets.
    pub content_type: &'static str,
    /// Format is "docx", "pptx", "xlsx" or "vsdx", for the product whose
    /// files have such a main part.
    pub format: &'static str,
}

/// MainFormats returns a copy of the main content type to format table.
pub fn main_formats() -> &'static [MainFormat] {
    MAIN_FORMATS
}

/// FormatOf returns the format whose main part has the content type ct,
/// and false when no Office-authored file in the table has one like it.
pub fn format_of(ct: &str) -> Option<&'static str> {
    MAIN_FORMATS
        .iter()
        .find(|m| m.content_type == ct)
        .map(|m| m.format)
}

/// Last returns the final path segment of a relationship type URI, which is
/// the same in the transitional and strict vocabularies.
pub fn last(rel: &str) -> &str {
    rel.rsplit_once('/').map_or(rel, |(_, s)| s)
}

/// Is reports whether actual is the relationship type want in either the
/// transitional or the strict vocabulary: they differ only before the last
/// segment. want is a Rel constant.
pub fn is(actual: &str, want: &str) -> bool {
    actual
        .strip_suffix(last(want))
        .is_some_and(|p| p.ends_with('/'))
}

/// Rebase returns the type of a sibling relationship in the same
/// vocabulary as actual (so a strict slideLayout yields the strict image
/// type): actual's prefix up to the last segment plus the last segment of
/// want. It reports false if actual has no prefix.
pub fn rebase(actual: &str, want: &str) -> Option<String> {
    actual
        .rsplit_once('/')
        .map(|(vocabulary, _)| format!("{vocabulary}/{}", last(want)))
}
