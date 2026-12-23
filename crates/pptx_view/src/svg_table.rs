use crate::*;

impl Svgw {
    /// nums shows lengths in the selected units, separated by spaces.
    pub(crate) fn nums(&self, v: &[f64]) -> String {
        v.iter()
            .map(|x| self.o.num(*x))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// edges returns the len(sizes)+1 grid lines of consecutive sizes from
/// start.
pub(crate) fn edges(start: f64, sizes: &[f64]) -> Vec<f64> {
    let mut at = start;
    let mut out = vec![start];
    for s in sizes {
        at += s;
        out.push(at);
    }
    out
}

impl Svgw {
    /// tableCells draws a table's cells: a g per row, holding a foreignObject
    /// per grid column under the cell's address, with the JSON view's values:
    /// the cell's html as its content (nothing for a cell without a text
    /// body), data-column-span and data-row-span when above 1, and
    /// data-merged on a cell another cell's span covers. A cell is placed on
    /// the grid from the top left of the box b when the box and the grid's
    /// sizes are read; b is nil for none.
    pub(crate) fn table_cells(&mut self, ob: &pptx_model::Object, b: Option<&geom::GeomBox>) {
        let Some(t) = get(&ob.table) else {
            return;
        };
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        if let (Some(b), Some(cols), Some(rows)) = (b, &t.cols, &t.rows) {
            (xs, ys) = (edges(b.x, cols), edges(b.y, rows));
        }
        // grid returns the start and size of the span cells from cell i.
        let grid = |lines: &[f64], i: usize, span: i64| {
            let end = usize::try_from((i as i64).wrapping_add(span.max(1))).ok()?;
            Some((*lines.get(i)?, lines.get(end)? - lines[i]))
        };
        for (i, row) in t.cells.iter().flatten().enumerate() {
            let at = format!("{}/row:{}", self.o.addr(&ob.id), i + 1);
            self.b += "    <g";
            self.attr("id", &at);
            self.b += ">\n";
            for (k, c) in row.iter().enumerate() {
                self.b += "      <foreignObject";
                self.attr("id", &format!("{at}/cell:{}", k + 1));
                if c.merged {
                    self.attr("data-merged", "1");
                    self.b += "/>\n";
                    continue;
                }
                if let (Some((x, w)), Some((y, h))) =
                    (grid(&xs, k, c.col_span), grid(&ys, i, c.row_span))
                {
                    self.num_attr("x", x);
                    self.num_attr("y", y);
                    self.num_attr("width", w);
                    self.num_attr("height", h);
                }
                if c.col_span > 1 {
                    self.attr("data-column-span", &c.col_span.to_string());
                }
                if c.row_span > 1 {
                    self.attr("data-row-span", &c.row_span.to_string());
                }
                self.b += ">";
                if c.has_text {
                    self.b += &c.html;
                }
                self.b += "</foreignObject>\n";
            }
            self.b += "    </g>\n";
        }
    }
}
