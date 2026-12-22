use crate::*;
use ooxml_tree::Node as XmlNode;
use std::collections::BTreeMap;

/// Loss reports OMML that the LaTeX grammar does not carry: content (it
/// changes what the equation shows or means) or formatting (character
/// formatting and layout hints, which LaTeX does not hold).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Loss {
    /// Kind is LossContent or LossFormatting.
    pub kind: String,
    /// What names the element or property, such as "m:rPr/m:lit".
    pub what: String,
    /// Count is how many times it occurs in the equation.
    pub count: i64,
}

/// LossContent is OMML that changes what the equation shows or means.
pub const LOSS_CONTENT: &str = "content";

/// LossFormatting is character formatting or a layout hint.
pub const LOSS_FORMATTING: &str = "formatting";

/// reader reads OMML into the model, counting what it drops.
#[derive(Clone, Debug, Default)]
pub(crate) struct Reader {
    pub(crate) losses: BTreeMap<(&'static str, String), i64>,
}

/// qname names an element for a loss report: m: or w: and its local name.
pub(crate) fn qname(n: XmlNode) -> String {
    if in_math(n) {
        format!("m:{}", elem_name(n))
    } else if in_word(n) {
        format!("w:{}", elem_name(n))
    } else {
        n.name().to_string()
    }
}

impl Reader {
    /// lose records one occurrence of a loss of the given kind and what.
    pub(crate) fn lose(&mut self, kind: &'static str, what: impl Into<String>) {
        *self.losses.entry((kind, what.into())).or_insert(0) += 1;
    }

    /// report returns the recorded losses sorted by kind and what.
    pub(crate) fn report(self) -> Vec<Loss> {
        self.losses
            .into_iter()
            .map(|((kind, what), count)| Loss {
                kind: kind.to_string(),
                what,
                count,
            })
            .collect()
    }

    /// readEquation reads an m:oMath or m:oMathPara.
    pub(crate) fn read_equation(&mut self, n: Option<XmlNode>) -> Equation {
        let Some(para) = n.filter(|n| is_elem(*n, "oMathPara")) else {
            return Equation {
                display: false,
                lines: vec![self.read_line(n)],
            };
        };
        let mut eq = Equation {
            display: true,
            lines: Vec::new(),
        };
        for c in para.elements_seq() {
            if is_elem(c, "oMath") {
                eq.lines.push(self.read_line(Some(c)));
            } else if is_elem(c, "oMathParaPr") {
                self.props(Some(c), &[]);
            } else {
                self.lose(LOSS_CONTENT, qname(c));
            }
        }
        if eq.lines.is_empty() {
            eq.lines.push(List::new());
        }
        eq
    }

    /// readLine reads one m:oMath: the only list that may hold line breaks
    /// and alignment points.
    pub(crate) fn read_line(&mut self, n: Option<XmlNode>) -> List {
        self.read_list(n, 0, true)
    }

    /// props reads a property bag, reporting every property not in known as
    /// formatting (m:ctrlPr and its w:rPr included).
    pub(crate) fn props(&mut self, bag: Option<XmlNode>, known: &[&str]) {
        let Some(bag) = bag else { return };
        for c in bag.elements_seq() {
            if known.contains(&elem_name(c)) && in_math(c) {
                continue;
            }
            self.lose(LOSS_FORMATTING, format!("{}/{}", qname(bag), qname(c)));
        }
    }

    /// bag returns the property bag of n named local, its properties not in known reported.
    fn bag(&mut self, n: XmlNode, local: &str, known: &[&str]) -> Option<XmlNode> {
        let bag = child_elem(Some(n), local);
        self.props(bag, known);
        bag
    }

    /// readList reads the element children of n as a math list.
    pub(crate) fn read_list(&mut self, n: Option<XmlNode>, depth: i64, top: bool) -> List {
        let mut l = List::new();
        let Some(n) = n.filter(|_| depth <= ooxml_tree::MAX_DEPTH) else {
            return l;
        };
        for c in n.elements_seq() {
            self.read_element(&mut l, c, depth + 1, top);
        }
        l
    }

