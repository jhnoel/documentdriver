package read

import (
	"encoding/base64"

	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// assetManifest lists the package's image assets (model.Assets, in URL
// order): media type, size, the parts holding those bytes, and with
// payloads (assets read with theirs) a data: URL. aliased gives each
// asset's url as its alias (assets/iN.<ext>, the src read's markup
// shows) and its stable URL as asset_url; else url is the stable URL.
func assetManifest(assets []model.Asset, aliased, payloads bool) []any {
	out := make([]any, len(assets))
	for i, a := range assets {
		parts := make([]any, len(a.Parts))
		for j, p := range a.Parts {
			parts[j] = p
		}
		v := Object{"url": a.URL, "mime": a.MIME, "size": a.Size, "parts": parts}
		if aliased {
			v["url"], v["asset_url"] = a.Alias, a.URL
		}
		if payloads {
			v["data_url"] = "data:" + a.MIME + ";base64," + base64.StdEncoding.EncodeToString(a.Data)
		}
		out[i] = v
	}
	return out
}
