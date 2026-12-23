package pptxcli

import (
	"bytes"
	"encoding/json"
	"io"
	"strings"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/geom"
	"github.com/jhnoel/documentdriver/internal/opc"
	"github.com/jhnoel/documentdriver/internal/pptx/model"
	"github.com/jhnoel/documentdriver/internal/pptx/render"
	sharedrender "github.com/jhnoel/documentdriver/internal/render"
)

// renderCommand is the grammar and help of pptx render.
func renderCommand() *cli.Command {
	return &cli.Command{
		Name:    "render",
		Args:    []string{"deck.pptx"},
		Place:   slidePlace(),
		JSON:    true,
		Summary: "rasterise a slide to a PNG, with optional overlays",
		Flags: []cli.Flag{
			{Name: "slide", Value: "slideN", Help: "the slide (required)"},
			cli.OutFlag(),
			{Name: "overlay", Value: "ids,sites,glue", Help: "marks to draw"},
			{Name: "ids", Value: "ids", Help: "limit the marks to these objects and their descendants"},
			{Name: "scale", Value: "n", Help: "pixels per point (default 1.5)"},
		},
		Help: `Rasterises one slide through headless LibreOffice to the PNG named by -o
(required). Overlays are drawn in slide coordinates: ids tags each object
(dense slides get numbers, listed in the result's key), sites dots each
connection site with its index, glue rings each glued connector end. Marks
come from the read model, so site labels equal the indices ` + cli.Spell("pptx", "read") + `
--detail sites reports. The result says what was written: saved, px, size
(points), scale, hidden, key.`,
	}
}

// runRender rasterises one slide to a PNG and writes the JSON result.
func runRender(p *cli.Parsed, stdout io.Writer) error {
	deck, slide, out := p.Args[0], p.Get("slide"), p.Get("out")
	switch {
	case slide == "":
		err := cli.Errorf(cli.CodeUsage, "--slide", "render needs --slide")
		if p, d, openErr := model.Open(deck); openErr == nil {
			defer p.Close()
			err.Hint = slidesHint(d)
		}
		return err
	case out == "":
		return cli.Errorf(cli.CodeUsage, "--out", "render needs -o, the PNG to write")
	}
	scale := render.DefaultScale
	if p.Has("scale") {
		v, err := sharedrender.ParseScale(p.Get("scale"))
		if err != nil {
			return cli.Wrap(cli.CodeUsage, "--scale", err)
		}
		scale = v
	}
	var ids []string
	for id := range strings.SplitSeq(p.Get("ids"), ",") {
		if id = strings.TrimSpace(id); id != "" {
			if _, short, ok := strings.Cut(id, "/"); ok {
				id = short
			}
			ids = append(ids, id)
		}
	}
	ov, err := sharedrender.ParseOverlay(p.Get("overlay"))
	if err != nil {
		return cli.Wrap(cli.CodeUsage, "--overlay", err)
	}
	// The deck is opened first, so a file that is not one is
	// invalid_document, as from read, before LibreOffice is looked for.
	pkg, _, _, err := openDeck(deck)
	if err != nil {
		return err
	}
	if err := pkg.Close(); err != nil {
		return cli.Errorf(cli.CodeIO, "", "close the deck: %v", err)
	}
	r, err := render.New()
	if err != nil {
		return cli.Wrap(cli.CodeIO, "", err)
	}
	defer r.Close()
	res, err := r.Slide(deck, slide, render.Options{Scale: scale})
	if err != nil {
		return cli.Wrap(cli.CodeOperationFailed, "", err)
	}
	var key []render.KeyEntry
	if ov.IDs || ov.Sites || ov.Glue {
		marks, err := slideMarks(deck, res.Info.Part, ids)
		if err != nil {
			return cli.Wrap(cli.CodeOperationFailed, "", err)
		}
		key = render.Draw(res.Image, res.Info.W, res.Info.H, marks, ov)
	}
	var buf bytes.Buffer
	if err := render.EncodePNG(&buf, res.Image); err != nil {
		return err
	}
	if err := opc.WriteFile(out, buf.Bytes(), 0o644); err != nil {
		return cli.Wrap(cli.CodeIO, "--out", err)
	}
	b := res.Image.Bounds()
	result := sharedrender.Result{Saved: out, Px: [2]int{b.Dx(), b.Dy()}, Size: [2]json.Number{json.Number(geom.FormatNum(res.Info.W)), json.Number(geom.FormatNum(res.Info.H))}, Scale: scale, Hidden: res.Info.Hidden, Key: []sharedrender.KeyEntry{}}
	for _, k := range key {
		result.Key = append(result.Key, sharedrender.KeyEntry{N: k.N, ID: slide + "/" + k.ID})
	}
	j, err := cli.Marshal(result)
	if err != nil {
		return err
	}
	return p.WriteResult(stdout, j)
}
