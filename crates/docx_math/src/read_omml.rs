use crate::*;
use ooxml_tree::Document;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reader {
    pub(crate) losses: std::collections::BTreeMap<[String; 2], i64>,
}

impl Reader {
    /// lose records one occurrence of a loss of the given kind and what.
    pub(crate) fn lose(&mut self, kind: &str, what: &str) {
        todo!()
    }

    /// report returns the recorded losses sorted by kind and what.
    pub(crate) fn report(&self) -> Vec<Loss> {
        todo!()
    }
}

/// qname names an element for a loss report: m: or w: and its local name.
pub(crate) fn qname(n: ooxml_tree::Node) -> String {
    todo!()
}

impl Reader {
    /// readEquation reads an m:oMath or m:oMathPara.
    pub(crate) fn read_equation(&mut self, n: impl Into<Option<ooxml_tree::Node>>) -> Equation {
        todo!()
    }

    /// readLine reads one m:oMath: the only list that may hold line breaks
    /// and alignment points.
    pub(crate) fn read_line(&mut self, n: impl Into<Option<ooxml_tree::Node>>) -> List {
        todo!()
    }

    /// props reads a property bag, reporting every property not in known as
    /// formatting (m:ctrlPr and its w:rPr included).
    pub(crate) fn props(&mut self, bag: impl Into<Option<ooxml_tree::Node>>, known: &std::collections::BTreeMap<String, bool>) {
        todo!()
    }

    /// readList reads the element children of n as a math list.
    pub(crate) fn read_list(&mut self, n: impl Into<Option<ooxml_tree::Node>>, depth: i64, top: bool) -> List {
        todo!()
    }

    /// arg reads the first child named local of n as a list.
    pub(crate) fn arg(&mut self, n: impl Into<Option<ooxml_tree::Node>>, local: &str, depth: i64) -> List {
        todo!()
    }

    /// readElement reads OMML element n into list l and returns the extended list, reporting losses.
    pub(crate) fn read_element(&mut self, l: &mut List, n: impl Into<Option<ooxml_tree::Node>>, depth: i64, top: bool) -> List {
        todo!()
    }
}

/// charProp returns the m:val of the character property local in bag,
/// def when the property or its value is absent.
pub(crate) fn char_prop(bag: impl Into<Option<ooxml_tree::Node>>, local: &str, def: &str) -> String {
    todo!()
}

impl Reader {
    /// delimiter returns the delimiter character property local in bag as
    /// charProp does. The schema allows one character (ST_Char); of a longer
    /// value it returns the first and reports the rest as lost content.
    pub(crate) fn delimiter(&mut self, bag: impl Into<Option<ooxml_tree::Node>>, local: &str, def: &str) -> String {
        todo!()
    }

    /// readNary reads an m:nary element and returns its nary, reporting hidden limits as losses.
    pub(crate) fn read_nary(&mut self, n: impl Into<Option<ooxml_tree::Node>>, depth: i64) -> Nary {
        todo!()
    }

    /// readRun reads an m:r: its style, breaks and alignment, and its text
    /// (m:t, w:t, and w:br, w:tab, w:cr and w:noBreakHyphen inside it).
    pub(crate) fn read_run(&mut self, l: &mut List, n: ooxml_tree::Node, top: bool) -> List {
        todo!()
    }

    /// mark adds a line break or alignment point, which only an m:oMath's own
    /// list can hold.
    pub(crate) fn mark(&mut self, l: &List, n: Rc<dyn Node>, top: bool) -> List {
        todo!()
    }
}

/// Office Math and WordprocessingML namespaces, transitional and strict.
pub(crate) const STRICT_OMMLNS: &str = "http://purl.oclc.org/ooxml/officeDocument/math";

pub(crate) const STRICT_WORD_NS: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";

/// inMath reports whether n is in the Office Math namespace, transitional or Strict.
pub(crate) fn in_math(n: ooxml_tree::Node) -> bool {
    todo!()
}

/// inWord reports whether n is in the WordprocessingML namespace, transitional or Strict.
pub(crate) fn in_word(n: ooxml_tree::Node) -> bool {
    todo!()
}
