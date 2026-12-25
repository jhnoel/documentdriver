//! The case format: one text file `case` per directory
//! `<cases>/<group>/<command>/<id>/`, naming blobs by SHA-256 in
//! `<cases>/blobs/<first two hex digits>/<hash>`.

use crate::sha256_hex;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A recorded command line and what it must do.
#[derive(Default, Clone, Debug)]
pub struct Case {
    /// `<group>/<command>/<id>`.
    pub id: String,
    /// The arguments after the program's name.
    pub args: Vec<String>,
    /// Input files, by name in the working directory, and their blobs.
    pub inputs: Vec<(String, String)>,
    /// Empty directories to make.
    pub dirs: Vec<String>,
    /// The blob on standard input, if any.
    pub stdin: Option<String>,
    /// The expected exit code.
    pub exit: i32,
    /// The expected streams' blobs.
    pub stdout: String,
    pub stderr: String,
    /// Every file the run creates or changes, and its content's hash. The
    /// blob itself may be absent (then a mismatch cannot be explained).
    pub outputs: Vec<(String, String)>,
    /// The plan's operation names.
    pub ops: Vec<String>,
    /// The case needs LibreOffice.
    pub soffice: bool,
    /// The format of the program under test, when it is one of the separate
    /// programs (see [`Case::single`]). It is not part of the case's text.
    pub single: Option<String>,
}

/// Undoes the escapes of a case file's values: `\\`, `\n`, `\r`, `\t`, and
/// `\s` for a space.
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('s') => out.push(' '),
            Some(c) => out.push(c),
            None => {}
        }
    }
    out
}

/// Puts in the escapes unescape undoes. A space at the end is one too: no
/// line may depend on white space at its end, which editors and merges drop.
fn escape(s: &str) -> String {
    let mut out = s
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    if out.ends_with(' ') {
        out.pop();
        out.push_str("\\s");
    }
    out
}

impl Case {
    /// The same case for the program of `format` alone: without the format's
    /// name on the command line, and `docx read` where the recorded streams
    /// show `documentdriver docx read`. None when it names no such format,
    /// and for --version, which names the program.
    pub fn single(&self, format: &str) -> Option<Case> {
        let mut c = self.clone();
        if c.args.first().is_none_or(|a| a != format) || c.args.iter().any(|a| a == "--version") {
            return None;
        }
        c.args.remove(0);
        c.single = Some(format.to_string());
        Some(c)
    }

    /// What a recorded stream is for the program under test.
    pub fn spelled(&self, recorded: Vec<u8>) -> Vec<u8> {
        let Some(format) = &self.single else {
            return recorded;
        };
        let named = format!("documentdriver {format}");
        crate::replace(&recorded, named.as_bytes(), format.as_bytes())
    }

    /// The case file's text, which parse reads.
    pub fn text(&self) -> String {
        let mut s = self.input_text();
        if !self.ops.is_empty() {
            s.push_str(&format!("ops {}\n", self.ops.join(" ")));
        }
        s.push_str(&format!(
            "exit {}\nstdout {}\nstderr {}\n",
            self.exit, self.stdout, self.stderr
        ));
        for (name, h) in &self.outputs {
            s.push_str(&format!("out {h} {}\n", escape(name)));
        }
        s
    }

    /// The part of the text that says what to run, and so which case it is.
    pub fn input_text(&self) -> String {
        let mut s = String::new();
        for a in &self.args {
            // An empty argument is the key alone.
            s.push_str(format!("arg {}", escape(a)).trim_end_matches(' '));
            s.push('\n');
        }
        let mut names: Vec<(&str, Option<&str>)> = self
            .inputs
            .iter()
            .map(|(n, h)| (n.as_str(), Some(h.as_str())))
            .chain(self.dirs.iter().map(|d| (d.as_str(), None)))
            .collect();
        names.sort();
        for (name, h) in names {
            match h {
                Some(h) => s.push_str(&format!("in {h} {}\n", escape(name))),
                None => s.push_str(&format!("dir {}\n", escape(name))),
            }
        }
        if let Some(h) = &self.stdin {
            s.push_str(&format!("stdin {h}\n"));
        }
        if self.soffice {
            s.push_str("soffice\n");
        }
        s
    }

