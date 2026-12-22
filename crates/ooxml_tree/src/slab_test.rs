use crate::edit_test::{must_parse, slide};
use crate::*;
use std::collections::HashSet;

struct Scanned(HashSet<Node>, Vec<Node>);

impl Visitor for Scanned {
    fn start(&mut self, n: Node) -> gostd::Result<()> {
        self.0.insert(n);
        if self.1.is_empty() {
            self.1.push(n.keep_scanned());
        }
        Ok(())
    }
    fn end(&mut self, _: Node) -> gostd::Result<()> {
        Ok(())
    }
    fn leaf(&mut self, n: Node) -> gostd::Result<()> {
        assert_eq!((n.parent(), n.first_child()), (None, None));
        self.0.insert(n);
        Ok(())
    }
}

/// A node's slot is its own for as long as the process lives.
#[test]
fn nodes_are_distinct() {
    let mut seen = HashSet::new();
    for _ in 0..200 {
        must_parse(&slide()).node().walk(&mut |n| {
            assert!(seen.insert(n));
            true
        });
    }
    assert!(seen.len() > SLAB_MAX);
}

/// Scan uses as many nodes as the source is deep, the same ones each time,
/// and a node a visitor keeps stays as it was.
#[test]
#[cfg(not(feature = "recycle-check"))] // which uses no node again
fn scan_reuses_nodes() {
    let src = keep(format!(
        r#"<r xmlns:p="urn:p" p:a="1">{}</r>"#,
        "<a><b>t</b></a><!--c-->".repeat(5000)
    ));
    let mut v = Scanned(HashSet::new(), Vec::new());
    for _ in 0..50 {
        scan_string(src, &mut v).unwrap();
        // A scan that stops leaves nothing behind.
        assert!(scan_string("<q x='1'><w>", &mut v).is_err());
    }
    assert!(v.0.len() <= 4, "{} nodes", v.0.len());
    let kept = v.1[0];
    assert_eq!((kept.name(), kept.lookup_prefix("p")), ("r", Some("urn:p")));
    assert_eq!(kept.attr_ns("urn:p", "a").unwrap(), "1");
}

/// A node stays 64 bytes on 64-bit platforms.
#[test]
#[cfg(all(target_pointer_width = "64", not(feature = "recycle-check")))]
fn node_size() {
    assert_eq!(size_of::<NodeData>(), 64);
}
