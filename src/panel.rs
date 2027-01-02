use super::*;
mod caption;
mod chrome;
mod layout;
#[cfg(test)]
mod live;
mod motion;
#[cfg(test)]
mod perf;
mod redraw;
pub(crate) mod settings;
mod sizing;
mod smooth;
use layout::Layout;
#[cfg(not(test))]
pub(crate) use smooth::Session;
mod tour;
pub(crate) use tour::startup;
const W: i32 = 380;
const H: i32 = 600;
const BG: u32 = 0x140b07;
const TILE: u32 = 0x3e2c20;
const TEXT: u32 = 0xf7f5f5;
const SOFT: u32 = 0xd5c4b9;
const INK: u32 = 0x26131b;
const TINT: u32 = 0xffc49c;
const RULE: u32 = 0x584638;
fn tint(index: usize) -> u32 {
    if index < 3 {
        TINT
    } else {
        motion::mix(COLORS[index].1, TEXT, 0.60)
    }
}
fn accent(index: usize) -> u32 {
    let color = tint(index);
    [0, 8, 16]
        .into_iter()
        .map(|n| (motion::value(116 + n / 8, ((color >> n) & 255) as f32).round() as u32) << n)
        .sum()
}
const TRACK: i32 = 164;
const START: i32 = 122;
const SLIDERS: [i32; 3] = [374, 414, 454];
#[derive(Clone, Copy, Default)]
struct Panel {
    tour: tour::Tour,
    shortcuts: bool,
    settings: bool,
    window: HWND,
    overlay: HWND,
    hover: usize,
    pressed: usize,
    drag: f32,
    track_click: bool,
    focus: usize,
}
thread_local! {static UI:Cell<Panel>=Cell::default();}
#[derive(Clone, Copy)]
struct Area(usize, i32, i32, i32, i32);
// Hit testing and painting share the same immutable logical controls.
fn areas() -> impl Iterator<Item = Area> {
    static PAGES: [std::sync::OnceLock<Vec<Area>>; 6] = [const { std::sync::OnceLock::new() }; 6];
    let ui = UI.get();
    let page = if ui.settings {
        settings::PAGE
    } else if ui.tour.step > 0 {
        ui.tour.step + 1
    } else {
        usize::from(ui.shortcuts)
    };
    PAGES[page].get_or_init(|| make_areas(page)).iter().copied()
}
fn make_areas(page: usize) -> Vec<Area> {
    if page == settings::PAGE {
        return settings::controls();
    }
    if page >= 2 {
        return tour::controls(page - 1);
    }
    if page == 1 {
        let mut list: Vec<_> = (0..12)
            .map(|i| Area(50 + i, 18, 76 + 36 * i as i32, 344, 32))
            .collect();
        list.extend([Area(105, 16, 541, 154, 38), Area(106, 258, 541, 106, 38)]);
        return list;
    }
    let mut v = vec![Area(settings::OPEN, 202, 16, 32, 32)];
    for i in 0..6 {
        v.push(Area(20 + i, 20 + i as i32 * 58, 99, 50, 34));
    }
    for i in 0..GRIDS.len() {
        v.push(Area(
            30 + i,
            20 + (i as i32 % 5) * 69,
            175 + (i as i32 / 5) * 51,
            64,
            46,
        ));
    }
    for i in 0..10 {
        v.push(Area(40 + i, 15 + i as i32 * 35, 308, 35, 32));
    }
    for (i, y) in SLIDERS.iter().enumerate() {
        v.push(Area(110 + i, START - 10, *y - 20, TRACK + 20, 40));
    }
    v.extend([
        Area(1, 16, 486, 116, 34),
        Area(103, 164, 486, 198, 34),
        Area(10, 23, 539, 95, 38),
        Area(104, 118, 539, 134, 38),
        Area(102, 256, 539, 101, 38),
    ]);
    v
}
fn fraction(f: Frame, id: usize) -> f32 {
    match id {
        110 => f.style.width as f32 / 6.,
        111 => f.style.opacity as f32 / 10.,
        _ => f.zoom as f32 / 300.,
    }
}
fn slide(id: usize, x: i32, track: i32) -> usize {
    let (base, n) = match id {
        110 => (60, 6),
        111 => (80, 10),
        _ => (200, 60),
    };
    base + (((x - START).clamp(0, track) * n + track / 2) / track) as usize
}
struct Canvas(
    HDC,
    Layout,
    std::cell::RefCell<Vec<layout::Label>>,
    smooth::Painter,
    redraw::Damage,
);
impl Canvas {
    unsafe fn focus_ring(&self, Area(_, x, y, w, h): Area, r: i32, accent: u32) {
        for (pad, color) in [(4, accent), (2, BG)] {
            self.block(
                Area(0, x - pad, y - pad, w + pad * 2, h + pad * 2),
                r + pad,
                color,
            );
        }
    }
    unsafe fn visible(&self, Area(_, x, y, w, h): Area) -> bool {
        RectVisible(
            self.0,
            &RECT {
                left: x - 5,
                top: y - 5,
                right: x + w + 5,
                bottom: y + h + 5,
            },
        ) != 0
    }
    unsafe fn block(&self, area: Area, r: i32, color: u32) {
        let Area(_, x, y, w, h) = area;
        if r == 0 && (w == 1 || h == 1) {
            let mut pts = [POINT { x, y }, POINT { x: x + w, y: y + h }];
            LPtoDP(self.0, pts.as_mut_ptr(), 2);
            let saved = SaveDC(self.0);
            SetMapMode(self.0, MM_TEXT);
            SetViewportOrgEx(self.0, 0, 0, null_mut());
            SetWindowOrgEx(self.0, 0, 0, null_mut());
            let t = ((self.1.pixels.1 + self.1.height / 2) / self.1.height).max(1);
            SetDCBrushColor(self.0, color);
            FillRect(
                self.0,
                &RECT {
                    left: pts[0].x,
                    top: pts[0].y,
                    right: if w == 1 { pts[0].x + t } else { pts[1].x },
                    bottom: if h == 1 { pts[0].y + t } else { pts[1].y },
                },
                GetStockObject(DC_BRUSH),
            );
            RestoreDC(self.0, saved);
            return;
        }
        if r > 0 && self.3.round(self, area, r, color) {
            return;
        }
        SetDCBrushColor(self.0, color);
        RoundRect(self.0, x, y, x + w + 1, y + h + 1, r * 2, r * 2);
    }
    // Paint highlights inside the window so there is no external shadow.
    unsafe fn pressed_glass(&self, area: Area, active: bool, radius: i32, color: u32) {
        let Area(id, x, y, w, h) = area;
        let amount = motion::pressure_amount(id, active);
        if amount == 0. {
            self.glass(area, radius, color);
            return;
        }
        let mut pts = [POINT { x, y }, POINT { x: x + w, y: y + h }];
        LPtoDP(self.0, pts.as_mut_ptr(), 2);
        let saved = self.physical();
        let scale = self.1.pixels.1 as f32 / self.1.height as f32;
        let d = (amount * scale).round() as i32;
        let a = Area(
            id,
            pts[0].x + d,
            pts[0].y + d,
            pts[1].x - pts[0].x - 2 * d,
            pts[1].y - pts[0].y - 2 * d,
        );
        self.glass(a, radius, color);
        RestoreDC(self.0, saved);
    }
    unsafe fn glass(&self, area: Area, radius: i32, base: u32) {
        if !self.visible(area) {
            return;
        }
        let Area(_, x, y, w, h) = area;
        self.block(area, radius, motion::mix(base, TEXT, 0.16));
        let saved = SaveDC(self.0);
        IntersectClipRect(self.0, x, y, x + w + 1, y + 3);
        self.3.clip(self.0, area);
        self.block(area, radius, motion::mix(base, TEXT, 0.35));
        self.3.reset();
        RestoreDC(self.0, saved);
        if !self.3.inner(self, area, radius, base) {
            self.block(Area(0, x + 1, y + 1, w - 2, h - 2), radius - 1, base);
        }
    }
    unsafe fn text(&self, area: Area, label: &str, px: i32, weight: u32, color: u32, align: u32) {
        if !self.visible(area) {
            return;
        }
        self.2.borrow_mut().push(layout::Label::new(
            self, area, label, px, weight, color, align,
        ));
    }
    unsafe fn page_shift(&self) {
        let pixels =
            (motion::value(124, 0.) * self.1.pixels.1 as f32 / self.1.height as f32).round() as i32;
        SetViewportOrgEx(self.0, 0, pixels, null_mut());
    }
    unsafe fn pill(&self, x: f32, y: i32, w: f32, h: i32, r: i32, color: u32) {
        let mut origin = POINT { x: 0, y: 0 };
        LPtoDP(self.0, &mut origin, 1);
        let saved = self.physical();
        let sx = self.1.pixels.0 as f32 / self.1.width as f32;
        let sy = self.1.pixels.1 as f32 / self.1.height as f32;
        let px = |n: f32| (n * sx).round() as i32;
        let py = |n: i32| (n as f32 * sy).round() as i32;
        self.block(
            Area(
                0,
                origin.x + px(x),
                origin.y + py(y),
                px(x + w) - px(x),
                py(y + h) - py(y),
            ),
            r, // block() applies the scale to radii itself.
            color,
        );
        RestoreDC(self.0, saved);
    }
    // `slot` holds the knob position, from 0 (off) to 1 (on).
    unsafe fn toggle(&self, x: i32, y: i32, slot: usize, on: bool, highlight: u32) {
        let t = motion::value(slot, f32::from(on));
        let x = x as f32;
        self.pill(x, y, 42., 22, 11, motion::mix(0x87786e, highlight, t));
        self.pill(
            x + 2. + 20. * t,
            y + 2,
            18.,
            18,
            9,
            motion::mix(TEXT, INK, t),
        );
    }
    unsafe fn slider(&self, cy: i32, track: i32, amount: f32, radius: f32, highlight: u32) {
        let mut pts = [
            POINT { x: START, y: cy },
            POINT {
                x: START + track,
                y: cy,
            },
        ];
        LPtoDP(self.0, pts.as_mut_ptr(), 2);
        let saved = self.physical();
        let scale = self.1.pixels.1 as f32 / self.1.height as f32;
        let len = pts[1].x - pts[0].x;
        let p = (len as f32 * amount).round() as i32;
        let t = (2. * scale).round().max(1.) as i32;
        let (x, y) = (pts[0].x, pts[0].y);
        self.block(Area(0, x, y - t, len, t * 2), t, 0x87786e);
        if p > 0 {
            self.block(Area(0, x, y - t, p, t * 2), t, highlight);
        }
        let r = (radius * scale).round() as i32;
        self.block(Area(0, x + p - r, y - r, 2 * r, 2 * r), r, TEXT);
        RestoreDC(self.0, saved);
    }
    unsafe fn render(&self, mut s: State, ui: Panel) {
        let dc = self.0;
        let save = SaveDC(dc);
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(NULL_PEN));
        SetBkMode(dc, TRANSPARENT as _);
        let fill = |x, y, w, h, r, c| self.block(Area(0, x, y, w, h), r, c);
        let label = |x, y, w, t: &str| self.text(Area(0, x, y, w, 22), t, 14, 600, TEXT, DT_LEFT);
        let extra = self.1.extra();
        let note =
            |y, t: &str| self.text(Area(0, 120 + extra, y, 240, 22), t, 14, 700, SOFT, DT_RIGHT);
        let highlight = accent(s.frame.style.color);
        let mut clip = RECT::default();
        GetClipBox(dc, &mut clip);
        for y in ((clip.top - 6).max(0) & !1..self.1.height.min(clip.bottom + 4)).step_by(2) {
            let d = (y as f32 / self.1.height as f32 - 0.59).abs();
            fill(
                0,
                y,
                self.1.width,
                3,
                0,
                motion::mix(BG, highlight, 0.69 * d * d),
            );
        }
        self.origin(false, 0, 0);
        if ui.settings {
            settings::render(self, ui, s, highlight);
            RestoreDC(dc, save);
            return;
        }
        if ui.tour.step > 0 {
            tour::render(self, ui);
            RestoreDC(dc, save);
            return;
        }
        self.page_shift();
        self.origin(false, 0, 0);
        let config = keys::CONFIG.get();
        let unavailable = config.failed.iter().filter(|v| **v).count();
        if ui.shortcuts {
            self.origin(false, 0, self.1.lift(50));
            self.text(
                Area(0, 20, 16, 218, 30),
                "Keyboard shortcuts",
                23,
                700,
                TEXT,
                DT_LEFT,
            );
            self.text(
                Area(0, 20, 48, 340, 20),
                if config.editing.is_some() {
                    "Press keys · Delete to clear · Esc to cancel"
                } else {
                    "Choose an action, then press your new keys."
                },
                13,
                400,
                SOFT,
                DT_LEFT,
            );
            for area in self.1.controls() {
                let Area(id, x, y, w, h) = area;
                let focus = ui.focus == id;
                let heat = motion::value(id, if ui.hover == id { 1. } else { 0. });
                self.origin(id >= 56, 216, self.1.lift(id));
                if id == 50 || self.1.wide && id == 56 {
                    self.glass(
                        Area(
                            0,
                            16,
                            y - 2,
                            348 + extra,
                            if self.1.wide { 216 } else { 432 },
                        ),
                        16,
                        TILE,
                    );
                }
                if !self.visible(area) {
                    continue;
                }
                if (51..62).contains(&id) && !(self.1.wide && id == 56) {
                    fill(30, y - 2, 320 + extra, 1, 0, RULE);
                }
                if focus {
                    self.focus_ring(area, if id >= 105 { 19 } else { 8 }, highlight);
                }
                let editing = config.editing.map(|i| i + 50) == Some(id);
                let active = ui.pressed == id;
                let lit = |base| motion::mix(base, TEXT, if active { 0.19 } else { heat * 0.10 });
                if id >= 105 {
                    let base = if id == 106 { highlight } else { TILE };
                    self.pressed_glass(area, active, 19, lit(base));
                    self.text(
                        area,
                        if id == 105 {
                            "Restore defaults"
                        } else {
                            "Back"
                        },
                        14,
                        600,
                        if id == 106 { INK } else { TEXT },
                        DT_CENTER,
                    );
                } else {
                    self.block(
                        area,
                        8,
                        if editing {
                            motion::mix(TILE, highlight, 0.23)
                        } else {
                            lit(TILE)
                        },
                    );
                    let i = id - 50;
                    self.text(
                        Area(0, x + 10, y, 145, h),
                        keys::LABELS[i],
                        13,
                        600,
                        TEXT,
                        DT_LEFT,
                    );
                    let key = if editing {
                        "Press keys…".to_string()
                    } else {
                        config.map[i].label()
                    };
                    self.text(
                        {
                            let width = (key.chars().count() as i32 * 7 + 18).min(175);
                            let area = Area(0, x + w - width - 10, y + 4, width, h - 8);
                            self.block(area, 7, if editing { 0x392216 } else { 0x503c29 });
                            area
                        },
                        &key,
                        13,
                        500,
                        if config.failed[i] {
                            0x9595ff
                        } else if editing {
                            TEXT
                        } else {
                            highlight
                        },
                        DT_CENTER,
                    );
                }
            }
            self.origin(false, 0, self.1.lift(106));
            let msg = if keys::LABELS.contains(&config.notice) {
                format!("Already used by {}", config.notice)
            } else if config.notice.is_empty() && unavailable > 0 {
                "Red shortcuts are unavailable.".into()
            } else {
                config.notice.to_string()
            };
            self.text(
                Area(0, 15, if self.1.wide { 314 } else { 508 }, 350 + extra, 30),
                &msg,
                13,
                500,
                TEXT,
                DT_CENTER,
            );
            RestoreDC(dc, save);
            return;
        }
        let row = |id| self.1.lift(id);
        self.origin(false, 0, row(tour::HELP));
        if self.visible(Area(0, 18, 14, 38, 38)) {
            self.logo(18, 14, 38);
        }
        self.text(
            Area(0, 64, 10, 136, 26),
            "FrameGuide",
            19,
            650,
            TEXT,
            DT_LEFT,
        );
        let (w, h) = if cfg!(test) { (1920, 1080) } else { size() };
        let [x, y, r, b] = s.frame.bounds(w, h);
        let status = if !s.excluded {
            "May be recorded".to_string()
        } else if unavailable > 0 {
            format!("{} keys unavailable", unavailable)
        } else {
            format!("{} × {} px", r - x, b - y)
        };
        self.text(
            Area(0, 65, 33, 134, 20),
            &status,
            13,
            700,
            if !s.excluded || unavailable > 0 {
                0x79c5ff
            } else {
                SOFT
            },
            DT_LEFT,
        );
        fill(16, 63, 348 + extra, 1, 0, RULE);
        self.origin(false, 0, row(20));
        self.glass(Area(0, 16, 95, 348 + extra, 42), 14, TILE);
        if self.1.wide {
            self.origin(true, 240, row(tour::HELP));
            if self.visible(Area(0, 12, 248, 356 + extra, self.1.preview_height())) {
                self.preview(s.frame, w, h, highlight);
            }
        }
        self.origin(true, 240, 0);
        self.glass(
            Area(
                0,
                16,
                352 + row(110),
                348 + extra,
                122 + row(112) - row(110),
            ),
            18,
            TILE,
        );
        fill(30, 394 + (row(110) + row(111)) / 2, 320 + extra, 1, 0, RULE);
        fill(30, 434 + (row(111) + row(112)) / 2, 320 + extra, 1, 0, RULE);
        self.origin(true, 240, row(102));
        self.glass(Area(0, 16, 532, 348 + extra, 52), 26, TILE);
        fill(118 + (extra + 1) / 3, 549, 1, 18, 0, RULE);
        self.origin(false, 0, row(20));
        let f = s.frame;
        let tab = motion::value(126, f.ratio as f32);
        let pitch = 58. + extra as f32 / 6.;
        self.pill(20. + tab * pitch, 99, pitch - 8., 34, 10, highlight);
        let style = f.style;
        let hint = if ui.focus != 0 { ui.focus } else { ui.hover };
        label(20, 72, 110, "Aspect ratio");
        note(
            72,
            RATIOS[if (20..26).contains(&hint) {
                hint - 20
            } else {
                f.ratio
            }]
            .0
            .split_whitespace()
            .last()
            .unwrap(),
        );
        self.origin(false, 0, row(30) - self.1.guide_padding());
        label(20, 149, 90, "Guides");

