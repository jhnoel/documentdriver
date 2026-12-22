/// UnreadablePartError is a part an edit needs that parses but is not
/// what its relationship says (a notes part without its w:footnotes or
/// w:endnotes root, a relationship to a part the package lacks): the operation's target is unreadable (contract
/// section 10). Explain says so in words for the contract's errors.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnreadablePartError {
    /// Part is the part name, with its leading slash.
    pub part: String,
    /// Why says what is wrong with it.
    pub why: String,
}

impl gostd::ErrorValue for UnreadablePartError {
    /// The error with the package prefix.
    fn message(&self) -> String {
        format!("edit: {} {}", self.part, self.why)
    }
    /// Explain names the part as read shows parts and says what is wrong.
    fn explain(&self) -> Option<String> {
        Some(format!(
            "{} {}",
            self.part.strip_prefix('/').unwrap_or(&self.part),
            self.why
        ))
    }
}
