//! Writes the generated files and checks the committed ones.
use crate::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where the packages are, how their generated files end and start.
const TREES: [(&str, &[&str], &str); 3] = [
    (py_module::DIR, &[".py"], py_module::MARKER),
    (js::DIR, &[".js", ".d.ts"], js::MARKER),
    (skills::DIR, &[".md"], skills::MARKER),
];

/// The repository's root.
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every generated file, by repository-relative path.
fn outputs() -> Result<BTreeMap<String, String>> {
    let formats = tables::formats();
    let mut files = BTreeMap::new();
    for (name, text) in py_module::outputs(&formats)?
        .into_iter()
        .chain(js::outputs(&formats)?)
        .chain(skills::outputs(&formats)?)
        .chain(plans::outputs(&formats)?)
    {
        if files.insert(name.clone(), text).is_some() {
            return Err(format!("{name} is generated twice"));
        }
    }
    Ok(files)
}

/// Writes the generated files.
pub fn write() -> Result<()> {
    for (name, text) in outputs()? {
        let path = root().join(&name);
        std::fs::create_dir_all(path.parent().unwrap_or(&path))
            .map_err(|e| format!("{name}: {e}"))?;
        std::fs::write(path, text).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

/// Collects the files under dir, relative to root.
fn walk(root: &Path, dir: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(root.join(dir))? {
        let entry = entry?;
        let path = format!("{dir}{}", entry.file_name().to_string_lossy());
        if entry.file_type()?.is_dir() {
            walk(root, &format!("{path}/"), out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

/// Fails when a committed file is not what the tables give, or is no longer
/// generated.
pub fn check() -> Result<()> {
    let (root, want) = (root(), outputs()?);
    let mut problems = Vec::new();
    for (name, text) in &want {
        if !std::fs::read(root.join(name)).is_ok_and(|b| b == text.as_bytes()) {
            problems.push(format!("{name} is stale"));
        }
    }
    for (dir, exts, marker) in TREES {
        let mut names = Vec::new();
        walk(&root, dir, &mut names).map_err(|e| format!("{dir}: {e}"))?;
        for name in names {
            if exts.iter().any(|e| name.ends_with(e))
                && !want.contains_key(&name)
                && std::fs::read(root.join(&name)).is_ok_and(|b| b.starts_with(marker.as_bytes()))
            {
                problems.push(format!("{name} is no longer generated; delete it"));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n") + "\nrun cargo run -p sdkgen")
    }
}
