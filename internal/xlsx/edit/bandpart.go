package edit

// bandPart returns a worksheet that holds of the base's rows only
// r1..r2, with the base's own root and sheetData tags, so that a scan of
// a few rows reads their bytes and not the whole part. ok is false when
// the rows are more than a quarter of the base (a scan of the base then
// copies nothing), the first of them has no r (its number depends on the
// row before it) or they are not in the sheetData of the layout, the
// first of a sheet that has several. A band without rows is "", true.
func (s *Sheet) bandPart(r1, r2 int) (part string, ok bool) {
	i, _ := findRow(s.ix, r1)
	j, _ := findRow(s.ix, r2+1)
	if i >= j {
		return "", true
	}
	_, _, from := s.ix.Row(i)
	to := s.lay.sdInnerEnd
	if j < s.ix.Rows() {
		_, _, to = s.ix.Row(j)
	}
	if from < s.lay.sdInner || to < from || to > s.lay.sdInnerEnd || to-from > len(s.base)/4 || !hasR(s.base[from:to]) {
		return "", false
	}
	return s.base[:s.lay.contentStart] + s.lay.sheetDataTag(s.base) + s.base[from:to] +
		s.base[s.lay.sdInnerEnd:s.lay.children[s.lay.sd].end] + s.base[s.lay.contentEnd:], true
}

// sheetDataTag returns the start tag of src's sheetData, which is not an
// empty-element tag.
func (l *layout) sheetDataTag(src string) string {
	return src[l.children[l.sd].start:l.sdInner]
}
