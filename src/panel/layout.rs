use super::*;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub width: i32,
    pub height: i32,
    pub wide: bool,
    pub(super) pixels: (i32, i32),
    column: i32,
    top: i32,
}
impl Layout {
    pub fn new(w: i32, h: i32) -> Self {
        let win = UI.get().window;
        let dpi = if win.is_null() {
            96
        } else {
            unsafe { GetDpiForWindow(win) }.max(96)
        };
        Self::at_dpi(w, h, dpi)
    }
    pub fn at_dpi(w: i32, h: i32, dpi: u32) -> Self {
        let wide = w * 5 >= h * 6;
        let (lw, lh) = if wide { (760, 380) } else { (W, H) };
        let (mw, mh) = if wide { (1400., 800.) } else { (700., 900.) };
        let fit = (w as f64 / lw as f64).min(h as f64 / lh as f64);
        let scale = fit.min((dpi as f64 / 64.).max(w as f64 / mw).max(h as f64 / mh));
        let width = lw.max((w as f64 / scale).round() as i32);
        let height = lh.max((h as f64 / scale).round() as i32);
        Self {
            width,
            height,
            wide,
            pixels: (w, h),
            column: if wide { width / 2 } else { width },
            top: (height - lh) / 2,
        }
    }
    pub(super) fn offset(self, right: bool, split: i32) -> (i32, i32) {
        if self.wide && right {
            (self.column, self.top - split)
        } else {
            (0, self.top)
        }
    }
    pub fn preview_height(self) -> i32 {
        104 + self.spacing(110) + self.top
    }
    pub fn extra(self) -> i32 {
        self.column - W
    }
    // Spread spare height between groups while keeping the header and footer anchored.
    fn spacing(self, id: usize) -> i32 {
        let percent = match id {
            tour::HELP | settings::OPEN => 0,
            // Pages keep their rows under the title and their buttons at the bottom.
            50..=61 | 91..=96 => 0,
            settings::BACK | 105 | 106 => 100,
            20..=25 => {
                if self.wide {
                    18
                } else {
                    10
                }
            }
            30..=34 => {
                if self.wide {
                    44
                } else {
                    21
                }
            }
            35..=39 => {
                if self.wide {
                    73
                } else {
                    27
                }
            }
            40..=49 => {
                if self.wide {
                    100
                } else {
                    39
                }
            }
            110..=112 => {
                if self.wide {
                    53 + 5 * (id as i32 - 110)
                } else {
                    55 + 6 * (id as i32 - 110)
                }
            }
            1 | 103 => {
                if self.wide {
                    83
                } else {
                    82
                }
            }
            10 | 102 | 104 => 100,
            _ => return 0,
        };
        (self.height - if self.wide { 380 } else { H }) * percent / 100 - self.top
    }
    pub fn guide_padding(self) -> i32 {
        ((self.spacing(35) - self.spacing(30)) / 2).min(32)
    }
    pub fn lift(self, id: usize) -> i32 {
        self.spacing(id)
            + match id {
                30..=34 => self.guide_padding(),
                35..=39 => -self.guide_padding(),
                _ => 0,
            }
    }
    // Distribute available width without stretching type, swatches or icons.
    pub fn area(self, Area(id, mut x, y, mut w, h): Area) -> Area {
        let e = self.extra();
        let split = |i: i32, n: i32| (e * i + n / 2) / n;
        match id {
            20..=25 | 30..=39 => {
                let (i, n) = if id < 30 {
                    (id as i32 - 20, 6)
                } else {
                    ((id as i32 - 30) % 5, 5)
                };
                x += split(i, n);
                w += split(i + 1, n) - split(i, n);
            }
            40..=49 => {
                let i = id as i32 - 40;
                x += split(i, 10);
                w += split(i + 1, 10) - split(i, 10);
            }
            50..=61 | 91..=96 | 110..=112 => w += e,
            10 => w += split(1, 3),
            104 => {
                x += split(1, 3);
                w += split(2, 3) - split(1, 3);
            }
            102 => {
                x += split(2, 3);
                w += e - split(2, 3);
            }
            1 => w += split(1, 3),
            97 | 103 | 106 => x += e,
            // The split view has no window buttons above this column.
            settings::OPEN => x += e + if self.wide { 130 } else { 0 },
            70 => x += e,
            71..=75 => x += e / 2,
            _ => {}
        }
        match id {
            30..=34 => Area(id, x, y - self.guide_padding(), w, h + self.guide_padding()),
            35..=39 => Area(id, x, y, w, h + self.guide_padding()),
            _ => Area(id, x, y, w, h),
        }
    }
    pub fn controls(self) -> impl Iterator<Item = Area> {
        areas().map(move |a| self.area(a))
    }
    pub fn hit(self, x: i32, y: i32) -> usize {
        self.controls()
            .find(|&Area(_, a, b, w, h)| x >= a && x < a + w && y >= b && y < b + h)
            .map_or(0, |a| a.0)
    }
    // Which column a control uses in the split view, and the height it splits at.
    pub fn side(ui: Panel, Area(id, _, y, _, _): Area) -> (bool, i32) {
        if ui.settings {
            (id >= 94, 216)
        } else if ui.shortcuts {
            (id >= 56, 216)
        } else if ui.tour.step > 0 {
            (id != tour::SKIP, 240)
        } else {
            (y >= 350, 240)
        }
    }
    pub fn point(self, px: i32, py: i32, ui: Panel) -> (i32, i32) {
        let x = px * self.width / self.pixels.0;
        let y = py * self.height / self.pixels.1 - self.top;
        let right = self.wide && (x >= self.column || ui.pressed >= 110);
        let x = if right { x - self.column } else { x };
        for a in self.controls() {
            let (side, split) = Self::side(ui, a);
            if self.wide && side != right {
                continue;
            }
            let local = y - self.lift(a.0) + if right { split } else { 0 };
            if (a.2..a.2 + a.4).contains(&local) {
                return (x, local);
            }
        }
        (x, -1)
    }
}
#[test]
fn dpi_limits() {
    for dpi in [96, 144, 192] {
        for (w, h) in [
            (320, 506),
            (380, 600),
            (700, 600),
            (720, 600),
            (760, 380),
            (1920, 1080),
            (3840, 2160),
        ] {
            let l = Layout::at_dpi(w, h, dpi);
            assert!(l.width >= 380 && l.height >= 380);
            assert_eq!(l.wide, w * 5 >= h * 6);
            assert!((l.width * h - l.height * w).abs() <= w + h);
        }
    }
    let layout = Layout::at_dpi(1920, 1080, 96);
    assert_eq!((layout.width, layout.height), (1280, 720));
}
impl Canvas {
    pub(super) unsafe fn origin(&self, right: bool, split: i32, dy: i32) {
        let (x, y) = self.1.offset(right, split);
        SetWindowOrgEx(self.0, -x, -y - dy, null_mut());
    }
    // A schematic of the primary display. No screenshots or capture APIs.
    pub(super) unsafe fn preview(&self, mut f: Frame, w: i32, h: i32, color: u32) {
        let [l, t, r, b] = f.bounds(w, h);
        let extra = self.1.extra();
        let stacked = self.1.height >= 480;
        let available = self.1.preview_height();
        let (max_w, max_h, cx, top) = if stacked {
            (320, (available - 81).clamp(28, 180), 190 + extra / 2, 297)
        } else {
            (
                (144 + extra / 2).min(240),
                (available - 30).min(108),
                94 + extra / 4,
                248 + (available - (available - 30).min(108)) / 2,
            )
        };
        let scale = (max_w as f32 / w as f32).min(max_h as f32 / h as f32);
        let map = |n: i32| (n as f32 * scale).round() as i32;
        let x = cx - map(w) / 2;
        let y = top + (max_h - map(h)) / 2;
        self.glass(Area(0, x - 4, y - 4, map(w) + 8, map(h) + 8), 8, BG);
        let (sx, sy, sw, sh) = (x + map(l), y + map(t), map(r - l).max(4), map(b - t).max(4));
        self.block(Area(0, sx, sy, sw, sh), 1, motion::mix(BG, color, 0.16));
        self.guide_icon(Area(0, sx, sy, sw, sh), f.grid, color);
        if stacked {
            let ty = top + max_h + 6;
            self.text(
                Area(0, 20, ty, 162 + extra / 2, 22),
                RATIOS[f.ratio].0,
                14,
                700,
                TEXT,
                DT_LEFT,
            );
            self.text(
                Area(0, 186 + extra / 2, ty, 174 + extra / 2, 22),
                GRIDS[f.grid],
                14,
                700,
                color,
                DT_RIGHT,
            );
            return;
        }
        self.text(
            Area(
                0,
                180 + extra / 2,
                top + max_h / 2 - 13,
                183 + extra / 2,
                28,
            ),
            RATIOS[f.ratio].0,
            18,
            700,
            TEXT,
            DT_LEFT,
        );
        self.text(
            Area(
                0,
                180 + extra / 2,
                top + max_h / 2 + 13,
                183 + extra / 2,
                22,
            ),
            GRIDS[f.grid],
            15,
            600,
            color,
            DT_LEFT,
        );
    }
}

