//! Tests of the reference names and the evaluator, from recompute_test.go.
use super::*;

#[test]
fn parse_ref_inverts_ref_name() {
    let section = |section: &'static str, section_ix, cell: &'static str| Key {
        section: section.into(),
        section_ix,
        row_ix: -1,
        cell: cell.into(),
        ..Key::default()
    };
    let cases = [
        (vsdx_sheet::shape_cell("Width"), "Width"),
        (
            vsdx_sheet::indexed_row_cell(vsd::SECTION_GEOMETRY, 0, 2, "X"),
            "Geometry1.X2",
        ),
        (
            section(vsd::SECTION_GEOMETRY, 0, "NoFill"),
            "Geometry1.NoFill",
        ),
        (
            vsdx_sheet::indexed_row_cell(vsd::SECTION_CONNECTION, -1, 0, "X"),
            "Connections.X1",
        ),
        (
            vsdx_sheet::named_row_cell(vsd::SECTION_PROPERTY, "Cost", "Value"),
            "Prop.Cost.Value",
        ),
        (
            vsdx_sheet::indexed_row_cell(vsd::SECTION_CHARACTER, -1, 0, "Size"),
            "Char.Size[1]",
        ),
        (
            vsdx_sheet::indexed_row_cell(vsd::SECTION_LAYER, -1, 0, "Name"),
            "Layer[1].Name",
        ),
    ];
    for (key, name) in cases {
        assert_eq!(recompute_ref_name(&key), name);
        assert_eq!(recompute_parse_ref(name), Some(key), "{name}");
    }
    for bad in [
        "",
        "Sheet.5!Width",
        "Layer[1",
        "Layer[0].Name",
        "Char.Size[x]",
        "a]b.c]",
        "Size[1]",
        "a.b.c.d",
        "Char.Size[99999999999999999999]",
    ] {
        assert_eq!(recompute_parse_ref(bad), None, "{bad}");
    }
}

#[test]
fn split_num() {
    assert_eq!(recompute_split_num("X2"), Some(("X".to_string(), 2)));
    for bad in ["", "X", "12", "X99999999999999999999"] {
        assert_eq!(recompute_split_num(bad), None, "{bad}");
    }
}

/// An evaluator over named formulas, every one of them a dependent.
fn eval_all(formulas: &[(&str, &str, &[usize])]) -> RecomputeEval {
    let n = formulas.len();
    RecomputeEval {
        cells: formulas
            .iter()
            .map(|f| RecomputeCell {
                ref_: f.0.into(),
                formula: f.1.into(),
                has_formula: true,
                ..RecomputeCell::default()
            })
            .collect(),
        fwd: formulas.iter().map(|f| f.2.to_vec()).collect(),
        dependent: vec![true; n],
        ref_index: formulas
            .iter()
            .enumerate()
            .map(|(i, f)| (f.0.to_lowercase(), i))
            .collect(),
        values: vec![0.0; n],
        done: vec![false; n],
    }
}

#[test]
fn evaluates_in_dependency_order() {
    let mut ev = eval_all(&[("A", "B*2", &[1]), ("B", "C+1", &[2]), ("C", "3", &[])]);
    assert!(ev.run());
    assert_eq!(ev.values, [8.0, 4.0, 3.0]);
    assert!(
        !eval_all(&[("A", "B*2", &[1]), ("B", "A+1", &[0])]).run(),
        "a cycle"
    );
}
