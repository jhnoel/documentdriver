//! The skill of each format: `help <format>` with a name and a description,
//! for an agent that finds its tools as skills. What help says is written
//! once, in the program's crates; for a command or an operation the skill
//! names the help to run, which is that of the program installed.
use crate::tables::Format;
use crate::*;

/// Where the skills are.
pub const DIR: &str = "skills/";

/// How a skill starts.
pub const MARKER: &str = "---\nname: ";

/// The skill files, by repository-relative path.
pub fn outputs(formats: &[Format]) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for f in formats {
        let front = f.app.guide.front_matter(f.name);
        if f.app.guide.when.is_empty() || f.app.guide.when.contains(['"', '\\', '\n']) {
            return Err(format!("{}: no one-line description of its skill", f.name));
        }
        let text = format!("{front}\n{}", f.app.usage());
        out.push((format!("{DIR}{}/SKILL.md", f.name), text));
    }
    Ok(out)
}