    /// arg reads the first child named local of n as a list.
    pub(crate) fn arg(&mut self, n: XmlNode, local: &str, depth: i64) -> List {
        self.read_list(child_elem(Some(n), local), depth, false)
    }

    /// entries reads every m:e child of n as a list.
    fn entries(&mut self, n: XmlNode, depth: i64) -> Vec<List> {
        n.children_seq()
            .filter(|e| is_elem(*e, "e"))
            .map(|e| self.read_list(Some(e), depth, false))
            .collect()
    }

    /// readElement reads OMML element n onto the end of list l, reporting losses.
    pub(crate) fn read_element(&mut self, l: &mut List, n: XmlNode, depth: i64, top: bool) {
        let name = elem_name(n);
        if !in_math(n) {
            self.lose(LOSS_CONTENT, qname(n));
            if in_word(n) && (name == "ins" || name == "moveTo") {
                // Tracked insertions inside an equation: the content counts,
                // the revision mark does not survive.
                for c in n.elements_seq() {
                    self.read_element(l, c, depth + 1, top);
                }
            }
            return;
        }
        if name.ends_with("Pr") {
            return;
        }
        let node = match name {
            "r" => return self.read_run(l, n, top),
            "oMath" => {
                // An equation inside an equation: its content, in place.
                self.lose(LOSS_CONTENT, "m:oMath inside an equation");
                let inner = self.read_list(Some(n), depth, false);
                return append_all(l, inner);
            }
            "f" => self.read_frac(n, depth),
            "sSub" | "sSup" | "sSubSup" => {
                self.bag(n, &format!("{name}Pr"), &[]);
                let (has_sub, has_sup) = (name != "sSup", name != "sSub");
                Node::Script(Script {
                    base: self.arg(n, "e", depth),
                    sub: if has_sub {
                        self.arg(n, "sub", depth)
                    } else {
                        List::new()
                    },
                    sup: if has_sup {
                        self.arg(n, "sup", depth)
                    } else {
                        List::new()
                    },
                    has_sub,
                    has_sup,
                })
            }
            "sPre" => {
                self.bag(n, "sPrePr", &[]);
                Node::Prescript(Prescript {
                    sub: self.arg(n, "sub", depth),
                    sup: self.arg(n, "sup", depth),
                    base: self.arg(n, "e", depth),
                })
            }
            "nary" => self.read_nary(n, depth),
            "rad" => self.read_radical(n, depth),
            "d" => self.read_delim(n, depth),
            "m" => self.read_matrix(n, depth),
            "eqArr" => self.read_eq_arr(n, depth),
            "acc" => {
                let bag = self.bag(n, "accPr", &["chr"]);
                Node::Accent(Accent {
                    chr: char_prop(bag, "chr", "\u{302}"),
                    base: self.arg(n, "e", depth),
                })
            }
            "bar" => {
                let bag = self.bag(n, "barPr", &["pos"]);
                Node::Bar(Bar {
                    top: is_top(bag),
                    base: self.arg(n, "e", depth),
                })
            }
            "groupChr" => {
                let bag = self.bag(n, "groupChrPr", &["chr", "pos", "vertJc"]);
                let top = is_top(bag);
                if attr(child_elem(bag, "vertJc"), "val").is_some_and(|jc| (jc == "top") == top) {
                    // The standard justification is the opposite of the
                    // position; this one cannot be written.
                    self.lose(LOSS_CONTENT, "m:groupChrPr/m:vertJc");
                }
                Node::Group(Group {
                    chr: char_prop(bag, "chr", "\u{23df}"),
                    top,
                    base: self.arg(n, "e", depth),
                })
            }
            "limLow" | "limUpp" => {
                self.bag(n, &format!("{name}Pr"), &[]);
                Node::Limit(Limit {
                    upper: name == "limUpp",
                    base: self.arg(n, "e", depth),
                    lim: self.arg(n, "lim", depth),
                })
            }
            "func" => {
                self.bag(n, "funcPr", &[]);
                Node::Function(Function {
                    name: self.arg(n, "fName", depth),
                    arg: self.arg(n, "e", depth),
                })
            }
            "phant" => {
                let bag = self.bag(
                    n,
                    "phantPr",
                    &["show", "zeroWid", "zeroAsc", "zeroDesc", "transp"],
                );
                let on = |local| on_off(child_elem(bag, local));
                Node::Phantom(Phantom {
                    show: child_elem(bag, "show").is_none() || on("show"),
                    zero_wid: on("zeroWid"),
                    zero_asc: on("zeroAsc"),
                    zero_desc: on("zeroDesc"),
                    transp: on("transp"),
                    base: self.arg(n, "e", depth),
                })
            }
            "borderBox" => {
                let bag = self.bag(n, "borderBoxPr", &BORDER_FLAGS);
                let base = self.arg(n, "e", depth);
                Node::BorderBox(BorderBox::from_flags(
                    |i| on_off(child_elem(bag, BORDER_FLAGS[i])),
                    base,
                ))
            }
            "box" => {
                let bag = self.bag(n, "boxPr", &["opEmu", "noBreak", "diff"]);
                let on = |local| on_off(child_elem(bag, local));
                Node::Box(MathBox {
                    op_emu: on("opEmu"),
                    no_break: on("noBreak"),
                    diff: on("diff"),
                    base: self.arg(n, "e", depth),
                })
            }
            _ => return self.lose(LOSS_CONTENT, qname(n)),
        };
        l.push(node);
    }

