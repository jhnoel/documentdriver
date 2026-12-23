use crate::*;
use docx_model as model;
use ooxml_tree::Node;
use std::rc::Rc;

/// propWriter edits one property container through its handle.
#[derive(Clone)]
pub(crate) struct PropWriter {
    pub(crate) h: Rc<ooxml_edit::Handle>,
    pub(crate) bag: Option<Node>,
}

impl PropWriter {
    /// container is the property container (bag), which every caller sets.
    fn container(&self) -> Node {
        self.bag.expect("a property writer has a container")
    }

    /// ensure returns bag's child w:tag under parent, created where the
    /// schema puts it when there is none.
    pub(crate) fn ensure(&self, parent: impl Into<Option<Node>>, tag: &str) -> gostd::Result<Node> {
        let parent = parent.into().unwrap_or_else(|| self.container());
        if model::is_w(parent, "trPr") {
            return self.ensure_row_property(parent, tag);
        }
        self.h.ensure_in(parent, &docx_edit::w(tag.to_string()))
    }
}

/// rowPropertyOrder is the order Word writes the row properties in: the
/// base properties of CT_TrPrBase are a repeated choice, which fixes no
/// order, followed by the row's revision marks and its property change.
pub(crate) static ROW_PROPERTY_ORDER: &[&str] = &[
    "cnfStyle",
    "divId",
    "gridBefore",
    "gridAfter",
    "wBefore",
    "wAfter",
    "cantSplit",
    "trHeight",
    "tblHeader",
    "tblCellSpacing",
    "jc",
    "hidden",
    "ins",
    "del",
    "trPrChange",
];

impl PropWriter {
    /// ensureRowProperty returns w:trPr's child w:tag, placing a new one
    /// before the first child Word writes after it (the schema's repeated
    /// choice cannot place it, so the position is chosen here).
    pub(crate) fn ensure_row_property(&self, tr_pr: Node, tag: &str) -> gostd::Result<Node> {
        if let Some(c) = model::child_w(tr_pr, tag) {
            return Ok(c);
        }
        let rank = ROW_PROPERTY_ORDER.iter().position(|l| *l == tag);
        // None, a tag or child the order lacks, sorts first (Go's -1).
        let before = tr_pr
            .elements_seq()
            .find(|c| ROW_PROPERTY_ORDER.iter().position(|l| model::is_w(*c, l)) > rank);
        let name = tr_pr.name();
        let prefix = name.strip_suffix("trPr").unwrap_or(name);
        let nodes = self.h.workspace().parse(
            tr_pr,
            format!("<{prefix}{tag}/>").as_bytes(),
            &Default::default(),
        );
        let node = match nodes {
            Ok(nodes) if nodes.len() == 1 => nodes[0],
            Ok(_) => {
                return Err(gostd::errorf!(
                    "docx: a new w:{tag} does not parse: %!w(<nil>)"
                ));
            }
            Err(err) => {
                return Err(gostd::errorf!(wrap err; "docx: a new w:{tag} does not parse: {err}"));
            }
        };
        self.h.place_at(tr_pr, node, before)?;
        Ok(node)
    }

    /// set sets WordprocessingML attribute local on n.
    pub(crate) fn set(&self, n: Node, local: &str, value: &str) -> gostd::Result<()> {
        self.h
            .set_node_attr(n, &qname(self.container(), local), value)
    }

    /// unset removes every attribute of n with local name local, whatever its
    /// prefix.
    pub(crate) fn unset(&self, n: Node, local: &str) -> gostd::Result<()> {
        for a in n.attrs() {
            if a.name == local || a.name.strip_suffix(local).is_some_and(|p| p.ends_with(':')) {
                self.h.remove_node_attr(n, a.name)?;
            }
        }
        Ok(())
    }

    /// val gives child w:tag the value v.
    pub(crate) fn val(&self, tag: &str, v: &str) -> gostd::Result<()> {
        let n = self.ensure(self.container(), tag)?;
        self.set(n, "val", v)
    }

