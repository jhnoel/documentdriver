//! Ports of internal/cli's Go tests (cli_test, program_test, enum_test,
//! help_nested_test, ophelp_test, region_test, seed_test, chars_test).
use cli::*;
use gostd::json::{self, RawMessage};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::rc::Rc;

fn strs(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).unwrap()
}

#[test]
fn parses_json() {
    let deep = "[".repeat(MAX_DEPTH as usize + 1);
    for (s, want) in [
        (r#"{"a":1,"a":2}"#, "duplicate key \"a\""),
        (r#"{"a":01}"#, "leading zero"),
        (r#"{"a":1} x"#, "unexpected text"),
        (r#"{"a":"\ud800"}"#, "unpaired surrogate"),
        ("[1,]", "expected a JSON value"),
        (deep.as_str(), "nested more than"),
        (r#"{"a":tru}"#, "expected a JSON value"),
    ] {
        let e = parse_json(s.as_bytes()).unwrap_err();
        assert!(
            e.code == CODE_INVALID_JSON && e.message.contains(want),
            "{s}: {e}"
        );
    }
    assert!(
        parse_json(b"\xff")
            .unwrap_err()
            .message
            .contains("not valid UTF-8")
    );
    let v =
        parse_json(r#"{"s":"aé\ud83d\ude00\n","n":-1.5e3,"l":[true,null]}"#.as_bytes()).unwrap();
    assert_eq!(
        (
            v.get("s").unwrap().str.as_str(),
            v.get("n").unwrap().num.as_str()
        ),
        ("aé😀\n", "-1.5e3")
    );
    for s in [
        "1e5",
        "\"x\"",
        r#"{"a":{"b":[1,2,{"c":null}]}}"#,
        "-0",
        "0.0",
        "1.",
        ".5",
        "+1",
        r#""\x""#,
        "{\"a\" 1}",
        "{,}",
        "nul",
    ] {
        assert_eq!(
            json::valid(s.as_bytes()),
            parse_json(s.as_bytes()).is_ok(),
            "{s}"
        );
    }
}

#[test]
fn parses_plans() {
    let base = format!("sha256:{}", "0".repeat(64));
    let plan = format!(
        r#"{{"base":"{base}","contract":1,"units":"pt","ops":[{{"op":"a.b"}},{{"op":"c.d","x":1}}]}}"#
    );
    let (env, d) = parse_plan(plan.as_bytes(), &GRAMMAR);
    d.err().unwrap();
    let env = env.unwrap();
    assert_eq!(
        (
            &env.base,
            env.ops.len(),
            env.names[1].as_str(),
            env.settings["units"].str.as_str()
        ),
        (&base, 2, "c.d", "pt")
    );
    for (plan, path) in [
        (r#"{"ops":[]}"#, "ops"),
        ("{}", "ops"),
        (r#"{"ops":[{"op":"a"}],"slide":"s"}"#, "slide"),
        (r#"{"ops":[{"op":"a"}],"base":"abc"}"#, "base"),
        (r#"{"ops":[{}]}"#, "ops[0].op"),
        (r#"{"ops":[1]}"#, "ops[0]"),
        ("[]", "ops"),
        ("[{\"op\":1}]", "ops[0].op"),
        ("1", ""),
    ] {
        let (_, d) = parse_plan(plan.as_bytes(), &GRAMMAR);
        let es = d.errs();
        assert!(
            es.len() == 1 && es[0].code == CODE_INVALID_PLAN && es[0].path == path,
            "{plan}: {es}"
        );
    }
    for contract in ["1", "2", "null", r#""x""#] {
        let plan = format!(r#"{{"ops":[{{"op":"a"}}],"contract":{contract}}}"#);
        let (env, d) = parse_plan(plan.as_bytes(), &GRAMMAR);
        assert!(env.is_some() && d.errs().is_empty(), "{plan}: {}", d.errs());
    }
    assert_eq!(check_base(&base, b"x").unwrap().code, CODE_STALE_BASE);
    assert!(check_base(&hash(b"x"), b"x").is_none());
}

fn test_app() -> App {
    let read = Command {
        name: "read".into(),
        args: vec!["file".into()],
        json: true,
        summary: "read it".into(),
        flags: vec![
            Flag {
                name: "view".into(),
                value: "view".into(),
                enum_: strs("a b"),
                help: "the view".into(),
                ..Flag::default()
            },
            Flag {
                name: "deep".into(),
                help: "more".into(),
                ..Flag::default()
            },
            out_flag(),
        ],
        ..Command::default()
    };
    let handler: Handler = Rc::new(|p, w| {
        if p.args[0] == "missing" {
            return Err(err!(CODE_IO, "", "no such file").into());
        }
        write_json(
            w,
            format!(r#"{{"view":"{}","out":"{}"}}"#, p.get("view"), p.get("out")).as_bytes(),
            p.has("pretty"),
        )
    });
    App {
        tool: "tool".into(),
        version: "0.1.0".into(),
        summary: "A tool.".into(),
        commands: vec![read],
        handlers: BTreeMap::from([("read".to_string(), handler)]),
        topics: BTreeMap::from([(
            "ops".to_string(),
            Rc::new(|| "the ops\n".to_string()) as Rc<dyn Fn() -> String>,
        )]),
        ..App::default()
    }
}

/// The grammar of plans with units and no operation known.
const GRAMMAR: Grammar<'static> = Grammar {
    settings: &[("units", &["pt", "in"])],
    aliases: &[],
    no_ops: &[],
    fields: &|_| None,
};

/// Runs an app: the exit code, stdout and stderr.
fn run(f: impl FnOnce(&mut dyn Write, &mut dyn Write) -> i64) -> (i64, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = f(&mut out, &mut err);
    (code, text(&out).to_string(), text(&err).to_string())
}

/// A member of the one entry of an errors object, "" without it.
fn entry(stderr: &str, key: &str) -> String {
    let v = json::parse(stderr.as_bytes()).unwrap();
    let es = v.get("errors").unwrap().as_array().unwrap();
    assert_eq!(es.len(), 1, "{stderr}");
    es[0]
        .get(key)
        .and_then(json::Value::as_str)
        .unwrap_or("")
        .to_string()
}

#[test]
fn runs_an_app() {
    for (args, exit, stdout, code, path) in [
        (
            "read f --view a -o x",
            0,
            "{\"view\":\"a\",\"out\":\"x\"}\n",
            "",
            "",
        ),
        (
            "read --view=b f",
            0,
            "{\"view\":\"b\",\"out\":\"\"}\n",
            "",
            "",
        ),
        (
            "read f --pretty",
            0,
            "{\n  \"view\": \"\",\n  \"out\": \"\"\n}\n",
            "",
            "",
        ),
        ("read -- -f", 0, "{\"view\":\"\",\"out\":\"\"}\n", "", ""),
        ("read f --view c", 2, "", "usage", "--view"),
        ("read f --nope", 2, "", "usage", "--nope"),
        ("read f -x", 2, "", "usage", "-x"),
        ("read f --deep=1", 2, "", "usage", "--deep"),
        ("read f --view", 2, "", "usage", "--view"),
        ("read f --deep --deep", 2, "", "usage", "--deep"),
        ("read", 2, "", "usage", ""),
        ("read a b", 2, "", "usage", ""),
        ("nope", 2, "", "usage", ""),
        ("", 2, "", "usage", ""),
        ("read missing", 1, "", "io", ""),
        ("help ops", 0, "the ops\n", "", ""),
        ("help zzz", 2, "", "usage", ""),
    ] {
        let (got, out, err) = run(|o, e| test_app().run(&strs(args), o, e));
        assert_eq!((got, out.as_str()), (exit, stdout), "{args}: {err}");
        if code.is_empty() {
            assert_eq!(err, "", "{args}");
            continue;
        }
        assert!(err.starts_with("{\"format\":\"tool\","), "{args}: {err}");
        assert_eq!(
            (entry(&err, "code").as_str(), entry(&err, "path").as_str()),
            (code, path),
            "{args}"
        );
    }
    for args in ["help", "--help", "read --help", "help read"] {
        let (code, out, err) = run(|o, e| test_app().run(&strs(args), o, e));
        assert!(
            code == 0 && out.contains("usage: documentdriver tool") && err.is_empty(),
            "{args}: {out}"
        );
    }
}

/// A program of two formats: aa reads, creates and has the topic ops; bb
/// reads and draws. A path names its format, "unknown" none.
fn test_program(asked: &Rc<RefCell<Vec<String>>>) -> Program {
    let command = |name: &str, arg: &str| Command {
        name: name.into(),
        args: vec![arg.into()],
        json: true,
        summary: format!("{name} it"),
        ..Command::default()
    };
    let read = || Command {
        flags: vec![Flag {
            name: "fail".into(),
            ..Flag::default()
        }],
        ..command("read", "file")
    };
    let app = |tool: &str, commands: Vec<Command>| {
        let handlers = commands.iter().map(|c| {
            let name = c.name.clone();
            let h: Handler = Rc::new(move |p, w| {
                if p.has("fail") {
                    return Err(err!(CODE_NOT_FOUND, "--fail", "asked to fail").into());
                }
                let v = json::Value::Object(BTreeMap::from([
                    ("ran".to_string(), name.as_str().into()),
                    ("args".to_string(), p.args.clone().into()),
                ]));
                p.write_result(w, &marshal(&v)?)
            });
            (c.name.clone(), h)
        });
        App {
            tool: tool.into(),
            version: "1.2.3".into(),
            summary: format!("{tool} is a test."),
            handlers: handlers.collect(),
            commands,
            ..App::default()
        }
    };
    let bb = app("bb", vec![read(), command("draw", "file")]);
    let mut aa = app(
        "aa",
        vec![
            read(),
            Command {
                no_document: true,
                ..command("create", "plan")
            },
        ],
    );
    aa.alias = "alpha";
    aa.topics
        .insert("ops".into(), Rc::new(|| "the aa ops\n".into()));
    let asked = asked.clone();
    Program {
        apps: vec![bb, aa],
        recognise: Rc::new(move |path| {
            asked.borrow_mut().push(path.to_string());
            match path.split('.').next() {
                Some("unknown") => {
                    Err(err!(CODE_USAGE, "", "cannot recognise it; name the format").into())
                }
                f => Ok(f.unwrap_or("").to_string()),
            }
        }),
    }
}

#[test]
fn dispatches() {
    const HELP: &str = "run `documentdriver help`";
    const AA_HELP: &str = "run `documentdriver aa help`";
    const NO_FILE: &str =
        "read has no format and no file to take it from: name the format, or put the file first";
    // args, stdout's start, the path recognition was asked about.
    for (args, out, asked) in [
        (
            "aa read f.x",
            r#"{"format":"aa","args":["f.x"],"ran":"read"}"#,
            "",
        ),
        (
            "aa read bb.x",
            r#"{"format":"aa","args":["bb.x"],"ran":"read"}"#,
            "",
        ),
        (
            "alpha read f.x",
            r#"{"format":"aa","args":["f.x"],"ran":"read"}"#,
            "",
        ),
        ("help alpha ops", "the aa ops", ""),
        (
            "read aa.x",
            r#"{"format":"aa","args":["aa.x"],"ran":"read"}"#,
            "aa.x",
        ),
        (
            "read bb.x --pretty",
            "{\n  \"format\": \"bb\",\n  \"args\": [",
            "bb.x",
        ),
        (
            "read aa",
            r#"{"format":"aa","args":["aa"],"ran":"read"}"#,
            "aa",
        ),
        (
            "aa create p",
            r#"{"format":"aa","args":["p"],"ran":"create"}"#,
            "",
        ),
        (
            "--version",
            r#"{"tool":"documentdriver","version":"1.2.3","formats":["aa","bb"]}"#,
            "",
        ),
        (
            "bb --version",
            r#"{"tool":"documentdriver","version":"1.2.3","formats":["aa","bb"]}"#,
            "",
        ),
        ("help", "documentdriver reads, edits and creates", ""),
        ("-h", "documentdriver reads, edits and creates", ""),
        (
            "help aa",
            "aa is a test.\n\nusage: documentdriver aa <command> [arguments]",
            "",
        ),
        (
            "aa help",
            "aa is a test.\n\nusage: documentdriver aa <command> [arguments]",
            "",
        ),
        ("help aa ops", "the aa ops", ""),
        ("aa help read", "usage: documentdriver aa read <file>", ""),
        (
            "help aa ops read",
            "the aa ops\n\nusage: documentdriver aa read <file>",
            "",
        ),
        (
            "read aa.x --help",
            "usage: documentdriver aa read <file>",
            "aa.x",
        ),
    ] {
        let seen = Rc::default();
        let (code, stdout, stderr) = run(|o, e| test_program(&seen).run(&strs(args), o, e));
        assert!(
            code == 0 && stdout.starts_with(out) && stderr.is_empty(),
            "{args}: {code} {stdout} {stderr}"
        );
        assert_eq!(seen.borrow().join(" "), asked, "{args}");
    }
    // args, exit code, then the errors object: format, code, message, hint.
    for (args, exit, format, code, message, hint) in [
        ("", 2, "", CODE_USAGE, "no command", HELP),
        ("frob", 2, "", CODE_USAGE, "unknown command \"frob\"", HELP),
        (
            "AA read f.x",
            2,
            "",
            CODE_USAGE,
            "unknown command \"AA\"",
            HELP,
        ),
        (
            "create p",
            2,
            "",
            CODE_USAGE,
            "create needs a format: `documentdriver aa create`",
            "run `documentdriver aa help create`",
        ),
        ("read", 2, "", CODE_USAGE, NO_FILE, HELP),
        ("read --pretty aa.x", 2, "", CODE_USAGE, NO_FILE, HELP),
        ("read - aa.x", 2, "", CODE_USAGE, NO_FILE, HELP),
        (
            "read unknown.x",
            2,
            "",
            CODE_USAGE,
            "cannot recognise it; name the format",
            "",
        ),
        (
            "draw aa.x",
            2,
            "aa",
            CODE_USAGE,
            "aa has no command draw",
            AA_HELP,
        ),
        ("aa", 2, "aa", CODE_USAGE, "no command", AA_HELP),
        (
            "aa create p.json -",
            2,
            "aa",
            CODE_USAGE,
            "aa create: unexpected argument \"-\": \"p.json\" is the input already, leave the \"-\" out",
            "run `documentdriver aa help create`",
        ),
        (
            "alpha nope",
            2,
            "aa",
            CODE_USAGE,
            "aa has no command nope",
            AA_HELP,
        ),
        (
            "read aa.x --nope",
            2,
            "aa",
            CODE_USAGE,
            "aa read: unknown flag --nope",
            "run `documentdriver aa help read`",
        ),
        (
            "read aa.x --fail",
            1,
            "aa",
            CODE_NOT_FOUND,
            "asked to fail",
            "",
        ),
        (
            "help read",
            2,
            "",
            CODE_USAGE,
            "help read needs a format; formats that have it: bb, aa",
            "run `documentdriver bb help read`",
        ),
        (
            "help ops",
            2,
            "",
            CODE_USAGE,
            "help ops needs a format; formats that have it: aa",
            "run `documentdriver aa help ops`",
        ),
        (
            "help ops read",
            2,
            "",
            CODE_USAGE,
            "help ops read needs a format; formats that have them: aa",
            "run `documentdriver aa help ops read`",
        ),
        (
            "help ops draw",
            2,
            "",
            CODE_USAGE,
            "no format has help on all of ops draw",
            HELP,
        ),
        (
            "help ops frob",
            2,
            "",
            CODE_USAGE,
            "no help for \"frob\"",
            HELP,
        ),
        ("help frob", 2, "", CODE_USAGE, "no help for \"frob\"", HELP),
        (
            "help aa frob",
            2,
            "aa",
            CODE_USAGE,
            "no help for \"frob\"",
            AA_HELP,
        ),
    ] {
        let (got, stdout, stderr) = run(|o, e| test_program(&Rc::default()).run(&strs(args), o, e));
        assert_eq!((got, stdout.as_str()), (exit, ""), "{args}");
        let start = if format.is_empty() {
            "{\"errors\":".to_string()
        } else {
            format!("{{\"format\":\"{format}\",")
        };
        assert!(stderr.starts_with(&start), "{args}: {stderr}");
        let got = ["code", "message", "hint"].map(|k| entry(&stderr, k));
        assert_eq!(got, [code, message, hint], "{args}");
    }
}

/// Help on several topics prints their pages, each as it is alone, or, when
/// one is unknown, only an error for each that is, with exit code 2.
#[test]
fn help_on_several_topics() {
    let help = |args: &str| run(|o, e| test_program(&Rc::default()).run(&strs(args), o, e));
    let pages = format!("{}\n{}", help("aa help ops").1, help("aa help read").1);
    assert_eq!(help("aa help ops read"), (0, pages, String::new()));
    for args in [
        "aa help nope ops neither read",
        "help aa nope ops neither read",
    ] {
        let (code, stdout, stderr) = help(args);
        assert_eq!((code, stdout.as_str()), (2, ""), "{args}");
        assert_eq!(stderr.matches(r#""code":"usage""#).count(), 2, "{stderr}");
        assert!(stderr.contains("nope") && stderr.contains("neither"));
    }
}

#[test]
fn result_writer() {
    for (input, flags, want) in [
        ("{\"base\":1}", "", "{\"format\":\"aa\",\"base\":1}"),
        (
            "{\"base\":1,\n\"notes\":[]}\n",
            "",
            "{\"format\":\"aa\",\"base\":1,\n\"notes\":[]}\n",
        ),
        (
            "{\n  \"base\": 1\n}\n",
            " --pretty",
            "{\n  \"format\": \"aa\",\n  \"base\": 1\n}\n",
        ),
    ] {
        let c = Command {
            json: true,
            ..Command::default()
        };
        let p = c.parse("aa", &strs(flags)).unwrap();
        for size in [1, 2, 3, input.len()] {
            let mut b = Vec::new();
            let mut w = p.result(&mut b);
            for part in input.as_bytes().chunks(size) {
                assert_eq!(w.write(part).unwrap(), part.len());
            }
            assert_eq!(text(&b), want);
        }
        let mut b = Vec::new();
        assert!(p.result(&mut b).write(b"[1]").is_err() && b.is_empty());
        let e = p.write_result(&mut b, b"[1]").unwrap_err().to_string();
        assert_eq!(
            e,
            "io: write the result: internal: the result is not a JSON object"
        );
    }
}

/// An error with a detail and an explanation of its own.
struct Detailed;

impl gostd::ErrorValue for Detailed {
    fn message(&self) -> String {
        "x".into()
    }
    fn explain(&self) -> Option<String> {
        Some("in words".into())
    }
    fn explain_detail(&self) -> Option<String> {
        Some("what it is instead".into())
    }
}

#[test]
fn errors() {
    let cause = gostd::Error::of(Detailed);
    let wrapped = gostd::errorf!(wrap cause; "open: {cause}");
    let e = Error {
        cause: Some(wrapped.clone()),
        ..Error::new(CODE_INVALID_DOCUMENT, "", "m")
    };
    let es = Errors(vec![e.clone(), e.with_detail("own")]);
    let (code, _, stderr) = run(|_, w| write_errors(w, "aa", &es.into()));
    let want = r#"{"format":"aa","errors":[{"code":"invalid_document","message":"m","detail":"what it is instead"},{"code":"invalid_document","message":"m","detail":"own"}]}"#;
    assert_eq!((code, stderr.trim_end()), (1, want));

    let w = wrap(CODE_IO, "p", wrapped.clone());
    assert_eq!(w.to_string(), "io p: in words");
    assert!(w.is(&cause) && wrap(CODE_INTERNAL, "", w.clone()).same(&w));
    assert_eq!(because(CODE_IO, "", "msg", &wrapped).detail, "in words");
    assert_eq!(as_errors(&gostd::errorf!("plain"))[0].code, CODE_INTERNAL);
    let e = std::fs::read("/nonexistent").unwrap_err();
    let es = as_errors(&gostd::errors::path_error("open", "/nonexistent", e));
    assert_eq!(
        es.to_string(),
        "io: open /nonexistent: no such file or directory"
    );
    let e = read_plan("/nonexistent", &mut std::io::empty()).unwrap_err();
    assert_eq!(
        e.to_string(),
        "io: read the plan: open /nonexistent: no such file or directory"
    );
    // An Errors in the chain wins over an Error around it; an empty one is none.
    let one = Errors(vec![err!(CODE_USAGE, "a", "x"), err!(CODE_USAGE, "b", "y")]);
    assert_eq!(one.exit_code(), EXIT_USAGE);
    let around = Error {
        cause: Some(one.into()),
        ..Error::new(CODE_IO, "", "around")
    };
    assert_eq!(
        as_errors(&around.into()).to_string(),
        "usage a: x; usage b: y"
    );
}

#[test]
fn snakes() {
    for (name, want) in [
        ("flipH", "flip_h"),
        ("txBox", "tx_box"),
        ("lnSpcReduction", "ln_spc_reduction"),
        ("forceAA", "force_aa"),
        ("noChangeAspect", "no_change_aspect"),
        ("anchor", "anchor"),
        ("text.lvl1.marL", "text.lvl1.mar_l"),
        ("HTMLParser", "html_parser"),
        ("adj1", "adj1"),
        ("éA", "éa"),
    ] {
        assert_eq!(snake(name), want);
    }
    assert_eq!(camel("no_change_aspect"), "noChangeAspect");
    assert_eq!(
        unsnake("no_grp", &["noRot", "noGrp"]).as_deref(),
        Some("noGrp")
    );
}

#[test]
fn enums() {
    let mut d = Decoder::new(br#"{"m":"track"}"#);
    let mut mode = "keep".to_string();
    let number = Value {
        kind: Kind::Number,
        num: "1".into(),
        ..Value::default()
    };
    let string = |s: &str| Value {
        kind: Kind::String,
        str: s.into(),
        ..Value::default()
    };
    let variants = ["track", "direct"];
    assert!(!decode_enum(&mut d, &number, "m", &variants, &mut mode));
    assert!(!decode_enum(
        &mut d,
        &string("bogus"),
        "m",
        &variants,
        &mut mode
    ));
    assert_eq!(mode, "keep");
    assert!(decode_enum(&mut d, &string("direct"), "m", &variants, &mut mode) && mode == "direct");
    let got: Vec<&str> = d.errs().iter().map(|e| e.message.as_str()).collect();
    assert_eq!(
        got,
        [
            "expected a string, found a number",
            "\"bogus\" is not one of track, direct"
        ]
    );
    assert_eq!(
        [join("ops[0]", "at"), join("", "author"), join("ops[0]", "")],
        ["ops[0].at", "author", "ops[0]"]
    );
}

#[derive(Default, cli::Plan)]
struct NestedEdit {
    #[tag(json = "select")]
    select: String,
    #[tag(json = "with", doc = "Replacement text.")]
    with: String,
    #[tag(json = "count", default_ = "null")]
    count: Option<u32>,
}

#[derive(Default, cli::Plan)]
struct NestedBox {
    #[tag(json = "width")]
    width: i64,
}

#[derive(Default, cli::Plan)]
struct NestedLoop {
    #[tag(json = "next")]
    next: Vec<NestedLoop>,
}

#[derive(Default, cli::Plan)]
struct NestedOwnForm {
    #[tag(json = "hidden")]
    hidden: String,
}

impl NestedOwnForm {
    fn decode_plan(&mut self, _: &Value, _: &str, _: &mut Decoder) {}
}

#[derive(Default, cli::Plan)]
struct NestedSpec {
    #[tag(json = "own")]
    own: NestedOwnForm,
    #[tag(json = "edits")]
    edits: Vec<NestedEdit>,
    #[tag(json = "box", default_ = "null")]
    box_: Option<NestedBox>,
    #[tag(json = "loop", default_ = "null")]
    loop_: Vec<NestedLoop>,
    #[tag(json = "name")]
    name: String,
}

#[test]
fn op_help_lists_nested_fields() {
    let op = OpDoc {
        name: "t.op".into(),
        fields: field_docs(&NestedSpec::default(), None),
        refuses: vec![no("a cut").help(), no("a name").at("name").help()],
        ..OpDoc::default()
    };
    let want = "t.op

fields:
  own                object, required
  edits              list of object, required
    edits[].select   string, required
    edits[].with     string, required. Replacement text.
    edits[].count    integer, optional
  box                object, optional
    box.width        integer, required
  loop               list of object, optional
    loop[].next      list of object, required
  name               string, required

refuses (operation_failed at at, unless said):
  a cut
  a name (at name)
";
    assert_eq!(op_help(&op), want);
    assert_eq!(
        find_op_help(std::slice::from_ref(&op), "t.op").unwrap(),
        want
    );
    assert!(find_op_help(std::slice::from_ref(&op), "x").is_none());
    let ops = ops_help("t", " intro ", &[op]);
    assert_eq!(
        ops,
        "intro\n\nt.op  own, edits, name [box, loop]\n\n`documentdriver t help <op>` gives one operation's fields, types and rules.\n"
    );
}

#[test]
fn regions() {
    for (s, want) in [
        ("1, 2, 3, 4", [1.0, 2.0, 3.0, 4.0]),
        ("-1.5,2.25,3,4e0", [-1.5, 2.25, 3.0, 4.0]),
    ] {
        assert_eq!(parse_region(s).unwrap(), want);
    }
    for (s, want) in [
        ("", "--region is x,y,w,h"),
        ("1,2,3", "--region is x,y,w,h"),
        ("1,2,x,4", "--region is four numbers: \"x\" is not one"),
        ("1,2,3,", "--region is four numbers: \"\" is not one"),
    ] {
        assert_eq!(parse_region(s).unwrap_err().to_string(), want);
    }
}

#[test]
fn seeds() {
    let flag = |name: &str| Flag {
        name: name.into(),
        value: "v".into(),
        ..Flag::default()
    };
    let c = Command {
        flags: vec![flag("seed"), flag("clock")],
        ..Command::default()
    };
    let source = |args: &str| seed_clock(&c.parse("t", &strs(args)).unwrap());
    assert!(source("").unwrap().is_none());
    let zero = gostd::time::date(2000, 1, 1, 0, 0, 0, 0);
    let clock = gostd::time::date(2026, 1, 2, 3, 4, 5, 0);
    for (args, want) in [
        ("--seed 5", ids::fixed(5, zero)),
        ("--seed=-3", ids::fixed(-3, zero)),
        ("--clock 2026-01-02T03:04:05Z", ids::fixed(0, clock)),
        (
            "--seed 7 --clock 2026-01-02T03:04:05Z",
            ids::fixed(7, clock),
        ),
    ] {
        let got = source(args).unwrap().unwrap();
        assert!(
            got.now().equal(want.now()) && got.guid() == want.guid(),
            "{args}"
        );
    }
    for (args, path) in [
        ("--seed bogus", "--seed"),
        ("--seed 1.5", "--seed"),
        ("--clock 2026-13-02T03:04:05Z", "--clock"),
    ] {
        let e = Error::from(source(args).err().unwrap());
        assert_eq!((e.code.as_str(), e.path.as_str()), (CODE_USAGE, path));
    }
}

#[test]
fn char_faults() {
    for (s, want) in [
        ("a\tb\r\n\u{1F600}", ""),
        (
            "ab\x0bc",
            "name holds the character U+000B at byte 2, which a document cannot store (XML has no such character)",
        ),
        (
            "é\u{FFFE}",
            "name holds the character U+FFFE at byte 2, which a document cannot store (XML has no such character)",
        ),
    ] {
        assert_eq!(char_fault("name", s), want);
    }
    let text = br#"{"cells":[["a","\u0001"],["\u0002"]],"rule":{"f":["=1","\u000c"]},"n":1}"#;
    let v = parse_json(text).unwrap();
    let mut d = Decoder::new(text);
    assert!(!d.xml_text(&v, "ops[0]", "x"));
    let got: Vec<&str> = d.errs().iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        got,
        [
            "ops[0].cells[0][1]",
            "ops[0].cells[1][0]",
            "ops[0].rule.f[1]"
        ]
    );
}

#[test]
fn encoder_and_size() {
    let raw = RawMessage::from("{ \"s\" :\t\"<&>\" ,\n \"t\": [ 1 , 2 ] }\n");
    let mut b = Vec::new();
    let mut e = ObjectEncoder::new(&mut b);
    e.write_string("[").unwrap();
    e.encode(&raw).unwrap();
    e.write_string("]").unwrap();
    assert_eq!(text(&b), r#"[{"s":"<&>","t":[1,2]}]"#);
    assert_eq!(size(&raw).unwrap(), b.len() as i64 - 2);
    assert!(size(&f64::NAN).is_err());
    assert_eq!(
        [
            valid_alias("_a1"),
            valid_alias("1a"),
            valid_alias("a-b"),
            valid_alias("é"),
            valid_alias("a b"),
            valid_alias("a/b"),
            valid_alias("a:b")
        ],
        [true, true, true, false, false, false, false]
    );
    assert_eq!(
        ["_a1", "", "1a", "a-b", "é"].map(valid_name),
        [true, false, false, false, false]
    );
}

/// A span that ends inside a character counts each byte of the cut one, as
/// Go does; whole characters count once.
#[test]
fn span_columns_count_characters_and_the_bytes_of_a_cut_one() {
    let text = "{\n\"\\u0041€€\":1}".as_bytes();
    let whole = cli::span_of(text, 2, text.len() as i64);
    assert_eq!((whole.line, whole.column), (2, 1));
    assert_eq!((whole.end_line, whole.end_column), (2, 14));
    // Two bytes into the first euro sign.
    let cut = cli::span_of(text, 2, 11);
    assert_eq!((cut.end_line, cut.end_column), (2, 10));
}
