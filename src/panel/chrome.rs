use super::*;

thread_local! {static ICON:Cell<(i32,HICON)>=const{Cell::new((0,null_mut()))};}
pub(super) unsafe fn clear_icon() {
    let (_, old) = ICON.replace((0, null_mut()));
    if !old.is_null() {
        DestroyIcon(old);
    }
}
impl Canvas {
    pub(super) unsafe fn physical(&self) -> i32 {
        let saved = SaveDC(self.0);
        SetMapMode(self.0, MM_TEXT);
        SetViewportOrgEx(self.0, 0, 0, null_mut());
        SetWindowOrgEx(self.0, 0, 0, null_mut());
        saved
    }
    pub(super) unsafe fn logo(&self, x: i32, y: i32, size: i32) {
        let mut pts = [
            POINT { x, y },
            POINT {
                x: x + size,
                y: y + size,
            },
        ];
        LPtoDP(self.0, pts.as_mut_ptr(), 2);
        let px = (pts[1].x - pts[0].x).max(1);
        let saved = self.physical();
        // Use the embedded multi-resolution ICO at the actual output size.
        let (last, mut icon) = ICON.get();
        if last != px || icon.is_null() {
            clear_icon();
            icon = LoadImageW(GetModuleHandleW(null()), APP_ICON, IMAGE_ICON, px, px, 0);
            ICON.set((px, icon));
        }
        if !icon.is_null() {
            DrawIconEx(
                self.0,
                pts[0].x,
                pts[0].y,
                icon,
                px,
                px,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
        RestoreDC(self.0, saved);
    }
    // Map the bounds once. All strokes are integral physical pixels, including
    // both edges of the inset and the short lines of a portrait preview.
    pub(super) unsafe fn guide_icon(&self, Area(_, x, y, w, h): Area, grid: usize, ink: u32) {
        let dc = self.0;
        let mut points = [POINT { x, y }, POINT { x: x + w, y: y + h }];
        LPtoDP(dc, points.as_mut_ptr(), 2);
        let saved = self.physical();
        let (x, y) = (points[0].x, points[0].y);
        let (w, h) = ((points[1].x - x).max(3), (points[1].y - y).max(3));
        let thickness = ((self.1.pixels.1 + self.1.height / 2) / self.1.height)
            .max(1)
            .min(w.min(h) / 3);
        let pen = CreatePen(PS_SOLID, thickness, ink);
        SelectObject(dc, pen);
        SelectObject(dc, GetStockObject(NULL_BRUSH));
        let curve = (h / 4).clamp(2, thickness * 7);
        if !self.3.outline(Area(0, x, y, w, h), thickness, ink) {
            RoundRect(dc, x, y, x + w, y + h, curve, curve);
        }
        if grid == 9 {
            let (mx, my) = (((w + 5) / 10).max(1), ((h + 5) / 10).max(1));
            Rectangle(dc, x + mx, y + my, x + w - mx, y + h - my);
        } else {
            for &p in (Frame {
                grid,
                ..Default::default()
            })
            .lines()
            {
                let col = x + ((w - 1) * p + 5000) / 10000;
                let row = y + ((h - 1) * p + 5000) / 10000;
                if !matches!(grid, 5 | 7) {
                    MoveToEx(dc, col, y, null_mut());
                    LineTo(dc, col, y + h - 1);
                }
                if grid != 6 {
                    MoveToEx(dc, x, row, null_mut());
                    LineTo(dc, x + w - 1, row);
                }
            }
        }
        RestoreDC(dc, saved);
        DeleteObject(pen);
    }
}
#[test]
fn guide_lines() {
    unsafe {
        STATE.set(State {
            excluded: true,
            ..Default::default()
        });
        for (w, h) in [(380, 600), (320, 506), (760, 380)] {
            let layout = Layout::new(w, h);
            surface(w, h, Panel::default(), |dc| {
                for (grid, (cols, rows)) in [
                    (2, 2),
                    (1, 1),
                    (2, 2),
                    (3, 3),
                    (0, 0),
                    (0, 2),
                    (2, 0),
                    (0, 1),
                    (4, 4),
                    (2, 2),
                ]
                .into_iter()
                .enumerate()
                {
                    let x = (32 + 69 * (grid as i32 % 5)) * w / layout.width;
                    let y = (185 + 51 * (grid as i32 / 5)) * h / layout.height;
                    let ink = if grid == 0 { INK } else { 0xf4e2d6 };
                    let count = |vertical: bool| {
                        (3..=7)
                            .map(|offset| {
                                let mut prev = false;
                                let mut runs = 0;
                                let (ww, hh) = (40 * w / layout.width, 26 * h / layout.height);
                                for p in -2..(if vertical { hh } else { ww }) + 2 {
                                    let (a, b) = if vertical {
                                        (x + ww * offset / 10, y + p)
                                    } else {
                                        (x + p, y + hh * offset / 10)
                                    };
                                    let on = GetPixel(dc, a, b) == ink;
                                    if on && !prev {
                                        runs += 1;
                                    }
                                    prev = on;
                                }
                                runs
                            })
                            .max()
                            .unwrap()
                    };
                    assert_eq!(
                        (count(false), count(true)),
                        (cols + 2, rows + 2),
                        "grid {grid} width {w}"
                    );
                }
            });
        }
    }
}
#[test]
fn smooth_controls_and_wide_panel() {
    unsafe {
        STATE.set(State {
            excluded: true,
            ..Default::default()
        });
        for (w, h) in [(380, 600), (760, 380), (950, 475), (1140, 570), (1520, 760)] {
            let layout = Layout::new(w, h);
            surface(w, h, Panel::default(), |dc| {
                let (x, y) = layout.offset(true, 240);
                let x = x + (layout.extra() * 2 + 1) / 3;
                let y = y + layout.lift(102);
                let pixel = |a: i32, b: i32| {
                    GetPixel(dc, (a + x) * w / layout.width, (b + y) * h / layout.height)
                };
                assert_eq!(pixel(278, 559), TINT);
                assert_eq!(pixel(211, 364 + layout.lift(110) - layout.lift(102)), TILE);
                let mut tones = std::collections::HashSet::new();
                for row in 539..553 {
                    for col in 256..273 {
                        tones.insert(pixel(col, row));
                    }
                }
                assert!(tones.len() > 5, "missing antialiasing at {w}x{h}");
            });
        }
    }
}
