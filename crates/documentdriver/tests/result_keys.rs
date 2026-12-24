//! The keys `help <command>` lists for a result are the keys the program
//! prints: every recorded result fits one form of its command's table, and
//! no key is listed that no result has.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The formats' surfaces.
fn apps() -> Vec<std::rc::Rc<cli::App>> {
    vec![
        docx_cli::app("test"),
        pptx_cli::app("test"),
        vsdx_cli::app("test"),
        xlsx_cli::app("test"),
    ]
}

/// The top-level keys of a recorded result, without format; None when the
/// case failed or printed no JSON object.
fn keys_of(store: &parity::Store, c: &parity::Case) -> Option<BTreeSet<String>> {
    if c.exit != 0 {
        return None;
    }
    let out = store.blob(&c.stdout).expect("the recorded output");
    if out.first() != Some(&b'{') {
        return None;
    }
    let value = gostd::json::parse(&out).ok()?;
    let keys = value.as_object()?.keys().map(|k| k.to_string());
    Some(keys.filter(|k| k != "format").collect())
}

#[test]
fn help_lists_the_keys_a_result_has() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/cases");
    let store = parity::Store { root };
    let mut results: BTreeMap<(String, String), Vec<(String, BTreeSet<String>)>> = BTreeMap::new();
    for c in store.load().expect("the cases") {
        let [format, command, ..] = &c.args[..] else {
            continue;
        };
        if let Some(keys) = keys_of(&store, &c) {
            let at = (format.clone(), command.clone());
            results.entry(at).or_default().push((c.id.clone(), keys));
        }
    }
    let mut faults = Vec::new();
    for app in apps() {
        for cmd in app
            .commands
            .iter()
            .filter(|c| !c.hidden && (c.json || !c.results.is_empty()))
        {
            let what = format!("{} {}", app.tool, cmd.name);
            if cmd.results.is_empty() {
                faults.push(format!("{what}: its help lists no result keys"));
            }
            let at = (app.tool.clone(), cmd.name.clone());
            let seen = results.remove(&at).unwrap_or_default();
            let mut unseen: BTreeSet<&str> = cmd
                .results
                .iter()
                .flat_map(|f| f.all().flat_map(|k| k.top()))
                .collect();
            for (id, keys) in &seen {
                keys.iter().for_each(|k| {
                    unseen.remove(k.as_str());
                });
                // What a form lacks of the result, and the result of the form.
                let gap = |f: &cli::ResultForm| -> Vec<String> {
                    let unknown = keys
                        .iter()
                        .filter(|k| f.all().all(|x| x.top().all(|n| n != *k)));
                    let needed = f.all().filter(|k| !k.optional).flat_map(|k| k.top());
                    let missing = needed.filter(|k| !keys.contains(*k));
                    let mut gap: Vec<String> = unknown.map(|k| format!("+{k}")).collect();
                    gap.extend(missing.map(|k| format!("-{k}")));
                    gap
                };
                let gaps: Vec<_> = cmd.results.iter().map(gap).collect();
                if let Some(least) = gaps.iter().min_by_key(|g| g.len())
                    && !least.is_empty()
                {
                    faults.push(format!("{what}: {id}: {}", least.join(" ")));
                }
            }
            if !seen.is_empty() && !unseen.is_empty() {
                faults.push(format!("{what}: no recorded result has {unseen:?}"));
            }
            // A slide is drawn by LibreOffice, which no recorded case needs.
            if seen.is_empty() && what != "pptx render" {
                faults.push(format!("{what}: no recorded result"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
