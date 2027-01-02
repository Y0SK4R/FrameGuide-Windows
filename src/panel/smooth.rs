//! Smooth native-size paths without a second full-screen bitmap.
use super::*;
use windows_sys::Win32::Graphics::GdiPlus as gp;

// GDI+ inherits the destination DC's device transform when drawing.
// Coordinates passed to it have already been mapped by LPtoDP.
struct DeviceSpace(HDC, i32);
impl DeviceSpace {
    unsafe fn enter(dc: HDC) -> Self {
        let saved = SaveDC(dc);
        SetMapMode(dc, MM_TEXT);
        SetViewportOrgEx(dc, 0, 0, null_mut());
        SetWindowOrgEx(dc, 0, 0, null_mut());
        Self(dc, saved)
    }
}
impl Drop for DeviceSpace {
    fn drop(&mut self) {
        unsafe {
            RestoreDC(self.0, self.1);
        }
    }
}
pub(crate) struct Session(usize);
impl Session {
    pub(crate) fn start() -> Self {
        if READY.get() {
            return Self(0);
        }
        let mut token = 0;
        let params = gp::GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..Default::default()
        };
        unsafe {
            if gp::GdiplusStartup(&mut token, &params, null_mut()) != 0 {
                return Self(0);
            }
        }
        READY.set(true);
        Self(token)
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                super::chrome::clear_icon();
                READY.set(false);
                gp::GdiplusShutdown(self.0);
            }
        }
    }
}
thread_local! {static READY:Cell<bool>=const{Cell::new(false)};}

