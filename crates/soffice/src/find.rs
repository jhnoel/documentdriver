/// DefaultPaths are where LibreOffice's soffice is looked for when it is
/// not on PATH: Homebrew, the macOS application bundle, and the usual
/// Linux locations.
pub static DEFAULT_PATHS: &[&str] = &[
    "/opt/homebrew/bin/soffice",
    "/Applications/LibreOffice.app/Contents/MacOS/soffice",
    "/usr/bin/soffice",
    "/usr/local/bin/soffice",
];

/// Find returns the binary to run: env when it is set (the caller reads
/// the environment variable, such as DD_SOFFICE or PPTX_SOFFICE, and
/// passes its value), else name found on PATH, else the first of extra
/// that is a regular file, else "".
pub fn find(env: &str, name: &str, extra: &[&str]) -> String {
    if !env.is_empty() {
        return env.to_string();
    }
    if let Ok(p) = gostd::os::look_path(name) {
        return p;
    }
    let file = |p: &&&str| std::fs::metadata(gostd::os::path(*p)).is_ok_and(|st| !st.is_dir());
    extra
        .iter()
        .find(file)
        .map_or_else(String::new, |p| p.to_string())
}
