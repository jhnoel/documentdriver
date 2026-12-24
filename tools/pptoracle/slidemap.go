package main

import (
	"archive/zip"
	"encoding/xml"
	"errors"
	"fmt"
	"io"
	"path"
	"strings"
)

// maxPart bounds the bytes read of one part of a deck.
const maxPart = 64 << 20

// presentation is what the tool reads of presentation.xml, in either
// conformance class: the slides' relationship ids, in order.
type presentation struct {
	Slides []struct {
		Attrs []xml.Attr `xml:",any,attr"`
	} `xml:"sldIdLst>sldId"`
}

// relationship is one entry of a relationships part.
type relationship struct {
	ID     string `xml:"Id,attr"`
	Type   string `xml:"Type,attr"`
	Target string `xml:"Target,attr"`
}

// relID returns the r:id of a slide's attributes in either conformance
// class; its other id has no namespace.
func relID(attrs []xml.Attr) (string, bool) {
	for _, a := range attrs {
		if a.Name.Local == "id" && strings.HasSuffix(a.Name.Space, "/relationships") {
			return a.Value, true
		}
	}
	return "", false
}

// readPart decodes the part name of the package into v. Part names do not
// differ by case.
func readPart(z *zip.Reader, name string, v any) error {
	for _, f := range z.File {
		if !strings.EqualFold("/"+f.Name, name) {
			continue
		}
		r, err := f.Open()
		if err != nil {
			return fmt.Errorf("%s: %w", name, err)
		}
		err = xml.NewDecoder(io.LimitReader(r, maxPart)).Decode(v)
		if err = errors.Join(err, r.Close()); err != nil {
			return fmt.Errorf("%s: %w", name, err)
		}
		return nil
	}
	return fmt.Errorf("%s: no such part", name)
}

// relationships returns the relationships of the part name ("/" is the
// package), each target as a part name.
func relationships(z *zip.Reader, name string) ([]relationship, error) {
	dir, base := path.Split(name)
	var doc struct {
		List []relationship `xml:"Relationship"`
	}
	if err := readPart(z, dir+"_rels/"+base+".rels", &doc); err != nil {
		return nil, err
	}
	for i, r := range doc.List {
		if !strings.HasPrefix(r.Target, "/") {
			doc.List[i].Target = path.Join(dir, r.Target)
		}
	}
	return doc.List, nil
}

// slidePartName turns "slide3", "slides/slide3.xml" or
// "/ppt/slides/slide3.xml" into the part name "/ppt/slides/slide3.xml".
// Absolute names are returned unchanged.
func slidePartName(s string) string {
	s = strings.TrimSpace(s)
	if strings.HasPrefix(s, "/") {
		return s
	}
	if !strings.HasSuffix(s, ".xml") {
		s += ".xml"
	}
	if !strings.Contains(s, "/") {
		s = "slides/" + s
	}
	return "/ppt/" + s
}

// slideOrder returns the slide part names of the deck at file in
// presentation order, as listed by presentation.xml's sldIdLst.
func slideOrder(file string) (out []string, err error) {
	z, err := zip.OpenReader(file)
	if err != nil {
		return nil, err
	}
	defer func() { err = errors.Join(err, z.Close()) }()
	pkgRels, err := relationships(&z.Reader, "/")
	if err != nil {
		return nil, err
	}
	var name string
	for _, r := range pkgRels {
		if name == "" && strings.HasSuffix(r.Type, "/officeDocument") {
			name = r.Target
		}
	}
	if name == "" {
		return nil, fmt.Errorf("%s: no officeDocument relationship", file)
	}
	var pres presentation
	if err := readPart(&z.Reader, name, &pres); err != nil {
		return nil, err
	}
	rels, err := relationships(&z.Reader, name)
	if err != nil {
		return nil, err
	}
	targets := map[string]string{}
	for _, r := range rels {
		targets[r.ID] = r.Target
	}
	for _, sld := range pres.Slides {
		rid, ok := relID(sld.Attrs)
		if !ok {
			return nil, fmt.Errorf("%s: sldId without r:id", name)
		}
		target, ok := targets[rid]
		if !ok {
			return nil, fmt.Errorf("%s: sldId r:id %q has no relationship", name, rid)
		}
		out = append(out, target)
	}
	return out, nil
}

// slideIndex maps a slide part ("slide3") to its 1-based position in the
// presentation's slide list.
func slideIndex(path, slide string) (int, error) {
	order, err := slideOrder(path)
	if err != nil {
		return 0, err
	}
	want := strings.ToLower(slidePartName(slide))
	for i, name := range order {
		if strings.ToLower(name) == want {
			return i + 1, nil
		}
	}
	return 0, fmt.Errorf("%s: %s is not in the slide list", path, slide)
}

// partBase returns "slide3" for "/ppt/slides/slide3.xml".
func partBase(name string) string {
	name = name[strings.LastIndex(name, "/")+1:]
	return strings.TrimSuffix(name, ".xml")
}

// slidesHidden reports, for each slide part in order, whether the slide
// is hidden (p:sld show="0").
func slidesHidden(file string, order []string) (out []bool, err error) {
	z, err := zip.OpenReader(file)
	if err != nil {
		return nil, err
	}
	defer func() { err = errors.Join(err, z.Close()) }()
	out = make([]bool, len(order))
	for i, name := range order {
		var sld struct {
			Show string `xml:"show,attr"`
		}
		if err := readPart(&z.Reader, name, &sld); err != nil {
			return nil, err
		}
		out[i] = sld.Show == "0" || sld.Show == "false"
	}
	return out, nil
}
