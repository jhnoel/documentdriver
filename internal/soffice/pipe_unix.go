//go:build unix

package soffice

import (
	"crypto/md5" //nolint:gosec // G501: LibreOffice names its pipe by MD5; this is a name, not security
	"encoding/binary"
	"errors"
	"fmt"
	"net"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
	"unicode/utf16"
)

// installFlag is the soffice argument prefix that names the run's user
// profile; LibreOffice's IPC pipe is named from its value.
const installFlag = "-env:UserInstallation="

// pipeDirs are where LibreOffice's osl layer makes its pipe sockets: /tmp,
// else /var/tmp (osl/unx/pipe.cxx, PIPEDEFAULTPATH and PIPEALTERNATEPATH).
var pipeDirs = []string{"/tmp", "/var/tmp"}

// pipeName returns the name of the single-instance IPC pipe LibreOffice
// makes for the user installation URL install: OSL_PIPE_<uid>_ then
// SingleOfficeIPC_ and the MD5 of the URL's UTF-16LE code units, each
// byte in hex without a leading zero (desktop/source/app/officeipcthread.cxx,
// CreateMD5FromString). TestPipeName pins it to a name LibreOffice made.
func pipeName(install string) string {
	units := utf16.Encode([]rune(install))
	b := make([]byte, 0, 2*len(units))
	for _, u := range units {
		b = binary.LittleEndian.AppendUint16(b, u)
	}
	sum := md5.Sum(b) //nolint:gosec // G401: LibreOffice's pipe name, not security
	var sb strings.Builder
	sb.WriteString("OSL_PIPE_")
	sb.WriteString(strconv.Itoa(os.Getuid()))
	sb.WriteString("_SingleOfficeIPC_")
	for _, c := range sum {
		sb.WriteString(strconv.FormatUint(uint64(c), 16))
	}
	return sb.String()
}

// pipePaths returns the paths the pipe of install may have: for the URL
// as given and, for a file URL, with its directories' symbolic links
// resolved (LibreOffice names the pipe after the resolved path: on macOS
// a profile in the per-user temporary directory, under the /var symbolic
// link, gets the pipe of its path under /private), each
// in every directory of pipeDirs.
func pipePaths(install string) []string {
	urls := []string{install}
	if r := resolvedURL(install); r != "" && r != install {
		urls = append(urls, r)
	}
	var paths []string
	for _, u := range urls {
		name := pipeName(u)
		for _, d := range pipeDirs {
			paths = append(paths, filepath.Join(d, name))
		}
	}
	return paths
}

// resolvedURL returns the file URL install with the symbolic links of its
// longest existing ancestor resolved, or "" when install is not a file
// URL or cannot be resolved.
func resolvedURL(install string) string {
	raw, ok := strings.CutPrefix(install, "file://")
	if !ok {
		return ""
	}
	p, err := url.PathUnescape(raw)
	if err != nil || !filepath.IsAbs(p) {
		return ""
	}
	p = filepath.Clean(p)
	rest := ""
	for {
		if r, err := filepath.EvalSymlinks(p); err == nil {
			return "file://" + filepath.Join(r, rest)
		}
		parent := filepath.Dir(p)
		if parent == p {
			return ""
		}
		rest = filepath.Join(filepath.Base(p), rest)
		p = parent
	}
}

// runPipes returns the pipe paths of the run with args: none when args
// name no user installation or one whose value LibreOffice would expand
// first (a $ variable). A path where a live LibreOffice already listens
// belongs to another process with the same profile and is left out, so
// the run never removes it; a stale one is removed now.
func runPipes(args []string) ([]string, error) {
	var install string
	for _, a := range args {
		if v, ok := strings.CutPrefix(a, installFlag); ok {
			install = v
		}
	}
	if install == "" || strings.Contains(install, "$") {
		return nil, nil
	}
	var own []string
	for _, p := range pipePaths(install) {
		if live(p) {
			continue
		}
		if err := removeStale(p); err != nil {
			return nil, err
		}
		own = append(own, p)
	}
	return own, nil
}

// live reports whether path is a socket that accepts a connection.
func live(path string) bool {
	st, err := os.Lstat(path) //nolint:gosec // G703: path is /tmp or /var/tmp joined with the hex pipe name pipeName computes
	if err != nil || st.Mode()&os.ModeSocket == 0 {
		return false
	}
	c, err := net.DialTimeout("unix", path, time.Second) //nolint:gosec // G704: a local unix socket path pipeName computes, not a network address
	if err != nil {
		return false
	}
	_ = c.Close()
	return true
}

// removeStale removes path when it is a socket no process listens on.
// Anything else at path (a file, a directory, a live socket) is left
// alone.
func removeStale(path string) error {
	st, err := os.Lstat(path) //nolint:gosec // G703: path is /tmp or /var/tmp joined with the hex pipe name pipeName computes
	if err != nil || st.Mode()&os.ModeSocket == 0 || live(path) {
		return nil
	}
	if err := os.Remove(path); err != nil && !errors.Is(err, os.ErrNotExist) { //nolint:gosec // G703: path is /tmp or /var/tmp joined with the hex pipe name pipeName computes
		return fmt.Errorf("remove stale LibreOffice pipe: %w", err)
	}
	return nil
}
