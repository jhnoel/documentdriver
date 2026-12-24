use geom::Pt;
use pptx_apply::Opened;
use pptx_model::{Conn, Slide};
use render::Mark;

/// slideMarks reads slide part of the deck into the model and converts it.
pub(crate) fn slide_marks(deck: &str, part: &str, ids: &[String]) -> gostd::Result<Vec<Mark>> {
    let (p, d) = pptx_model::open(deck)?;
    let _open = Opened(p);
    Ok(marks_from_model(&*d.read_slide(part)?, ids))
}

/// marksFromModel converts the read model to render marks: slide-space boxes
/// and rotation for every object (group children included), the derived
/// connection sites (the slice index is the site index pptx read reports),
/// and, for connectors, the path from the derived end points with a glue end
/// wherever stCxn or endCxn is present. A connector is marked by its path
/// rather than its box: the box of a straight or elbow connector is mostly
/// empty space and says nothing about where the ends are. Objects without a
/// derived box have no outline but keep their sites. ids filters as
/// pptx read --ids does.
pub(crate) fn marks_from_model(s: &Slide, ids: &[String]) -> Vec<Mark> {
    let objs = if ids.is_empty() {
        s.objects.borrow().clone()
    } else {
        pptx_view::select(s, ids)
    };
    let mut marks = Vec::new();
    for o in objs {
        let mut m = Mark {
            id: o.id.clone(),
            ..Default::default()
        };
        if let Some(b) = &o.box_ {
            m.box_ = [pt(b.x), pt(b.y), pt(b.w), pt(b.h)];
            m.rot = b.rot;
        }
        for st in o.sites.borrow().iter() {
            if st.index != m.sites.len() as i64 {
                break; // indices are positional in render; never mislabel
            }
            m.sites.push(pt_pair(st.pt));
        }
        if let Some(c) = o.conn.borrow().as_deref() {
            m.path = conn_path(c);
            if c.start.is_some() {
                m.ends.push(pt_pair(c.from));
            }
            if c.end.is_some() {
                m.ends.push(pt_pair(c.to));
            }
        } else if o.box_.is_none() && m.sites.is_empty() {
            continue; // with sites, the zero box: nothing to outline
        }
        marks.push(m);
    }
    marks
}

/// connPath returns a connector's path as point coordinates, sampling curves.
pub(crate) fn conn_path(c: &Conn) -> Vec<[f64; 2]> {
    let mut path = vec![pt_pair(c.from)];
    if c.curve.len() < 4 {
        path.extend(c.elbows.iter().map(|e| pt_pair(*e)));
        path.push(pt_pair(c.to));
        return path;
    }
    // start, then (c1, c2, end) per cubic segment.
    let mut p0 = c.curve[0];
    for seg in c.curve[1..].as_chunks::<3>().0 {
        let (p1, p2, p3) = (seg[0], seg[1], seg[2]);
        for k in 1..=16 {
            let t = f64::from(k) / 16.0;
            let u = 1.0 - t;
            path.push(pt_pair(Pt {
                x: u * u * u * p0.x
                    + 3.0 * u * u * t * p1.x
                    + 3.0 * u * t * t * p2.x
                    + t * t * t * p3.x,
                y: u * u * u * p0.y
                    + 3.0 * u * u * t * p1.y
                    + 3.0 * u * t * t * p2.y
                    + t * t * t * p3.y,
            }));
        }
        p0 = p3;
    }
    path
}

/// pt converts an EMU length to points.
pub(crate) fn pt(emu: f64) -> f64 {
    emu / pptx_model::EMU_PER_POINT as f64
}

/// ptPair returns a point's coordinates converted from EMU to points.
pub(crate) fn pt_pair(p: Pt) -> [f64; 2] {
    [pt(p.x), pt(p.y)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use pptx_model::{Glue, Object};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn at(x: f64, y: f64) -> Pt {
        Pt {
            x: x * 12700.0,
            y: y * 12700.0,
        }
    }

    #[test]
    fn connectors_are_marked_by_their_path() {
        let mut c = Conn {
            from: at(0.0, 0.0),
            to: at(10.0, 10.0),
            elbows: vec![at(10.0, 0.0)],
            ..Default::default()
        };
        assert_eq!(conn_path(&c), [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
        c.curve = vec![at(0.0, 0.0), at(0.0, 5.0), at(10.0, 5.0), at(10.0, 10.0)];
        let path = conn_path(&c);
        assert_eq!(
            (path.len(), path[8], path[16]),
            (17, [5.0, 5.0], [10.0, 10.0])
        );
    }

    #[test]
    fn marks_follow_the_model() {
        let site = |index, x| pptx_derive::Site {
            index,
            pt: at(x, 0.0),
            ..Default::default()
        };
        let mut boxed = Object::default();
        boxed.id = "s1".into();
        boxed.box_ = Some(Rc::new(geom::GeomBox {
            x: 12700.0,
            w: 25400.0,
            rot: 30.0,
            ..Default::default()
        }));
        boxed.sites = RefCell::new(vec![site(0, 1.0), site(1, 2.0), site(3, 3.0)]);
        let mut conn = Object::default();
        conn.id = "s2".into();
        conn.conn = RefCell::new(Some(Rc::new(Conn {
            to: at(4.0, 0.0),
            end: Some(Rc::new(Glue::default())),
            ..Default::default()
        })));
        let mut bare = Object::default();
        bare.id = "s3".into();
        let s = Slide {
            objects: RefCell::new([boxed, conn, bare].map(Rc::new).to_vec()),
            ..Default::default()
        };
        let marks = marks_from_model(&s, &[]);
        assert_eq!(
            marks.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["s1", "s2"]
        );
        assert_eq!((marks[0].box_, marks[0].rot), ([1.0, 0.0, 2.0, 0.0], 30.0));
        assert_eq!(marks[0].sites, [[1.0, 0.0], [2.0, 0.0]]);
        assert_eq!(marks[1].ends, [[4.0, 0.0]]);
    }
}
