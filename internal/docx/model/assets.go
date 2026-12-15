package model

import (
	"crypto/sha256"
	"encoding/hex"
	"maps"
	"slices"
	"strconv"
)

// AssetURL is the stable URL of an image part's bytes:
// "assets/<sha256 hex of b>.<ImageExt(part)>".
func AssetURL(part string, b []byte) string {
	s := sha256.Sum256(b)
	return "assets/" + hex.EncodeToString(s[:]) + "." + ImageExt(part)
}

// Asset is one image of a package as read lists it: the image parts
// whose bytes and extension are the same share one asset.
type Asset struct {
	// URL is the asset's stable URL (AssetURL), the same for every part
	// holding its bytes.
	URL string
	// Alias is the short name read's markup gives the image in an
	// <img src>: "assets/i<n>.<ext>", n counting the package's assets
	// from 1 in URL order. It names the image within this package only.
	Alias string
	// MIME and Size are the media type and byte count of the last of
	// Parts (in package order) to hold the bytes.
	MIME string
	Size int
	// Parts are the image parts holding the bytes, sorted.
	Parts []string
	// Data is the last part's bytes, when Assets was asked for them.
	Data []byte
}

// Assets lists the image parts of pkg (those ImageMIME names) as
// assets, in URL order, each with its alias (the one derivation of
// read's assets/iN names, which header.set and paragraph.replace
// resolve against the document): parts with identical bytes and
// extension share an asset, which takes the media type and size of the
// last of them, and its bytes too when payloads is set. A part that
// cannot be read is left out (pkg.Get notes it).
func Assets(pkg *Package, payloads bool) []Asset {
	byURL := map[string]*Asset{}
	for _, p := range pkg.Parts() {
		mime, ok := ImageMIME(p.Name)
		if !ok {
			continue
		}
		data, ok := pkg.Get(p.Name)
		if !ok {
			continue
		}
		url := AssetURL(p.Name, data)
		a := byURL[url]
		if a == nil {
			a = &Asset{URL: url}
			byURL[url] = a
		}
		a.MIME, a.Size = mime, len(data)
		a.Parts = append(a.Parts, p.Name)
		if payloads {
			a.Data = data
		}
	}
	urls := slices.Sorted(maps.Keys(byURL))
	out := make([]Asset, len(urls))
	for i, u := range urls {
		a := byURL[u]
		slices.Sort(a.Parts)
		a.Alias = "assets/i" + strconv.Itoa(i+1) + "." + ImageExt(u)
		out[i] = *a
	}
	return out
}

// AssetAliases maps the URL of each asset of pkg (Assets) to its alias.
func AssetAliases(pkg *Package) map[string]string {
	return Aliases(Assets(pkg, false))
}

// Aliases maps the URL of each of assets to its alias.
func Aliases(assets []Asset) map[string]string {
	out := make(map[string]string, len(assets))
	for _, a := range assets {
		out[a.URL] = a.Alias
	}
	return out
}
