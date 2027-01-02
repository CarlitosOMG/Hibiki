//! Rasterize Unicode UI labels with Windows font fallback on a small, private DIB.
use std::{io, mem, ptr, slice};

use windows_sys::{
    Win32::{
        Foundation::{POINT, RECT},
        Graphics::Gdi::*,
    },
    w,
};

use super::super::{lyrics::Caption, player::Card};
use hibiki::player::{Hit, Player};

// COLORREF uses BGR byte order.
const INK: u32 = 0x231811;
const MINT: u32 = 0xd8ef74;
const WHITE: u32 = 0xfffaf6;
const QUIET: u32 = 0xcdbeb1;
const DISABLED: u32 = 0x796757;

pub(super) struct Bitmap {
    dc: HDC,
    image: HBITMAP,
    bits: *mut u8,
    card: Card,
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: The private DC owns all selections. Release them before
        // deleting the bitmap. GDI accepts a null handle on partial creation.
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.image);
        }
    }
}

impl Bitmap {
    pub fn new(card: Card) -> io::Result<Self> {
        // SAFETY: A top-down 32-bit BI_RGB DIB has no row padding. Layout bounds
        // the allocation and the image stays selected only into our memory DC.
        unsafe {
            let mut canvas = Self {
                dc: CreateCompatibleDC(0),
                image: 0,
                bits: ptr::null_mut(),
                card,
            };
            if canvas.dc == 0 {
                return Err(io::Error::last_os_error());
            }
            let mut info: BITMAPINFO = mem::zeroed();
            info.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = card.width as i32;
            info.bmiHeader.biHeight = -(card.height as i32);
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut data = ptr::null_mut();
            canvas.image = CreateDIBSection(canvas.dc, &info, DIB_RGB_COLORS, &mut data, 0, 0);
            if canvas.image == 0 || data.is_null() || SelectObject(canvas.dc, canvas.image) == 0 {
                return Err(io::Error::other("Cannot allocate player bitmap"));
            }
            canvas.bits = data.cast();
            // Initialize the reserved byte too, before the upload reads whole pixels.
            ptr::write_bytes(canvas.bits, 0, (card.width * card.height * 4) as usize);
            SelectObject(canvas.dc, GetStockObject(NULL_PEN));
            SelectObject(canvas.dc, GetStockObject(DC_BRUSH));
            SetBkMode(canvas.dc, TRANSPARENT as i32);
            Ok(canvas)
        }
    }

    fn block(&self, bounds: [i32; 4], diameter: i32, color: u32) {
        let [x, y, w, h] = bounds;
        // SAFETY: The DC owns a stock brush. GDI clips to the selected bitmap.
        unsafe {
            SetDCBrushColor(self.dc, color);
            if diameter == 0 {
                Rectangle(self.dc, x, y, x + w, y + h);
            } else {
                RoundRect(self.dc, x, y, x + w, y + h, diameter, diameter);
            }
        }
    }

    fn label(&self, text: &str, y: i32, height: i32, weight: u32, color: u32) {
        let px = |n| self.card.px(n);
        let rect = RECT {
            left: px(77),
            top: px(y),
            right: self.card.center(Hit::Previous) - px(25),
            bottom: px(y + height + 9),
        };
        self.text(text, rect, px(height), weight, color, DT_LEFT);
    }

    fn text(&self, text: &str, mut rect: RECT, height: i32, weight: u32, color: u32, align: u32) {
        // An empty Vec has a dangling sentinel, not a pointer to UTF-16
        // storage. Blank instrumental cues and the final preview are valid.
        if text.is_empty() {
            return;
        }
        // Both the media worker and local parser bound the input length.
        let units: Vec<_> = text.encode_utf16().collect();
        // SAFETY: DrawTextW reads the given UTF-16 count with DT_MODIFYSTRING
        // unset. Restore the previous font before releasing our owned HFONT.
        unsafe {
            let font = CreateFontW(
                -height,
                0,
                0,
                0,
                weight as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                0,
                0,
                ANTIALIASED_QUALITY.into(),
                0,
                w!("Segoe UI"),
            );
            if font == 0 {
                return;
            }
            let previous = SelectObject(self.dc, font);
            if previous != 0 {
                SetTextColor(self.dc, color);
                DrawTextW(
                    self.dc,
                    units.as_ptr(),
                    units.len() as i32,
                    &mut rect,
                    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | align,
                );
                SelectObject(self.dc, previous);
            }
            DeleteObject(font);
        }
    }

    fn triangle(&self, x: i32, y: i32, direction: i32, radius: i32, color: u32) {
        let dx = direction * radius;
        let vertices = [
            POINT {
                x: x - dx,
                y: y - radius,
            },
            POINT { x: x + dx, y },
            POINT {
                x: x - dx,
                y: y + radius,
            },
        ];
        // SAFETY: The three stack points stay live throughout Polygon.
        unsafe {
            SetDCBrushColor(self.dc, color);
            Polygon(self.dc, vertices.as_ptr(), 3);
        }
    }

