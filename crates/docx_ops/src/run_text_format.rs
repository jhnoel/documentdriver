use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// FormatText is text.format (docxdriver's format_text).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, godrive::Plan)]
pub struct FormatText {
    #[tag(
        json = "at",
        default_ = "null",
        doc = "The paragraph: its id as find shows it (0A1B2C3D), a cell that holds one paragraph (table:1/row:2/cell:1), or $name. Left out: the one place in the document where select is."
    )]
    pub at: Option<ParagraphAddress>,
    #[tag(json = "select", doc = "The exact text, as read shows it.")]
    pub select: String,
    #[tag(
        json = "occurrence",
        default_ = "null",
        doc = "Which match of select, counting from 1; needed when select is there more than once."
    )]
    pub occurrence: Option<Whole>,
    #[tag(
        json = "style",
        doc = "The id of a character style of the document, or of one of Word (Strong, Emphasis), which is added when the document lacks it.",
        default_ = "null"
    )]
    pub style: Option<String>,
    #[tag(
        json = "bold",
        default_ = "null",
        doc = "true sets it, false turns it off, also where the style has it."
    )]
    pub bold: Option<bool>,
    #[tag(
        json = "italic",
        default_ = "null",
        doc = "true sets it, false turns it off, also where the style has it."
    )]
    pub italic: Option<bool>,
    #[tag(
        json = "underline",
        default_ = "null",
        doc = "true sets it, false turns it off, also where the style has it."
    )]
    pub underline: Option<bool>,
    #[tag(
        json = "strike",
        default_ = "null",
        doc = "true sets it, false turns it off, also where the style has it."
    )]
    pub strike: Option<bool>,
    #[tag(
        json = "superscript",
        default_ = "null",
        doc = "true sets it, false turns it off, also where the style has it."
    )]
    pub superscript: Option<bool>,
    #[tag(
        json = "subscript",
        default_ = "null",
        doc = "true sets it, false turns it off, also where the style has it."
    )]
    pub subscript: Option<bool>,
    #[tag(json = "color", default_ = "null", doc = "#RRGGBB, RRGGBB or #RGB.")]
    pub color: Option<cli::Rgb>,
    #[tag(
        json = "highlight",
        default_ = "null",
        doc = "Word's highlight colours; none turns it off, also where the style has one.",
        enum_ = "black,blue,cyan,green,magenta,red,yellow,white,dark_blue=darkBlue,dark_cyan=darkCyan,dark_green=darkGreen,dark_magenta=darkMagenta,dark_red=darkRed,dark_yellow=darkYellow,dark_gray=darkGray,light_gray=lightGray,none"
    )]
    pub highlight: Option<HighlightColor>,
    #[tag(
        json = "font_size",
        default_ = "null",
        doc = "1 to 1638, in steps of 0.5."
    )]
    pub font_size: Option<Points>,
    #[tag(
        json = "clear",
        default_ = "[]",
        enum_ = "bold,italic,underline,strike,superscript,subscript,highlight,color,font_size,style",
        doc = "Properties to remove from the text, so that it has its style's."
    )]
    pub clear: Vec<String>,
}

impl Spec for FormatText {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        self.run(env)
    }
}

/// opTextFormat is text.format's entry in the operation table.
pub(crate) fn op_text_format() -> OpDef {
    OpDef {
        name: "text.format".into(),
        new: Some(Rc::new(|| Box::new(FormatText::default()))),
        rules: format_text_rules(),
        ..Default::default()
    }
}

/// runProp is one requested direct run property: its w:rPr child and its
/// w:val, or clear (removed, so styles supply it again).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RunProp {
    pub(crate) name: String,
    pub(crate) val: String,
    pub(crate) clear: bool,
}

