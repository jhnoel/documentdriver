use crate::*;
use pptx_create::{LAYOUTS, Look, Size};
use std::io::Write;

/// The keys of what create prints.
const CREATE_RESULTS: &[cli::ResultForm] = &[cli::ResultForm {
    of: "",
    shared: &cli::CREATE_KEYS,
    keys: &[cli::maybe("units", "the unit of lengths, with a plan")],
}];

/// create_command is the grammar and help of pptx create.
pub(crate) fn create_command() -> cli::Command {
    let hidden = |name, value| cli::Flag {
        hidden: true,
        ..flag(name, value, &[], "")
    };
    cli::Command {
        name: "create".into(),
        optional: vec!["plan.json|-".into()],
        flags: vec![
            cli::empty_flag(),
            flag("dry-run", "", &[], "check and write nothing"),
            cli::out_flag(),
            flag(
                "size",
                "16:9|4:3",
                &Size::NAMES,
                "the slide size: 960 x 540 pt (default) or 720 x 540 pt",
            ),
            flag(
                "accents",
                "colours",
                &[],
                "the theme's accent colours from accent1 on, one to six, comma-separated: \"#1F4E79,#C55A11\"",
            ),
            flag(
                "fonts",
                "names",
                &[],
                "the theme's font, or the titles' and the text's: \"Georgia,Calibri\" (default Calibri)",
            ),
            hidden("seed", "n"),
            hidden("clock", "rfc3339"),
        ],
        json: true,
        results: CREATE_RESULTS,
        no_document: true,
        summary: "write a new deck, optionally with a plan applied".into(),
        help: create_help(),
        ..Default::default()
    }
}

/// EXAMPLE is the plan `help create` shows: a title slide, bullets, a
/// picture made of shapes and two columns.
pub const EXAMPLE: &str = include_str!("create_example.json");

/// layout_list is the table of the layouts of a new deck: the address
/// slide.add takes, the name, and what the placeholders s2, s3, ... hold.
fn layout_list() -> String {
    (1..)
        .zip(&LAYOUTS)
        .map(|(i, l)| {
            let holds: Vec<String> = (2..)
                .zip(l.holds)
                .map(|(id, what)| format!("s{id} {what}"))
                .collect();
            let holds = match holds[..] {
                [] => "(no placeholder)".into(),
                _ => holds.join(", "),
            };
            format!("  slideLayout{i}  {:<21} {holds}\n", l.name)
        })
        .collect()
}

/// create_help is the text of pptx create's help.
fn create_help() -> String {
    format!(
        r#"Writes a new deck and applies the plan to it when one is given. The deck
starts with no slides: each slide.add of the plan makes one, in order.
Takes exactly one input: a plan, as a file or as - for stdin, or --empty for
a deck with one empty title slide.
Prints units, new_base, dry_run, saved, aliases, changed, deleted, hazards
and parts.
The plan must not have base. A file that exists is replaced. Accent colours
not given keep their defaults; accent1 also colours the bullets. Fonts are
neither checked nor embedded. The deck has one slide master and a notes
master, so slide.set_speaker_notes works on every slide.

Layouts, as slide.add takes them, with the placeholders of the new slide:
{layouts}
Fill a placeholder with text.set. In one with bullets each <p> is a bullet
of the layout, <p data-level="2"> one of the second level (up to 5); do not
write <ul>. A title has room for two lines, content for eight bullets of
one line. Delete a placeholder you leave empty (object.delete): it does not
show in the slide show, but in the editor it does.

Boxes of a 960 x 540 slide, in points [x, y, w, h]: title [48, 28, 864, 70],
content [48, 114, 864, 368], columns [48, 114, 416, 368] and
[496, 114, 416, 368]; on slideLayout1 title [48, 132, 704, 154] and subtitle
[48, 298, 704, 84]; on slideLayout3 title [80, 150, 832, 120] and text
[80, 280, 832, 90]. With --size 4:3, title [48, 28, 624, 70], content
[48, 114, 624, 368], columns [48, 114, 296, 368] and [376, 114, 296, 368]; on
slideLayout1 [48, 132, 504, 154] and [48, 298, 504, 84]; on slideLayout3
[80, 150, 592, 120] and [80, 280, 592, 90]. A closing slide is slideLayout1 or
slideLayout3 again.

Shapes and pictures are object.add. A new shape has no fill and no line, and
its text is 18 pt, dark, at the top left: set fill, text_block {{"valign": "middle"}}
and in html <p style="text-align:center">, <span
style="color:var(--bg1);font-size:14pt">. Colours of the theme: bg1 (white),
tx1 (text), bg2 (light grey), tx2 (titles), accent1 to accent6; bg1 is
readable on tx2 and on the default accents. Columns of figures are one text
with tab characters and data-tabs="250pt:r 370pt:r", the stops from the
left of the text; a column too narrow for its text breaks the line.
To put a picture on slideLayout9, add it over the placeholder s3 and delete
s3: {{"op": "object.add", "at": "$photo", "kind": "picture", "name": "Site",
"image": "site.png", "box": {picture}, "descr": "The new site"}}. The
box does not crop: give an image of its proportions, or crop.

A complete plan, which `{create}` takes as it is:

{example}"#,
        layouts = layout_list(),
        picture = "[376, 0, 584, 540]",
        create = cli::spell("pptx", "create plan.json -o deck.pptx"),
        example = EXAMPLE.trim_end(),
    )
}

