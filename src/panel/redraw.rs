use super::*;

// One UI thread, one panel. Never keep a display-sized allocation at rest.
thread_local! { static CACHE:Cell<Option<Buffer>>=const { Cell::new(None) }; }
pub(super) struct Buffer {
    pub dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    size: (i32, i32),
    pub fonts: Vec<(i32, i32, HFONT)>,
}
// GDI+ and our own code write straight into this memory. With a device bitmap,
// every antialiased shape copies its pixels out and back.
pub unsafe fn bitmap(dc: HDC, w: i32, h: i32) -> (HBITMAP, *mut u32) {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    (bitmap, bits.cast())
}
impl Buffer {
    pub unsafe fn take(w: i32, h: i32) -> Option<Self> {
        if let Some(b) = CACHE.take().filter(|b| b.size == (w, h)) {
            return Some(b);
        }
        let display = GetDC(null_mut());
        if display.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(display);
        let (bitmap, _) = bitmap(dc, w, h);
        ReleaseDC(null_mut(), display);
        let previous = if dc.is_null() || bitmap.is_null() {
            null_mut()
        } else {
            SelectObject(dc, bitmap)
        };
        if previous.is_null() {
            DeleteDC(dc);
            DeleteObject(bitmap);
            return None;
        }
        Some(Self {
            dc,
            bitmap,
            previous,
            size: (w, h),
            fonts: Vec::with_capacity(12),
        })
    }
    pub fn keep(self) {
        CACHE.set(Some(self));
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
            for (_, _, font) in self.fonts.drain(..) {
                DeleteObject(font);
            }
        }
    }
}
pub fn release() {
    CACHE.set(None);
}

// Preserve gaps between controls (for example, a tile and its right-aligned
// hint). The destination DC clips the final copy to this same update region.
pub struct Damage {
    pub bounds: RECT,
    region: HRGN,
}
impl Damage {
    pub fn rect(bounds: RECT) -> Self {
        Self {
            bounds,
            region: null_mut(),
        }
    }
    pub unsafe fn pending(win: HWND) -> Self {
        let mut d = Self::rect(RECT::default());
        d.region = CreateRectRgn(0, 0, 0, 0);
        if !d.region.is_null() && GetUpdateRgn(win, d.region, 0) != COMPLEXREGION {
            DeleteObject(d.region);
            d.region = null_mut();
        }
        d
    }
    fn add(&mut self, r: RECT) {
        unsafe {
            let prev = self.bounds;
            if IsRectEmpty(&prev) != 0 {
                self.bounds = r;
                return;
            }
            if EqualRect(&r, &prev) != 0 && self.region.is_null() {
                return;
            }
            UnionRect(&mut self.bounds, &prev, &r);
            if self.region.is_null() {
                self.region = CreateRectRgnIndirect(&prev);
            }
            let other = CreateRectRgnIndirect(&r);
            if other.is_null()
                || self.region.is_null()
                || CombineRgn(self.region, self.region, other, RGN_OR) == 0
            {
                DeleteObject(self.region);
                self.region = null_mut();
            }
            DeleteObject(other);
        }
    }
    pub unsafe fn intersects(&self, r: RECT) -> bool {
        if self.region.is_null() {
            r.left < self.bounds.right
                && r.right > self.bounds.left
                && r.top < self.bounds.bottom
                && r.bottom > self.bounds.top
        } else {
            RectInRegion(self.region, &r) != 0
        }
    }
}
impl Drop for Damage {
    fn drop(&mut self) {
        if !self.region.is_null() {
            unsafe {
                DeleteObject(self.region);
            }
        }
    }
}

