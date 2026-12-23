//! The sizes of a table's rows and columns, and the text bodies of a new
//! table's cells.
use crate::*;
use std::rc::Rc;

/// shares splits total into whole parts in proportion to weights, which add
/// up to it exactly; equal parts when the weights are all 0.
pub fn shares(total: i64, weights: &[f64]) -> Vec<i64> {
    let sum: f64 = weights.iter().map(|w| w.max(0.0)).sum();
    let equal = 1.0 / weights.len().max(1) as f64;
    let (mut upto, mut given) = (0.0, 0);
    weights
        .iter()
        .enumerate()
        .map(|(i, w)| {
            upto += if sum > 0.0 { w.max(0.0) / sum } else { equal };
            let end = if i + 1 == weights.len() {
                total
            } else {
                ((total as f64 * upto).round() as i64).min(total)
            };
            let part = end - given;
            given = end;
            part
        })
        .collect()
}

impl Workspace {
    /// fit_table gives the columns of the table at ref the width its frame
    /// has now, when the first of sized is set, and its rows the frame's
    /// height, when the second is, in proportion.
    pub fn fit_table(&self, ref_: &Ref, sized: [bool; 2]) -> std::result::Result<(), gostd::Error> {
        let (branches, frames) = self.table_branches(ref_)?;
        let h = self.core.target(&ref_.part, &ref_.string(), &frames);
        for b in &branches {
            let sides = [
                (b.cx.0, &b.grid.cols, &b.cols, "w"),
                (b.cy.0, &b.grid.rows, &b.rows, "h"),
            ];
            for ((size, was, lines, attr), sized) in sides.into_iter().zip(sized) {
                if !sized {
                    continue;
                }
                let was: Vec<f64> = was.iter().map(|v| v.0 as f64).collect();
                for (&line, v) in lines.iter().zip(shares(size, &was)) {
                    h.set_node_attr(line, attr, &v.to_string())?;
                }
            }
        }
        Ok(())
    }

    /// table_bodies returns a handle on the text body of every cell of the
    /// table at ref, which the plan made whole, row by row.
    pub fn table_bodies(
        self: &Rc<Self>,
        ref_: &Ref,
    ) -> std::result::Result<Vec<Vec<Rc<Handle>>>, gostd::Error> {
        let (branches, _) = self.table_branches(ref_)?;
        let mut out = Vec::new();
        for (i, row) in branches[0].grid.cells.iter().enumerate() {
            let mut cells = Vec::with_capacity(row.len());
            for (k, cell) in row.iter().enumerate() {
                let Some(body) = cell.body else {
                    gostd::bail!(wrap err_no_cell_body(); "{}: {ref_}", err_no_cell_body());
                };
                let label = format!("{ref_}/row:{}/cell:{}", i + 1, k + 1);
                cells.push(Rc::new(Handle {
                    handle: self.core.peek(&ref_.part, &label, &[body]),
                    w: self.clone(),
                    ref_: ref_.clone(),
                    cell: true,
                }));
            }
            out.push(cells);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The parts add up to the whole, whatever the weights.
    #[test]
    fn whole() {
        for (total, weights, want) in [
            (100, vec![1.0; 3], vec![33, 34, 33]),
            (10, vec![0.0, 0.0], vec![5, 5]),
            (90, vec![1.0, 2.0, 0.0], vec![30, 60, 0]),
            (7, vec![3.5], vec![7]),
            (7, vec![], vec![]),
        ] {
            assert_eq!(shares(total, &weights), want);
        }
    }
}
