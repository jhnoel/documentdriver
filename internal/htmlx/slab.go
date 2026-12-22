package htmlx

// A parse allocates its nodes, their first children and their
// attributes from chunks (slabs) rather than one by one: a chunk holds
// many, so a parse of n elements makes O(log n + n/chunk) allocations
// for them instead of O(n). Chunks grow by doubling up to a cap, so a
// small parse stays small. A slice handed out has its capacity cut to
// what it was given, so an append past it (a later child, a merged
// attribute) copies instead of writing into a neighbour's entries. The
// caps keep a chunk near 4 KB, so the unused end of the last chunk is
// small beside the nodes of a large parse.

const (
	firstChunk = 8 // entries in the first chunk of a slab
	firstKids  = 4 // capacity of an element's first slice of children

	nodeChunk = 46  // nodes in a full chunk (88 bytes each, 4,048 in all)
	kidChunk  = 512 // child pointers in a full chunk
	attrChunk = 128 // attributes in a full chunk (32 bytes each)
)

// slab hands out entries of type T from chunks of at most limit entries
// (a request for more gets a chunk of its own size).
type slab[T any] struct {
	chunk []T
	limit int
}

// take returns n zeroed entries with capacity n, starting a new chunk
// when the current one has fewer than n left.
func (s *slab[T]) take(n int) []T {
	if cap(s.chunk)-len(s.chunk) < n {
		size := min(max(2*cap(s.chunk), firstChunk), s.limit)
		s.chunk = make([]T, 0, max(size, n))
	}
	i := len(s.chunk)
	s.chunk = s.chunk[:i+n]
	return s.chunk[i : i+n : i+n]
}

// node returns a new node from the builder's node slab.
func (b *h5) node(n Node) *Node {
	p := &b.nodes.take(1)[0]
	*p = n
	return p
}

// appendKid appends k to the children of p. The first child starts a
// slice of firstKids from the children slab, and a full slice moves to
// one twice its size there, until it outgrows a quarter of a chunk and
// grows as append grows it.
func (b *h5) appendKid(p, k *Node) {
	if n := len(p.Kids); n == cap(p.Kids) && 2*n <= kidChunk/4 {
		kids := b.kids.take(max(firstKids, 2*n))[:n]
		copy(kids, p.Kids)
		p.Kids = kids
	}
	p.Kids = append(p.Kids, k)
}

// appendText adds text to n, merging it into a trailing text node. A node
// merged into has its text only after settleText, so that many pieces
// are copied once each.
func (b *h5) appendText(n *Node, s string, off int) {
	if k := len(n.Kids); k > 0 && n.Kids[k-1].Tag == "" {
		if t := n.Kids[k-1]; b.grown != t {
			b.settleText()
			b.grown, b.growing = t, append(b.growing[:0], t.Text...)
		}
		b.growing = append(b.growing, s...)
		return
	}
	b.appendKid(n, b.node(Node{Text: s, Off: off}))
}

// settleText gives the text node appendText last merged into its text.
func (b *h5) settleText() {
	if b.grown != nil {
		b.grown.Text = string(b.growing)
		b.grown = nil
	}
}

// attrs returns a copy of a in the tokenizer's attribute slab, or nil
// for no attributes.
func (t *tokenizer) attrs(a []Attr) []Attr {
	if len(a) == 0 {
		return nil
	}
	out := t.attrSlab.take(len(a))
	copy(out, a)
	return out
}