impl FormatText {
    /// requested is the properties the operation asks for (typed.rs
    /// char_format_properties): false writes an explicit off value, and clear
    /// wins over a value set in the same operation; superscript and subscript
    /// share w:vertAlign, the later winning.
    pub(crate) fn requested(&self) -> Vec<RunProp> {
        fn put(out: &mut Vec<RunProp>, name: &str, val: String, clear: bool) {
            let p = RunProp {
                name: name.into(),
                val,
                clear,
            };
            match out.iter_mut().find(|q| q.name == p.name) {
                Some(q) => *q = p,
                None => out.push(p),
            }
        }
        let mut out = Vec::new();
        for (name, v, on, off) in [
            ("b", self.bold, "1", "0"),
            ("i", self.italic, "1", "0"),
            ("u", self.underline, "single", "none"),
            ("strike", self.strike, "1", "0"),
            ("vertAlign", self.superscript, "superscript", "baseline"),
            ("vertAlign", self.subscript, "subscript", "baseline"),
        ] {
            if let Some(v) = v {
                put(&mut out, name, if v { on } else { off }.into(), false);
            }
        }
        if let Some(highlight) = &self.highlight {
            put(&mut out, "highlight", highlight.0.clone(), false);
        }
        if let Some(color) = &self.color {
            put(&mut out, "color", color.digits().to_string(), false);
        }
        if let Some(size) = self.font_size {
            let half_points = (size.float() * 2.0).round().max(1.0);
            put(
                &mut out,
                "sz",
                gostd::strconv::format_float(half_points, 'f', -1, 64),
                false,
            );
        }
        if let Some(style) = &self.style {
            put(&mut out, "rStyle", style.clone(), false);
        }
        for c in &self.clear {
            let tag = match c.as_str() {
                "style" => "rStyle",
                "bold" => "b",
                "italic" => "i",
                "underline" => "u",
                "strike" => "strike",
                "superscript" | "subscript" => "vertAlign",
                "highlight" => "highlight",
                "color" => "color",
                "font_size" => "sz",
                _ => continue,
            };
            put(&mut out, tag, String::new(), true);
        }
        out
    }
}

/// changes returns the requested properties run's direct properties do
/// not already hold (typed.rs changed_run_properties): a property is held
/// when it is absent and cleared, or present once with the requested
/// value and no other attribute or content (a themed colour is rewritten).
pub(crate) fn changes(run: Node, want: &[RunProp]) -> Vec<RunProp> {
    let props = docx_model::child_w(run, "rPr")
        .map(|rpr| rpr.elements())
        .unwrap_or_default();
    let held = |p: &RunProp| {
        let mut nodes = props
            .iter()
            .copied()
            .filter(|&c| docx_model::is_w(c, &p.name));
        let Some(n) = nodes.next() else {
            return p.clear;
        };
        if nodes.next().is_some() || p.clear {
            return false;
        }
        let v = docx_model::attr(n, "val");
        let same = match p.name.as_str() {
            "sz" => v.as_deref().is_some_and(|v| same_font_size(v, &p.val)),
            "b" | "i" | "strike" => {
                let on = matches!(v.as_deref(), None | Some("1" | "true" | "on"));
                let off = matches!(v.as_deref(), Some("0" | "false" | "off"));
                (p.val == "1" && on) || (p.val == "0" && off)
            }
            _ => v.as_deref() == Some(p.val.as_str()),
        };
        let attrs = n
            .attrs()
            .iter()
            .filter(|a| !a.name.starts_with("xmlns"))
            .count();
        same && (attrs == 0 || (attrs == 1 && v.is_some())) && n.children().is_empty()
    };
    want.iter().filter(|p| !held(p)).cloned().collect()
}

