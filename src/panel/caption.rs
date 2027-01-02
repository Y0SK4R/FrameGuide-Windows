use super::*;

const BAR: u32 = 0x302015;
impl Layout {
    // Keep window actions within reach even when the content is centered.
    pub(super) fn caption_button(self, id: usize, _ui: Panel) -> Area {
        let scale = self.pixels.1 as f32 / self.height as f32;
        let px = |v: f32| (v * scale).round() as i32;
        let w = px(38.);
        let y = if self.wide { px(9.) } else { px(16.) };
        Area(
            id,
            self.pixels.0 - px(17.) - w * (16 - id as i32),
            y,
            w,
            px(32.),
        )
    }
    pub(super) fn caption_at(self, x: i32, y: i32, ui: Panel) -> usize {
        (13..=15)
            .find(|&id| {
                let Area(_, a, b, w, h) = self.caption_button(id, ui);
                x >= a && x < a + w && y >= b && y < b + h
            })
            .unwrap_or(0)
    }
}

impl Canvas {
    pub(super) unsafe fn caption(&self, ui: Panel) {
        let saved = SaveDC(self.0);
        SetMapMode(self.0, MM_TEXT);
        SetWindowOrgEx(self.0, 0, 0, null_mut());
        SelectObject(self.0, GetStockObject(DC_BRUSH));
        SelectObject(self.0, GetStockObject(NULL_PEN));
        let Area(_, x, y, w, h) = self.1.caption_button(13, ui);
        self.block(Area(0, x - 1, y - 1, 3 * w + 2, h + 2), 18, 0x584536);
        self.block(Area(0, x, y, 3 * w, h), 16, BAR);
        for id in 13..=15 {
            let Area(_, left, top, _, _) = self.1.caption_button(id, ui);
            let down = ui.pressed == id;
            let heat = if down {
                1.
            } else {
                motion::value(id, if ui.hover == id { 1. } else { 0. })
            };
            let focused = ui.focus == id;
            let target = if id == 15 { 0x4640ce } else { 0x644d3b };
            let fill = motion::mix(BAR, target, heat);
            if focused {
                self.focus_ring(
                    Area(id, left + 4, top + 4, w - 8, h - 8),
                    10,
                    accent(STATE.get().frame.style.color),
                );
            }
            if heat > 0. || focused {
                let p = if focused { 4 } else { 1 };
                self.block(
                    Area(0, left + p, top + p, w - 2 * p, h - 2 * p),
                    if focused { 10 } else { 16 },
                    fill,
                );
            }
            let cx = left as f32 + w as f32 / 2.;
            let cy = top as f32 + h as f32 / 2.;
            let k = (h as f32 / 32.).max(0.84) * (1. - motion::pressure(id, down) as f32 * 0.055);
            let ink = motion::mix(0xf4e3d5, TEXT, heat);
            let restore = id == 14 && !ui.window.is_null() && IsZoomed(ui.window) != 0;
            let segments: &[(i32, i32, i32, i32)] = match id {
                13 => &[(-5, 0, 5, 0)],
                14 if restore => &[
                    (-6, 1, -1, 1),
                    (-5, 5, -1, 1),
                    (5, -5, 1, -1),
                    (-1, 1, -1, 6),
                    (1, -6, 1, -1),
                    (1, -1, 6, -1),
                ],
                14 => &[
                    (-5, 5, 5, -5),
                    (-5, 0, -5, 5),
                    (-5, 5, 0, 5),
                    (0, -5, 5, -5),
                    (5, -5, 5, 0),
                ],
                _ => &[(-4, -4, 4, 4), (4, -4, -4, 4)],
            };
            self.3.glyph(self.0, (cx, cy), k, ink, segments);
        }
        RestoreDC(self.0, saved);
    }
}
#[test]
fn caption_boundaries() {
    for (w, h) in [
        (266, 380),
        (380, 600),
        (475, 750),
        (760, 380),
        (913, 740),
        (1920, 1080),
        (3840, 2160),
    ] {
        let l = Layout::new(w, h);
        for page in 0..3 {
            let mut ui = Panel {
                shortcuts: page == 1,
                ..Default::default()
            };
            if page == 2 {
                ui.tour.step = 1;
            }
            UI.set(ui);
            for id in 13..=15 {
                let Area(_, x, y, bw, bh) = l.caption_button(id, ui);
                for px in [x, x + bw / 2, x + bw - 1] {
                    for py in [y, y + bh / 2, y + bh - 1] {
                        assert_eq!(l.caption_at(px, py, ui), id);
                        let (a, b) = l.point(px, py, ui);
                        assert_eq!(l.hit(a, b), 0, "caption overlaps page {page} at {w}x{h}");
                    }
                }
                assert_eq!(l.caption_at(x, y - 1, ui), 0);
                assert_eq!(l.caption_at(x, y + bh, ui), 0);
            }
        }
    }
    UI.set(Panel::default());
}
