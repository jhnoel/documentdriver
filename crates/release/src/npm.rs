//! The npm packages: one with the program for each platform, one with the
//! WebAssembly build, and the SDK.
use crate::Result;
use crate::files::{
    self, FONTS, FORMATS, File, LICENSE_EXPRESSION, LICENSES, PROJECT_URL, TOOL, is_clean, walk,
};
use crate::tar;
use crate::target::{TARGETS, Target};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The directory of the SDK's package.
pub const SOURCE: &str = "packaging/js/documentdriver";

/// The directory of the sources of the package with the WebAssembly build.
const WASM_SOURCE: &str = "packaging/js/wasm";

/// The packages that carry the program are in this scope.
const SCOPE: &str = "@documentdriver/";

/// The version in the sources' package.json, of the package and of the ones
/// it depends on.
const PLACEHOLDER: &str = "\"0.0.0\"";

/// The SDK's module that holds its version.
const VERSION_FILE: &str = "lib/version.js";

/// The release file name of the npm package `package`, as npm pack spells
/// it: @documentdriver/wasm is documentdriver-wasm-0.1.0.tgz.
pub fn file_name(package: &str, version: &str) -> String {
    format!(
        "{}-{version}.tgz",
        package.trim_start_matches('@').replace('/', "-")
    )
}

/// The names of a release's npm packages, those the SDK depends on first:
/// the order to publish them in.
pub fn packages() -> Vec<String> {
    let mut names: Vec<String> = TARGETS
        .iter()
        .map(|t| SCOPE.to_string() + &t.npm_platform())
        .collect();
    names.push(format!("{SCOPE}wasm"));
    names.push(TOOL.to_string());
    names
}

/// The npm packages of a release by file name. `programs` are those of
/// [`TARGETS`], in its order, and `wasm` is the WebAssembly build.
pub fn make(
    root: &Path,
    version: &str,
    programs: &[Vec<u8>],
    wasm: &[u8],
    licenses: &[File],
) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut packages: Vec<(String, Vec<File>)> = Vec::new();
    for (t, program) in TARGETS.iter().zip(programs) {
        let p = t.npm_platform();
        packages.push((
            format!("{SCOPE}{p}"),
            vec![
                File::new("package.json", manifest(version, t)),
                File::new("README.md", format!("The {TOOL} program for {p}. Install [{TOOL}](https://www.npmjs.com/package/{TOOL}), which depends on it.\n")),
                File::program(format!("bin/{TOOL}"), program.as_slice()),
            ],
        ));
    }
    let mut module = read_source(&root.join(WASM_SOURCE), version)?;
    module.push(File::new("documentdriver.wasm", wasm));
    for (name, path) in walk(&root.join(FONTS), |_| false)? {
        if name.ends_with(".ttf") && !name.contains('/') {
            module.push(File::new(format!("fonts/{name}"), files::read(&path)?));
        }
    }
    packages.push((format!("{SCOPE}wasm"), module));
    packages.push((TOOL.to_string(), read_source(&root.join(SOURCE), version)?));
    let mut out = BTreeMap::new();
    for (name, mut files) in packages {
        files.extend(
            licenses
                .iter()
                .map(|l| File::new(format!("licenses/{}", l.name), l.data.clone())),
        );
        let tgz = tar::pack(&files).map_err(|e| format!("npm package {name}: {e}"))?;
        out.insert(file_name(&name, version), tgz);
    }
    Ok(out)
}

/// The package.json of the package that carries the program for `t`; npm
/// skips it on another platform. Of the two for Linux, an npm that knows
/// libc takes the one for the system's C library; an older one takes both,
/// and the SDK chooses (lib/host-node.js). preferUnplugged has Yarn unpack
/// it: a program cannot run from inside a zip.
pub fn manifest(version: &str, t: &Target) -> String {
    let p = t.npm_platform();
    let libc = match (t.os, t.libc) {
        ("linux", "") => ",\n  \"libc\": [\"glibc\"]".to_string(),
        ("linux", libc) => format!(",\n  \"libc\": [\"{libc}\"]"),
        _ => String::new(),
    };
    format!(
        r#"{{
  "name": "{SCOPE}{p}",
  "version": "{version}",
  "description": "The {TOOL} program for {p}.",
  "license": "{LICENSE_EXPRESSION}",
  "repository": {{ "type": "git", "url": "git+{PROJECT_URL}.git" }},
  "publishConfig": {{ "access": "public" }},
  "preferUnplugged": true,
  "os": ["{}"],
  "cpu": ["{}"]{libc}
}}
"#,
        t.os,
        t.npm_arch()
    )
}