    /// align gives child w:jc (a CT_JcTable) the alignment v (left, center or
    /// right), named as the container's conformance class spells it
    /// (model.Side: start and end in a Strict part); an alignment it has
    /// under its other name (start for left: model.SideOf) is kept.
    pub(crate) fn align(&self, v: &str) -> gostd::Result<()> {
        if model::child_w(self.container(), "jc")
            .is_some_and(|c| model::side_of(&model::attr_or(c, "val")) == v)
        {
            return Ok(());
        }
        self.val("jc", model::side(self.container(), v))
    }

    /// remove removes every child w:tag of the container.
    pub(crate) fn remove(&self, tag: &str) -> gostd::Result<()> {
        for c in children_w(self.container(), tag) {
            self.h.remove_node(c)?;
        }
        Ok(())
    }

    /// width writes a CT_TblWidth child w:tag of parent: auto, points (dxa
    /// twips) or a percentage (pct). A width that already reads as the one
    /// asked (model.TableWidth: "72pt" is 1440 twips, "50%" is 2500
    /// fiftieths) is kept as it is stored; a changed one is written in the
    /// form w:w already has, or with none in the form of the part's
    /// conformance class (model.FormatTwips, model.FormatPercent); a new
    /// auto width's w:w is zero in that form ("0pt" in a Strict part, whose
    /// ST_MeasurementOrPercent takes no count), and an auto width held
    /// without a w:w is left so. A length past Word's largest that is not the
    /// one held is refused at field (beyondStored).
    pub(crate) fn width(
        &self,
        parent: impl Into<Option<Node>>,
        tag: &str,
        tw: &TableWidth,
        field: &str,
    ) -> gostd::Result<()> {
        let n = self.ensure(parent, tag)?;
        let cur = model::attr(n, "w");
        let has = cur.is_some();
        let cur = cur.unwrap_or_default();
        let typ = model::attr_or(n, "type");
        let strict = model::is_strict(self.container());
        let (mut kind, mut value) = ("auto", model::format_twips("", false, strict, 0));
        match tw.unit.as_str() {
            "points" => {
                kind = "dxa";
                let held = model::table_width(&cur, has, &typ)
                    .filter(|t| t.type_ == kind)
                    .map(|t| t.twips);
                beyond_stored(tw.points.0, 0, MAX_LENGTH, held, field, DIMENSION_MSG)?;
                value = model::format_twips(&cur, has && typ == kind, strict, tw.points.0);
            }
            "percent" => {
                kind = "pct";
                value = model::format_percent(&cur, has && typ == kind, strict, tw.percent);
            }
            _ => {
                if typ == kind && !has {
                    // An auto width needs no w:w (it is optional, and unused):
                    // one held without it stays so.
                    return Ok(());
                }
                if typ == kind && model::table_width(&cur, has, &typ).is_some() {
                    value = cur.into_owned();
                }
            }
        }
        self.set_changed(n, "w", &value)?;
        self.set_changed(n, "type", kind)
    }

    /// setChanged sets WordprocessingML attribute local on n to value unless
    /// it already holds it.
    pub(crate) fn set_changed(&self, n: Node, local: &str, value: &str) -> gostd::Result<()> {
        if model::attr(n, local).is_some_and(|v| v == value) {
            return Ok(());
        }
        self.set(n, local, value)
    }

    /// twipsAttr sets length attribute local of n to v twips: a value that
    /// already reads as v is kept as stored, a changed one is written in its
    /// form or the conformance class's (model.FormatTwips), and one past
    /// Word's largest length that is not the one held is refused at field.
    pub(crate) fn twips_attr(
        &self,
        n: Node,
        local: &str,
        v: i64,
        field: &str,
    ) -> gostd::Result<()> {
        beyond_stored(v, 0, MAX_LENGTH, attr_twips(n, local), field, DIMENSION_MSG)?;
        let cur = model::attr(n, local);
        let value = model::format_twips(
            cur.as_deref().unwrap_or(""),
            cur.is_some(),
            model::is_strict(self.container()),
            v,
        );
        self.set_changed(n, local, &value)
    }

