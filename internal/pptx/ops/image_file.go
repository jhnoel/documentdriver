package ops

import (
	"bytes"
	"fmt"
	"io"
	"os"
)

// readImageFile returns the content of the local file name, which must be
// a regular file (or a link to one) of at most limit bytes. The kind is
// checked before the file is opened, since opening a pipe waits for its
// writer, and the limit holds for the bytes read, whatever size the file
// system states. A folder gives the file system's own error.
func readImageFile(name string, limit int64) ([]byte, error) {
	tooLarge := fmt.Errorf("%s holds more than %d bytes", name, limit)
	if st, err := os.Stat(name); err == nil && !st.IsDir() {
		if !st.Mode().IsRegular() {
			return nil, fmt.Errorf("%s is not a regular file", name)
		}
		if st.Size() > limit {
			return nil, tooLarge
		}
	}
	f, err := os.Open(name) //nolint:gosec // G304: the path is the caller's argument (library API), never a document-supplied name
	if err != nil {
		return nil, err
	}
	defer f.Close() //nolint:errcheck // errcheck: the file is only read
	var b bytes.Buffer
	if _, err := b.ReadFrom(io.LimitReader(f, limit+1)); err != nil {
		return nil, err
	}
	if int64(b.Len()) > limit {
		return nil, tooLarge
	}
	return b.Bytes(), nil
}
