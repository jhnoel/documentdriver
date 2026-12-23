package main

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
)

// noticeSource is the directory, relative to the repository root, of the
// notices of what a Rust build contains; the names in licenseFiles that
// begin with rust/ are files of it, written by tools/licenses.sh, and
// those that begin with linux/ too, copied from the sources README.md names.
const noticeSource = "packaging/licenses"

// lockedCrate is a package of Cargo.lock that comes from outside the
// repository: only those have a source.
var lockedCrate = regexp.MustCompile(`(?m)^\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"\nsource = `)

// compilerVersion is the version rust-toolchain.toml pins.
var compilerVersion = regexp.MustCompile(`(?m)^channel = "([^"]+)"`)

// checkNotices checks that the packages carry the notices of what a Rust
// build at root contains: one of every outside crate in Cargo.lock, at its
// version, those of the pinned compiler's standard library, and every file
// of noticeSource/rust. The notice of the C library in the Linux programs
// must name the versions tools/rust-release.sh links.
func checkNotices(root string) error {
	lock, err := os.ReadFile(filepath.Join(root, "Cargo.lock")) //nolint:gosec // G304: a file of the repository
	if err != nil {
		return fmt.Errorf("read Cargo.lock: %w", err)
	}
	toolchain, err := os.ReadFile(filepath.Join(root, "rust-toolchain.toml")) //nolint:gosec // G304: a file of the repository
	if err != nil {
		return fmt.Errorf("read rust-toolchain.toml: %w", err)
	}
	var names []string
	base := filepath.Join(root, filepath.FromSlash(noticeSource))
	if err := filepath.WalkDir(filepath.Join(base, "rust"), func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		rel, err := filepath.Rel(base, p)
		names = append(names, filepath.ToSlash(rel))
		return err
	}); err != nil {
		return fmt.Errorf("list the notices: %w", err)
	}
	if err := checkGlibcNotice(root); err != nil {
		return err
	}
	var packed []string
	for _, l := range licenseFiles {
		packed = append(packed, l.Name)
	}
	return missingNotices(string(lock), string(toolchain), names, packed)
}

// glibcSources are the files of glibc's source, as tools/rust-release.sh
// names them. A release carries them because the Linux programs contain
// glibc, whose licence asks for it.
var glibcSources = []string{
	"glibc_2.31-0ubuntu9.18.debian.tar.xz",
	"glibc_2.31-0ubuntu9.18.dsc",
	"glibc_2.31.orig.tar.xz",
}

// linkedPackage is a package of tools/rust-release.sh whose files go into
// the Linux programs.
var linkedPackage = regexp.MustCompile(`/lib(?:c6|gcc-9)-dev_([^_"]+)_\$arch\.deb`)

// checkGlibcNotice checks that the notice of the C library names every
// version tools/rust-release.sh links and every file of glibcSources, and
// that the script fetches those.
func checkGlibcNotice(root string) error {
	script, err := os.ReadFile(filepath.Join(root, "tools", "rust-release.sh")) //nolint:gosec // G304: a file of the repository
	if err != nil {
		return fmt.Errorf("read the build script: %w", err)
	}
	notice, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(noticeSource), "linux", "NOTICE.md")) //nolint:gosec // G304: a file of the repository
	if err != nil {
		return fmt.Errorf("read the notice of glibc: %w", err)
	}
	return staleGlibcNotice(string(script), string(notice))
}

// staleGlibcNotice returns an error naming what script, the text of
// tools/rust-release.sh, and notice disagree about.
func staleGlibcNotice(script, notice string) error {
	linked := linkedPackage.FindAllStringSubmatch(script, -1)
	if len(linked) != 2 {
		return fmt.Errorf("tools/rust-release.sh names %d packages of the C library, want 2", len(linked))
	}
	var errs []error
	for _, m := range linked {
		if !strings.Contains(notice, m[1]) {
			errs = append(errs, fmt.Errorf("the notice of glibc does not name version %s", m[1]))
		}
	}
	for _, name := range glibcSources {
		if !strings.Contains(notice, name) || !strings.Contains(script, "/"+name) {
			errs = append(errs, fmt.Errorf("the notice of glibc or tools/rust-release.sh does not name %s", name))
		}
	}
	return errors.Join(errs...)
}

// missingNotices returns an error naming each notice that Cargo.lock and
// rust-toolchain.toml, given as text, ask for and names lacks, and each of
// names that no package carries.
func missingNotices(lock, toolchain string, names, packed []string) error {
	var errs []error
	for _, m := range lockedCrate.FindAllStringSubmatch(lock, -1) {
		if !slices.Contains(names, "rust/crates/"+m[1]+"-"+m[2]+".txt") {
			errs = append(errs, fmt.Errorf("%s has no notice of the crate %s %s; run tools/licenses.sh", noticeSource, m[1], m[2]))
		}
	}
	if n := strings.Count(lock, "\nsource = "); n != len(lockedCrate.FindAllString(lock, -1)) {
		errs = append(errs, fmt.Errorf("not all of the %d outside crates of Cargo.lock are understood", n))
	}
	if m := compilerVersion.FindStringSubmatch(toolchain); m == nil {
		errs = append(errs, errors.New("rust-toolchain.toml pins no compiler"))
	} else if !slices.Contains(names, "rust/"+m[1]+"/COPYRIGHT-library.html") {
		errs = append(errs, fmt.Errorf("%s has no notices of Rust %s's standard library; run tools/licenses.sh", noticeSource, m[1]))
	}
	for _, n := range names {
		if !slices.Contains(packed, n) {
			errs = append(errs, fmt.Errorf("licenseFiles lacks the notice %s", n))
		}
	}
	return errors.Join(errs...)
}
