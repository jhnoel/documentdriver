//! Command sdkgen generates the per-format surface of the Python and the
//! JavaScript package (packaging/), the skills (skills/) and the schemas of
//! plans (docs/) from the tables the Rust program decodes and prints help
//! with. It is a developer's tool: nothing of it is in the
//! program. It took the place of two Go generators.
//!
//!     cargo run -p sdkgen             write the files
//!     cargo run -p sdkgen -- --check  fail if a committed file is stale
//!     cargo run -p sdkgen -- --json   print the tables as JSON
#![forbid(unsafe_code)]

mod js;
mod js_embed;
mod js_overview;
mod js_types;
mod plans;
mod py_help;
mod py_methods;
mod py_module;
mod py_plan;
mod py_spec;
mod pytext;
mod skills;
mod speech;
mod tables;
#[cfg(test)]
mod tables_test;
mod tree;
mod words;

/// What a generator gives: a file, or the fact it cannot write faithfully.
type Result<T> = std::result::Result<T, String>;

/// Runs the tool.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => tree::write().and_then(|()| tree::check()),
        ["--check"] => tree::check(),
        ["--json"] => {
            println!("{}", tables::json(&tables::formats()));
            Ok(())
        }
        _ => Err("usage: sdkgen [--check|--json]".to_string()),
    };
    if let Err(e) = done {
        eprintln!("sdkgen: {e}");
        std::process::exit(1);
    }
}

/// The committed files are what the tables give.
#[test]
fn test_committed_outputs() {
    tree::check().unwrap();
}
