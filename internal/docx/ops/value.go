package ops

// kind is a canonical JSON value's kind (CanonicalJSON). A number is an
// unsigned integer, a negative integer or a float.
type kind uint8

const (
	kNull kind = iota
	kBool
	kU64
	kI64
	kF64
	kString
	kArray
	kObject
)

// value is one JSON value of a plan's canonical form. Plans are read by
// the shared parser (internal/cli), never into this type.
type value struct {
	kind kind
	b    bool
	u    uint64
	i    int64
	f    float64
	s    string
	a    []*value
	m    []member
}

// member is one object entry.
type member struct {
	key string
	val *value
}

// isHexDigit reports whether byte c is a hex digit.
func isHexDigit(c byte) bool {
	return '0' <= c && c <= '9' || 'a' <= c && c <= 'f' || 'A' <= c && c <= 'F'
}
