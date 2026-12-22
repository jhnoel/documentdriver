use crate::*;
use ooxml_xmlscan::{AttrEdit, Edit, Kind, Token};
use xlsx_sheet::{SheetBox, Validation};

/// ValidationSpec is one <dataValidation> to write, every value in its
/// stored form: Sqref the space-separated areas, Type, Operator and
/// ErrorStyle schema values, the texts as they go in the attributes and
/// Formula1 and Formula2 the stored formula texts. "" and false leave an
/// attribute or child out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ValidationSpec {
    pub sqref: String,
    pub type_: String,
    pub operator: String,
    pub error_style: String,
    pub allow_blank: bool,
    pub show_drop_down: bool,
    pub show_input_message: bool,
    pub show_error_message: bool,
    pub prompt_title: String,
    pub prompt: String,
    pub error_title: String,
    pub error: String,
    pub formula1: String,
    pub formula2: String,
}

/// modeledValidationAttrs are the dataValidation attributes a
/// ValidationSpec writes; ValidationElement copies every other attribute
/// of the element it replaces (imeMode, xr:uid, a namespace
/// declaration).
pub(crate) const MODELED_VALIDATION_ATTRS: &[&str] = &[
    "type",
    "errorStyle",
    "operator",
    "allowBlank",
    "showDropDown",
    "showInputMessage",
    "showErrorMessage",
    "errorTitle",
    "error",
    "promptTitle",
    "prompt",
    "sqref",
];

/// ValidationElement returns spec as a <dataValidation> element in the
/// sheet's element prefix p ("" or "x:"): its attributes in
/// CT_DataValidation's order (type, errorStyle, operator, allowBlank,
/// showDropDown, showInputMessage, showErrorMessage, errorTitle, error,
/// promptTitle, prompt, sqref; booleans as "1", as Excel writes them),
/// then, when old is a dataValidation start tag (a text and the tag in
/// it of the element it replaces), each attribute of old a
/// spec does not model, as stored; then formula1 and formula2. With
/// wrap, the element is returned inside a new
/// <p:dataValidations count="1"> of its own.
pub fn validation_element(
    p: &str,
    spec: &ValidationSpec,
    old: Option<(&str, Token)>,
    wrap: bool,
) -> std::result::Result<String, gostd::Error> {
    let mut w = ooxml_splice::Writer::default();
    if wrap {
        w.start(&format!("{p}dataValidations"));
        w.attr("count", "1");
    }
    w.start(&format!("{p}dataValidation"));
    for (name, value) in [
        ("type", &spec.type_),
        ("errorStyle", &spec.error_style),
        ("operator", &spec.operator),
    ] {
        if !value.is_empty() {
            w.attr(name, value);
        }
    }
    for (name, on) in [
        ("allowBlank", spec.allow_blank),
        ("showDropDown", spec.show_drop_down),
        ("showInputMessage", spec.show_input_message),
        ("showErrorMessage", spec.show_error_message),
    ] {
        if on {
            w.attr(name, "1");
        }
    }
    for (name, value) in [
        ("errorTitle", &spec.error_title),
        ("error", &spec.error),
        ("promptTitle", &spec.prompt_title),
        ("prompt", &spec.prompt),
    ] {
        if !value.is_empty() {
            w.attr(name, value);
        }
    }
    w.attr("sqref", &spec.sqref);
    if let Some((text, tag)) = old {
        for a in ooxml_xmlscan::attrs(text, tag) {
            let name = a.name(text);
            if !MODELED_VALIDATION_ATTRS.contains(&name) {
                w.attr(name, &a.value(text));
            }
        }
    }
    for (name, value) in [("formula1", &spec.formula1), ("formula2", &spec.formula2)] {
        if !value.is_empty() {
            w.start(&format!("{p}{name}"));
            w.text(value);
            w.end();
        }
    }
    w.end();
    if wrap {
        w.end();
    }
    w.string()
}

/// SameValidation reports whether v, as stored, is spec: the same areas
/// in the same order, type (absent is "none", the schema default),
/// operator, error style, booleans, texts and stored formula texts.
/// Attributes a spec does not model are not compared.
pub fn same_validation(v: &Validation, areas: &[SheetBox], spec: &ValidationSpec) -> bool {
    let type_ = if v.type_.is_empty() { "none" } else { &v.type_ };
    v.areas == areas
        && type_ == spec.type_
        && v.operator == spec.operator
        && v.error_style == spec.error_style
        && v.allow_blank == spec.allow_blank
        && v.show_drop_down == spec.show_drop_down
        && v.show_input_message == spec.show_input_message
        && v.show_error_message == spec.show_error_message
        && v.prompt_title == spec.prompt_title
        && v.prompt == spec.prompt
        && v.error_title == spec.error_title
        && v.error == spec.error
        && v.formula1 == spec.formula1
        && v.formula2 == spec.formula2
}

