package render

import "encoding/binary"

// maxScanBlocks bounds the 8 by 8 blocks the scans of one JPEG picture
// visit in all. A progressive picture has about 10 scans; the largest
// Rasterise draws (maxImagePixels) may have more than 40 of one full
// component each, one of a megapixel more than 2,000.
const maxScanBlocks = 1 << 25

// tooManyScans reports whether data is a JPEG whose scans visit more
// than maxScanBlocks blocks in all, read from its markers alone. It
// walks the segments as the decoder does; what the decoder refuses is
// left to it.
func tooManyScans(data []byte) bool {
	if len(data) < 2 || data[0] != 0xff || data[1] != 0xd8 {
		return false
	}
	var units, blocks int64
	var perUnit [256]int64 // by component id: its blocks in one MCU
	for i := 2; i+1 < len(data); {
		m := data[i+1]
		if data[i] != 0xff || m == 0 || m == 0xff {
			i++ // entropy-coded data or fill
			continue
		}
		i += 2
		if m >= 0xd0 && m <= 0xd7 {
			continue
		}
		if m == 0xd9 || i+2 > len(data) {
			return false
		}
		n := int(binary.BigEndian.Uint16(data[i:]))
		if n < 2 || i+n > len(data) {
			return false
		}
		seg := data[i+2 : i+n]
		i += n
		switch {
		case m >= 0xc0 && m <= 0xc2:
			if len(seg) < 6 || len(seg) != 6+3*int(seg[5]) {
				return false
			}
			units = frameUnits(seg, &perUnit)
		case m == 0xda && len(seg) > 0:
			for k := 1; k < 1+2*int(seg[0]) && k < len(seg); k += 2 {
				blocks += units * perUnit[seg[k]]
			}
			if blocks > maxScanBlocks {
				return true
			}
		}
	}
	return false
}

// frameUnits returns the number of MCUs of the frame whose header is
// seg (its length already checked), and sets each component's blocks in
// one of them. The sampling factors of a single component do not count.
func frameUnits(seg []byte, perUnit *[256]int64) int64 {
	maxH, maxV := int64(1), int64(1)
	for c := 6; c < len(seg); c += 3 {
		h, v := int64(seg[c+1]>>4), int64(seg[c+1]&0x0f) //nolint:gosec // G602: the caller checked that len(seg) is 6 plus 3 for each component
		if seg[5] == 1 {
			h, v = 1, 1
		}
		maxH, maxV = max(maxH, h), max(maxV, v)
		perUnit[seg[c]] = h * v
	}
	height, width := int64(binary.BigEndian.Uint16(seg[1:])), int64(binary.BigEndian.Uint16(seg[3:]))
	return ((width + 8*maxH - 1) / (8 * maxH)) * ((height + 8*maxV - 1) / (8 * maxV))
}