impl Layout {
    fn pixels_for(self, Area(id, x, y, w, h): Area, right: bool, split: i32, lift: i32) -> RECT {
        let (a, b) = self.offset(right, split);
        let (x, y) = (x + a, y + b + lift);
        let (pw, ph) = self.pixels;
        // Include focus outlines, press insets and fractional-DPI antialiasing.
        let pad = match id {
            30..=39 => 4,
            0 if h == 22 => 1,
            _ => 5,
        };
        RECT {
            left: ((x - pad) * pw / self.width - 1).max(0),
            top: ((y - pad) * ph / self.height - 1).max(0),
            right: ((x + w + pad) * pw / self.width + if pad == 4 { 1 } else { 2 }).min(pw),
            bottom: ((y + h + pad) * ph / self.height + 2).min(ph),
        }
    }
    fn control_rect(self, ui: Panel, id: usize) -> Option<RECT> {
        if (13..=15).contains(&id) {
            let Area(_, x, y, w, h) = self.caption_button(id, ui);
            return Some(RECT {
                left: x - 6,
                top: y - 6,
                right: x + w + 6,
                bottom: y + h + 6,
            });
        }
        let a = self.controls().find(|a| a.0 == id)?;
        let (right, split) = Self::side(ui, a);
        Some(self.pixels_for(extent(a, self.extra()), right, split, self.lift(id)))
    }
    pub fn damage(self, ui: Panel, ids: impl IntoIterator<Item = usize>, hints: bool) -> Damage {
        let mut out = Damage::rect(RECT::default());
        let mut add = |r: RECT| out.add(r);
        let all = full(self.pixels.0, self.pixels.1);
        for slot in ids {
            let id = match slot {
                0 => continue,
                116..=118 | 124 => return Damage::rect(all),
                120..=123 => {
                    add(self.pixels_for(Area(0, 12 + self.extra() / 2, 68, 356, 214), false, 0, 0));
                    continue;
                }
                113..=115 => slot - 3,
                119 => 40 + STATE.get().frame.style.color,
                241..=250 => 30 + slot - 241,
                125 => 103,
                126 => {
                    if ui.tour.step > 0 {
                        add(self.pixels_for(
                            Area(0, 18 + self.extra() / 2, 413, 344, 52),
                            true,
                            240,
                            0,
                        ));
                    } else {
                        add(self.pixels_for(
                            Area(0, 16, 95, 348 + self.extra(), 42),
                            false,
                            0,
                            self.lift(20),
                        ));
                    }
                    continue;
                }
                127 => continue,
                settings::SLOT..=254 => settings::RESTORE + slot - settings::SLOT,
                HEADER => {
                    add(self.pixels_for(Area(0, 65, 33, 134, 20), false, 0, self.lift(tour::HELP)));
                    continue;
                }
                PREVIEW => {
                    if self.wide {
                        add(self.pixels_for(
                            Area(0, 12, 248, 356 + self.extra(), self.preview_height()),
                            true,
                            240,
                            self.lift(tour::HELP),
                        ));
                    }
                    continue;
                }
                128.. => slot - 128,
                _ => slot,
            };
            if let Some(r) = self.control_rect(ui, id) {
                add(r);
            }
            if hints && !ui.shortcuts && ui.tour.step == 0 {
                let (y, lift) = match id {
                    20..=25 => (72, self.lift(20)),
                    30..=39 => (149, self.lift(30) - self.guide_padding()),
                    40..=49 => (284, self.lift(40)),
                    _ => continue,
                };
                add(self.pixels_for(Area(0, 120 + self.extra(), y, 240, 22), false, 0, lift));
            }
        }
        out
    }
}
pub unsafe fn invalidate(ids: impl IntoIterator<Item = usize>, hints: bool) {
    let ui = UI.get();
    let win = ui.window;
    let mut r = RECT::default();
    if win.is_null()
        || IsIconic(win) != 0
        || GetClientRect(win, &mut r) == 0
        || r.right <= 0
        || r.bottom <= 0
    {
        return;
    }
    let dirty = Layout::new(r.right, r.bottom).damage(ui, ids, hints);
    if !dirty.region.is_null() {
        InvalidateRgn(win, dirty.region, 0);
    } else if IsRectEmpty(&dirty.bounds) == 0 {
        InvalidateRect(win, &dirty.bounds, 0);
    }
}
pub fn full(w: i32, h: i32) -> RECT {
    RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    }
}
pub fn extent(a: Area, extra: i32) -> Area {
    match a {
        Area(id @ 110..=112, _, y, _, h) => Area(id, 16, y, 348 + extra, h),
        _ => a,
    }
}