/// The files of a source package, with the release's version in its
/// package.json and version module, and the licence and the repository in
/// the first.
pub fn read_source(dir: &Path, version: &str) -> Result<Vec<File>> {
    let version = format!("\"{version}\"");
    let mut out = Vec::new();
    for (name, path) in walk(dir, |name| name == ".DS_Store")? {
        let mut data = files::read(&path)?;
        if name == VERSION_FILE || name == "package.json" {
            let text = String::from_utf8(data).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut text = text.replace(PLACEHOLDER, &version);
            if name == "package.json" {
                let more = format!(
                    "  \"license\": \"{LICENSE_EXPRESSION}\",\n  \"repository\": {{ \"type\": \"git\", \"url\": \"git+{PROJECT_URL}.git\" }},\n  \"type\": "
                );
                text = text.replacen("  \"type\": ", &more, 1);
            }
            data = text.into_bytes();
        }
        out.push(File::new(name, data));
    }
    Ok(out)
}

/// Checks the npm package `package`: its manifest names it and the version,
/// with no placeholder left, every module and type file its manifest or
/// index can name is there, and the package that carries a program has it,
/// executable.
pub fn verify(tgz: &[u8], package: &str, version: &str) -> Result<()> {
    let (mut files, mut modes) = (BTreeMap::new(), BTreeMap::new());
    for e in tar::unpack(tgz)? {
        let name = e
            .name
            .strip_prefix("package/")
            .filter(|n| e.kind == b'0' && is_clean(n))
            .ok_or_else(|| format!("the entry {:?} is no file under package/", e.name))?
            .to_string();
        modes.insert(name.clone(), e.mode);
        files.insert(name, e.data);
    }
    let text = |name: &str| String::from_utf8_lossy(files.get(name).map_or(&[], Vec::as_slice));
    let manifest = text("package.json");
    for want in [
        format!("\"name\": \"{package}\""),
        format!("\"version\": \"{version}\""),
        "\"license\": ".to_string(),
    ] {
        if !manifest.contains(&want) {
            return Err(format!("package.json has no {want}"));
        }
    }
    if manifest.contains(PLACEHOLDER) {
        return Err(format!("package.json still has the version {PLACEHOLDER}"));
    }
    let program = format!("bin/{TOOL}");
    let mut want: Vec<String> = Vec::new();
    if package == format!("{SCOPE}wasm") {
        want.extend(["index.js", "index.d.ts", "fonts.js", "fonts.d.ts"].map(String::from));
        verify_wasm(&files)?;
    } else if package == TOOL {
        want.extend(
            [
                "README.md",
                "index.js",
                "index.d.ts",
                "embed.js",
                "embed.d.ts",
                "lib/codes.d.ts",
            ]
            .map(String::from),
        );
        want.extend(
            FORMATS
                .iter()
                .flat_map(|f| [format!("{f}.js"), format!("{f}.d.ts")]),
        );
        if !text(VERSION_FILE).contains(&format!("\"{version}\"")) {
            return Err(format!("{VERSION_FILE} does not have the version"));
        }
    } else {
        if modes.get(&program).is_none_or(|m| m & 0o111 != 0o111) {
            return Err("the program is not executable".to_string());
        }
        want.extend(["README.md".to_string(), program]);
    }
    want.extend(LICENSES.iter().map(|(_, name)| format!("licenses/{name}")));
    match want
        .iter()
        .find(|n| files.get(*n).is_none_or(Vec::is_empty))
    {
        Some(name) => Err(format!("it has no {name}")),
        None => Ok(()),
    }
}

/// Checks the program and the fonts of @documentdriver/wasm: the fonts are
/// the ones fonts.js names, which a bundler would miss.
pub fn verify_wasm(files: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let starts = |name: &str, magic: &[u8]| files.get(name).is_some_and(|b| b.starts_with(magic));
    if !starts("documentdriver.wasm", b"\0asm") {
        return Err("documentdriver.wasm is no WebAssembly module".to_string());
    }
    let module = String::from_utf8_lossy(files.get("fonts.js").map_or(&[], Vec::as_slice));
    // How fonts.js names a font of its package: new URL("./fonts/A.ttf", ...
    let named: BTreeSet<&str> = module
        .split("new URL(\"./")
        .skip(1)
        .filter_map(|rest| rest.split_once('"'))
        .map(|(name, _)| name)
        .filter(|name| name.len() > 6 && name.starts_with("fonts/"))
        .collect();
    if named.is_empty() {
        return Err("fonts.js names no font".to_string());
    }
    if let Some(name) = named.iter().find(|n| !starts(n, &[0, 1, 0, 0])) {
        return Err(format!(
            "{name}, which fonts.js names, is missing or no font"
        ));
    }
    match files
        .keys()
        .find(|n| n.starts_with("fonts/") && !named.contains(n.as_str()))
    {
        Some(name) => Err(format!("fonts.js does not name {name}")),
        None => Ok(()),
    }
}
