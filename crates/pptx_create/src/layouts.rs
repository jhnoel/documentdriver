use crate::*;

/// Layout is one slide layout of the template. Its address in slide.add is
/// slideLayoutN, N its place in LAYOUTS from 1.
pub struct Layout {
    /// name is the name PowerPoint shows; type_ its p:sldLayout type.
    pub name: &'static str,
    pub(crate) type_: &'static str,
    /// holds says what the placeholders of a slide made from the layout
    /// are for, in order: s2, s3, ...
    pub holds: &'static [&'static str],
    /// plain layouts leave out what the master draws on a slide.
    plain: bool,
    /// shaded slides have the theme's light grey background.
    shaded: bool,
    shapes: fn(&Page) -> Vec<String>,
}

/// LAYOUTS are the layouts of a new deck, in order.
pub static LAYOUTS: [Layout; 9] = [
    Layout {
        name: "Title Slide",
        type_: "title",
        holds: &["title", "subtitle"],
        plain: true,
        shaded: false,
        shapes: title_slide,
    },
    Layout {
        name: "Title and Content",
        type_: "obj",
        holds: &["title", "bullets"],
        plain: false,
        shaded: false,
        shapes: title_and_content,
    },
    Layout {
        name: "Section Header",
        type_: "secHead",
        holds: &["title", "text"],
        plain: true,
        shaded: true,
        shapes: section_header,
    },
    Layout {
        name: "Two Content",
        type_: "twoObj",
        holds: &["title", "left bullets", "right bullets"],
        plain: false,
        shaded: false,
        shapes: two_content,
    },
    Layout {
        name: "Comparison",
        type_: "twoTxTwoObj",
        holds: &[
            "title",
            "left heading",
            "left bullets",
            "right heading",
            "right bullets",
        ],
        plain: false,
        shaded: false,
        shapes: comparison,
    },
    Layout {
        name: "Title Only",
        type_: "titleOnly",
        holds: &["title"],
        plain: false,
        shaded: false,
        shapes: title_only,
    },
    Layout {
        name: "Blank",
        type_: "blank",
        holds: &[],
        plain: true,
        shaded: false,
        shapes: blank,
    },
    Layout {
        name: "Content with Caption",
        type_: "objTx",
        holds: &["title", "bullets", "caption"],
        plain: false,
        shaded: false,
        shapes: content_with_caption,
    },
    Layout {
        name: "Picture with Caption",
        type_: "picTx",
        holds: &["title", "picture", "caption"],
        plain: true,
        shaded: false,
        shapes: picture_with_caption,
    },
];

/// Page is the slide the shapes of a layout are placed on, in points.
pub(crate) struct Page {
    /// w is the slide's width, m its left and right margin.
    pub(crate) w: i64,
    pub(crate) m: i64,
}

/// Rect is a box in points: left, top, width, height.
pub(crate) type Rect = [i64; 4];

impl Page {
    /// new returns the page of a slide size.
    pub(crate) fn new(size: Size) -> Page {
        Page {
            w: size.width(),
            m: 48,
        }
    }

    /// title is the box of the title; TOP and BOTTOM bound what is below.
    pub(crate) fn title(&self) -> Rect {
        [self.m, 28, self.inner(), 70]
    }

    /// body is the box of the content below the title.
    pub(crate) fn body(&self) -> Rect {
        [self.m, TOP, self.inner(), BOTTOM - TOP]
    }

    /// inner is the width between the margins.
    fn inner(&self) -> i64 {
        self.w - 2 * self.m
    }

    /// columns returns the left edges and the width of two columns.
    fn columns(&self) -> (i64, i64, i64) {
        const GAP: i64 = 32;
        let w = (self.inner() - GAP) / 2;
        (self.m, self.m + w + GAP, w)
    }

    /// footers returns the date, footer and slide number placeholders in
    /// their boxes at the foot of the slide, from left to right.
    fn footers(&self) -> Vec<String> {
        self.footers_in(self.footer_boxes())
    }

    /// footer_boxes are the boxes of the date, the footer and the number.
    pub(crate) fn footer_boxes(&self) -> [Rect; 3] {
        let side = self.inner() / 5;
        [
            [self.m, FOOT, side, 20],
            [self.m + side + 16, FOOT, self.inner() - 2 * side - 32, 20],
            [self.w - self.m - side, FOOT, side, 20],
        ]
    }

