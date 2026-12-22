use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// HyperlinkSpec is one hyperlink of object.set's and object.add's
/// hyperlinks, in read's form (docs/contract.md §3, Hyperlinks): the
/// row name ("" for the default Row_<n>, n its 1-based place in the
/// list), the six text cells ("" writes an empty cell) and the three
/// boolean cells.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct HyperlinkSpec {
    #[tag(go = "Name")]
    pub name: String,
    #[tag(go = "Address")]
    pub address: String,
    #[tag(go = "SubAddress")]
    pub sub_address: String,
    #[tag(go = "Description")]
    pub description: String,
    #[tag(go = "ExtraInfo")]
    pub extra_info: String,
    #[tag(go = "Frame")]
    pub frame: String,
    #[tag(go = "SortKey")]
    pub sort_key: String,
    #[tag(go = "NewWindow")]
    pub new_window: bool,
    #[tag(go = "Default")]
    pub default: bool,
    #[tag(go = "Invisible")]
    pub invisible: bool,
}

impl HyperlinkSpec {
    /// HelpType names HyperlinkSpec's plan type in help.
    pub fn help_type(&self) -> String {
        todo!()
    }
}

/// hyperlinkFields are the members a hyperlink object takes, for the
/// unknown-field hint.
pub(crate) static HYPERLINK_FIELDS: &'static [&'static str] = &[
    "name",
    "address",
    "sub_address",
    "description",
    "extra_info",
    "frame",
    "sort_key",
    "new_window",
    "default",
    "invisible",
];

/// decodeHyperlinks decodes a hyperlinks value: an array (possibly
/// empty) of hyperlink objects. A value of another form, an item that
/// is not an object and an unknown member are invalid_plan faults; a
/// name outside the row-name rule, a repeated name (given or default),
/// an address outside newAddressOK when isNew (object.add: the shape
/// is new, so every address is; object.set judges its addresses when it
/// runs, setHyperlinks, rulings R5) and a text with a control character
/// or one XML cannot store are invalid_operation faults at the member,
/// all reported together.
pub(crate) fn decode_hyperlinks(v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder, is_new: bool) -> Option<Vec<HyperlinkSpec>> {
    todo!()
}

/// decodeLinkText decodes the text member name of a hyperlink into
/// dst: a string with no character XML cannot store
/// (cli.Decoder.XMLText, which names the character) and no other
/// control character (a link must not hide them), both
/// invalid_operation at the member. It reports whether the member is
/// free of faults.
pub(crate) fn decode_link_text(v: Option<&cli::Value>, path: &str, name: &str, d: &mut cli::Decoder, dst: Option<&String>) -> bool {
    todo!()
}

/// hyperlinkRowName returns the row name hyperlink h at index i of
/// its list is written under: its name, or Row_<i+1>, as Visio names
/// the rows it adds.
pub(crate) fn hyperlink_row_name(h: &HyperlinkSpec, i: i64) -> String {
    todo!()
}

/// newAddressOK reports whether s may be written as a new hyperlink
/// Address: empty (no address), or a target linkurl.Allowed takes (http,
/// https, mailto or tel). Any other scheme (javascript:, file:, data:,
/// vbscript:, ...), a target with no scheme (a relative, rooted, drive
/// or UNC path) and a control character are refused (rulings F3, owner
/// decision 2026-12-15). An address a shape already stores is kept
/// whatever it is (setHyperlinks).
pub(crate) fn new_address_ok(s: &str) -> bool {
    todo!()
}

/// addressError is the fault of a new hyperlink address outside
/// newAddressOK, invalid_operation at path.
pub(crate) fn address_error(path: &str, address: &str) -> cli::Error {
    todo!()
}