/// run_create reads the look and the plan, creates the deck and writes the
/// result.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn Write) -> gostd::Result<()> {
    let out = p.created("deck", false)?;
    let mut look = Look {
        size: Size::parse(p.get("size")).unwrap_or_default(),
        ..Look::default()
    };
    if p.has("accents") {
        look.set_accents(p.get("accents"))?;
    }
    if p.has("fonts") {
        look.set_fonts(p.get("fonts"))?;
    }
    let ids = cli::seed_clock(p)?;
    let plan = match p.args.first() {
        Some(name) => Some(cli::read_plan(name, &mut std::io::stdin())?),
        None => None,
    };
    let opt = pptx_create::Options {
        out: out.to_string(),
        dry_run: p.has("dry-run"),
        ids,
        look,
    };
    let res = pptx_create::run(plan.as_deref(), &opt)?;
    p.write_result(stdout, &res.json()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    /// run runs the command line and returns its exit code, stdout and stderr.
    fn run(args: &[&str]) -> (i64, String, String) {
        let args: Vec<String> = ["pptx"].iter().chain(args).map(|a| a.to_string()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let program = cli::Program {
            apps: vec![Rc::unwrap_or_clone(app("1.2.3"))],
            recognise: Rc::new(|_| Ok("pptx".into())),
        };
        let code = program.run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    /// boxes returns the boxes of the slide's objects as read shows them.
    fn boxes(deck: &str, slide: &str) -> Vec<String> {
        let (code, out, err) = run(&["read", deck, "--slide", slide]);
        assert_eq!(code, 0, "{err}");
        out.split("\"box\":")
            .skip(1)
            .map(|b| b[..=b.find(']').unwrap()].replace(',', ", "))
            .collect()
    }

    /// The plan in the help makes the deck it promises, in both sizes and
    /// with other colours and fonts, and the help shows it whole.
    #[test]
    fn the_example_of_the_help_works() {
        let dir = laws::TempDir::new();
        let (plan, deck) = (dir.file("plan.json"), dir.file("deck.pptx"));
        std::fs::write(&plan, EXAMPLE).unwrap();
        let (_, help, _) = run(&["help", "create"]);
        assert!(help.contains(EXAMPLE.trim_end()), "{help}");
        for more in [
            &[][..],
            &[
                "--size",
                "4:3",
                "--accents",
                "#C0392B",
                "--fonts",
                "Georgia",
            ],
        ] {
            let args = [&["create", &plan, "-o", &deck][..], more].concat();
            let (code, out, err) = run(&args);
            assert_eq!(code, 0, "{err}");
            // The example's boxes are for 16:9: a narrower slide cuts them.
            let whole = !more.contains(&"4:3");
            assert_eq!(out.contains("\"hazards\": []"), whole, "{out}");
            assert_eq!(!out.contains("\"reason\":\"crosses_edge\""), whole, "{out}");
            assert!(!out.contains("\"base\""), "{out}");
            assert!(out.contains("\"id\":\"slide4\""), "{out}");
            assert!(!out.contains("\"id\":\"slide5\""), "{out}");
        }
        let (_, out, _) = run(&["read", &deck, "--slide", "slide2"]);
        assert!(out.contains("\"accent1\":\"#C0392B\""), "{out}");
        assert!(out.contains("\"+mj-lt\":\"Georgia\""), "{out}");
    }

    /// The layouts, placeholders and boxes the help gives are the deck's.
    #[test]
    fn the_help_says_what_the_deck_has() {
        let dir = laws::TempDir::new();
        let (plan, deck) = (dir.file("plan.json"), dir.file("deck.pptx"));
        let ops: Vec<String> = (1..=LAYOUTS.len())
            .map(|i| format!(r#"{{"op":"slide.add","layout":"slideLayout{i}"}}"#))
            .collect();
        std::fs::write(&plan, format!(r#"{{"ops":[{}]}}"#, ops.join(","))).unwrap();
        let (_, help, _) = run(&["help", "create"]);
        for size in Size::NAMES {
            let (code, _, err) = run(&["create", &plan, "-o", &deck, "--size", size]);
            assert_eq!(code, 0, "{err}");
            for (i, layout) in (1..).zip(&LAYOUTS) {
                let slide = format!("slide{i}");
                assert_eq!(boxes(&deck, &slide).len(), layout.holds.len(), "{slide}");
            }
            let mut told = boxes(&deck, "slide4");
            told.push(boxes(&deck, "slide2")[1].clone());
            told.extend(["slide1", "slide3"].iter().flat_map(|s| boxes(&deck, s)));
            if size == "16:9" {
                told.push(boxes(&deck, "slide9")[1].clone());
            }
            for b in told {
                assert!(help.contains(&b), "{size} {b}");
            }
        }
    }

    #[test]
    fn a_wrong_command_line_writes_nothing() {
        let dir = laws::TempDir::new();
        let deck = dir.file("deck.pptx");
        for (args, want) in [
            (&["create"][..], "\"path\":\"-o\""),
            (&["create", "-o", &deck, "--size", "16:10"], "--size"),
            (
                &["create", "--empty", "-o", &deck, "--accents", "red"],
                "--accents",
            ),
            (
                &["create", "--empty", "-o", &deck, "--fonts", ""],
                "--fonts",
            ),
            (&["create", "a.json", "b.json", "-o", &deck], "usage"),
        ] {
            let (code, out, err) = run(args);
            assert_eq!(code, 2, "{args:?}: {out}{err}");
            assert!(err.contains(want), "{args:?}: {err}");
        }
        let (code, out, _) = run(&["create", "--empty", "--dry-run", "-o", &deck]);
        assert_eq!(code, 0);
        assert_eq!(
            run(&["create", "--empty", "--dry-run"]),
            (0, out.clone(), String::new())
        );
        for key in [
            r#""units": "pt""#,
            r#""dry_run": true"#,
            r#"{"id":"slide1","#,
            r#""hazards": []"#,
        ] {
            assert!(out.contains(key), "{out}");
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