pub(super) struct Painter {
    g: *mut gp::GpGraphics,
    path: *mut gp::GpPath,
    brush: *mut gp::GpSolidFill,
}
impl Painter {
    pub unsafe fn new(dc: HDC) -> Self {
        let mut p = Self {
            g: null_mut(),
            path: null_mut(),
            brush: null_mut(),
        };
        if READY.get() && gp::GdipCreateFromHDC(dc, &mut p.g) == 0 {
            gp::GdipSetSmoothingMode(p.g, gp::SmoothingModeAntiAlias8x8);
            gp::GdipSetPixelOffsetMode(p.g, gp::PixelOffsetModeHalf);
            gp::GdipCreatePath(gp::FillModeAlternate, &mut p.path);
            gp::GdipCreateSolidFill(0xff000000, &mut p.brush);
        }
        p
    }
    unsafe fn color(&self, c: u32) -> bool {
        !self.g.is_null()
            && !self.path.is_null()
            && !self.brush.is_null()
            && gp::GdipSetSolidFillColor(self.brush, 0xff000000 | (c.swap_bytes() >> 8)) == 0
    }
    pub unsafe fn clip(&self, dc: HDC, Area(_, x, y, w, _): Area) {
        if self.g.is_null() {
            return;
        }
        let mut a = [POINT { x, y }, POINT { x: x + w, y: y + 3 }];
        LPtoDP(dc, a.as_mut_ptr(), 2);
        gp::GdipSetClipRectI(
            self.g,
            a[0].x,
            a[0].y,
            a[1].x - a[0].x,
            a[1].y - a[0].y,
            gp::CombineModeReplace,
        );
    }
    pub unsafe fn glyph(
        &self,
        dc: HDC,
        (cx, cy): (f32, f32),
        scale: f32,
        color: u32,
        segments: &[(i32, i32, i32, i32)],
    ) {
        let mut pen = null_mut();
        let width = (1.55 * scale).max(1.);
        let native = !self.g.is_null()
            && gp::GdipCreatePen1(
                0xff000000 | (color.swap_bytes() >> 8),
                width,
                gp::UnitPixel,
                &mut pen,
            ) == 0;
        if native {
            gp::GdipSetPenStartCap(pen, gp::LineCapRound);
            gp::GdipSetPenEndCap(pen, gp::LineCapRound);
        } else {
            SelectObject(dc, GetStockObject(DC_PEN));
            SetDCPenColor(dc, color);
        }
        for &(x, y, u, v) in segments {
            let (a, b, c, d) = (
                cx + scale * x as f32,
                cy + scale * y as f32,
                cx + scale * u as f32,
                cy + scale * v as f32,
            );
            if native {
                gp::GdipDrawLine(self.g, pen, a, b, c, d);
            } else {
                MoveToEx(dc, a as i32, b as i32, null_mut());
                LineTo(dc, c as i32, d as i32);
            }
        }
        if native {
            gp::GdipDeletePen(pen);
        }
    }
    pub unsafe fn reset(&self) {
        if !self.g.is_null() {
            gp::GdipResetClip(self.g);
        }
    }
    pub unsafe fn round(&self, c: &Canvas, Area(_, x, y, w, h): Area, r: i32, color: u32) -> bool {
        if !self.color(color) {
            return false;
        }
        let mut pts = [POINT { x, y }, POINT { x: x + w, y: y + h }];
        LPtoDP(c.0, pts.as_mut_ptr(), 2);
        let _device = DeviceSpace::enter(c.0);
        let (a, b) = (pts[0].x as f32, pts[0].y as f32);
        let (u, v) = (pts[1].x as f32, pts[1].y as f32);
        let d = (2.0 * r as f32 * c.1.pixels.1 as f32 / c.1.height as f32)
            .min(u - a)
            .min(v - b);
        if d < 1. {
            return false;
        }
        if w == h && r * 2 >= w {
            return gp::GdipFillEllipse(self.g, self.brush.cast(), a, b, u - a, v - b) == 0;
        }
        self.rounded(c.0, [a, b, u, v], d, color)
    }
    // Only corners need antialiasing. Whole-pixel edges let GDI fill the rest,
    // which is far cheaper on large cards.
    unsafe fn rounded(&self, dc: HDC, [a, b, u, v]: [f32; 4], d: f32, color: u32) -> bool {
        let e = (d / 2.).ceil();
        if 2. * e > (u - a).min(v - b) {
            gp::GdipResetPath(self.path);
            self.contour(a, b, u, v, d);
            return gp::GdipFillPath(self.g, self.brush.cast(), self.path) == 0;
        }
        SetDCBrushColor(dc, color);
        for (left, top, right, bottom) in [
            (a + e, b, u - e, b + e),
            (a, b + e, u, v - e),
            (a + e, v - e, u - e, v),
        ] {
            FillRect(
                dc,
                &RECT {
                    left: left as i32,
                    top: top as i32,
                    right: right as i32,
                    bottom: bottom as i32,
                },
                GetStockObject(DC_BRUSH),
            );
        }
        for (x, y, angle, edge, inner) in [
            (a, b, 180., (a + e, b), (a, b + e)),
            (u - d, b, 270., (u, b + e), (u - e, b)),
            (u - d, v - d, 0., (u - e, v), (u, v - e)),
            (a, v - d, 90., (a, v - e), (a + e, v)),
        ] {
            let middle = (
                if x == a { a + e } else { u - e },
                if y == b { b + e } else { v - e },
            );
            gp::GdipResetPath(self.path);
            gp::GdipAddPathArc(self.path, x, y, d, d, angle, 90.);
            for (p, q) in [(edge, middle), (middle, inner)] {
                gp::GdipAddPathLine(self.path, p.0, p.1, q.0, q.1);
            }
            gp::GdipClosePathFigure(self.path);
            if gp::GdipFillPath(self.g, self.brush.cast(), self.path) != 0 {
                return false;
            }
        }
        true
    }
    unsafe fn contour(&self, a: f32, b: f32, u: f32, v: f32, d: f32) {
        for (x, y, angle) in [
            (a, b, 180.),
            (u - d, b, 270.),
            (u - d, v - d, 0.),
            (a, v - d, 90.),
        ] {
            gp::GdipAddPathArc(self.path, x, y, d, d, angle, 90.);
        }
        gp::GdipClosePathFigure(self.path);
    }
    pub unsafe fn outline(&self, Area(_, x, y, w, h): Area, stroke: i32, ink: u32) -> bool {
        if !self.color(ink) || w.min(h) < 6 * stroke {
            return false;
        }
        let (a, b, u, v) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
        let t = stroke as f32;
        let d = (h as f32 * 0.27).min(8. * t).min(w as f32).max(3. * t);
        gp::GdipResetPath(self.path);
        self.contour(a, b, u, v, d);
        self.contour(a + t, b + t, u - t, v - t, d - 2. * t);
        gp::GdipFillPath(self.g, self.brush.cast(), self.path) == 0
    }
    pub unsafe fn inner(&self, c: &Canvas, Area(_, x, y, w, h): Area, r: i32, base: u32) -> bool {
        if !self.color(base) {
            return false;
        }
        let mut pts = [POINT { x, y }, POINT { x: x + w, y: y + h }];
        LPtoDP(c.0, pts.as_mut_ptr(), 2);
        let _device = DeviceSpace::enter(c.0);
        let scale = c.1.pixels.1 as f32 / c.1.height as f32;
        let t = scale.round().max(1.);
        let (a, b, u, v) = (
            pts[0].x as f32 + t,
            pts[0].y as f32 + t,
            pts[1].x as f32 - t,
            pts[1].y as f32 - t,
        );
        let d = (2. * (r as f32 * scale - t)).min(u - a).min(v - b);
        if d < 1. {
            return false;
        }
        self.rounded(c.0, [a, b, u, v], d, base)
    }
    pub unsafe fn rim(&self, dc: HDC, w: i32, h: i32, diameter: i32) {
        if !self.color(RULE) {
            return;
        }
        let _device = DeviceSpace::enter(dc);
        // Four small arcs avoid rasterizing a window-sized antialiasing mask.
        let mut pen = null_mut();
        if gp::GdipCreatePen1(
            0xff000000 | (RULE.swap_bytes() >> 8),
            1.,
            gp::UnitPixel,
            &mut pen,
        ) != 0
        {
            return;
        }
        let (w, h, d) = (w as f32 - 0.5, h as f32 - 0.5, diameter as f32 - 1.);
        let r = d / 2.;
        for (x, y, start) in [
            (0.5, 0.5, 180.),
            (w - d, 0.5, 270.),
            (w - d, h - d, 0.),
            (0.5, h - d, 90.),
        ] {
            gp::GdipDrawArc(self.g, pen, x, y, d, d, start, 90.);
        }
        for y in [0.5, h] {
            gp::GdipDrawLine(self.g, pen, 0.5 + r, y, w - r, y);
        }
        for x in [0.5, w] {
            gp::GdipDrawLine(self.g, pen, x, 0.5 + r, x, h - r);
        }
        gp::GdipDeletePen(pen);
    }
    pub unsafe fn polygon(&self, dc: HDC, vertices: &[POINT], color: u32) -> bool {
        if !self.color(color) {
            return false;
        }
        let mut pts = vertices.to_vec();
        LPtoDP(dc, pts.as_mut_ptr(), pts.len() as i32);
        let _device = DeviceSpace::enter(dc);
        let v: Vec<_> = pts.iter().map(|p| gp::Point { X: p.x, Y: p.y }).collect();
        gp::GdipFillPolygonI(
            self.g,
            self.brush.cast(),
            v.as_ptr(),
            v.len() as i32,
            gp::FillModeAlternate,
        ) == 0
    }
    // Drawing straight into the frame's memory bypasses the DC's clip region.
    pub unsafe fn clip_region(&self, region: HRGN) {
        if !self.g.is_null() {
            gp::GdipSetClipHrgn(self.g, region, gp::CombineModeReplace);
        }
    }
}
impl Drop for Painter {
    fn drop(&mut self) {
        unsafe {
            if !self.path.is_null() {
                gp::GdipDeletePath(self.path);
            }
            if !self.brush.is_null() {
                gp::GdipDeleteBrush(self.brush.cast());
            }
            if !self.g.is_null() {
                gp::GdipDeleteGraphics(self.g);
            }
        }
    }
}
