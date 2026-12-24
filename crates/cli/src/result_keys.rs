//! The keys of a command's result, as `help <command>` lists them. A test of
//! the program holds the tables against every recorded result.

/// One key of a result.
#[derive(Clone, Copy, Debug)]
pub struct ResultKey {
    /// The key, or several with ", " between; what is within one by its path
    /// (`matches[].at`).
    pub name: &'static str,
    /// What it holds, for a list; when it is not in every such result, when
    /// it is there.
    pub doc: &'static str,
    /// Whether it may be absent.
    pub optional: bool,
}

impl ResultKey {
    /// The keys of the result itself that the row is about.
    pub fn top(&self) -> impl Iterator<Item = &'static str> {
        let names = self.name.split(" (").next().unwrap_or_default();
        let end = |c: char| c == '.' || c == '[';
        names
            .split(", ")
            .map(move |n| n.split(end).next().unwrap_or_default())
    }
}

/// A key that is always there.
pub const fn key(name: &'static str, doc: &'static str) -> ResultKey {
    ResultKey {
        name,
        doc,
        optional: false,
    }
}

/// A key that may be absent; doc says when it is there.
pub const fn maybe(name: &'static str, doc: &'static str) -> ResultKey {
    ResultKey {
        name,
        doc,
        optional: true,
    }
}

/// The keys of one form of a command's result.
#[derive(Clone, Copy, Debug)]
pub struct ResultForm {
    /// The arguments it comes with ("with --slide"); "" for a command with
    /// one form.
    pub of: &'static str,
    /// The keys shared with other commands, which come first; the same in
    /// every form of one command.
    pub shared: &'static [ResultKey],
    /// The command's own.
    pub keys: &'static [ResultKey],
}

impl ResultForm {
    /// Every key but format, which each result starts with.
    pub fn all(&self) -> impl Iterator<Item = &'static ResultKey> {
        self.shared.iter().chain(self.keys)
    }
}

/// The key base of a command that reads a document.
pub const BASE: ResultKey = key("base", "the hash of the file read, for a plan's base");

/// The key notes of read and find.
pub const NOTES: ResultKey = key(
    "notes",
    "what was left out or could not be read, each {\"at\", \"reason\"}; [] means the output is complete",
);

/// The key truncated of a find that may stop early.
pub const TRUNCATED: ResultKey = maybe(
    "truncated",
    "when --limit cut the output: {\"after\"}, the last match shown",
);

/// The key dry_run of a command that may write.
pub const DRY_RUN: ResultKey = key("dry_run", "true when nothing was to be written");

/// The key saved of a command that may write.
pub const SAVED: ResultKey = maybe(
    "saved",
    "the file written; absent on a dry run or when nothing changed",
);

/// The key new_base of a command that may write.
pub const NEW_BASE: ResultKey = maybe(
    "new_base",
    "the hash of the file written: the base of the next plan",
);

/// What a plan did: the keys after those of the files.
pub const EDIT_KEYS: [ResultKey; 5] = [
    key("aliases", "each as name and the address it got"),
    key(
        "changed",
        "everything the plan made or changed, as it is now, in the form read shows it; with --changed ids the addresses alone",
    ),
    key("deleted", "the addresses of what the plan removed"),
    key(
        "hazards",
        "what is wrong with the document or may surprise its reader, each {\"kind\", \"at\", \"detail\"}; \"new\": true when the plan brought it",
    ),
    key(
        "parts",
        "the parts of the file whose bytes differ; [] when nothing changed",
    ),
];

/// EDIT_KEYS of a create, which has them only when it is given a plan.
pub const PLAN_KEYS: [ResultKey; 5] = {
    let mut keys = EDIT_KEYS;
    let mut i = 0;
    while i < keys.len() {
        keys[i].optional = true;
        i += 1;
    }
    // create has no --changed.
    keys[1].doc = "everything the plan made or changed, as it is now, in the form read shows it";
    keys
};

/// The keys of a create that takes a plan.
pub const CREATE_KEYS: [ResultKey; 8] = [
    NEW_BASE,
    DRY_RUN,
    SAVED,
    PLAN_KEYS[0],
    PLAN_KEYS[1],
    PLAN_KEYS[2],
    PLAN_KEYS[3],
    PLAN_KEYS[4],
];

/// The keys of every format's apply, in the order it prints them.
pub const APPLY_KEYS: [ResultKey; 9] = [
    BASE,
    NEW_BASE,
    DRY_RUN,
    SAVED,
    EDIT_KEYS[0],
    EDIT_KEYS[1],
    EDIT_KEYS[2],
    EDIT_KEYS[3],
    EDIT_KEYS[4],
];

/// The lines of a list of keys, the text wrapped beside the names.
pub(crate) fn keys_help<'a>(keys: impl IntoIterator<Item = &'a ResultKey>) -> String {
    const WIDTH: usize = 80;
    // A longer name has a line of its own.
    const LONGEST: usize = 24;
    let keys: Vec<&ResultKey> = keys.into_iter().collect();
    let names = keys
        .iter()
        .map(|k| k.name.len())
        .max()
        .unwrap_or(0)
        .clamp(10, LONGEST);
    let mut b = String::new();
    for k in keys {
        let mut line = format!("  {:<names$} ", k.name);
        let start = names + 3;
        if line.len() > start {
            b += line.trim_end();
            b.push('\n');
            line = " ".repeat(start);
        }
        for word in k.doc.split(' ') {
            if line.len() > start && line.len() + 1 + word.len() > WIDTH {
                b += &line;
                b.push('\n');
                line = " ".repeat(start);
            }
            line.push(' ');
            line += word;
        }
        b += &line;
        b.push('\n');
    }
    b
}

/// The result section of `help <command>`: "" for a command without a table.
/// Keys that every form shares are printed once. The keys named in hide are
/// left out: an SDK has no file to name.
pub fn results_help(forms: &[ResultForm], hide: &[&str]) -> String {
    let lines = |keys: &[ResultKey]| keys_help(keys.iter().filter(|k| !hide.contains(&k.name)));
    let [first, _, ..] = forms else {
        let one = |f: &ResultForm| {
            let all: Vec<ResultKey> = f.all().copied().collect();
            format!("\nresult:\n{}", lines(&all))
        };
        return forms.iter().map(one).collect();
    };
    let mut b = format!("\nevery result:\n{}", lines(first.shared));
    for f in forms {
        b += &format!("\nresult {}, also:\n{}", f.of, lines(f.keys));
    }
    b
}