/// ValidationsInside returns the indexes of the validations of items
/// that lie inside at (each of a validation's areas inside one of at's
/// areas), in order. One with a cell in at that does not lie inside it
/// is a Rejection (operation_failed at at, detail its range): the tool
/// does not cut a validation's range. With opaqueOK false, one inside
/// at that holds markup the tool does not model (Validation.Opaque) is
/// a Rejection too: replacing it would lose that markup. A validation
/// whose sqref does not parse is left alone (a defect the input had;
/// contract section 10). Cost: areas of items times areas of at.
pub fn validations_inside(
    items: &[xlsx_sheet::Validation],
    sheet_name: &str,
    at: &[xlsx_sheet::SheetBox],
    opaque_ok: bool,
) -> std::result::Result<Vec<i64>, gostd::Error> {
    let mut inside = Vec::new();
    for (i, v) in items.iter().enumerate() {
        if !v.areas_ok || !boxes_meet(&v.areas, at) {
            continue;
        }
        let failed = |msg: &str| {
            Err(Rejection {
                detail: sqref_text(sheet_name, &v.areas),
                ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
            }
            .into())
        };
        if !boxes_inside(&v.areas, at) {
            return failed(
                "the range cuts a data validation: give a range that holds all of its cells, or none of them",
            );
        }
        if v.opaque && !opaque_ok {
            return failed(
                "a data validation inside the range holds markup the tool does not model (such as an x12ac:list); it can be deleted but not replaced",
            );
        }
        inside.push(i as i64);
    }
    Ok(inside)
}

/// X14Meets checks the sqref texts of a sheet's extension-list (x14)
/// data validations or conditional formats (what names them in the
/// message: "data validation") against at: one with a cell in at, or
/// one whose sqref does not parse (its cells are unknown), is a
/// Rejection (operation_failed at at): the tool reads and writes no
/// extension-list entry, so it does not write over one.
pub fn x14_meets(
    sqrefs: &[String],
    sheet_name: &str,
    at: &[xlsx_sheet::SheetBox],
    what: &str,
) -> std::result::Result<(), gostd::Error> {
    for sq in sqrefs {
        let detail = match xlsx_sheet::sqref_boxes(sq) {
            Some(boxes) if !boxes_meet(&boxes, at) => continue,
            Some(boxes) => sqref_text(sheet_name, &boxes),
            None => xlsx_model::sheet_id(sheet_name),
        };
        let msg = format!(
            "an extension-list (x14) {what} covers cells of the range; the tool does not write over it"
        );
        return Err(Rejection {
            detail,
            ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
        }
        .into());
    }
    Ok(())
}

/// SpliceValidations returns the <dataValidations> element xml (as
/// edit.Sheet.Element gives it, "" for none; list its
/// sheet.ReadValidations) with the validations at the indexes remove
/// taken out and add (a <dataValidation> element, "" for none) put in:
/// where the first removed one was, or after the last one when none is
/// removed. Its count attribute, when it has one, is the number left.
/// When xml is "" or a self-closing element (which holds nothing), the
/// result is wrapped (add inside a dataValidations element of its own,
/// ValidationElement with wrap). The result is
/// "" when no validation is left; the bytes of every other validation
/// and the element's other attributes are kept.
pub fn splice_validations(
    xml: &str,
    list: &xlsx_sheet::ValidationList,
    remove: &[i64],
    add: &str,
    wrapped: &str,
) -> std::result::Result<String, gostd::Error> {
    let n = list.items.len() as i64 - remove.len() as i64 + i64::from(!add.is_empty());
    if n == 0 {
        return Ok(String::new());
    }
    let root = list.root;
    if xml.is_empty() || root.kind == Kind::EmptyTag {
        return Ok(wrapped.to_string());
    }
    let mut edits = Vec::with_capacity(remove.len() + 2);
    if ooxml_xmlscan::find_attr(xml, root, "count").is_some() {
        let count = AttrEdit {
            name: "count".into(),
            value: n.to_string(),
            remove: false,
        };
        edits.push(Edit {
            start: root.start,
            end: root.end,
            text: ooxml_xmlscan::edit_tag(xml, root, &[count])?,
        });
    }
    let mut add = add;
    for &i in remove {
        let v = &list.items[i as usize];
        edits.push(Edit {
            start: v.start,
            end: v.end,
            text: std::mem::take(&mut add).to_string(),
        });
    }
    if !add.is_empty() {
        edits.push(Edit {
            start: list.content_end,
            end: list.content_end,
            text: add.to_string(),
        });
    }
    ooxml_xmlscan::apply(xml, &mut edits)
}

