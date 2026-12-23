use gostd::fmt::q;
use pptx_apply::Opened;
use std::io::Write;

/// say prints to a stream; a stream that is gone changes nothing.
macro_rules! say {
    ($w:expr, $($arg:tt)+) => { drop(write!($w, $($arg)+)) };
}

/// debugUsage returns the usage text of the hidden debug commands.
pub(crate) fn debug_usage() -> String {
    format!(
        r#"usage: {}

Hidden commands for exercising the engine by hand.

  roundtrip deck.pptx...
      Parse every XML part and report any whose serialisation differs from
      the stored bytes. Exits 1 if any part differs. Parts that are not well
      formed are listed but are not differences: they are never edited.

  set-attr deck.pptx <part> <selector> <attr> <value> [-o out.pptx]
      Set an attribute on every element the selector matches, in one
      transaction. Without -o the deck is edited in place.
      Selector: /p:sld/p:cSld/p:spTree/p:sp[2]/p:spPr/a:xfrm/a:off,
      //p:cNvPr[@id='4'], //a:off[1] (prefixes as declared on the root).
"#,
        cli::spell("pptx", "debug <command> [args]")
    )
}

/// runDebug dispatches a hidden debug command and returns its exit code.
pub(crate) fn run_debug(args: &[String], stdout: &mut dyn Write, stderr: &mut dyn Write) -> i64 {
    let Some((name, rest)) = args.split_first() else {
        say!(stderr, "{}", debug_usage());
        return 2;
    };
    match name.as_str() {
        "roundtrip" => debug_round_trip(rest, stdout, stderr),
        "set-attr" => debug_set_attr(rest, stdout, stderr),
        "-h" | "--help" | "help" => {
            say!(stdout, "{}", debug_usage());
            0
        }
        _ => {
            say!(
                stderr,
                "{}: unknown command {}\n{}",
                cli::spell("pptx", "debug"),
                q(name),
                debug_usage()
            );
            2
        }
    }
}

/// debugRoundTrip reports XML parts whose reserialisation differs from their stored bytes.
pub(crate) fn debug_round_trip(
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i64 {
    if args.is_empty() {
        say!(stderr, "{}", debug_usage());
        return 2;
    }
    let mut status = 0;
    for path in args {
        let p = match opc::open(path) {
            Ok(p) => Opened(p),
            Err(err) => {
                say!(stderr, "{path}: {err}\n");
                status = 1;
                continue;
            }
        };
        let (mut parts, mut same, mut malformed, mut differ) = (0, 0, 0, 0);
        for name in p.0.names() {
            let Ok(pt) = p.0.part(&name) else { continue };
            if !p.0.is_xml(&name) {
                continue;
            }
            parts += 1;
            let orig = match pt.original() {
                Ok(orig) => orig,
                Err(err) => {
                    say!(stdout, "{path}: {name}: unreadable: {err}\n");
                    malformed += 1;
                    continue;
                }
            };
            let doc = match pt.tree() {
                Ok(doc) => doc,
                Err(err) => {
                    say!(
                        stdout,
                        "{path}: {name}: not well formed (would be copied untouched): {err}\n"
                    );
                    malformed += 1;
                    continue;
                }
            };
            let got = doc.bytes();
            if got == orig {
                same += 1;
                continue;
            }
            differ += 1;
            say!(
                stdout,
                "{path}: {name}: DIFFERS at byte {}\n",
                first_diff(&got, &orig)
            );
        }
        say!(
            stdout,
            "{path}: {parts} XML parts, {same} identical, {differ} differ, {malformed} not parsed\n"
        );
        if differ > 0 {
            status = 1;
        }
    }
    status
}

/// firstDiff returns the index of the first byte where two slices differ.
pub(crate) fn first_diff(a: &[u8], b: &[u8]) -> usize {
    a.iter()
        .zip(b)
        .position(|(x, y)| x != y)
        .unwrap_or(a.len().min(b.len()))
}

/// debugSetAttr sets one attribute on every element a selector matches in a deck.
pub(crate) fn debug_set_attr(
    args: &[String],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> i64 {
    let mut out = "";
    let mut pos = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        if arg == "-o"
            && let Some(value) = rest.as_slice().first()
        {
            out = value;
            rest.next();
            continue;
        }
        pos.push(arg);
    }
    let [deck, part, selector, attr, value] = pos[..] else {
        say!(stderr, "{}", debug_usage());
        return 2;
    };
    let mut op = pptx_ops::DebugSetAttr {
        part: part.clone(),
        selector: selector.clone(),
        attr: attr.clone(),
        value: value.clone(),
        matched: 0,
    };
    if let Err(err) = set_attr(deck, out, &mut op) {
        say!(
            stderr,
            "{}: {err} (nothing written)\n",
            cli::spell("pptx", "debug set-attr")
        );
        return 1;
    }
    let dst = if out.is_empty() { deck } else { out };
    say!(
        stdout,
        "set {} on {} element(s) in {}; wrote {dst}\n",
        op.attr,
        op.matched,
        op.part
    );
    0
}

/// set_attr runs op alone on the deck and saves it to out, or in place
/// when out is "".
fn set_attr(deck: &str, out: &str, op: &mut pptx_ops::DebugSetAttr) -> gostd::Result<()> {
    let tx = pptx_ops::begin(deck, &[])?;
    let done = tx.run(op).and_then(|()| {
        if out.is_empty() {
            tx.commit()
        } else {
            tx.commit_to(out)
        }
    });
    tx.rollback();
    done
}