        note(
            149,
            GRIDS[if (30..40).contains(&hint) {
                hint - 30
            } else {
                f.grid
            }],
        );
        self.origin(false, 0, row(40));
        label(20, 284, 110, "Outline color");
        note(
            284,
            COLORS[if (40..50).contains(&hint) {
                hint - 40
            } else {
                style.color
            }]
            .0,
        );

        for area in self.1.controls() {
            let Area(id, x, y, w, h) = area;
            self.origin(y >= 350, 240, row(id));
            let bounds = redraw::extent(area, extra);
            if !self.visible(bounds) {
                continue;
            }
            if (30..40).contains(&id) && ui.focus != id {
                let mut p = [POINT { x, y }, POINT { x: x + w, y: y + h }];
                LPtoDP(dc, p.as_mut_ptr(), 2);
                if !self.4.intersects(RECT {
                    left: p[0].x - 1,
                    top: p[0].y - 1,
                    right: p[1].x + 2,
                    bottom: p[1].y + 2,
                }) {
                    continue;
                }
            }
            let over = ui.hover == id;
            let active = ui.pressed == id;
            let selected = id == 20 + f.ratio || id == 30 + f.grid || id == 102;
            let hover = motion::value(id, if over { 1. } else { 0. });
            let base = if id == 1 {
                if s.hidden { highlight } else { TILE }
            } else if selected {
                highlight
            } else {
                TILE
            };
            let tile = if active {
                motion::mix(base, TEXT, 0.19)
            } else {
                motion::mix(base, 0xffffff, hover * 0.10)
            };
            if ui.focus == id {
                let target = if id >= 110 {
                    Area(id, x, y + 4, w, h - 8)
                } else {
                    area
                };
                self.focus_ring(
                    target,
                    if matches!(id, 1 | 102 | 104 | 10 | settings::OPEN) {
                        18
                    } else {
                        10
                    },
                    highlight,
                );
                if (20..26).contains(&id) {
                    self.block(area, 10, if selected { highlight } else { TILE });
                }
            }
            let button = |t: &str, px, fg| {
                if matches!(id, 10 | 104) {
                    if active || hover > 0. {
                        self.block(
                            Area(id, x + 2, y + 1, w - 4, h - 2),
                            18,
                            motion::mix(TILE, TEXT, if active { 0.19 } else { hover * 0.10 }),
                        );
                    }
                    self.text(area, t, px, 600, fg, DT_CENTER);
                    return;
                }
                self.pressed_glass(
                    area,
                    active,
                    if matches!(id, 1 | 102 | 104 | 10 | settings::OPEN) {
                        19
                    } else {
                        11
                    },
                    tile,
                );
                self.text(area, t, px, 600, fg, DT_CENTER);
            };
            match id {
                settings::OPEN => {
                    self.pressed_glass(area, active, 16, tile);
                    for (j, offset) in [11, 20, 14].into_iter().enumerate() {
                        let cy = y + 10 + j as i32 * 6;
                        fill(x + 8, cy - 1, 16, 2, 1, TEXT);
                        fill(x + offset - 3, cy - 3, 6, 6, 3, TILE);
                        fill(x + offset - 2, cy - 2, 4, 4, 2, TEXT);
                    }
                }
                1 => button(
                    if s.hidden {
                        "Show guides"
                    } else {
                        "Hide guides"
                    },
                    14,
                    if s.hidden { INK } else { TEXT },
                ),

                103 => {
                    if hover > 0. || active {
                        self.block(
                            area,
                            10,
                            motion::mix(BG, tile, if active { 1. } else { hover }),
                        );
                    }
                    label(
                        177 + extra,
                        492,
                        133,
                        if s.tray_failed {
                            "Tray failed · Retry"
                        } else {
                            "Keep in tray"
                        },
                    );
                    let on = tray_on(s);
                    self.toggle(318 + extra, 492, 125, on, highlight);
                }
                102 => button("Done", 15, INK),
                104 => button("Shortcuts", 14, TEXT),
                10 => button("Reset frame", 14, TEXT),

                20..=25 => self.text(
                    area,
                    RATIOS[id - 20].0.split_whitespace().next().unwrap(),
                    14,
                    600,
                    if (tab - (id - 20) as f32).abs() < 0.45 || (selected && ui.focus == id) {
                        INK
                    } else if over {
                        TEXT
                    } else {
                        SOFT
                    },
                    DT_CENTER,
                ),
                30..=39 => {
                    let blend = motion::value(241 + id - 30, if selected { 1. } else { 0. });
                    let base = motion::mix(TILE, highlight, blend);
                    let tile = motion::mix(base, TEXT, if active { 0.19 } else { hover * 0.1 });
                    self.pressed_glass(area, active, 12, tile);
                    let n = (extra * 3 / 320).min(3);
                    let (iw, ih) = (40 + n * 2, 26 + (n * 4 + 1) / 3);
                    self.guide_icon(
                        Area(id, x + (w - iw) / 2, y + (h - ih) / 2, iw, ih),
                        id - 30,
                        motion::mix(0xf4e2d6, INK, blend),
                    );
                }
                40..=49 => {
                    let chosen = id == 40 + style.color;
                    let (cx, cy) = (x + w / 2, y + h / 2);
                    let radius = 11 + (extra / 160).min(2);
                    let disc = |r, c| fill(cx - r, cy - r, r * 2, r * 2, r, c);
                    if chosen || over {
                        let ring = if chosen {
                            ((radius + 4) as f32 * motion::value(119, 1.)).round() as i32
                        } else {
                            radius + 4
                        };
                        disc(ring, if chosen { highlight } else { SOFT });
                        disc(ring - 2, BG);
                    }
                    let r = radius + (hover * 1.5).round() as i32 - motion::pressure(id, active);
                    if id == 42 {
                        disc(r + 1, 0x87786e);
                    }
                    disc(r, COLORS[id - 40].1);
                }
                110..=112 => {
                    let i = id - 110;
                    let cy = SLIDERS[i];
                    let value = match i {
                        0 => format!("{} px", WIDTHS[style.width]),
                        1 => format!("{}%", OPACITY[style.opacity]),
                        _ => format!("{}%", 100 + f.zoom),
                    };
                    label(28, cy - 11, 92, ["Thickness", "Opacity", "Zoom"][i]);
                    let track = TRACK + extra;
                    let amount = if active && !ui.track_click {
                        ui.drag
                    } else {
                        motion::value(113 + i, fraction(f, id))
                    };
                    let radius =
                        motion::value(128 + id, if active { 11. } else { 8. + 2. * hover });
                    self.slider(cy, track, amount, radius, highlight);
                    self.text(
                        Area(0, 296 + extra, cy - 13, 56, 26),
                        &value,
                        14,
                        600,
                        TEXT,
                        DT_RIGHT,
                    );
                }
                _ => {}
            }
        }

