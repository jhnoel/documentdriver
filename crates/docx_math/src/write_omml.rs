use crate::*;

/// writeOMML writes the model as an m:oMath (inline) or m:oMathPara
/// (display) fragment declaring xmlns:m.
pub(crate) fn write_omml(eq: &Equation) -> String {
    let mut b = String::new();
    if eq.display {
        b.push_str(&format!("<m:oMathPara xmlns:m=\"{OMMLNS}\">"));
        for l in &eq.lines {
            write_omml_arg(&mut b, "oMath", l);
        }
        b.push_str("</m:oMathPara>");
        return b;
    }
    b.push_str(&format!("<m:oMath xmlns:m=\"{OMMLNS}\">"));
    for l in &eq.lines {
        write_omml_list(&mut b, l);
    }
    b.push_str("</m:oMath>");
    b
}

/// runProps are what an m:rPr says besides the style.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunProps {
    pub(crate) brk: bool,
    pub(crate) aln_at: i64,
    pub(crate) aln: bool,
}

/// flush writes the marks pending in pr on an empty run, if there are any.
fn flush(b: &mut String, pr: &mut RunProps) {
    if *pr != RunProps::default() {
        write_omml_run(b, &Run::default(), std::mem::take(pr));
    }
}

/// writeOMMLList writes list l as OMML to b, carrying line-break and alignment marks on runs.
pub(crate) fn write_omml_list(b: &mut String, l: &List) {
    let mut pending = RunProps::default();
    let mut i = 0;
    while let Some(n) = l.get(i) {
        i += 1;
        match n {
            Node::LineBreak(n) => {
                flush(b, &mut pending);
                (pending.brk, pending.aln_at) = (true, n.aln_at);
            }
            Node::AlignPoint => {
                if pending.aln {
                    flush(b, &mut pending);
                }
                pending.aln = true;
            }
            Node::Run(n) if all_default(n) => {
                // Runs whose characters all have their default style go into
                // one m:r without m:sty.
                let mut r = Run {
                    sty: "",
                    ..n.clone()
                };
                while let Some(Node::Run(next)) = l.get(i) {
                    if !all_default(next)
                        || next.scr != n.scr
                        || next.plain != n.plain
                        || next.lit != n.lit
                    {
                        break;
                    }
                    r.text.push_str(&next.text);
                    i += 1;
                }
                write_omml_run(b, &r, std::mem::take(&mut pending));
            }
            Node::Run(n) => write_omml_run(b, n, std::mem::take(&mut pending)),
            n => {
                flush(b, &mut pending);
                write_omml_node(b, n);
            }
        }
    }
    flush(b, &mut pending);
}

/// allDefault reports whether every character of a math run has its
/// default style, so the run needs no m:sty.
pub(crate) fn all_default(r: &Run) -> bool {
    r.plain || r.text.chars().all(|c| default_sty(c) == r.sty)
}

/// writeOMMLRun writes an m:r; r.sty "" writes no m:sty.
pub(crate) fn write_omml_run(b: &mut String, r: &Run, pr: RunProps) {
    let mut rp = String::new();
    if r.lit {
        rp.push_str("<m:lit/>");
    }
    if r.plain {
        rp.push_str("<m:nor/>");
    } else {
        if !r.scr.is_empty() {
            rp.push_str(&format!("<m:scr m:val=\"{}\"/>", r.scr));
        }
        if !r.sty.is_empty() {
            rp.push_str(&format!("<m:sty m:val=\"{}\"/>", r.sty));
        }
    }
    if pr.brk {
        if pr.aln_at > 0 {
            rp.push_str(&format!("<m:brk m:alnAt=\"{}\"/>", pr.aln_at));
        } else {
            rp.push_str("<m:brk/>");
        }
    }
    if pr.aln {
        rp.push_str("<m:aln/>");
    }
    b.push_str("<m:r>");
    push_props(b, "rPr", &rp);
    b.push_str(if needs_preserve(&r.text) {
        "<m:t xml:space=\"preserve\">"
    } else {
        "<m:t>"
    });
    b.push_str(&escape_mt(&r.text));
    b.push_str("</m:t></m:r>");
}

/// push_props writes the property bag m:name holding props, or nothing when props is empty.
fn push_props(b: &mut String, name: &str, props: &str) {
    if !props.is_empty() {
        b.push_str(&format!("<m:{name}>{props}</m:{name}>"));
    }
}

/// needsPreserve reports whether text t needs xml:space preserve for its whitespace.
pub(crate) fn needs_preserve(t: &str) -> bool {
    t.contains(['\t', '\n', '\r']) || t.starts_with(' ') || t.ends_with(' ') || t.contains("  ")
}

/// escapeMT escapes m:t text; a carriage return becomes a reference, as an
/// XML parser would turn a literal one into a line feed.
pub(crate) fn escape_mt(t: &str) -> String {
    escape_text(t).replace('\r', "&#13;")
}

/// open writes the start tag of m:name.
fn open(b: &mut String, name: &str) {
    b.push_str("<m:");
    b.push_str(name);
    b.push('>');
}

/// close writes the end tag of m:name.
fn close(b: &mut String, name: &str) {
    b.push_str("</m:");
    b.push_str(name);
    b.push('>');
}

/// writeOMMLArg writes list l as an m:name argument element to b.
pub(crate) fn write_omml_arg(b: &mut String, name: &str, l: &List) {
    open(b, name);
    write_omml_list(b, l);
    close(b, name);
}

/// val returns the m:name property element with value v, attribute-escaped.
pub(crate) fn val(name: &str, v: &str) -> String {
    format!("<m:{name} m:val=\"{}\"/>", escape_attr(v))
}