/// boxesMeet reports whether any box of a shares a cell with any box of
/// b.
pub(crate) fn boxes_meet(a: &[xlsx_sheet::SheetBox], b: &[xlsx_sheet::SheetBox]) -> bool {
    a.iter().any(|x| b.iter().any(|y| x.meets(*y)))
}

/// boxesInside reports whether each box of a lies inside one box of b.
pub(crate) fn boxes_inside(a: &[xlsx_sheet::SheetBox], b: &[xlsx_sheet::SheetBox]) -> bool {
    a.iter().all(|x| b.iter().any(|y| x.inside(*y)))
}

/// sqrefText is areas on sheetName in the address form read shows: the
/// first sheet-qualified, the others after a space ("Budget!A1:A10 C1").
pub(crate) fn sqref_text(sheet_name: &str, areas: &[SheetBox]) -> String {
    xlsx_formula::sheet_prefix(sheet_name, "") + &xlsx_sheet::sqref_text(areas)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Count kept right, the first removed one's place, a self-closing
    /// element opened, an element without count left without, and "" when
    /// none is left.
    #[test]
    fn splice_validations_bytes() {
        let (a, b) = (
            r#"<dataValidation sqref="A1"/>"#,
            r#"<dataValidation sqref="B1"><formula1>1</formula1></dataValidation>"#,
        );
        let add = r#"<dataValidation sqref="C1"/>"#;
        let wrapped = format!(r#"<x:dataValidations count="1">{add}</x:dataValidations>"#);
        let counted = |n: i64, body: &str| {
            format!(r#"<dataValidations count="{n}">{body}</dataValidations>"#)
        };
        let ab = [a, b].concat();
        let cases: [(String, &[i64], &str, String); 8] = [
            (String::new(), &[], add, wrapped.clone()),
            (String::new(), &[], "", String::new()),
            (counted(2, &ab), &[1], add, counted(2, &[a, add].concat())),
            (counted(2, &ab), &[], add, counted(3, &[&ab, add].concat())),
            (counted(2, &ab), &[0], "", counted(1, b)),
            (counted(2, &ab), &[0, 1], "", String::new()),
            (
                format!(r#"<dataValidations disablePrompts="1">{a}</dataValidations>"#),
                &[],
                add,
                format!(r#"<dataValidations disablePrompts="1">{a}{add}</dataValidations>"#),
            ),
            (
                r#"<dataValidations count="0" />"#.into(),
                &[],
                add,
                wrapped.clone(),
            ),
        ];
        for (xml, remove, add, want) in cases {
            let list = if xml.is_empty() {
                Default::default()
            } else {
                xlsx_sheet::read_validations(&xml).unwrap()
            };
            assert_eq!(
                splice_validations(&xml, &list, remove, add, &wrapped).unwrap(),
                want,
                "{xml} {remove:?}"
            );
        }
    }

    /// Attributes in the schema's order, then those of the replaced
    /// element a spec does not model.
    #[test]
    fn validation_element_keeps_unmodeled() {
        let old = r#"<dataValidation type="list" imeMode="off" sqref="B1" xr:uid="{1}"/>"#;
        let tag = ooxml_xmlscan::next(old, 0).unwrap();
        let spec = ValidationSpec {
            sqref: "A1".into(),
            type_: "whole".into(),
            operator: "equal".into(),
            allow_blank: true,
            error: "no".into(),
            formula1: "A2<3".into(),
            ..Default::default()
        };
        assert_eq!(
            validation_element("x:", &spec, Some((old, tag)), false).unwrap(),
            r#"<x:dataValidation type="whole" operator="equal" allowBlank="1" error="no" sqref="A1" imeMode="off" xr:uid="{1}"><x:formula1>A2&lt;3</x:formula1></x:dataValidation>"#
        );
        assert_eq!(
            validation_element(
                "",
                &ValidationSpec {
                    sqref: "A1".into(),
                    ..Default::default()
                },
                None,
                true
            )
            .unwrap(),
            r#"<dataValidations count="1"><dataValidation sqref="A1"/></dataValidations>"#
        );
    }
}