        RestoreDC(dc, save);
    }
}

#[cfg(test)]
unsafe fn surface(width: i32, height: i32, ui: Panel, output: impl FnMut(HDC)) {
    draw(
        width,
        height,
        ui,
        redraw::Damage::rect(redraw::full(width, height)),
        false,
        output,
    );
}
unsafe fn draw(
    width: i32,
    height: i32,
    ui: Panel,
    damage: redraw::Damage,
    retain: bool,
    mut output: impl FnMut(HDC),
) {
    let Some(mut buffer) = redraw::Buffer::take(width, height) else {
        return;
    };
    let dc = buffer.dc;
    let dirty = damage.bounds;
    let layout = Layout::new(width, height);
    motion::begin_frame();
    let saved = SaveDC(dc);
    if saved == 0 {
        return;
    }
    // Supersampled text reads the surrounding background at clip edges.
    IntersectClipRect(
        dc,
        dirty.left - 4,
        dirty.top - 4,
        dirty.right + 4,
        dirty.bottom + 4,
    );
    #[cfg(test)]
    let _session = smooth::Session::start();
    let painter = smooth::Painter::new(dc);
    SetMapMode(dc, MM_ANISOTROPIC);
    SetWindowExtEx(dc, layout.width, layout.height, null_mut());
    SetViewportExtEx(dc, width, height, null_mut());
    let canvas = Canvas(dc, layout, Default::default(), painter, damage);
    canvas.render(STATE.get(), ui);
    if dirty.top <= layout.caption_button(13, ui).2 + layout.caption_button(13, ui).4 + 6 {
        canvas.caption(ui);
    }
    if (dirty.left <= 1 || dirty.top <= 1 || dirty.right >= width - 1 || dirty.bottom >= height - 1)
        && (ui.window.is_null() || IsZoomed(ui.window) == 0)
    {
        canvas.3.rim(
            dc,
            width,
            height,
            if ui.window.is_null() {
                24
            } else {
                24 * sizing::dpi(ui.window) / 96
            },
        );
    }
    drop(canvas.3);
    RestoreDC(dc, saved);
    let saved = SaveDC(dc);
    if saved == 0 {
        return;
    }
    IntersectClipRect(
        dc,
        dirty.left - 4,
        dirty.top - 4,
        dirty.right + 4,
        dirty.bottom + 4,
    );
    SetBkMode(dc, TRANSPARENT as _);
    layout::paint_labels(dc, canvas.2.into_inner(), &mut buffer.fonts);
    RestoreDC(dc, saved);
    output(dc);
    if retain {
        buffer.keep();
    }
}
pub unsafe fn above_overlay() -> HWND {
    let win = UI.get().window;
    if !win.is_null() && IsWindowVisible(win) != 0 && IsIconic(win) == 0 {
        win
    } else {
        HWND_TOPMOST
    }
}
pub(super) unsafe fn refresh_action(id: usize, before: Frame) {
    let ui = UI.get();
    if ui.settings || ui.shortcuts || ui.tour.step != 0 {
        refresh();
        return;
    }
    let f = STATE.get().frame;
    match id {
        60..=66 => redraw::invalidate([110], false),
        80..=90 => redraw::invalidate([111], false),
        1 | 103 => redraw::invalidate([id], false),
        2 | 12 | 30..=39 => redraw::invalidate([30 + before.grid, 30 + f.grid, PREVIEW], true),
        3 | 20..=25 => redraw::invalidate([126, 20 + f.ratio, PREVIEW, HEADER], true),
        4..=10 | 200..=260 => redraw::invalidate([112, PREVIEW, HEADER], false),
        _ => refresh(),
    }
}
const HEADER: usize = 256;
const PREVIEW: usize = 257;
pub unsafe fn refresh() {
    let win = UI.get().window;
    if !win.is_null() && IsIconic(win) == 0 {
        InvalidateRect(win, null(), 0);
    }
}
unsafe fn minimize(win: HWND) {
    motion::stop(win);
    keys::listen(None);
    ShowWindow(win, SW_MINIMIZE);
    UI.set(Panel {
        tour: UI.get().tour,
        window: win,
        overlay: UI.get().overlay,
        ..Default::default()
    });
}
fn tray_on(s: State) -> bool {
    !s.tray_off && !s.tray_failed
}
fn shortcut_row(shortcuts: bool, id: usize) -> bool {
    shortcuts && (50..=61).contains(&id)
}
#[test]
fn thickness_never_edits_shortcuts() {
    for x in START..=START + TRACK {
        assert!(!shortcut_row(false, slide(110, x, TRACK)));
    }
    for id in 50..=61 {
        assert!(shortcut_row(true, id));
    }
}
unsafe fn choose(win: HWND, id: usize) {
    if (13..=15).contains(&id) {
        let command = match id {
            13 => SC_MINIMIZE,
            14 if IsZoomed(win) != 0 => SC_RESTORE,
            14 => SC_MAXIMIZE,
            _ => SC_CLOSE,
        };
        UI.set(Panel {
            hover: 0,
            pressed: 0,
            ..UI.get()
        });
        SendMessageW(win, WM_SYSCOMMAND, command as usize, 0);
        return;
    }
    let mut ui = UI.get();
    if ui.settings || id == settings::OPEN {
        settings::select(ui, id);
        return;
    }
    if ui.tour.step > 0 || id == tour::HELP {
        tour::choose(ui, id);
        return;
    }
    match id {
        104 | 106 => {
            motion::animate(win, 124, if id == 104 { 8. } else { -8. }, 0., 220.);
            keys::listen(None);
            ui.shortcuts = id == 104;
            ui.hover = 0;
            // Keyboard users return to the button they opened the page with.
            ui.focus = if id == 106 && ui.focus != 0 { 104 } else { 0 };
            UI.set(ui);
            refresh();
            return;
        }
        _ if shortcut_row(ui.shortcuts, id) => {
            keys::listen(Some(id - 50));
            refresh();
            return;
        }
        105 => {
            keys::reset(ui.overlay);
            refresh();
            return;
        }
        _ => {}
    }
    if id == 103 {
        let on = f32::from(tray_on(STATE.get()));
        motion::animate(win, 125, on, 1. - on, 180.);
    }
    if id == 102 {
        minimize(win);
    } else if id != 0 {
        let before = STATE.get().frame;
        action(UI.get().overlay, id);
        let after = STATE.get().frame;
        if before.style.color != after.style.color {
            motion::cancel(119);
            motion::animate(win, 119, 0.8, 1., 160.);
            for i in 0..3 {
                let component = |color: u32| ((color >> (i * 8)) & 255u32) as f32;
                motion::animate(
                    win,
                    116 + i,
                    component(tint(before.style.color)),
                    component(tint(after.style.color)),
                    240.,
                );
            }
        }
        if before.ratio != after.ratio {
            motion::animate(win, 126, before.ratio as f32, after.ratio as f32, 220.);
        }
        if before.grid != after.grid {
            motion::animate(win, 241 + before.grid, 1., 0., 160.);
            motion::animate(win, 241 + after.grid, 0., 1., 160.);
        }
        for slider in 110..=112 {
            if fraction(before, slider) != fraction(after, slider) {
                motion::animate(
                    win,
                    slider + 3,
                    fraction(before, slider),
                    fraction(after, slider),
                    100.,
                );
            }
        }
    }
}
pub unsafe fn menu(overlay: HWND) {
    let win = UI.get().window;
    if !win.is_null() && IsWindowVisible(win) != 0 && IsIconic(win) == 0 {
        minimize(win);
    } else {
        show(overlay);
    }
}
pub unsafe fn show(overlay: HWND) {
    let mut win = UI.get().window;
    if win.is_null() {
        let name = wide("FrameGuide.Panel");
        let wc = WNDCLASSW {
            hIcon: LoadIconW(GetModuleHandleW(null()), APP_ICON),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: name.as_ptr(),
            lpfnWndProc: Some(events),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            // A separate system shadow can leak into recordings.
            style: 0,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            startup_error("register the control panel");
        }
        win = CreateWindowExW(
            sizing::EXTENDED,
            name.as_ptr(),
            wide("FrameGuide").as_ptr(),
            sizing::STYLE,
            0,
            0,
            W,
            H,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        if win.is_null() {
            startup_error("create the control panel");
        }
        sizing::dark_caption(win);
        SetWindowPos(
            win,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        UI.set(Panel {
            window: win,
            overlay,
            tour: if tour::first_run() {
                tour::Tour::start(STATE.get().frame)
            } else {
                tour::Tour::default()
            },
            ..Default::default()
        });
        if SetWindowDisplayAffinity(win, WDA_EXCLUDEFROMCAPTURE) == 0 {
            let mut state = STATE.get();
            state.excluded = false;
            STATE.set(state);
        }
    }
    if IsIconic(win) != 0 {
        ShowWindow(win, SW_RESTORE);
    } else if IsWindowVisible(win) == 0 {
        sizing::initial(win);
        sizing::cloak(win, true);
        ShowWindow(win, SW_SHOW);
    }
    // Paint the first frame at its starting offset before measuring elapsed motion.
    motion::animate(win, 124, 8., 0., 260.);
    refresh();
    UpdateWindow(win);
    sizing::cloak(win, false);
    if motion::running() {
        motion::cancel(124);
        motion::animate(win, 124, 8., 0., 260.);
    }
    SetForegroundWindow(win);
    SetFocus(win);
    refresh();
}
unsafe extern "system" fn events(win: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut ui = UI.get();
    let mut rc = RECT::default();
    GetClientRect(win, &mut rc);
    let (w, h) = (rc.right.max(1), rc.bottom.max(1));
    let layout = Layout::new(w, h);
    let (x, y) = layout.point(lp as i16 as i32, (lp >> 16) as i16 as i32, ui);
    match msg {
        WM_NCCALCSIZE => sizing::client(win, lp),
        // Keep Windows activation handling, but suppress its temporary frame
        // redraw. Our client fills the whole window in one buffered paint.
        WM_NCACTIVATE => return DefWindowProcW(win, msg, wp, -1),
        WM_NCPAINT => return 0,
        WM_ERASEBKGND => return 1,
        WM_THEMECHANGED | WM_DWMCOMPOSITIONCHANGED => {
            sizing::dark_caption(win);
            refresh();
            return DefWindowProcW(win, msg, wp, lp);
        }
        WM_NCHITTEST => return sizing::hit_test(win, lp, ui, w, h),
        WM_DPICHANGED if lp != 0 => sizing::display(win, *(lp as *const RECT)),
        WM_DISPLAYCHANGE => {
            let mut r = RECT::default();
            GetWindowRect(win, &mut r);
            sizing::display(win, r);
        }
        WM_TIMER if wp == motion::TIMER => motion::tick(win),
        WM_SETTINGCHANGE => {
            motion::stop(win);
            refresh();
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let mut damage = redraw::Damage::pending(win);
            let dc = BeginPaint(win, &mut ps);
            if IsIconic(win) == 0 {
                let r = ps.rcPaint;
                damage.bounds = r;
                draw(
                    w,
                    h,
                    ui,
                    damage,
                    motion::running() || ui.pressed >= 110,
                    |mem| {
                        BitBlt(
                            dc,
                            r.left,
                            r.top,
                            r.right - r.left,
                            r.bottom - r.top,
                            mem,
                            r.left,
                            r.top,
                            SRCCOPY,
                        );
                    },
                );
            }
            EndPaint(win, &ps);
        }
        WM_CLOSE => {
            flush_style();
            motion::stop(win);
            DestroyWindow(ui.overlay);
            DestroyWindow(win);
        }
        WM_GETMINMAXINFO if lp != 0 => sizing::minimum(win, &mut *(lp as *mut MINMAXINFO)),
        WM_EXITSIZEMOVE => sizing::save(win),
        WM_SIZE => {
            if wp == SIZE_MINIMIZED as usize {
                flush_style();
                motion::stop(win);
                keys::listen(None);
            } else {
                // Windows shows new area as black until we paint it, and the old
                // region hides that area. Finish the frame before revealing it.
                InvalidateRect(win, null(), 0);
                let damage = redraw::Damage::rect(redraw::full(w, h));
                draw(w, h, ui, damage, motion::running(), |mem| {
                    sizing::corners(win);
                    let dc = GetDC(win);
                    if BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY) != 0 {
                        ValidateRect(win, null());
                    }
                    ReleaseDC(win, dc);
                });
                // Both do nothing unless the frame above could not be made.
                sizing::corners(win);
                UpdateWindow(win);
            }
        }
        0x02a3 => {
            // WM_MOUSELEAVE
            if ui.hover != 0 {
                motion::animate(win, ui.hover, 1., 0., 160.);
            }
            let previous = ui.hover;
            ui.hover = 0;
            UI.set(ui);
            redraw::invalidate([previous], true);
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let button =
                Layout::new(w, h).caption_at(lp as i16 as i32, (lp >> 16) as i16 as i32, ui);
            let id = if button == 0 {
                layout.hit(x, y)
            } else {
                button
            };
            let old = ui;
            if id != 0 && ui.hover == 0 {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: win,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
            }
            ui.hover = id;
            if old.hover != id {
                if old.hover != 0 {
                    motion::animate(win, old.hover, 1., 0., 160.);
                }
                if id != 0 {
                    motion::animate(win, id, 0., 1., 120.);
                }
            }
            if msg == WM_LBUTTONDOWN {
                ui.focus = 0;
                ui.pressed = id;
                if id >= 110 {
                    ui.track_click = false;
                    motion::animate(win, 128 + id, 8. + 2. * motion::value(id, 0.), 11., 70.);
                }
                SetCapture(win);
            }
            if ui.pressed >= 110 {
                let track = TRACK + layout.extra();
                let (offset, _) = layout.offset(true, 240);
                let px = lp as i16 as f32;
                ui.drag = ((px * layout.width as f32 / w as f32 - (offset + START) as f32)
                    / track as f32)
                    .clamp(0., 1.);
                if old.drag != ui.drag {
                    redraw::invalidate([ui.pressed], false);
                }
                let f = STATE.get().frame;
                let next = slide(ui.pressed, x, track);
                let start = fraction(f, ui.pressed);
                if msg == WM_LBUTTONDOWN {
                    ui.track_click = (start - ui.drag).abs() * track as f32 > 11.;
                    if !ui.track_click {
                        motion::cancel(ui.pressed + 3);
                    }
                } else if old.drag != ui.drag && ui.track_click {
                    ui.track_click = false;
                    motion::cancel(ui.pressed + 3);
                }
                if next != 60 + f.style.width
                    && next != 80 + f.style.opacity
                    && next != 200 + f.zoom as usize / 5
                {
                    apply_action(ui.overlay, next, true);
                }
                if ui.track_click && msg == WM_LBUTTONDOWN {
                    motion::animate(
                        win,
                        ui.pressed + 3,
                        start,
                        fraction(STATE.get().frame, ui.pressed),
                        140.,
                    );
                }
                if msg == WM_LBUTTONUP {
                    if !ui.track_click {
                        motion::animate(
                            win,
                            ui.pressed + 3,
                            ui.drag,
                            fraction(STATE.get().frame, ui.pressed),
                            140.,
                        );
                    }
                    motion::animate(
                        win,
                        128 + ui.pressed,
                        11.,
                        if id == ui.pressed { 10. } else { 8. },
                        120.,
                    );
                }
            }
            if msg == WM_LBUTTONUP {
                if ui.pressed != 0 && ui.pressed < 110 {
                    motion::cancel(128 + ui.pressed);
                    motion::animate(win, 128 + ui.pressed, 2., 0., 180.);
                }
                ui.pressed = 0;
            }
            UI.set(ui);
            if msg == WM_LBUTTONUP {
                flush_style();
                ReleaseCapture();
                if old.pressed == id && id != 0 && id < 110 {
                    choose(win, id);
                    if id == 15 {
                        return 0;
                    }
                }
            }
            if old.hover != id || msg != WM_MOUSEMOVE {
                redraw::invalidate(
                    [
                        old.hover,
                        id,
                        old.pressed,
                        if old.focus != ui.focus { old.focus } else { 0 },
                    ],
                    true,
                );
            }
            if id != 0 {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            }
        }
        WM_CAPTURECHANGED => {
            flush_style();
            let previous = ui.pressed;
            if previous >= 110 {
                motion::cancel(128 + previous);
                motion::cancel(previous + 3);
            }
            ui.pressed = 0;
            UI.set(ui);
            redraw::invalidate([previous], false);
        }
        WM_KILLFOCUS if ui.shortcuts => {
            keys::listen(None);
            refresh();
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if ui.shortcuts && keys::CONFIG.get().editing.is_some() => {
            if lp & (1 << 30) == 0 {
                keys::capture(ui.overlay, wp as u16);
            }
        }
        WM_KEYDOWN => match wp as u16 {
            key @ (VK_0 | VK_OEM_PLUS | VK_ADD | VK_OEM_MINUS | VK_SUBTRACT)
                if GetKeyState(VK_CONTROL.into()) < 0 && GetKeyState(VK_MENU.into()) >= 0 =>
            {
                sizing::adjust(
                    win,
                    match key {
                        VK_0 => 0,
                        VK_ADD | VK_OEM_PLUS => 1,
                        _ => -1,
                    },
                );
            }
            VK_ESCAPE if ui.tour.step > 0 => choose(win, tour::SKIP),
            VK_RETURN if ui.tour.step > 0 && ui.focus == 0 && lp & (1 << 30) == 0 => {
                choose(win, tour::NEXT)
            }
            VK_LEFT | VK_RIGHT if (13..=15).contains(&ui.focus) => {
                let previous = ui.focus;
                ui.focus = 13 + (ui.focus - 13 + if wp as u16 == VK_LEFT { 2 } else { 1 }) % 3;
                UI.set(ui);
                redraw::invalidate([previous, ui.focus], false);
            }
            VK_RIGHT if ui.tour.step > 0 => choose(win, tour::NEXT),
            VK_LEFT if ui.tour.step > 0 => choose(win, tour::BACK),
            VK_ESCAPE if ui.settings => choose(win, settings::BACK),
            VK_ESCAPE if ui.shortcuts => choose(win, 106),
            VK_ESCAPE => minimize(win),
            key @ (VK_TAB | VK_UP | VK_DOWN) if key == VK_TAB || ui.settings || ui.shortcuts => {
                let mut all = tab_stops(STATE.get().frame);
                all.extend((13..=15).map(|id| Layout::new(w, h).caption_button(id, ui)));
                let n = all.len();
                let back = key == VK_UP || key == VK_TAB && GetKeyState(VK_SHIFT as i32) < 0;
                let i = all.iter().position(|a| a.0 == ui.focus).map_or(
                    if back { n - 1 } else { 0 },
                    |i| {
                        if back { (i + n - 1) % n } else { (i + 1) % n }
                    },
                );
                let previous = ui.focus;
                ui.focus = all[i].0;
                UI.set(ui);
                redraw::invalidate([previous, ui.focus, ui.hover], true);
            }
            VK_SPACE | VK_RETURN if ui.focus < 110 && lp & (1 << 30) == 0 => choose(win, ui.focus),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN
                if !ui.settings && !ui.shortcuts && ui.tour.step == 0 =>
            {
                let f = STATE.get().frame;
                let d = if wp as u16 == VK_LEFT || wp as u16 == VK_DOWN {
                    -1
                } else {
                    1
                };
                let id = match ui.focus {
                    20..=25 | 30..=39 | 40..=49 => {
                        let next = neighbor(ui.focus, wp as u16);
                        ui.focus = next;
                        UI.set(ui);
                        next as i32
                    }
                    110 => 60 + (f.style.width as i32 + d).clamp(0, 6),
                    111 => 80 + (f.style.opacity as i32 + d).clamp(0, 10),
                    112 => {
                        if d == 1 {
                            4
                        } else {
                            5
                        }
                    }
                    _ => match wp as u16 {
                        VK_LEFT => 6,
                        VK_RIGHT => 7,
                        VK_UP => 8,
                        _ => 9,
                    },
                };
                choose(win, id as usize);
            }
            _ => {}
        },
        _ => return DefWindowProcW(win, msg, wp, lp),
    }
    0
}
fn tab_stops(f: Frame) -> Vec<Area> {
    areas()
        .filter(|a| match a.0 {
            20..=25 => a.0 == 20 + f.ratio,
            30..=39 => a.0 == 30 + f.grid,
            40..=49 => a.0 == 40 + f.style.color,
            _ => true,
        })
        .collect()
}
#[test]
fn contrast_all_accents() {
    fn luminance(c: u32) -> f64 {
        let linear = |shift: u32| {
            let x = f64::from((c >> shift) & 255) / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(0) + 0.7152 * linear(8) + 0.0722 * linear(16)
    }
    let ratio = |light, dark| (luminance(light) + 0.05) / (luminance(dark) + 0.05);
    for i in 0..COLORS.len() {
        assert!(ratio(tint(i), TILE) >= 4.5 && ratio(tint(i), INK) >= 4.5);
    }
    assert!(ratio(0x87786e, TILE) >= 3.);
    assert!(ratio(0x87786e, BG) >= 3.);
}
#[test]
fn focus_groups_and_warnings() {
    UI.set(Panel::default());
    for color in 0..10 {
        let mut state = State {
            tray_failed: true,
            excluded: false,
            ..Default::default()
        };
        state.frame.style.color = color;
        state.frame.grid = color;
        state.frame.ratio = color % 6;
        STATE.set(state);
        let stops = tab_stops(state.frame);
        assert_eq!(stops.len() + 3, 15);
        for id in [20 + color % 6, 30 + color, 40 + color, 102] {
            assert!(stops.iter().any(|a| a.0 == id));
        }
        unsafe {
            surface(
                W,
                H,
                Panel {
                    focus: 102,
                    ..Default::default()
                },
                |dc| {
                    assert_eq!(GetPixel(dc, 300, 535), tint(color));
                    assert!((34..53).any(|y| (65..197).any(|x| GetPixel(dc, x, y) == 0x79c5ff)));
                    if color == 0 && std::env::var_os("FRAMEGUIDE_PREVIEW").is_some() {
                        let mut data = Vec::new();
                        for y in 0..H {
                            for x in 0..W {
                                data.extend_from_slice(&GetPixel(dc, x, y).to_le_bytes()[..3]);
                            }
                        }
                        std::fs::write("target/failures.rgb", data).unwrap();
                    }
                    assert_eq!(GetPixel(dc, 300, 538), BG);
                },
            );
        }
    }
}
fn neighbor(id: usize, key: u16) -> usize {
    let base = id / 10 * 10;
    let count = if base == 20 { 6 } else { 10 };
    let stride = if base == 30 { 5 } else { 1 };
    let shift = match key {
        VK_UP => count - stride,
        VK_DOWN => stride,
        VK_LEFT => count - 1,
        _ => 1,
    };
    base + (id - base + shift) % count
}
#[test]
fn deck_navigation() {
    assert_eq!(neighbor(20, VK_LEFT), 25);
    assert_eq!(neighbor(39, VK_UP), 34);
    assert_eq!(neighbor(34, VK_DOWN), 39);
    assert_eq!(neighbor(49, VK_RIGHT), 40);
}
#[test]
fn palette_at_small_size() {
    unsafe {
        for color in 0..COLORS.len() {
            let mut s = State {
                excluded: true,
                ..Default::default()
            };
            s.frame.style.color = color;
            s.frame.ratio = 1;
            s.frame.grid = 4;
            STATE.set(s);
            let (w, h) = (320, 506);
            surface(w, h, Panel::default(), |dc| {
                assert_eq!(GetPixel(dc, 277, 167), tint(color));
                if color == 8 && std::env::var_os("FRAMEGUIDE_PREVIEW").is_some() {
                    let mut bytes = Vec::with_capacity((w * h * 3) as usize);
                    for y in 0..h {
                        for x in 0..w {
                            bytes.extend_from_slice(&GetPixel(dc, x, y).to_le_bytes()[..3]);
                        }
                    }
                    std::fs::write("target/small.rgb", bytes).unwrap();
                }
            });
        }
        STATE.set(State::default());
    }
}
#[test]
fn controls() {
    for Area(id, x, y, w, h) in areas() {
        assert_eq!(Layout::new(W, H).hit(x + w / 2, y + h / 2), id);
    }
    for (id, low, high) in [(110, 60, 66), (111, 80, 90), (112, 200, 260)] {
        assert_eq!(slide(id, -100, TRACK), low);
        assert_eq!(slide(id, 500, TRACK), high);
    }
}
#[test]
fn full_hd_surface() {
    unsafe {
        surface(1920, 1080, Panel::default(), |dc| {
            let mut bitmap = BITMAP::default();
            GetObjectW(
                GetCurrentObject(dc, OBJ_BITMAP as u32),
                std::mem::size_of::<BITMAP>() as _,
                (&mut bitmap as *mut BITMAP).cast(),
            );
            assert_eq!((bitmap.bmWidth, bitmap.bmHeight), (1920, 1080));
            assert_ne!(GetPixel(dc, 1919, 1079), u32::MAX);
        });
    }
}
#[test]
fn preview() {
    unsafe {
        STATE.set(State {
            excluded: true,
            ..Default::default()
        });
        for page in 0..6 {
            let shortcuts = page == 1;
            let mut tour = tour::Tour::default();
            if (2..5).contains(&page) {
                tour.step = page - 1;
                if page == 4 {
                    tour = tour::Tour::start(Frame {
                        zoom: 20,
                        ..Default::default()
                    });
                    tour.step = 3;
                }
            }
            UI.set(Panel {
                tour,
                settings: page == settings::PAGE,
                shortcuts,
                ..Default::default()
            });
            for Area(id, x, y, w, h) in areas() {
                assert_eq!(Layout::new(W, H).hit(x + w / 2, y + h / 2), id);
            }
            for (width, height) in [
                (380, 600),
                (760, 380),
                (1400, 720),
                (1920, 1080),
                (3840, 2160),
                (600, 600),
                (700, 600),
                (710, 600),
                (720, 600),
                (960, 420),
                (320, 506),
            ] {
                for dpi in [96, 120, 144, 192, 240] {
                    // Smaller windows are not possible at this scaling.
                    if width * 96 < 320 * dpi || height * 96 < 380 * dpi {
                        continue;
                    }
                    let layout = Layout::at_dpi(width, height, dpi as u32);
                    for area in layout.controls() {
                        let Area(id, x, y, w, h) = area;
                        let (right, split) = Layout::side(UI.get(), area);
                        let (a, b) = layout.offset(right, split);
                        let b = b + layout.lift(id);
                        for (cx, cy) in [
                            (x + w / 2, y + h / 2),
                            (x + 3, y + 3),
                            (x + w - 4, y + h - 4),
                        ] {
                            let (px, py) = (
                                (cx + a) * width / layout.width,
                                (cy + b) * height / layout.height,
                            );
                            let at = format!("{width}x{height} at {dpi}, page {page}, {id}");
                            assert!(px >= 0 && px < width && py >= 0 && py < height, "{at}");
                            let (rx, ry) = layout.point(px, py, UI.get());
                            assert_eq!(layout.hit(rx, ry), id, "{at}");
                        }
                    }
                }
            }
            for (width, height, prefix) in [
                (W, H, ""),
                (760, 380, "wide-"),
                (700, 600, "photo-"),
                (720, 600, "split-"),
            ] {
                if page > 0 && width >= 700 && height == 600 {
                    continue;
                }
                surface(width, height, UI.get(), |dc| {
                    if page == 0 && width == W {
                        assert_eq!(GetPixel(dc, 32, 324), 0xffffff);
                    }
                    if std::env::var_os("FRAMEGUIDE_PREVIEW").is_some() {
                        let mut bytes = Vec::new();
                        for y in 0..height {
                            for x in 0..width {
                                bytes.extend_from_slice(&GetPixel(dc, x, y).to_le_bytes()[..3]);
                            }
                        }
                        std::fs::write(
                            format!(
                                "target/{prefix}{}.rgb",
                                [
                                    "panel",
                                    "shortcuts",
                                    "welcome",
                                    "guides",
                                    "zoom",
                                    "settings"
                                ][page]
                            ),
                            bytes,
                        )
                        .unwrap();
                    }
                });
            }
        }
        UI.set(Panel::default());
    }
}