// Keep glyphs out of the supersampling pass. Hint them on the final pixel grid.
pub(super) struct Label {
    bounds: RECT,
    text: Vec<u16>,
    size: i32,
    weight: i32,
    color: u32,
    align: u32,
}
impl Label {
    fn scale(&self) -> i32 {
        match self.size {
            0..=20 => 3,
            21..=36 => 2,
            _ => 1,
        }
    }
    pub fn new(
        c: &Canvas,
        Area(_, x, y, w, h): Area,
        label: &str,
        px: i32,
        weight: u32,
        color: u32,
        align: u32,
    ) -> Self {
        let mut corners = [POINT { x, y }, POINT { x: x + w, y: y + h }];
        unsafe {
            LPtoDP(c.0, corners.as_mut_ptr(), 2);
        }
        let bounds = RECT {
            left: corners[0].x,
            top: corners[0].y,
            right: corners[1].x,
            bottom: corners[1].y,
        };
        let size = (((px + 1) * c.1.pixels.1 + c.1.height / 2) / c.1.height).max(10);
        Self {
            bounds,
            text: wide(label),
            size,
            weight: if weight >= 600 { 700 } else { 400 },
            color,
            align,
        }
    }
    // Find the largest font size that fits, and the space the text takes in it.
    unsafe fn fit(
        &self,
        dc: HDC,
        face: &[u16],
        fonts: &mut Vec<(i32, i32, HFONT)>,
    ) -> Option<(HFONT, SIZE)> {
        for size in (9..=self.size).rev() {
            let font = if let Some(&(_, _, font)) = fonts
                .iter()
                .find(|&&(s, w, _)| s == size && w == self.weight)
            {
                font
            } else {
                let font = CreateFontW(
                    -size,
                    0,
                    0,
                    0,
                    self.weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as _,
                    0,
                    0,
                    ANTIALIASED_QUALITY as _,
                    0,
                    face.as_ptr(),
                );
                fonts.push((size, self.weight, font));
                font
            };
            if font.is_null() {
                return None;
            }
            let old = SelectObject(dc, font);
            let mut extent = SIZE::default();
            GetTextExtentPoint32W(
                dc,
                self.text.as_ptr(),
                self.text.len() as i32 - 1,
                &mut extent,
            );
            SelectObject(dc, old);
            if size == 9
                || (extent.cx <= self.bounds.right - self.bounds.left
                    && extent.cy <= self.bounds.bottom - self.bounds.top)
            {
                return Some((font, extent));
            }
        }
        None
    }
    unsafe fn paint(&mut self, dc: HDC, font: HFONT) {
        let old = SelectObject(dc, font);
        SetTextColor(dc, self.color);
        DrawTextW(
            dc,
            self.text.as_ptr(),
            -1,
            &mut self.bounds,
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | self.align,
        );
        SelectObject(dc, old);
    }
}
// Shrink the top-left w * h blocks of scale * scale samples to one pixel each,
// in place. Every write lands on a sample that was already read.
fn average(pixels: &mut [u32], stride: usize, w: usize, h: usize, scale: usize) {
    let n = (scale * scale) as u32;
    for y in 0..h {
        for x in 0..w {
            // Sum red and blue in one word: nine samples of eight bits fit.
            let (mut rb, mut g) = (0u32, 0u32);
            for row in 0..scale {
                let from = (y * scale + row) * stride + x * scale;
                for &p in &pixels[from..from + scale] {
                    rb += p & 0xff00ff;
                    g += p >> 8 & 0xff;
                }
            }
            let mean = |sum: u32| (sum + n / 2) / n;
            pixels[y * stride + x] = mean(rb >> 16) << 16 | mean(g) << 8 | mean(rb & 0xffff);
        }
    }
}
#[test]
fn averages_in_place() {
    // Two rows of two 3 * 3 blocks, each block a flat color plus one odd sample.
    let flat = [0x102030, 0xffffff, 0x000000, 0xff0001];
    let mut p: Vec<u32> = (0..42)
        .map(|i| flat[i / 7 / 3 * 2 + (i % 7 / 3).min(1)])
        .collect();
    p[0] = 0x192030;
    average(&mut p, 7, 2, 2, 3);
    assert_eq!([p[0], p[1], p[7], p[8]], [0x112030, 0xffffff, 0, 0xff0001]);
}
pub(super) unsafe fn paint_labels(dc: HDC, labels: Vec<Label>, fonts: &mut Vec<(i32, i32, HFONT)>) {
    if labels.is_empty() {
        return;
    }
    let face = wide("Bahnschrift");
    // Supersample just one label at a time. The same small allocation serves
    // every label, so a maximized window needs no extra screen-sized surface.
    let mut width = 0;
    let mut height = 0;
    for l in &labels {
        let scale = l.scale();
        if scale == 1 {
            continue;
        }
        width = width.max((l.bounds.right - l.bounds.left) * scale);
        height = height.max((l.bounds.bottom - l.bounds.top) * scale);
    }
    if width == 0 || height == 0 {
        for mut label in labels {
            if let Some((font, _)) = label.fit(dc, &face, fonts) {
                label.paint(dc, font);
            }
        }
        return;
    }
    let temp = CreateCompatibleDC(dc);
    let (bmp, bits) = redraw::bitmap(dc, width, height);
    let ready = !temp.is_null() && !bmp.is_null();
    let old = if ready {
        SelectObject(temp, bmp)
    } else {
        null_mut()
    };
    if ready {
        SetBkMode(temp, TRANSPARENT as _);
        SetStretchBltMode(temp, COLORONCOLOR);
    }
    for mut label in labels {
        let scale = label.scale();
        if !ready || scale == 1 {
            if let Some((font, _)) = label.fit(dc, &face, fonts) {
                label.paint(dc, font);
            }
            continue;
        }
        let RECT {
            left,
            top,
            right,
            bottom,
        } = label.bounds;
        let (w, h) = (right - left, bottom - top);
        label.size *= scale;
        label.bounds = RECT {
            left: 0,
            top: 0,
            right: w * scale,
            bottom: h * scale,
        };
        let Some((font, SIZE { cx, cy })) = label.fit(temp, &face, fonts) else {
            continue;
        };
        // Resample only the pixels under the text. Boxes are often far larger.
        let crop = |room: i32, used: i32, start: i32| {
            let from = (start / scale - 2).clamp(0, room);
            (from, ((start + used) / scale + 3).clamp(from, room) - from)
        };
        let gap = w * scale - cx;
        let (dx, w) = crop(
            w,
            cx,
            match label.align {
                DT_CENTER => gap / 2,
                DT_RIGHT => gap,
                _ => 0,
            },
        );
        let (dy, h) = crop(h, cy, (h * scale - cy) / 2);
        let (left, top, sw, sh) = (left + dx, top + dy, w * scale, h * scale);
        OffsetRect(&mut label.bounds, -dx * scale, -dy * scale);
        StretchBlt(temp, 0, 0, sw, sh, dc, left, top, w, h, SRCCOPY);
        label.paint(temp, font);
        GdiFlush();
        let pixels = std::slice::from_raw_parts_mut(bits, width as usize * height as usize);
        average(
            pixels,
            width as usize,
            w as usize,
            h as usize,
            scale as usize,
        );
        BitBlt(dc, left, top, w, h, temp, 0, 0, SRCCOPY);
    }
    if ready {
        SelectObject(temp, old);
    }
    DeleteObject(bmp);
    DeleteDC(temp);
}