impl FormatText {
    /// Run applies character formatting to the selected text (typed.rs
    /// format_text_typed): the span is isolated, and every run in it whose
    /// direct properties change gets them, recorded as a w:rPrChange with the
    /// properties before (Reviser.Property; direct mode accepts it). A run
    /// whose properties already record a pending change keeps that record,
    /// whose snapshot holds the properties before any pending change (Word's
    /// rule; docxdriver refuses the operation).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        if let Some(style) = &self.style
            && !self.clear.iter().any(|c| c == "style")
            && !env.character_style(style)
        {
            return Err(reject(
                "not_found",
                "style",
                format!("unknown character style {}", gostd::fmt::q(style)),
            ));
        }
        let (at, occurrence) = env.text_place(
            self.at.as_ref(),
            Some(&self.select),
            self.occurrence.as_ref(),
        )?;
        let t = env.text_target_of(&at)?;
        let (cs, ce, _) = select_one(t.p, &t.id, &self.select, occurrence.as_ref())?;
        let para = docx_span::read(t.p);
        let s = para.select(docx_model::View::Current, cs, ce)?;
        ruby_guard(&para, &t.id, s, "select")?;
        let want = self.requested();
        let selected = |g: &docx_model::Segment| {
            if g.start < s.end && g.end > s.start {
                g.run
            } else {
                None
            }
        };
        // The runs whose properties change, found before anything is split.
        let touched = para
            .segs
            .iter()
            .filter_map(selected)
            .any(|run| !changes(run, &want).is_empty());
        if !touched {
            return Ok(());
        }
        let (_, para) = t.isolate_from(para, s, "select")?;
        let mut runs: Vec<Node> = Vec::new();
        for run in para.segs.iter().filter_map(selected) {
            if !runs.contains(&run) {
                runs.push(run);
            }
        }
        let h = &t.h;
        for run in runs {
            let ch = changes(run, &want);
            if ch.is_empty() {
                continue;
            }
            let rpr = match docx_model::child_w(run, "rPr") {
                Some(rpr) => rpr,
                None => h.ensure_in(run, &docx_edit::w("rPr"))?,
            };
            env.reviser()
                .property(h, rpr, &mut || write_run_props(h, rpr, &ch))?;
        }
        Ok(())
    }
}

/// writeRunProps sets each property in rpr (typed.rs write_run_properties):
/// existing elements of its name go, and a set value is placed where the
/// schema puts it. A font size is written in the form the size it
/// replaces was in, or with none in the form of the part's conformance
/// class (heldFontSize).
pub(crate) fn write_run_props(
    h: &ooxml_edit::Handle,
    rpr: Node,
    ch: &[RunProp],
) -> std::result::Result<(), gostd::Error> {
    for p in ch {
        let mut val = p.val.clone();
        let mut held = false;
        for c in rpr.elements() {
            if docx_model::is_w(c, &p.name) {
                if p.name == "sz" && !p.clear && !held {
                    val = held_font_size(c, &p.val);
                    held = true;
                }
                h.remove_node(c)?;
            }
        }
        if p.clear {
            continue;
        }
        let n = h.ensure_in(rpr, &docx_edit::w(p.name.to_string()))?;
        if p.name == "sz" && !held {
            val = held_font_size(n, &p.val);
        }
        h.set_node_attr(n, &qualified(rpr, "val"), &val)?;
    }
    Ok(())
}

/// qualified is local in the WordprocessingML namespace as n's scope
/// spells it.
pub(crate) fn qualified(n: Node, local: &str) -> String {
    match n.name().split_once(':') {
        Some((prefix, _)) => format!("{prefix}:{local}"),
        None => local.into(),
    }
}

/// sameFontSize reports whether held, a w:sz's w:val (half points or a
/// universal measure, read in twips: model.HpsMeasure), is the size
/// want, a count of half points.
pub(crate) fn same_font_size(held: &str, want: &str) -> bool {
    let (Some(h), Some(w)) = (docx_model::hps_measure(held), docx_model::parse_i64(want)) else {
        return false;
    };
    (0..=i64::MAX / docx_model::TWIPS_PER_HALF_POINT).contains(&w)
        && h == w * docx_model::TWIPS_PER_HALF_POINT
}

/// heldFontSize is the w:val to write for a font size of want half points
/// (a count) on w:sz element c, or on the one it replaces: want in the
/// form c's value is in, or with none the form of the part's conformance
/// class (model.FormatHalfPoints).
pub(crate) fn held_font_size(c: Node, want: &str) -> String {
    let Some(w) = docx_model::parse_i64(want) else {
        return want.into();
    };
    let cur = docx_model::attr(c, "val");
    docx_model::format_half_points(
        cur.as_deref().unwrap_or_default(),
        cur.is_some(),
        docx_model::is_strict(c),
        w,
    )
}