/// onIf returns an m:name element when on is true, otherwise the empty string.
pub(crate) fn on_if(name: &str, on: bool) -> String {
    if on {
        format!("<m:{name}/>")
    } else {
        String::new()
    }
}

/// node_props returns the element name of node n (not a run or a mark), the
/// name of its property bag and the properties to write in it.
fn node_props(n: &Node) -> (&'static str, &'static str, String) {
    match n {
        Node::Run(_) | Node::LineBreak(_) | Node::AlignPoint => ("", "", String::new()),
        Node::Frac(n) => (
            "f",
            "fPr",
            if n.kind != FRAC_BAR {
                val("type", n.kind)
            } else {
                String::new()
            },
        ),
        Node::Script(n) => (
            match (n.has_sub, n.has_sup) {
                (_, false) => "sSub",
                (false, true) => "sSup",
                (true, true) => "sSubSup",
            },
            "",
            String::new(),
        ),
        Node::Prescript(_) => ("sPre", "", String::new()),
        Node::Nary(n) => {
            let mut pr = val("chr", &n.chr);
            if !n.lim_loc.is_empty() {
                pr += &val("limLoc", n.lim_loc);
            }
            if !n.has_sub {
                pr += &val("subHide", "1");
            }
            if !n.has_sup {
                pr += &val("supHide", "1");
            }
            ("nary", "naryPr", pr)
        }
        Node::Radical(n) => (
            "rad",
            "radPr",
            if n.has_deg {
                String::new()
            } else {
                val("degHide", "1")
            },
        ),
        Node::Delim(n) => {
            let mut pr = String::new();
            for (name, v, def) in [
                ("begChr", &n.beg, "("),
                ("sepChr", &n.sep, "|"),
                ("endChr", &n.end, ")"),
            ] {
                if v != def {
                    pr += &val(name, v);
                }
            }
            ("d", "dPr", pr)
        }
        Node::Matrix(_) => ("m", "", String::new()),
        Node::EqArr(_) => ("eqArr", "", String::new()),
        Node::Accent(n) => ("acc", "accPr", val("chr", &n.chr)),
        Node::Bar(n) => (
            "bar",
            "barPr",
            val("pos", if n.top { "top" } else { "bot" }),
        ),
        Node::Group(n) => {
            let (pos, jc) = if n.top {
                ("top", "bot")
            } else {
                ("bot", "top")
            };
            (
                "groupChr",
                "groupChrPr",
                val("chr", &n.chr) + &val("pos", pos) + &val("vertJc", jc),
            )
        }
        Node::Limit(n) => (if n.upper { "limUpp" } else { "limLow" }, "", String::new()),
        Node::Function(_) => ("func", "", String::new()),
        Node::Phantom(n) => {
            let show = if n.show {
                String::new()
            } else {
                val("show", "0")
            };
            let flags = [
                ("zeroWid", n.zero_wid),
                ("zeroAsc", n.zero_asc),
                ("zeroDesc", n.zero_desc),
                ("transp", n.transp),
            ];
            (
                "phant",
                "phantPr",
                show + &flags.map(|(name, on)| on_if(name, on)).concat(),
            )
        }
        Node::BorderBox(n) => (
            "borderBox",
            "borderBoxPr",
            n.flags().map(|(name, on)| on_if(name, on)).collect(),
        ),
        Node::Box(n) => (
            "box",
            "boxPr",
            on_if("opEmu", n.op_emu) + &on_if("noBreak", n.no_break) + &on_if("diff", n.diff),
        ),
    }
}

/// writeOMMLNode writes node n as its OMML element to b.
pub(crate) fn write_omml_node(b: &mut String, n: &Node) {
    let (name, bag, props) = node_props(n);
    if name.is_empty() {
        return;
    }
    open(b, name);
    push_props(b, bag, &props);
    match n {
        Node::Run(_) | Node::LineBreak(_) | Node::AlignPoint => {}
        Node::Frac(n) => {
            write_omml_arg(b, "num", &n.num);
            write_omml_arg(b, "den", &n.den);
        }
        Node::Script(n) => {
            write_omml_arg(b, "e", &n.base);
            if n.has_sub {
                write_omml_arg(b, "sub", &n.sub);
            }
            if n.has_sup {
                write_omml_arg(b, "sup", &n.sup);
            }
        }
        Node::Prescript(Prescript { sub, sup, base })
        | Node::Nary(Nary {
            sub,
            sup,
            body: base,
            ..
        }) => {
            write_omml_arg(b, "sub", sub);
            write_omml_arg(b, "sup", sup);
            write_omml_arg(b, "e", base);
        }
        Node::Radical(n) => {
            write_omml_arg(b, "deg", &n.deg);
            write_omml_arg(b, "e", &n.body);
        }
        Node::Delim(Delim { entries, .. }) | Node::EqArr(EqArr { rows: entries }) => {
            for e in entries {
                write_omml_arg(b, "e", e);
            }
        }
        Node::Matrix(n) => {
            for r in &n.rows {
                open(b, "mr");
                for c in r {
                    write_omml_arg(b, "e", c);
                }
                close(b, "mr");
            }
        }
        Node::Limit(n) => {
            write_omml_arg(b, "e", &n.base);
            write_omml_arg(b, "lim", &n.lim);
        }
        Node::Function(n) => {
            write_omml_arg(b, "fName", &n.name);
            write_omml_arg(b, "e", &n.arg);
        }
        Node::Accent(Accent { base, .. })
        | Node::Bar(Bar { base, .. })
        | Node::Group(Group { base, .. })
        | Node::Phantom(Phantom { base, .. })
        | Node::BorderBox(BorderBox { base, .. })
        | Node::Box(MathBox { base, .. }) => write_omml_arg(b, "e", base),
    }
    close(b, name);
}
