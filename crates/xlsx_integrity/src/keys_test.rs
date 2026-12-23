use crate::*;
use std::collections::BTreeMap;
use std::rc::Rc;

const SRC: &str = "/xl/worksheets/sheet1.xml";
const DUP: &str = "/xl/worksheets/sheet2.xml";

/// findings has one finding for each key in range, in part.
fn findings(part: &str, range: std::ops::Range<i64>) -> Findings {
    let f = Findings::default();
    for i in range {
        f.add(WORKSHEET_SST, part, &i.to_string(), "");
    }
    f
}

/// With more distinct findings of a kind in a part than keys are kept, fewer
/// or as many introduce nothing, and one more does; so too in a copy of the
/// part.
#[test]
fn introduced_past_keys() {
    let n = MAX_KEYS + 44;
    let before = Rc::new(findings(SRC, 0..n));
    let sources = BTreeMap::from([(opc::part_key(DUP), opc::part_key(SRC))]);
    for (range, want) in [
        (0..n, false),
        (1..n, false),
        (n - 4..n, false),
        (0..n + 1, true),
    ] {
        let after = findings(SRC, range.clone());
        assert_eq!(!introduced(&before, &after).is_empty(), want, "{range:?}");
        let after = findings(DUP, range.clone());
        let budget = copy_budget(&before, &after, &sources);
        assert_eq!(
            !introduced(&budget, &after).is_empty(),
            want,
            "copy {range:?}"
        );
    }
    // A key the input names is still compared by itself.
    let after = findings(SRC, 1..n);
    after.add(WORKSHEET_SST, SRC, "5", "");
    let got = introduced(&before, &after);
    assert_eq!(got.iter().map(|f| &*f.key).collect::<Vec<_>>(), ["5"]);
}