    /// read_frac reads an m:f element.
    fn read_frac(&mut self, n: XmlNode, depth: i64) -> Node {
        let bag = self.bag(n, "fPr", &["type"]);
        let kind = match attr(child_elem(bag, "type"), "val").as_deref() {
            Some(FRAC_NO_BAR) => FRAC_NO_BAR,
            Some(FRAC_LIN) => FRAC_LIN,
            Some(FRAC_SKW) => FRAC_SKW,
            _ => FRAC_BAR,
        };
        Node::Frac(Frac {
            kind,
            num: self.arg(n, "num", depth),
            den: self.arg(n, "den", depth),
        })
    }

    /// read_radical reads an m:rad element, reporting a hidden degree as a loss.
    fn read_radical(&mut self, n: XmlNode, depth: i64) -> Node {
        let bag = self.bag(n, "radPr", &["degHide"]);
        let mut r = Radical {
            body: self.arg(n, "e", depth),
            ..Radical::default()
        };
        let deg = self.arg(n, "deg", depth);
        if !deg.is_empty() {
            if on_off(child_elem(bag, "degHide")) {
                self.lose(LOSS_CONTENT, "m:rad/m:deg hidden by m:degHide");
            } else {
                (r.deg, r.has_deg) = (deg, true);
            }
        }
        Node::Radical(r)
    }

    /// read_delim reads an m:d element.
    fn read_delim(&mut self, n: XmlNode, depth: i64) -> Node {
        let bag = self.bag(n, "dPr", &["begChr", "endChr", "sepChr"]);
        let mut d = Delim {
            beg: self.delimiter(bag, "begChr", "("),
            end: self.delimiter(bag, "endChr", ")"),
            sep: "|".into(),
            entries: self.entries(n, depth),
        };
        if d.entries.is_empty() {
            d.entries.push(List::new());
        }
        if d.entries.len() > 1 {
            d.sep = self.delimiter(bag, "sepChr", "|");
        } else if char_prop(bag, "sepChr", "|") != "|" {
            // One entry shows no separator.
            self.lose(LOSS_FORMATTING, "m:dPr/m:sepChr");
        }
        Node::Delim(d)
    }

    /// read_matrix reads an m:m element.
    fn read_matrix(&mut self, n: XmlNode, depth: i64) -> Node {
        self.bag(n, "mPr", &[]);
        let mut m = Matrix::default();
        for r in n.children_seq().filter(|r| is_elem(*r, "mr")) {
            let mut row = self.entries(r, depth);
            if row.is_empty() {
                row.push(List::new());
            }
            m.rows.push(row);
        }
        if m.rows.is_empty() {
            m.rows.push(vec![List::new()]);
        }
        Node::Matrix(m)
    }

