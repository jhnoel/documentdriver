use ooxml_edit::NS;
use ooxml_tree::{Kind, Node};
use std::sync::LazyLock;

/// WML is the WordprocessingML main namespace (transitional, then
/// strict), tabulated as "w": the read model's family, so read and
/// edit agree on what is WordprocessingML.
pub fn wml() -> &'static NS {
    docx_model::word_ml()
}

/// W14 is the Office 2010 wordprocessing extension namespace of
/// w14:paraId and w14:textId.
pub fn w14() -> &'static NS {
    static V: LazyLock<NS> = LazyLock::new(|| {
        ns(
            &["http://schemas.microsoft.com/office/word/2010/wordml"],
            "w14",
            "",
        )
    });
    &V
}

/// M is Office Math (transitional, then strict), tabulated as "m": the
/// WordprocessingML tables list m:oMath and m:oMathPara among a
/// paragraph's content, so an equation is placed like a run.
pub fn m() -> &'static NS {
    static V: LazyLock<NS> = LazyLock::new(|| {
        ns(
            &[
                "http://schemas.openxmlformats.org/officeDocument/2006/math",
                "http://purl.oclc.org/ooxml/officeDocument/math",
            ],
            "m",
            "m",
        )
    });
    &V
}

/// MC is the markup-compatibility namespace of mc:Ignorable.
pub fn mc() -> &'static NS {
    static V: LazyLock<NS> = LazyLock::new(|| {
        ns(
            &["http://schemas.openxmlformats.org/markup-compatibility/2006"],
            "mc",
            "",
        )
    });
    &V
}

/// ns builds a namespace family.
pub(crate) fn ns(uris: &'static [&'static str], prefix: &'static str, table: &'static str) -> NS {
    NS {
        uris,
        prefix,
        table,
    }
}

/// W returns the WordprocessingML element name local.
pub fn w(local: impl Into<std::borrow::Cow<'static, str>>) -> ooxml_edit::Name {
    wml().name(local)
}

/// is reports whether e is the WordprocessingML element local.
pub(crate) fn is(e: impl Into<Option<Node>>, local: &str) -> bool {
    wml().is(e, local)
}

/// isRoot reports whether e is a part's root element.
pub(crate) fn is_root(e: impl Into<Option<Node>>) -> bool {
    e.into().is_some_and(|e| {
        e.kind() == Kind::ElementNode && e.parent().is_some_and(|p| p.kind() == Kind::DocumentNode)
    })
}