    /// padding writes the sides of a margins child w:tag (w:tblCellMar,
    /// w:tcMar), each named as the container's conformance class spells it
    /// (model.Side: w:start and w:end in a Strict part).
    pub(crate) fn padding(&self, tag: &str, p: &CellPadding) -> gostd::Result<()> {
        let n = self.ensure(self.container(), tag)?;
        for (side, v) in [
            ("top", p.top),
            ("left", p.left),
            ("bottom", p.bottom),
            ("right", p.right),
        ] {
            let Some(points) = v else { continue };
            let width = TableWidth {
                unit: "points".into(),
                points,
                ..Default::default()
            };
            self.width(
                n,
                model::side(self.container(), side),
                &width,
                &format!("format.padding.{side}"),
            )?;
        }
        Ok(())
    }

    /// borders writes the sides of a borders child w:tag (w:tblBorders,
    /// w:tcBorders): style, colour (theme colour attributes go) and width in
    /// eighths of a point, each side named as the container's conformance
    /// class spells it (model.Side: w:start and w:end in a Strict part).
    pub(crate) fn borders(&self, tag: &str, b: &TableBorders) -> gostd::Result<()> {
        let n = self.ensure(self.container(), tag)?;
        for (side, v) in [
            ("top", &b.top),
            ("left", &b.left),
            ("bottom", &b.bottom),
            ("right", &b.right),
            ("insideH", &b.inside_horizontal),
            ("insideV", &b.inside_vertical),
        ] {
            let Some(v) = v else { continue };
            let e = self.ensure(n, model::side(self.container(), side))?;
            self.set(e, "val", &v.style)?;
            if let Some(color) = &v.color {
                self.set(e, "color", color.strip_prefix('#').unwrap_or(color))?;
                for a in ["themeColor", "themeTint", "themeShade"] {
                    self.unset(e, a)?;
                }
            }
            if let Some(width) = v.width {
                // Eighths of a point: twips times 8/20, exact for the
                // quarter-point widths the rules allow.
                self.set(
                    e,
                    "sz",
                    &((width.0 as f64 * 0.4).round() as i64).to_string(),
                )?;
            }
        }
        Ok(())
    }

    /// onOff writes an on/off row property: Word's bare element for on, "off"
    /// for off, or "0" in a Strict part. The pinned Transitional schema's
    /// ST_OnOff (shared-commonSimpleTypes.xsd) is the union of xsd:boolean
    /// and ST_OnOff1, on and off; "0" is xsd:boolean's, valid in both
    /// classes, and what Word's Strict files write for off (w:autoSpaceDN in
    /// the styles of the corpus's tdf116410.docx).
    pub(crate) fn on_off(&self, tag: &str, on: bool) -> gostd::Result<()> {
        let n = self.ensure(self.container(), tag)?;
        if on {
            return self.unset(n, "val");
        }
        self.set(
            n,
            "val",
            if model::is_strict(self.container()) {
                "0"
            } else {
                "off"
            },
        )
    }

    /// clears removes the children the clear list names, by field.
    pub(crate) fn clears(
        &self,
        fields: &[String],
        tags: &std::collections::BTreeMap<String, String>,
    ) -> gostd::Result<()> {
        for field in fields {
            if let Some(tag) = tags.get(field.as_str()) {
                self.remove(tag)?;
            }
        }
        Ok(())
    }
}

/// pendingRecord reports whether property container bag (nil: none) has a
/// pending property change of its own.
pub(crate) fn pending_record(bag: impl Into<Option<Node>>, record: &str) -> bool {
    bag.into()
        .is_some_and(|b| model::child_w(b, record).is_some())
}

/// ensureBag returns element e's property container w:tag, creating it
/// where the schema puts it. created reports a new one, which the caller
/// removes again when the edit leaves it empty.
pub(crate) fn ensure_bag(
    h: &ooxml_edit::Handle,
    e: Node,
    tag: &str,
) -> gostd::Result<(Node, bool)> {
    if let Some(b) = model::child_w(e, tag) {
        return Ok((b, false));
    }
    Ok((h.ensure_in(e, &docx_edit::w(tag.to_string()))?, true))
}

/// dropIfEmpty removes a container the edit created and left empty.
pub(crate) fn drop_if_empty(h: &ooxml_edit::Handle, bag: Node, created: bool) -> gostd::Result<()> {
    if !created || bag.parent().is_none() || bag.has_elements() || bag.has_attrs() {
        return Ok(());
    }
    h.remove_node(bag)
}