    /// read_eq_arr reads an m:eqArr element.
    fn read_eq_arr(&mut self, n: XmlNode, depth: i64) -> Node {
        self.bag(n, "eqArrPr", &[]);
        let mut a = EqArr::default();
        for row in self.entries(n, depth) {
            let (row, dropped) = align_row(row);
            if dropped {
                self.lose(LOSS_FORMATTING, "style of an alignment & in m:eqArr");
            }
            a.rows.push(row);
        }
        if a.rows.is_empty() {
            a.rows.push(List::new());
        }
        Node::EqArr(a)
    }

    /// delimiter returns the delimiter character property local in bag as
    /// charProp does. The schema allows one character (ST_Char); of a longer
    /// value it returns the first and reports the rest as lost content.
    pub(crate) fn delimiter(&mut self, bag: Option<XmlNode>, local: &str, def: &str) -> String {
        let mut s = char_prop(bag, local, def);
        let size = s.chars().next().map_or(0, char::len_utf8);
        if size < s.len() {
            self.lose(
                LOSS_CONTENT,
                format!("m:dPr/m:{local} after its first character"),
            );
        }
        s.truncate(size);
        s
    }

    /// readNary reads an m:nary element and returns its nary, reporting hidden limits as losses.
    pub(crate) fn read_nary(&mut self, n: XmlNode, depth: i64) -> Node {
        let bag = self.bag(n, "naryPr", &["chr", "limLoc", "subHide", "supHide"]);
        let mut x = Nary {
            chr: char_prop(bag, "chr", "\u{222b}"),
            body: self.arg(n, "e", depth),
            ..Nary::default()
        };
        x.lim_loc = match attr(child_elem(bag, "limLoc"), "val").as_deref() {
            Some("undOvr") => "undOvr",
            Some("subSup") => "subSup",
            _ => "",
        };
        let (sub, sup) = (self.arg(n, "sub", depth), self.arg(n, "sup", depth));
        if !sub.is_empty() {
            if on_off(child_elem(bag, "subHide")) {
                self.lose(LOSS_CONTENT, "m:nary/m:sub hidden by m:subHide");
            } else {
                (x.sub, x.has_sub) = (sub, true);
            }
        }
        if !sup.is_empty() {
            if on_off(child_elem(bag, "supHide")) {
                self.lose(LOSS_CONTENT, "m:nary/m:sup hidden by m:supHide");
            } else {
                (x.sup, x.has_sup) = (sup, true);
            }
        }
        Node::Nary(x)
    }

    /// readRun reads an m:r: its style, breaks and alignment, and its text
    /// (m:t, w:t, and w:br, w:tab, w:cr and w:noBreakHyphen inside it).
    pub(crate) fn read_run(&mut self, l: &mut List, n: XmlNode, top: bool) {
        let (mut sty, mut scr, mut plain, mut lit) = ("", String::new(), false, false);
        if let Some(r_pr) = n.elements_seq().find(|c| is_elem(*c, "rPr") && in_math(*c)) {
            for c in r_pr.elements_seq() {
                match elem_name(c) {
                    "sty" => match attr(Some(c), "val").as_deref() {
                        Some("p") => sty = "p",
                        Some("b") => sty = "b",
                        Some("i") => sty = "i",
                        Some("bi") => sty = "bi",
                        _ => {}
                    },
                    "scr" => {
                        if let Some(v) = attr(Some(c), "val").filter(|v| v != "roman") {
                            scr = v.into_owned();
                        }
                    }
                    "nor" => plain = on_off(Some(c)),
                    "brk" => {
                        let aln_at = attr(Some(c), "alnAt")
                            .and_then(|v| gostd::strconv::atoi(&v).ok())
                            .filter(|k| (1..256).contains(k))
                            .unwrap_or(0);
                        self.mark(l, Node::LineBreak(LineBreak { aln_at }), top);
                    }
                    "aln" => {
                        if on_off(Some(c)) {
                            self.mark(l, Node::AlignPoint, top);
                        }
                    }
                    "lit" => lit = on_off(Some(c)),
                    _ => self.lose(LOSS_FORMATTING, format!("m:rPr/{}", qname(c))),
                }
            }
        }
        for c in n.elements_seq() {
            match elem_name(c) {
                "rPr" => {
                    if !in_math(c) {
                        self.lose(LOSS_FORMATTING, qname(c));
                    }
                }
                "t" => append_styled(l, &text_content(c), sty, &scr, plain, lit),
                "delText" if in_math(c) => {
                    self.lose(LOSS_CONTENT, "m:delText");
                    append_styled(l, &text_content(c), sty, &scr, plain, lit);
                }
                "br" | "cr" if in_word(c) => {
                    self.mark(l, Node::LineBreak(LineBreak::default()), top)
                }
                "tab" if in_word(c) => append_styled(l, "\t", sty, &scr, plain, lit),
                "noBreakHyphen" if in_word(c) => {
                    append_styled(l, "\u{2011}", sty, &scr, plain, lit)
                }
                _ => self.lose(LOSS_CONTENT, format!("m:r/{}", qname(c))),
            }
        }
    }

