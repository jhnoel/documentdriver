// The glyph table in this file is derived from basicfont.Face7x13 in
// golang.org/x/image/font/basicfont (v0.48.0, data.go), whose bitmaps come
// from the Plan 9 Port font/fixed files based on the public-domain X11
// misc-fixed 7x13 font. It was extracted once; the generator is not kept.
// The basicfont source carries this licence:
//
// Copyright 2009 The Go Authors.
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are
// met:
//
//    * Redistributions of source code must retain the above copyright
// notice, this list of conditions and the following disclaimer.
//    * Redistributions in binary form must reproduce the above
// copyright notice, this list of conditions and the following disclaimer
// in the documentation and/or other materials provided with the
// distribution.
//    * Neither the name of Google LLC nor the names of its
// contributors may be used to endorse or promote products derived from
// this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
// "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
// LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
// A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
// OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
// SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
// LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
// DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
// THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
// (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

use crate::*;
use gostd::image::{Rgba, color::RGBA};

/// The 7x13 fixed font the overlay labels use: every glyph cell is 7 pixels
/// wide (6 drawn columns and one blank) and 13 high, with the baseline 11
/// rows down.
pub(crate) const FONT_ADVANCE: i64 = 7;

pub(crate) const FONT_WIDTH: i64 = 6;

pub(crate) const FONT_HEIGHT: i64 = 13;

/// drawText draws s with its first cell's top-left corner at (x, y) in c.
/// Characters outside printable ASCII draw as U+FFFD, as basicfont did.
pub(crate) fn draw_text(img: &mut Rgba, mut x: i64, y: i64, s: &str, c: RGBA) {
    for r in s.chars() {
        let g = match r {
            ' '..='~' => &GLYPH7X13[r as usize - 0x20],
            _ => &GLYPH7X13[95],
        };
        for (row, bits) in (0..).zip(g) {
            for col in 0..FONT_WIDTH {
                if bits & (0x80 >> col) != 0 {
                    set(img, x.wrapping_add(col), y.wrapping_add(row), c);
                }
            }
        }
        x = x.wrapping_add(FONT_ADVANCE);
    }
}