    /// Parses a case file's text; `id` is its directory below the root.
    pub fn parse(id: &str, text: &str) -> Result<Case, String> {
        let mut c = Case {
            id: id.to_string(),
            ..Case::default()
        };
        for line in text.split('\n').filter(|l| !l.is_empty()) {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            let pair = || {
                rest.split_once(' ')
                    .map(|(h, n)| (unescape(n), h.to_string()))
                    .ok_or_else(|| format!("{id}: bad line {line:?}"))
            };
            match key {
                "arg" => c.args.push(unescape(rest)),
                "in" => c.inputs.push(pair()?),
                "out" => c.outputs.push(pair()?),
                "dir" => c.dirs.push(unescape(rest)),
                "stdin" => c.stdin = Some(rest.to_string()),
                "exit" => {
                    c.exit = rest
                        .parse()
                        .map_err(|_| format!("{id}: bad line {line:?}"))?
                }
                "stdout" => c.stdout = rest.to_string(),
                "stderr" => c.stderr = rest.to_string(),
                "ops" => c.ops = rest.split(' ').map(str::to_string).collect(),
                "soffice" => c.soffice = true,
                _ => return Err(format!("{id}: unknown key {key:?}")),
            }
        }
        Ok(c)
    }

    /// The group its results are counted under: `<format>/<command>`.
    pub fn group(&self) -> &str {
        self.id.rsplit_once('/').map_or(&self.id, |(g, _)| g)
    }

    /// The command line as a shell would take it.
    pub fn command_line(&self) -> String {
        let mut s = self.single.clone().unwrap_or("documentdriver".into());
        for a in &self.args {
            s.push(' ');
            let plain = !a.is_empty()
                && a.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_./=:,$".contains(&b));
            if plain {
                s.push_str(a);
            } else {
                s.push_str(&format!("'{}'", a.replace('\'', "'\\''")));
            }
        }
        if self.stdin.is_some() {
            s.push_str(" < stdin");
        }
        s
    }
}

/// A directory of cases.
pub struct Store {
    pub root: PathBuf,
}

impl Store {
    /// The path of a blob.
    pub fn blob_path(&self, hash: &str) -> PathBuf {
        self.root
            .join("blobs")
            .join(hash.get(..2).unwrap_or(""))
            .join(hash)
    }

    /// A blob's bytes.
    pub fn blob(&self, hash: &str) -> io::Result<Vec<u8>> {
        let data = fs::read(self.blob_path(hash))
            .map_err(|e| io::Error::new(e.kind(), format!("blob {hash}: {e}")))?;
        if sha256_hex(&data) != hash {
            // A merge by git can edit a blob it takes for a renamed file.
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("blob {hash}: its content is not what its name says"),
            ));
        }
        Ok(data)
    }

    /// Writes a blob, unless it is there, and returns its hash.
    pub fn put(&self, b: &[u8]) -> io::Result<String> {
        let hash = sha256_hex(b);
        let path = self.blob_path(&hash);
        if !path.exists() {
            fs::create_dir_all(path.parent().unwrap_or(&self.root))?;
            fs::write(&path, b)?;
        }
        Ok(hash)
    }

    /// Writes a case file.
    pub fn save(&self, c: &Case) -> io::Result<()> {
        let dir = self.root.join(&c.id);
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("case"), c.text())
    }

    /// Every case below the root, in id order.
    pub fn load(&self) -> Result<Vec<Case>, String> {
        let mut out = Vec::new();
        let mut stack = vec![self.root.clone()];
        while let Some(dir) = stack.pop() {
            let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            for e in entries {
                let e = e.map_err(|e| e.to_string())?;
                let path = e.path();
                if path.is_dir() {
                    if path != self.root.join("blobs") {
                        stack.push(path);
                    }
                } else if e.file_name() == "case" {
                    let id = dir.strip_prefix(&self.root).unwrap_or(&dir);
                    let id = id.to_string_lossy().replace('\\', "/");
                    let text = fs::read_to_string(&path)
                        .map_err(|e| format!("{}: {e}", path.display()))?;
                    out.push(Case::parse(&id, &text)?);
                }
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(out)
    }

    /// Writes a case's input files into `dir`.
    pub fn stage(&self, c: &Case, dir: &Path) -> io::Result<()> {
        for d in &c.dirs {
            fs::create_dir_all(dir.join(d))?;
        }
        for (name, hash) in &c.inputs {
            fs::write(dir.join(name), self.blob(hash)?)?;
        }
        Ok(())
    }
}
