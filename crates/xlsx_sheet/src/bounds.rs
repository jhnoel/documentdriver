/// Bounds is a rectangle of cells grown cell by cell: rows R1..R2 and
/// columns C1..C2, 1-based; OK is false until the first Add. The private
/// bounds in this package goes in M7.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Bounds {
    pub r1: i64,
    pub c1: i64,
    pub r2: i64,
    pub c2: i64,
    pub ok: bool,
}

impl Bounds {
    /// Add grows b to hold the cell at row r, column c.
    pub fn add(&mut self, r: i64, c: i64) {
        if !self.ok {
            *self = Bounds {
                r1: r,
                c1: c,
                r2: r,
                c2: c,
                ok: true,
            };
            return;
        }
        (self.r1, self.r2) = (self.r1.min(r), self.r2.max(r));
        (self.c1, self.c2) = (self.c1.min(c), self.c2.max(c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds() {
        let mut b = Bounds::default();
        assert!(!b.ok, "zero bounds is not empty");
        b.add(5, 7);
        b.add(2, 9);
        b.add(8, 3);
        assert_eq!(
            b,
            Bounds {
                r1: 2,
                c1: 3,
                r2: 8,
                c2: 9,
                ok: true
            }
        );
    }
}