    /// footers_in returns the three placeholders in the boxes given.
    fn footers_in(&self, boxes: [Rect; 3]) -> Vec<String> {
        let own = boxes != self.footer_boxes();
        let at = |i: usize| own.then_some(boxes[i]);
        vec![
            sp(
                &Ph::new("dt", 10, "Date Placeholder", at(0)).size("half"),
                "",
            ),
            sp(
                &Ph::new("ftr", 11, "Footer Placeholder", at(1)).size("quarter"),
                "",
            ),
            sp(
                &Ph::new("sldNum", 12, "Slide Number Placeholder", at(2)).size("quarter"),
                NUMBER_FIELD,
            ),
        ]
    }
}

/// TOP is where content starts below the title, BOTTOM where it ends,
/// FOOT the top of the footers.
const TOP: i64 = 114;
const BOTTOM: i64 = 482;
const FOOT: i64 = 498;

/// NUMBER_FIELD is the text of a slide number placeholder.
pub(crate) const NUMBER_FIELD: &str = r#"<a:p><a:fld id="{5D3A6F0E-8A41-4C7B-9C55-2B1E0F6D7A90}" type="slidenum"><a:rPr lang="en-US"/><a:t>‹#›</a:t></a:fld><a:endParaRPr lang="en-US"/></a:p>"#;

/// Ph is a placeholder of the master or of a layout.
pub(crate) struct Ph {
    type_: &'static str,
    idx: i64,
    name: &'static str,
    /// place is its box, None when it is the master's.
    place: Option<Rect>,
    size: &'static str,
    /// body is what its a:bodyPr holds or sets, list its a:lstStyle.
    body: &'static str,
    list: String,
}

impl Ph {
    /// new returns the placeholder type_ (`` for content) with index idx
    /// (0 for none).
    pub(crate) fn new(
        type_: &'static str,
        idx: i64,
        name: &'static str,
        place: impl Into<Option<Rect>>,
    ) -> Ph {
        Ph {
            type_,
            idx,
            name,
            place: place.into(),
            size: "",
            body: "<a:bodyPr/>",
            list: String::new(),
        }
    }

    /// size sets the placeholder's size word: half or quarter.
    pub(crate) fn size(mut self, size: &'static str) -> Ph {
        self.size = size;
        self
    }

    /// body sets the placeholder's a:bodyPr element.
    pub(crate) fn body(mut self, body: &'static str) -> Ph {
        self.body = body;
        self
    }

    /// list sets the content of the placeholder's a:lstStyle.
    pub(crate) fn list(mut self, list: String) -> Ph {
        self.list = list;
        self
    }
}

/// sp returns the shape of a placeholder without its id, which tree gives
/// it. text is its paragraphs; "" is the prompt of its type.
pub(crate) fn sp(ph: &Ph, text: &str) -> String {
    let attr = |name: &str, v: &str| match v {
        "" => String::new(),
        v => format!(r#" {name}="{v}""#),
    };
    let idx = match ph.idx {
        0 => String::new(),
        i => i.to_string(),
    };
    let place = ph.place.map_or("<p:spPr/>".into(), |r| {
        format!("<p:spPr>{}</p:spPr>", xfrm(r))
    });
    let text = match (text, ph.type_) {
        ("", "dt" | "ftr") => r#"<a:p><a:endParaRPr lang="en-US"/></a:p>"#.into(),
        ("", "title" | "ctrTitle") => paragraph("Title", 0),
        ("", "subTitle") => paragraph("Subtitle", 0),
        ("", "pic") => paragraph("Picture", 0),
        ("", "") => LEVELS
            .iter()
            .zip(0..)
            .map(|(t, i)| paragraph(t, i))
            .collect(),
        ("", _) => paragraph("Text", 0),
        (text, _) => text.into(),
    };
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{ID}" name="{} {ID}"/><p:cNvSpPr><a:spLocks noGrp="1"{}/></p:cNvSpPr><p:nvPr><p:ph{}{}{}/></p:nvPr></p:nvSpPr>{place}<p:txBody>{}{}{text}</p:txBody></p:sp>"#,
        ph.name,
        if ph.type_ == "pic" {
            r#" noChangeAspect="1""#
        } else {
            ""
        },
        attr("type", ph.type_),
        attr("sz", ph.size),
        attr("idx", &idx),
        ph.body,
        if ph.list.is_empty() {
            "<a:lstStyle/>".into()
        } else {
            format!("<a:lstStyle>{}</a:lstStyle>", ph.list)
        },
    )
}

/// ID stands for the id of a shape until tree numbers it.
pub(crate) const ID: &str = "{id}";

/// LEVELS are the prompts of the five levels of content.
pub(crate) const LEVELS: [&str; 5] = [
    "Text",
    "Second level",
    "Third level",
    "Fourth level",
    "Fifth level",
];