    pub fn paint(&mut self, player: &Player, hover: Option<Hit>) -> io::Result<&[u8]> {
        let c = self.card;
        let px = |v| c.px(v);
        let mid = px(42);
        self.block([0, 0, c.width as i32, c.height as i32], 0, INK);
        // A fixed waveform marks the drag handle, even without a provider.
        self.block([px(16), px(16), px(52), px(52)], px(26), 0x493923);
        for (i, h) in [6, 12, 8, 16, 5].into_iter().enumerate() {
            self.block(
                [px(26 + i as i32 * 7), mid - px(h), px(4), px(2 * h)],
                px(4),
                MINT,
            );
        }
        self.label(&player.title, 15, 17, FW_SEMIBOLD, WHITE);
        self.label(&player.subtitle, 42, 13, FW_NORMAL, QUIET);
        for button in [Hit::Previous, Hit::Playback, Hit::Next, Hit::Menu] {
            let x = c.center(button);
            let active = player.command(button).is_some() || button == Hit::Menu;
            let hot = hover == Some(button) && active;
            if hot || button == Hit::Playback {
                let size = px(if button == Hit::Playback { 44 } else { 34 });
                let color = match (button, active, hot) {
                    (Hit::Playback, true, true) => 0xeaffab,
                    (Hit::Playback, true, false) => MINT,
                    _ => 0x473a2d,
                };
                self.block([x - size / 2, mid - size / 2, size, size], size, color);
            }
            let color = if !active {
                DISABLED
            } else if button == Hit::Playback {
                INK
            } else {
                WHITE
            };
            match button {
                Hit::Previous | Hit::Next => {
                    let sign = if button == Hit::Previous { -1 } else { 1 };
                    self.triangle(x - sign * px(2), mid, sign, px(7), color);
                    self.block(
                        [x + sign * px(7) - px(1), mid - px(7), px(3), px(14)],
                        0,
                        color,
                    );
                }
                Hit::Playback if player.playing => {
                    for off in [-6, 2] {
                        self.block([x + px(off), mid - px(8), px(4), px(16)], px(2), color);
                    }
                }
                Hit::Playback => self.triangle(x + px(2), mid, 1, px(8), color),
                Hit::Menu => {
                    for off in [-7, 0, 7] {
                        self.block(
                            [x + px(off) - px(2), mid - px(2), px(4), px(4)],
                            px(4),
                            color,
                        );
                    }
                }
                Hit::Drag => unreachable!(),
            }
        }
        self.pixels()
    }

    pub fn lyrics(&mut self, caption: &Caption, compact: bool) -> io::Result<&[u8]> {
        let card = self.card;
        let px = |n| card.px(n);
        self.block([0, 0, card.width as i32, card.height as i32], 0, INK);
        let row = |text: &str, top, bottom, font, weight, color| {
            let rect = RECT {
                left: px(20),
                top: px(top),
                right: card.width as i32 - px(20),
                bottom: px(bottom),
            };
            self.text(text, rect, px(font), weight, color, DT_CENTER);
        };
        if compact {
            row(&caption.current, 0, 84, 39, FW_SEMIBOLD, MINT);
        } else {
            row(&caption.heading, 5, 25, 12, FW_NORMAL, QUIET);
            row(&caption.current, 25, 57, 21, FW_SEMIBOLD, MINT);
            row(&caption.next, 57, 79, 14, FW_NORMAL, WHITE);
        }
        self.pixels()
    }

    fn pixels(&self) -> io::Result<&[u8]> {
        let c = self.card;
        // SAFETY: The memory DC and bitmap are private to this thread. Flush
        // batched writes before lending bytes, and prevent drawing until the
        // caller finishes uploading the top-down BGRX image.
        unsafe {
            if GdiFlush() == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(slice::from_raw_parts(
                self.bits,
                (c.width * c.height * 4) as usize,
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_cues_and_the_last_line_render_without_a_following_label() {
        let card = Card {
            x: 0,
            y: 0,
            width: 456,
            height: 84,
        };
        let mut bitmap = Bitmap::new(card).unwrap();
        for current in ["", "End"] {
            let caption = Caption {
                heading: String::new(),
                current: current.into(),
                next: String::new(),
            };
            let pixels = bitmap.lyrics(&caption, false).unwrap();
            assert_eq!(pixels.len(), 456 * 84 * 4);
        }

        // In a one-line window a future cue must never look active.
        let mut gap = Caption {
            heading: String::new(),
            current: String::new(),
            next: String::new(),
        };
        let blank = bitmap.lyrics(&gap, true).unwrap().to_vec();
        gap.next = "Upcoming".into();
        assert_eq!(bitmap.lyrics(&gap, true).unwrap(), blank);
        gap.current = gap.next.clone();
        assert_ne!(bitmap.lyrics(&gap, true).unwrap(), blank);
    }
}