/// glyph7x13 holds the printable ASCII glyphs (0x20 to 0x7e) and then
/// U+FFFD, one byte per row with the leftmost column in the high bit.
pub(crate) static GLYPH7X13: [[u8; 13]; 96] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 16, 16, 16, 16, 16, 16, 16, 0, 16, 0, 0],
    [0, 0, 40, 40, 40, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 40, 40, 124, 40, 124, 40, 40, 0, 0, 0],
    [0, 0, 0, 16, 60, 80, 56, 20, 120, 16, 0, 0, 0],
    [0, 0, 68, 164, 72, 16, 16, 32, 72, 148, 136, 0, 0],
    [0, 0, 0, 0, 96, 144, 144, 96, 148, 136, 116, 0, 0],
    [0, 0, 16, 16, 16, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 8, 16, 16, 32, 32, 32, 16, 16, 8, 0, 0],
    [0, 0, 32, 16, 16, 8, 8, 8, 16, 16, 32, 0, 0],
    [0, 0, 0, 0, 72, 48, 252, 48, 72, 0, 0, 0, 0],
    [0, 0, 0, 0, 16, 16, 124, 16, 16, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 56, 48, 64, 0],
    [0, 0, 0, 0, 0, 0, 124, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 16, 56, 16, 0],
    [0, 0, 4, 4, 8, 8, 16, 32, 32, 64, 64, 0, 0],
    [0, 0, 48, 72, 132, 132, 132, 132, 132, 72, 48, 0, 0],
    [0, 0, 16, 48, 80, 16, 16, 16, 16, 16, 124, 0, 0],
    [0, 0, 120, 132, 132, 4, 8, 48, 64, 128, 252, 0, 0],
    [0, 0, 252, 4, 8, 16, 56, 4, 4, 132, 120, 0, 0],
    [0, 0, 8, 24, 40, 72, 136, 136, 252, 8, 8, 0, 0],
    [0, 0, 252, 128, 128, 184, 196, 4, 4, 132, 120, 0, 0],
    [0, 0, 56, 64, 128, 128, 184, 196, 132, 132, 120, 0, 0],
    [0, 0, 252, 4, 8, 16, 16, 32, 32, 64, 64, 0, 0],
    [0, 0, 120, 132, 132, 132, 120, 132, 132, 132, 120, 0, 0],
    [0, 0, 120, 132, 132, 140, 116, 4, 4, 8, 112, 0, 0],
    [0, 0, 0, 0, 16, 56, 16, 0, 0, 16, 56, 16, 0],
    [0, 0, 0, 0, 16, 56, 16, 0, 0, 56, 48, 64, 0],
    [0, 0, 4, 8, 16, 32, 64, 32, 16, 8, 4, 0, 0],
    [0, 0, 0, 0, 0, 252, 0, 0, 252, 0, 0, 0, 0],
    [0, 0, 64, 32, 16, 8, 4, 8, 16, 32, 64, 0, 0],
    [0, 0, 120, 132, 132, 4, 8, 16, 16, 0, 16, 0, 0],
    [0, 0, 120, 132, 132, 156, 164, 172, 148, 128, 120, 0, 0],
    [0, 0, 48, 72, 132, 132, 132, 252, 132, 132, 132, 0, 0],
    [0, 0, 248, 68, 68, 68, 120, 68, 68, 68, 248, 0, 0],
    [0, 0, 120, 132, 128, 128, 128, 128, 128, 132, 120, 0, 0],
    [0, 0, 248, 68, 68, 68, 68, 68, 68, 68, 248, 0, 0],
    [0, 0, 252, 128, 128, 128, 240, 128, 128, 128, 252, 0, 0],
    [0, 0, 252, 128, 128, 128, 240, 128, 128, 128, 128, 0, 0],
    [0, 0, 120, 132, 128, 128, 128, 156, 132, 140, 116, 0, 0],
    [0, 0, 132, 132, 132, 132, 252, 132, 132, 132, 132, 0, 0],
    [0, 0, 124, 16, 16, 16, 16, 16, 16, 16, 124, 0, 0],
    [0, 0, 28, 8, 8, 8, 8, 8, 8, 136, 112, 0, 0],
    [0, 0, 132, 136, 144, 160, 192, 160, 144, 136, 132, 0, 0],
    [0, 0, 128, 128, 128, 128, 128, 128, 128, 128, 252, 0, 0],
    [0, 0, 132, 204, 204, 180, 180, 132, 132, 132, 132, 0, 0],
    [0, 0, 132, 132, 196, 164, 148, 140, 132, 132, 132, 0, 0],
    [0, 0, 120, 132, 132, 132, 132, 132, 132, 132, 120, 0, 0],
    [0, 0, 248, 132, 132, 132, 248, 128, 128, 128, 128, 0, 0],
    [0, 0, 120, 132, 132, 132, 132, 132, 164, 148, 120, 4, 0],
    [0, 0, 248, 132, 132, 132, 248, 160, 144, 136, 132, 0, 0],
    [0, 0, 120, 132, 128, 128, 120, 4, 4, 132, 120, 0, 0],
    [0, 0, 124, 16, 16, 16, 16, 16, 16, 16, 16, 0, 0],
    [0, 0, 132, 132, 132, 132, 132, 132, 132, 132, 120, 0, 0],
    [0, 0, 132, 132, 132, 72, 72, 72, 48, 48, 48, 0, 0],
    [0, 0, 132, 132, 132, 132, 180, 180, 204, 204, 132, 0, 0],
    [0, 0, 132, 132, 72, 72, 48, 72, 72, 132, 132, 0, 0],
    [0, 0, 68, 68, 40, 40, 16, 16, 16, 16, 16, 0, 0],
    [0, 0, 252, 4, 8, 16, 48, 32, 64, 128, 252, 0, 0],
    [0, 120, 64, 64, 64, 64, 64, 64, 64, 64, 64, 120, 0],
    [0, 0, 64, 64, 32, 32, 16, 8, 8, 4, 4, 0, 0],
    [0, 120, 8, 8, 8, 8, 8, 8, 8, 8, 8, 120, 0],
    [0, 0, 16, 40, 68, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 252, 0],
    [0, 32, 16, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 120, 4, 124, 132, 140, 116, 0, 0],
    [0, 0, 128, 128, 128, 184, 196, 132, 132, 196, 184, 0, 0],
    [0, 0, 0, 0, 0, 120, 132, 128, 128, 132, 120, 0, 0],
    [0, 0, 4, 4, 4, 116, 140, 132, 132, 140, 116, 0, 0],
    [0, 0, 0, 0, 0, 120, 132, 252, 128, 132, 120, 0, 0],
    [0, 0, 56, 68, 64, 64, 240, 64, 64, 64, 64, 0, 0],
    [0, 0, 0, 0, 0, 116, 136, 136, 112, 128, 120, 132, 120],
    [0, 0, 128, 128, 128, 184, 196, 132, 132, 132, 132, 0, 0],
    [0, 0, 0, 16, 0, 48, 16, 16, 16, 16, 124, 0, 0],
    [0, 0, 0, 4, 0, 12, 4, 4, 4, 4, 68, 68, 56],
    [0, 0, 128, 128, 128, 136, 144, 224, 144, 136, 132, 0, 0],
    [0, 0, 48, 16, 16, 16, 16, 16, 16, 16, 124, 0, 0],
    [0, 0, 0, 0, 0, 104, 84, 84, 84, 84, 68, 0, 0],
    [0, 0, 0, 0, 0, 184, 196, 132, 132, 132, 132, 0, 0],
    [0, 0, 0, 0, 0, 120, 132, 132, 132, 132, 120, 0, 0],
    [0, 0, 0, 0, 0, 184, 196, 132, 196, 184, 128, 128, 128],
    [0, 0, 0, 0, 0, 116, 140, 132, 140, 116, 4, 4, 4],
    [0, 0, 0, 0, 0, 184, 68, 64, 64, 64, 64, 0, 0],
    [0, 0, 0, 0, 0, 120, 132, 96, 24, 132, 120, 0, 0],
    [0, 0, 0, 64, 64, 240, 64, 64, 64, 68, 56, 0, 0],
    [0, 0, 0, 0, 0, 132, 132, 132, 132, 140, 116, 0, 0],
    [0, 0, 0, 0, 0, 68, 68, 68, 40, 40, 16, 0, 0],
    [0, 0, 0, 0, 0, 68, 68, 84, 84, 84, 40, 0, 0],
    [0, 0, 0, 0, 0, 132, 72, 48, 48, 72, 132, 0, 0],
    [0, 0, 0, 0, 0, 132, 132, 132, 140, 116, 4, 132, 120],
    [0, 0, 0, 0, 0, 252, 8, 16, 32, 64, 252, 0, 0],
    [0, 28, 32, 32, 32, 16, 96, 16, 32, 32, 32, 28, 0],
    [0, 0, 16, 16, 16, 16, 16, 16, 16, 16, 16, 0, 0],
    [0, 112, 8, 8, 8, 16, 12, 16, 8, 8, 8, 112, 0],
    [0, 0, 36, 84, 72, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 56, 108, 84, 116, 108, 108, 124, 108, 56, 0, 0],
];
