//! The examples of crates/godrive/README.md, and what they decode to.
#![allow(dead_code)]
use cli::{CODE_INVALID_PLAN, Decoder, Encoded, Kind, PlanStruct, Value};
use gostd::json::{self, RawMessage};

#[derive(Clone, Default, Debug, PartialEq, cli::Plan)]
struct ParagraphAddress(pub String);

#[derive(Clone, Default, Debug, cli::Plan)]
struct ParagraphTargets {
    items: Vec<ParagraphAddress>,
    list: bool,
}

impl ParagraphTargets {
    fn decode_plan(&mut self, v: Option<&Value>, path: &str, d: &mut Decoder) {
        let v = v.unwrap();
        self.list = v.kind == Kind::Array;
        if self.list {
            d.value(v, path, &mut self.items);
        } else {
            let mut a = ParagraphAddress::default();
            d.value(v, path, &mut a);
            self.items = vec![a];
        }
    }
    fn encode_plan(&self) -> Encoded {
        match &self.items[..] {
            [a] if !self.list => Encoded::String(a.0.clone()),
            _ => cli::PlanValue::encode_value(&self.items),
        }
    }
}

#[derive(Clone, Default, cli::Plan)]
struct TextReplace {
    #[tag(json = "at", default_ = "null")]
    at: Option<ParagraphTargets>,
    #[tag(
        json = "all,omitzero",
        default_ = "false",
        doc = "Replace every match within the scope."
    )]
    all: bool,
    #[tag(json = "with", chars = "xml")]
    with: String,
    #[tag(json = "level", enum_ = "1=one,2")]
    level: u64,
}

#[derive(Clone, Default, Debug, cli::Plan)]
struct PaintSpec {
    none: bool,
    hex: String,
}

