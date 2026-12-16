package model

import "maps"

// maxOriginSets bounds the origin maps one walk keeps for sharing, so
// the search in shareOrigins stays constant per object.
const maxOriginSets = 32

// shareOrigins makes a finished object's Origins the walk's one copy of
// that map when an earlier object of the page has the same origins: a
// page's shapes have few distinct sets, and a map per object was an
// eighth of BuildPage's live heap. Origins is not written after this.
func (w *walker) shareOrigins(o *Object) {
	if len(o.Origins) == 0 {
		return
	}
	for _, have := range w.origins {
		if maps.Equal(have, o.Origins) {
			o.Origins = have
			return
		}
	}
	if len(w.origins) < maxOriginSets {
		w.origins = append(w.origins, o.Origins)
	}
}