/// paragraph returns a paragraph of prompt text at a level from 0.
fn paragraph(text: &str, level: i64) -> String {
    let ppr = match level {
        0 => String::new(),
        n => format!(r#"<a:pPr lvl="{n}"/>"#),
    };
    format!(r#"<a:p>{ppr}<a:r><a:rPr lang="en-US"/><a:t>{text}</a:t></a:r></a:p>"#)
}

/// xfrm returns the a:xfrm of a box in points.
pub(crate) fn xfrm([x, y, w, h]: Rect) -> String {
    let e = |pt: i64| pt * EMU;
    format!(
        r#"<a:xfrm><a:off x="{}" y="{}"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#,
        e(x),
        e(y),
        e(w),
        e(h)
    )
}

/// EMU is a point in English Metric Units.
pub(crate) const EMU: i64 = 12700;

/// accent returns a decorative rectangle in accent1, with the colour
/// changes given (a:lumMod and such), marked as decoration for screen
/// readers by having no name a reader would announce.
pub(crate) fn accent(place: Rect, change: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{ID}" name="Accent {ID}"/><p:cNvSpPr/><p:nvPr userDrawn="1"/></p:nvSpPr><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="accent1">{change}</a:schemeClr></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"#,
        xfrm(place)
    )
}

/// style returns the lvl1pPr of a placeholder: a size in points, bold or
/// not, and the colour given as an a:solidFill's content; no bullet.
fn style(size: i64, bold: bool, color: &str) -> String {
    format!(
        r#"<a:lvl1pPr marL="0" indent="0"><a:buNone/><a:defRPr sz="{}00" b="{}"><a:solidFill>{color}</a:solidFill></a:defRPr></a:lvl1pPr>"#,
        size,
        i64::from(bold)
    )
}

/// INK is the colour of titles, SOFT that of subtitles and footers: the
/// text colour lightened, still 6 to 1 against white.
const INK: &str = r#"<a:schemeClr val="tx2"/>"#;
pub(crate) const SOFT: &str =
    r#"<a:schemeClr val="tx1"><a:lumMod val="65000"/><a:lumOff val="35000"/></a:schemeClr>"#;

/// Body properties of placeholders: text at the bottom or the top of its
/// box, made smaller by PowerPoint when it does not fit.
const LOW: &str = r#"<a:bodyPr anchor="b"><a:normAutofit/></a:bodyPr>"#;
const HIGH: &str = r#"<a:bodyPr anchor="t"><a:normAutofit/></a:bodyPr>"#;

/// title is the title in the master's box.
fn title() -> String {
    sp(&Ph::new("title", 0, "Title", None), "")
}

/// content is a content placeholder in a box of its own.
fn content(idx: i64, place: Rect) -> String {
    sp(
        &Ph::new("", idx, "Content Placeholder", place).size("half"),
        "",
    )
}

/// title_slide is a title and subtitle beside a coloured panel.
fn title_slide(p: &Page) -> Vec<String> {
    let panel = p.w / 6;
    let w = p.w - panel - 2 * p.m;
    let mut out = vec![
        accent([p.w - panel, 0, panel, 540], ""),
        accent([p.w - panel, 396, panel, 144], r#"<a:lumMod val="75000"/>"#),
        sp(
            &Ph::new("ctrTitle", 0, "Title", [p.m, 132, w, 154])
                .body(LOW)
                .list(style(44, true, INK)),
            "",
        ),
        sp(
            &Ph::new("subTitle", 1, "Subtitle", [p.m, 298, w, 84])
                .body(HIGH)
                .list(style(24, false, SOFT)),
            "",
        ),
    ];
    let side = w / 4;
    out.extend(p.footers_in([
        [p.m, FOOT, side, 20],
        [p.m + side + 16, FOOT, w - 2 * side - 32, 20],
        [p.m + w - side, FOOT, side, 20],
    ]));
    out
}

/// title_and_content is the title above one content box.
fn title_and_content(p: &Page) -> Vec<String> {
    let mut out = vec![
        title(),
        sp(&Ph::new("", 1, "Content Placeholder", None), ""),
    ];
    out.extend(p.footers());
    out
}

/// section_header opens a part of the deck: a title and a line of text
/// beside a coloured band.
fn section_header(p: &Page) -> Vec<String> {
    let left = p.m + 32;
    let w = p.w - left - p.m;
    let mut out = vec![
        accent([0, 0, 24, 540], ""),
        sp(
            &Ph::new("title", 0, "Title", [left, 150, w, 120])
                .body(LOW)
                .list(style(38, true, INK)),
            "",
        ),
        sp(
            &Ph::new("body", 1, "Text Placeholder", [left, 280, w, 90])
                .body(HIGH)
                .list(style(22, false, SOFT)),
            "",
        ),
    ];
    let side = w / 5;
    out.extend(p.footers_in([
        [left, FOOT, side, 20],
        [left + side + 16, FOOT, w - 2 * side - 32, 20],
        [p.w - p.m - side, FOOT, side, 20],
    ]));
    out
}

/// two_content is the title above two columns of content.
fn two_content(p: &Page) -> Vec<String> {
    let (left, right, w) = p.columns();
    let mut out = vec![
        title(),
        content(1, [left, TOP, w, BOTTOM - TOP]),
        content(2, [right, TOP, w, BOTTOM - TOP]),
    ];
    out.extend(p.footers());
    out
}

/// comparison is two columns, each with a heading.
fn comparison(p: &Page) -> Vec<String> {
    let (left, right, w) = p.columns();
    let heading = |idx: i64, x: i64| {
        sp(
            &Ph::new("body", idx, "Text Placeholder", [x, TOP, w, 36])
                .body(LOW)
                .list(style(24, true, INK)),
            "",
        )
    };
    let list = TOP + 46;
    let mut out = vec![
        title(),
        heading(1, left),
        content(2, [left, list, w, BOTTOM - list]),
        heading(3, right),
        content(4, [right, list, w, BOTTOM - list]),
    ];
    out.extend(p.footers());
    out
}

/// title_only is the title above room for shapes and pictures.
fn title_only(p: &Page) -> Vec<String> {
    let mut out = vec![title()];
    out.extend(p.footers());
    out
}

/// blank has nothing but the footers.
fn blank(p: &Page) -> Vec<String> {
    p.footers()
}

/// caption returns the title and the caption of a layout whose left third
/// they share, the caption with index idx.
fn caption(p: &Page, w: i64, idx: i64) -> [String; 2] {
    [
        sp(
            &Ph::new("title", 0, "Title", [p.m, 48, w, 70])
                .body(LOW)
                .list(style(26, true, INK)),
            "",
        ),
        sp(
            &Ph::new("body", idx, "Text Placeholder", [p.m, 130, w, BOTTOM - 130])
                .body(HIGH)
                .size("half")
                .list(style(18, false, SOFT)),
            "",
        ),
    ]
}

/// content_with_caption is content beside a title and a caption.
fn content_with_caption(p: &Page) -> Vec<String> {
    let w = p.inner() / 3;
    let x = p.m + w + 40;
    let [title, text] = caption(p, w, 2);
    let mut out = vec![
        title,
        sp(
            &Ph::new(
                "",
                1,
                "Content Placeholder",
                [x, 84, p.w - p.m - x, BOTTOM - 84],
            ),
            "",
        ),
        text,
    ];
    out.extend(p.footers());
    out
}

/// picture_with_caption is a picture that fills the right of the slide
/// beside a title and a caption.
fn picture_with_caption(p: &Page) -> Vec<String> {
    let w = p.inner() / 3;
    let x = p.m + w + 40;
    let [title, text] = caption(p, w, 2);
    let mut out = vec![
        title,
        sp(
            &Ph::new("pic", 1, "Picture Placeholder", [x, 0, p.w - x, 540])
                .body(r#"<a:bodyPr anchor="ctr"/>"#)
                .list(style(16, false, SOFT)),
            "",
        ),
        text,
    ];
    let third = w / 4;
    out.extend(p.footers_in([
        [p.m, FOOT, third + 16, 20],
        [p.m + third + 20, FOOT, w - 2 * third - 24, 20],
        [p.m + w - third, FOOT, third, 20],
    ]));
    out
}

impl Layout {
    /// xml returns the layout's part.
    pub(crate) fn xml(&self, size: Size) -> String {
        let bg = if self.shaded {
            r#"<p:bg><p:bgPr><a:solidFill><a:schemeClr val="bg2"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>"#
        } else {
            ""
        };
        format!(
            r#"{DECL}<p:sldLayout {}{} type="{}" preserve="1"><p:cSld name="{}">{bg}{}</p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>{}"#,
            namespaces(),
            if self.plain {
                r#" showMasterSp="0""#
            } else {
                ""
            },
            self.type_,
            self.name,
            tree(&(self.shapes)(&Page::new(size))),
            "\n",
        )
    }
}

/// tree returns the p:spTree of the shapes, with ids from 2.
pub(crate) fn tree(shapes: &[String]) -> String {
    let mut out = String::from(
        r#"<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#,
    );
    for (id, shape) in (2..).zip(shapes) {
        // PowerPoint numbers the name one less than the id.
        out += &shape
            .replacen(ID, &id.to_string(), 1)
            .replacen(ID, &(id - 1).to_string(), 1);
    }
    out + "</p:spTree>"
}