impl PaintSpec {
    fn help_type(&self) -> String {
        "object|\"none\"".into()
    }
    fn decode_plan(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        match v.kind {
            Kind::String if v.str == "none" => self.none = true,
            Kind::Object => {
                if let Some(h) = v.get("hex") {
                    d.value(h, &cli::join(path, "hex"), &mut self.hex);
                }
            }
            _ => d.fail(
                CODE_INVALID_PLAN,
                path,
                v,
                format!("expected a string or an object, found {}", v.kind),
            ),
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq, cli::Plan)]
struct Position(pub String);

impl Position {
    fn decode_plan(&mut self, v: &Value, path: &str, d: &mut Decoder) {
        cli::decode_enum(d, v, path, &["before", "after"], self);
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, cli::Plan, cli::ToJson)]
enum Rule {
    #[default]
    #[tag(json = "auto")]
    Auto,
    #[tag(json = "at_least")]
    AtLeast,
}

#[derive(Clone, Default)]
struct Opt<T> {
    v: T,
    set: bool,
}
cli::optional!(Opt);

#[derive(Clone, Default, cli::Plan)]
struct Transform {
    #[tag(json = "box")]
    box_: Opt<[f64; 4]>,
    #[tag(json = "rot", doc = "Degrees.")]
    rot: Opt<f64>,
}

#[derive(Clone, Default, cli::Plan)]
struct Color {
    #[tag(json = "hex")]
    hex: Opt<String>,
    #[tag(json = "mods")]
    mods: Opt<Vec<RawMessage>>,
}

#[derive(Clone, Default, cli::Plan)]
struct SetSpec {
    #[tag(json = "at")]
    at: String,
    #[tag(embed)]
    transform: Transform,
    #[tag(json = "color")]
    color: Option<Color>,
    #[tag(json = "colors,omitempty", plan = "optional")]
    colors: Vec<Color>,
    #[tag(json = "fill")]
    fill: Option<PaintSpec>,
    #[tag(json = "position", plan = "needed", default_ = "after")]
    position: Position,
    #[tag(json = "rule", plan = "optional")]
    rule: Rule,
    #[tag(json = "value", plan = "optional")]
    value: json::Value,
    #[tag(json = "raw")]
    raw: Opt<RawMessage>,
    cache: i64,
}

trait Spec: PlanStruct {}
impl Spec for SetSpec {}
impl Spec for TextReplace {}

/// Decodes text into spec; the faults, joined.
fn decode(text: &str, spec: &mut dyn Spec) -> String {
    let mut d = Decoder::new(text.as_bytes());
    let v = cli::parse_json(text.as_bytes()).unwrap();
    d.struct_(&v, "ops[0]", spec, &["op"]);
    d.errs().to_string()
}

#[test]
fn decodes() {
    let mut s = SetSpec::default();
    let text = r#"{"op":"x","at":"a","box":[1,2,3,4.5],"color":{"hex":"r","mods":[{"a": 1},"b"]},"colors":[{},{"hex":"z"}],
        "fill":"none","position":"before","rule":"at_least","value":{"b":[1,"x"]},"raw":[1, 2]}"#;
    assert_eq!(decode(text, &mut s), "");
    assert_eq!(
        (
            s.at.as_str(),
            s.transform.box_.v,
            s.transform.box_.set,
            s.transform.rot.set
        ),
        ("a", [1.0, 2.0, 3.0, 4.5], true, false)
    );
    let c = s.color.as_ref().unwrap();
    assert_eq!(
        (c.hex.v.as_str(), c.mods.v[0].as_str(), c.mods.v.len()),
        ("r", r#"{"a": 1}"#, 2)
    );
    assert!(!s.colors[0].hex.set && s.colors[1].hex.set && s.fill.as_ref().unwrap().none);
    assert_eq!(
        (s.position.0.as_str(), s.rule, s.raw.v.as_str()),
        ("before", Rule::AtLeast, "[1, 2]")
    );
    assert_eq!(json::to_string(&s.value).unwrap(), r#"{"b":[1,"x"]}"#);
}

#[test]
fn faults() {
    let mut s = SetSpec::default();
    let got = decode(
        r#"{"nope":1,"box":[1,2],"rot":null,"colors":[{"hex":1}],"fill":3,"position":"x","rule":"y"}"#,
        &mut s,
    );
    let want = "invalid_plan ops[0].nope: unknown field \"nope\"; \
        invalid_plan ops[0].box: expected a list of 4, found 2; \
        invalid_plan ops[0].rot: null is not a value; leave the field out; \
        invalid_plan ops[0].colors[0].hex: expected a string, found a number; \
        invalid_plan ops[0].fill: expected a string or an object, found a number; \
        invalid_operation ops[0].position: \"x\" is not one of before, after; \
        invalid_operation ops[0].rule: \"y\" is not one of auto, at_least; \
        invalid_plan ops[0].at: missing field \"at\"";
    assert_eq!(got, want);
    assert!(!s.transform.rot.set);
    let mut s = TextReplace::default();
    let got = decode(r#"{"with":"a\u000b","level":-1}"#, &mut s);
    let want = "invalid_operation ops[0].with: with holds the character U+000B at byte 1, which a document cannot store (XML has no such character); \
        invalid_plan ops[0].level: expected a whole number from 0 that fits 64 bits, found -1";
    assert_eq!(got, want);
}

#[test]
fn encodes() {
    let mut s = TextReplace::default();
    assert_eq!(decode(r#"{"at":"P","with":"w","level":3}"#, &mut s), "");
    let str = |s: &str| Encoded::String(s.into());
    let want = [
        ("at", str("P")),
        ("with", str("w")),
        ("level", Encoded::U64(3)),
    ]
    .map(|(k, v)| (k.to_string(), v));
    assert_eq!(s.encode_struct(), Encoded::Object(want.into()));
}

#[test]
fn docs() {
    let docs = cli::field_docs(&SetSpec::default(), None);
    let doc = cli::OpDoc {
        name: "object.set".into(),
        fields: docs,
        ..Default::default()
    };
    let want = "object.set

fields:
  at                 string, required
  box                list of 4 numbers, optional
  rot                number, optional. Degrees.
  color              object, optional
    color.hex        string, optional
    color.mods       list of list of integer, optional
  colors             list of object, optional
    colors[].hex     string, optional
    colors[].mods    list of list of integer, optional
  fill               object|\"none\", optional
  position           string, required
  rule               string, optional
  value              value, optional
  raw                list of integer, optional
";
    assert_eq!(cli::op_help(&doc), want);
    let docs = cli::field_docs(
        &TextReplace::default(),
        Some(&|t| t.deref().name().to_string()),
    );
    assert_eq!(
        (
            docs[0].type_.as_str(),
            docs[1].default.as_str(),
            docs[0].default.as_str()
        ),
        ("ParagraphTargets", "false", "")
    );
    assert_eq!(docs[3].enum_, ["1", "2"]);
}

#[test]
fn visits() {
    let mut s: Box<dyn Spec> = Box::new(SetSpec {
        position: Position("$a".into()),
        ..Default::default()
    });
    s.visit_mut(&mut |f, x| {
        if let Some(p) = x.downcast_mut::<Position>() {
            assert_eq!(f.name, "position");
            p.0 = "b".into();
        }
    });
    let mut names = Vec::new();
    s.visit(&mut |f, x| {
        names.push(f.name);
        if let Some(p) = x.downcast_ref::<Position>() {
            assert_eq!(p.0, "b");
        }
    });
    assert_eq!(
        names,
        [
            "at", "box", "rot", "color", "colors", "fill", "position", "rule", "value", "raw"
        ]
    );
}

#[test]
fn index() {
    struct Def {
        name: &'static str,
        new: fn() -> Box<dyn Spec>,
    }
    let defs = [
        Def {
            name: "a",
            new: || Box::new(SetSpec::default()),
        },
        Def {
            name: "b",
            new: || Box::new(TextReplace::default()),
        },
        Def {
            name: "a",
            new: || Box::new(TextReplace::default()),
        },
    ];
    let x = cli::OpIndex::new(&defs, |d| d.name.into(), |d| (d.new)().plan_type_id());
    assert!(std::ptr::eq(x.lookup("a").unwrap(), &defs[0]));
    let spec = (defs[2].new)();
    assert!(std::ptr::eq(x.of(&*spec).unwrap(), &defs[1]));
    assert!(x.lookup("c").is_none());
}

#[test]
fn json_tags() {
    #[derive(cli::ToJson)]
    struct Head {
        #[tag(json = "base")]
        base: String,
        #[tag(json = "n,omitempty")]
        n: Option<i64>,
    }
    #[derive(cli::ToJson)]
    struct Out<'a> {
        #[tag(embed)]
        head: Head,
        #[tag(json = "items")]
        items: Vec<&'a str>,
        #[tag(json = "none,omitempty")]
        none: Vec<i64>,
        #[tag(json = "zero,omitzero")]
        zero: bool,
        #[tag(json = ",omitempty", go = "Named")]
        named: f64,
        #[tag(go = "Plain")]
        plain: Rule,
        #[tag(json = "-")]
        skip: i64,
        #[tag(json = "size,omitempty")]
        size: json::Number,
        untagged: i64,
    }
    let o = Out {
        head: Head {
            base: "<b>".into(),
            n: Some(0),
        },
        items: vec![],
        none: vec![],
        zero: false,
        named: 1.5,
        plain: Rule::AtLeast,
        skip: 1,
        size: "".into(),
        untagged: 1,
    };
    assert_eq!(
        cli::marshal(&o).unwrap(),
        br#"{"base":"<b>","n":0,"items":[],"Named":1.5,"Plain":"at_least"}"#
    );
}