    /// mark adds a line break or alignment point, which only an m:oMath's own
    /// list can hold.
    pub(crate) fn mark(&mut self, l: &mut List, n: Node, top: bool) {
        if top {
            l.push(n);
        } else {
            self.lose(LOSS_CONTENT, "line break or alignment inside a structure");
        }
    }
}

/// charProp returns the m:val of the character property local in bag,
/// def when the property or its value is absent.
pub(crate) fn char_prop(bag: Option<XmlNode>, local: &str, def: &str) -> String {
    attr(child_elem(bag, local), "val").map_or_else(|| def.to_string(), |v| v.into_owned())
}

/// is_top reports whether the m:pos of property bag is top.
fn is_top(bag: Option<XmlNode>) -> bool {
    attr(child_elem(bag, "pos"), "val").is_some_and(|v| v == "top")
}

// The Strict Office Math and WordprocessingML namespaces.
pub(crate) const STRICT_OMMLNS: &str = "http://purl.oclc.org/ooxml/officeDocument/math";
pub(crate) const STRICT_WORD_NS: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";

/// inMath reports whether n is in the Office Math namespace, transitional or Strict.
pub(crate) fn in_math(n: XmlNode) -> bool {
    matches!(n.space(), OMMLNS | STRICT_OMMLNS)
}

/// inWord reports whether n is in the WordprocessingML namespace, transitional or Strict.
pub(crate) fn in_word(n: XmlNode) -> bool {
    matches!(n.space(), WORD_NS | STRICT_WORD_NS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(xml: &str) -> (String, Vec<(String, String, i64)>) {
        let root = ooxml_tree::parse(xml.as_bytes())
            .expect("well-formed XML")
            .root();
        let (latex, _, losses) = omml_to_la_te_x(root);
        (
            latex,
            losses
                .into_iter()
                .map(|l| (l.kind, l.what, l.count))
                .collect(),
        )
    }

    #[test]
    fn omml_to_latex() {
        for (body, want) in [
            (
                r#"<m:r><m:t>a=b</m:t><w:br/><m:t>c=d</m:t></m:r>"#,
                r"\begin{split}a=b \\ c=d\end{split}",
            ),
            (
                r#"<m:r><m:t>a</m:t></m:r><m:r><m:rPr><m:brk m:alnAt="1"/></m:rPr><m:t>=b</m:t></m:r>"#,
                r"\begin{split}a \\\docxalnat{1} =b\end{split}",
            ),
            (
                r#"<m:eqArr><m:e><m:r><m:t>a&amp;=b</m:t></m:r></m:e><m:e><m:r><m:t>c&amp;=d</m:t></m:r></m:e></m:eqArr>"#,
                r"\begin{aligned}a&=b \\ c&=d\end{aligned}",
            ),
            (
                "<m:r><m:t xml:space=\"preserve\">a\tb\nc&#13;d  e</m:t></m:r>",
                r"a\unicode{x9}b\unicode{xA}c\unicode{xD}d\ \ e",
            ),
            (
                r#"<m:groupChr><m:groupChrPr><m:pos m:val="top"/></m:groupChrPr><m:e><m:r><m:t>x</m:t></m:r></m:e></m:groupChr>"#,
                "\\docxovergroup{\u{23df}}{x}",
            ),
            (
                r#"<m:bar><m:e><m:r><m:t>x</m:t></m:r></m:e></m:bar>"#,
                r"\underline{x}",
            ),
            (
                r#"<m:d><m:dPr><m:begChr m:val=""/></m:dPr><m:e><m:r><m:t>x</m:t></m:r></m:e><m:e><m:r><m:t>y</m:t></m:r></m:e></m:d>"#,
                r"\left.x\middle|y\right)",
            ),
        ] {
            let xml =
                format!(r#"<m:oMath xmlns:m="{OMMLNS}" xmlns:w="{WORD_NS}">{body}</m:oMath>"#);
            assert_eq!(convert(&xml), (want.to_string(), vec![]), "{body}");
        }
    }

    /// Delimiters \left cannot take as they stand, and the losses of long ones.
    #[test]
    fn delimiters() {
        const X: &str = "<m:e><m:r><m:t>x</m:t></m:r></m:e>";
        const Y: &str = "<m:e><m:r><m:t>y</m:t></m:r></m:e>";
        let after = |p: &str| {
            (
                LOSS_CONTENT.to_string(),
                format!("m:dPr/m:{p} after its first character"),
                1,
            )
        };
        for (props, two, want, losses) in [
            (
                r#"<m:begChr m:val=" "/><m:endChr m:val=" "/>"#,
                false,
                r"\left\unicode{x20}x\right\unicode{x20}",
                vec![],
            ),
            (
                r#"<m:begChr m:val="."/>"#,
                false,
                r"\left\unicode{x2E}x\right)",
                vec![],
            ),
            (r#"<m:begChr m:val=""/>"#, false, r"\left.x\right)", vec![]),
            (
                r#"<m:sepChr m:val="&#xA0;"/>"#,
                true,
                r"\left(x\middle\unicode{xA0}y\right)",
                vec![],
            ),
            (
                r#"<m:endChr m:val=")NN"/>"#,
                false,
                r"\left(x\right)",
                vec![after("endChr")],
            ),
            (
                r#"<m:begChr m:val="⟨⟨"/><m:sepChr m:val=";;"/>"#,
                true,
                r"\left\langle x\middle;y\right)",
                vec![after("begChr"), after("sepChr")],
            ),
            (
                r#"<m:sepChr m:val=";;"/>"#,
                false,
                r"\left(x\right)",
                vec![(LOSS_FORMATTING.to_string(), "m:dPr/m:sepChr".to_string(), 1)],
            ),
        ] {
            let xml = format!(
                r#"<m:oMath xmlns:m="{OMMLNS}"><m:d><m:dPr>{props}</m:dPr>{X}{}</m:d></m:oMath>"#,
                if two { Y } else { "" }
            );
            assert_eq!(convert(&xml), (want.to_string(), losses), "{props}");
        }
    }

    /// OMML to LaTeX to OMML keeps every golden equation, and the LaTeX is canonical.
    #[test]
    fn round_trip_goldens() {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../internal/docx/math/testdata/omml"
        );
        let mut total = 0;
        for f in std::fs::read_dir(dir).unwrap() {
            let doc = ooxml_tree::parse(&std::fs::read(f.unwrap().path()).unwrap()).unwrap();
            doc.node().walk(&mut |n| {
                if !is_elem(n, "oMath") && !is_elem(n, "oMathPara") {
                    return true;
                }
                total += 1;
                let want = Reader::default().read_equation(Some(n));
                let latex = write_equation(&want);
                let parsed = parse_equation(&latex, want.display).unwrap();
                assert_eq!(parsed, want, "{latex}");
                assert_eq!(write_equation(&parsed), latex);
                let back = ooxml_tree::parse(write_omml(&parsed).as_bytes()).unwrap();
                let mut rd = Reader::default();
                assert_eq!(rd.read_equation(back.root()), want, "{latex}");
                assert_eq!(rd.report(), vec![], "{latex}");
                false
            });
        }
        assert!(total > 0);
    }
}
