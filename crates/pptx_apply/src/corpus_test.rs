//! The law suites on the corpus: every PowerPoint-native deck of
//! $PPTX_CORPUS/manifest.jsonl, a process for each suite and deck, as
//! parsed trees are never freed. CORPUS_PARALLEL decks run at once (default: one a
//! processor), and CORPUS_SHARD=i/n runs shard i of n, the files the Go
//! suites put in it.
use crate::laws_test::Counts;
use crate::*;
use gostd::json;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

/// Deck runs a suite file's laws on the deck at a path, with a budget of
/// plans for each law.
type Deck = fn(&str, usize) -> Counts;

/// SUITES are the suite files' deck functions and their budgets.
const SUITES: &[(&str, Deck, usize)] = &[
    ("transform", laws_test::deck, 3),
    ("set", laws_set_test::deck, 2),
    ("geometry", laws_geometry_test::deck, 3),
    ("text", laws_text_test::deck, 3),
    ("text ops", laws_text_ops_test::deck, 3),
    ("picture", laws_picture_test::deck, 3),
    ("shape text", laws_shape_text_test::deck, 3),
    ("equation", laws_equation_test::deck, 3),
    ("table objects", laws_table_add_test::deck, 2),
    ("table cells", laws_table_test::deck, 3),
    ("table shape", laws_table_shape_test::deck, 3),
    ("properties", laws_properties_test::deck, 3),
    ("slide", laws_slide_test::deck, 3),
    ("slide add", laws_slide_add_test::deck, 3),
    ("slide duplicate", laws_slide_duplicate_test::deck, 3),
    ("notes", laws_notes_test::deck, 3),
    ("find", laws_find_test::deck, 3),
];

/// DECK names the deck a child process runs a suite on.
const DECK: &str = "PPTX_LAWS_DECK";
/// SUITE names the suite it runs.
const SUITE: &str = "PPTX_LAWS_SUITE";
/// COUNT starts each line a child reports a count on.
const COUNT: &str = "laws-count ";
/// DONE is what a child prints once its suite has run.
const DONE: &str = "laws-done";

/// native are the PowerPoint-native decks of the corpus in dir, by the name
/// relative to it.
fn native(dir: &Path) -> Vec<String> {
    let manifest =
        std::fs::read_to_string(dir.join("manifest.jsonl")).expect("the corpus manifest");
    let mut out = Vec::new();
    for line in manifest.lines().filter(|l| !l.trim().is_empty()) {
        let e = json::parse(line.as_bytes()).expect("a manifest line");
        if e.get("powerpoint_native").and_then(json::Value::as_bool) == Some(true) {
            let field = |key: &str| {
                e.get(key)
                    .and_then(json::Value::as_str)
                    .expect("a manifest field")
            };
            out.push(format!("repos/{}/{}", field("source"), field("path")));
        }
    }
    out.sort();
    out
}

/// in_shard reports whether the file named name is in shard, "i/n" or "" for
/// all: the 64-bit FNV-1a hash of the name picks its shard.
fn in_shard(name: &str, shard: &str) -> bool {
    if shard.is_empty() {
        return true;
    }
    let (i, n) = shard.split_once('/').expect("CORPUS_SHARD=i/n");
    let (i, n): (u64, u64) = (
        i.parse().expect("a shard"),
        n.parse().expect("a number of shards"),
    );
    assert!(1 <= i && i <= n, "CORPUS_SHARD={shard}: want 1 <= i <= n");
    let hash = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    hash % n == i - 1
}

/// run_child runs a suite on the deck at path in a new process of this
/// test, and returns what it counted, or what the process printed when it
/// failed.
fn run_child(path: &Path, suite: &str) -> Result<Counts, String> {
    let out = Command::new(std::env::current_exe().expect("this program"))
        .args([
            "--exact",
            "corpus_test::laws_on_the_corpus",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(DECK, path)
        .env(SUITE, suite)
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        return Err(format!(
            "{suite}: {}\n{text}{}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let mut c = Counts::default();
    for (n, name) in text
        .lines()
        .filter_map(|l| l.strip_prefix(COUNT)?.split_once(' '))
    {
        c.add(name, n.parse().expect("a count"));
    }
    // A suite may find nothing to do on a deck, but it says that it ran.
    if text.contains(DONE) {
        Ok(c)
    } else {
        Err(format!("{suite} did not run: {text}"))
    }
}

/// The laws of every suite on every deck of the corpus.
#[test]
fn laws_on_the_corpus() {
    if let Ok(path) = std::env::var(DECK) {
        let suite = std::env::var(SUITE).expect("the suite to run");
        let (_, deck, budget) = SUITES
            .iter()
            .find(|(name, ..)| *name == suite)
            .expect("a suite");
        println!();
        deck(&path, *budget)
            .0
            .iter()
            .for_each(|(name, n)| println!("{COUNT}{n} {name}"));
        println!("{DONE}");
        return;
    }
    let Some(dir) = std::env::var_os("PPTX_CORPUS") else {
        return;
    };
    let dir = Path::new(&dir);
    let shard = std::env::var("CORPUS_SHARD").unwrap_or_default();
    let (mut decks, missing): (Vec<_>, Vec<_>) = native(dir)
        .into_iter()
        .partition(|name| dir.join(name).is_file());
    decks.retain(|name| in_shard(name, &shard));
    // The largest first, so that none is left to run alone at the end.
    decks.sort_by_key(|name| std::fs::metadata(dir.join(name)).map_or(0, |m| m.len()));
    let parallel = std::env::var("CORPUS_PARALLEL")
        .ok()
        .map(|n| n.parse().expect("CORPUS_PARALLEL"));
    let parallel =
        parallel.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    let (left, done) = (
        Mutex::new(decks),
        Mutex::new((Counts::default(), Vec::new())),
    );
    std::thread::scope(|scope| {
        for _ in 0..parallel {
            scope.spawn(|| {
                loop {
                    let Some(name) = left.lock().unwrap().pop() else {
                        return;
                    };
                    for (suite, ..) in SUITES {
                        let res = run_child(&dir.join(&name), suite);
                        let mut done = done.lock().unwrap();
                        match res {
                            Ok(c) => done.0.merge(c),
                            Err(e) => done.1.push(format!("{name}: {e}")),
                        }
                    }
                    done.lock().unwrap().0.add("decks", 1);
                }
            });
        }
    });
    let (counts, failed) = done.into_inner().unwrap();
    println!(
        "{counts:#?}\n{} decks of the manifest are not on disk",
        missing.len()
    );
    assert!(
        failed.is_empty(),
        "{} suites failed\n{}",
        failed.len(),
        failed.join("\n")
    );
    assert!(
        !shard.is_empty() || counts.0.contains_key("decks"),
        "no deck ran"
    );
}
