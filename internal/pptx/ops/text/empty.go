package text

// Empty reports whether html, in the text grammar, is a text body of one
// empty paragraph with no properties: what "" means to text.set and
// what an empty body (or one empty paragraph) reads as.
func Empty(html string) (bool, error) {
	b, err := Parse(html)
	if err != nil {
		return false, err
	}
	return key(b) == key(Body{Paras: []Para{{Lvl: 1}}}), nil
}
