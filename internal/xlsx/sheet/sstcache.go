package sheet

// Bounds of an SST's decoded items: an item of at least cachedItem bytes
// of markup is kept (a shorter one costs little to decode again), up to
// maxCached bytes of text, each item counting itemCost more.
const (
	cachedItem = 256
	maxCached  = 4 << 20
	itemCost   = 64
)

// sstItem is a decoded shared string: its text, and whether it has runs.
type sstItem struct {
	text string
	runs bool
}

// sstCache holds the long items decoded last, by index. It is emptied
// when the next one would pass maxCached.
type sstCache struct {
	items map[int]sstItem
	size  int
}

// add keeps item i, whose markup is span bytes long, within the bounds.
func (c *sstCache) add(i, span int, it sstItem) {
	size := len(it.text) + itemCost
	if span < cachedItem || size > maxCached {
		return
	}
	if c.items == nil || c.size+size > maxCached {
		c.items, c.size = map[int]sstItem{}, 0
	}
	c.items[i] = it
	c.size += size
}
