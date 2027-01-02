use super::*;
pub const HELP: usize = 107;
pub const SKIP: usize = 70;
pub const BACK: usize = 71;
pub const NEXT: usize = 72;
const CHOICES: [[&str; 3]; 3] = [
    ["16:9", "9:16", "1:1"],
    ["Thirds", "Center", "Outline"],
    ["100%", "120%", "150%"],
];
const VALUES: [[usize; 3]; 3] = [[0, 1, 2], [0, 1, 4], [0, 20, 50]];
#[derive(Clone, Copy, Default)]
pub struct Tour {
    pub step: usize,
    selected: [usize; 3],
}
impl Tour {
    pub fn start(frame: Frame) -> Self {
        let values = [frame.ratio, frame.grid, frame.zoom as usize];
        Self {
            step: 1,
            selected: std::array::from_fn(|i| {
                VALUES[i].iter().position(|v| *v == values[i]).unwrap_or(0)
            }),
        }
    }
    fn settings(self) -> [usize; 3] {
        std::array::from_fn(|i| VALUES[i][self.selected[i]])
    }
    fn view(self) -> [i32; 4] {
        let [ratio, _, zoom] = self.settings();
        let (_, a, b) = RATIOS[ratio];
        let scale = (320. / a as f32).min(180. / b as f32) * 100. / (100 + zoom) as f32;
        let w = (scale * a as f32).round() as i32;
        let h = (scale * b as f32).round() as i32;
        [190 - w / 2, 174 - h / 2, w, h]
    }
}
fn marker() -> Option<std::path::PathBuf> {
    Some(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("FrameGuide")
            .join("welcome-v1"),
    )
}
pub fn first_run() -> bool {
    marker().is_none_or(|p| !p.exists())
}
fn parse_start(s: &str) -> Option<(usize, i32)> {
    let (a, b) = s.split_once(' ')?;
    let (ratio, zoom) = (a.parse().ok()?, b.parse::<i32>().ok()?);
    (ratio < RATIOS.len() && (0..=300).contains(&zoom) && zoom % 5 == 0).then_some((ratio, zoom))
}
pub fn startup() -> (usize, i32) {
    marker()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| parse_start(&s))
        .unwrap_or_default()
}
fn remember(t: Tour, apply: bool) {
    if let Some(p) = marker() {
        if !apply && p.exists() {
            return;
        }
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let [ratio, _, zoom] = t.settings();
        let _ = std::fs::write(
            p,
            if apply {
                format!("{ratio} {zoom}")
            } else {
                "0 0".into()
            },
        );
    }
}
pub fn controls(step: usize) -> Vec<Area> {
    let mut v = vec![Area(SKIP, 184, 16, 54, 32)];
    for i in 0..3 {
        v.push(Area(73 + i, 24 + 112 * i as i32, 417, 108, 44));
    }
    if step > 1 {
        v.push(Area(BACK, 20, 524, 90, 50));
    }
    v.push(if step > 1 {
        Area(NEXT, 120, 524, 240, 50)
    } else {
        Area(NEXT, 20, 524, 340, 50)
    });
    v
}
pub unsafe fn choose(mut ui: Panel, id: usize) {
    let old = ui.tour;
    let win = ui.window;
    match id {
        HELP => ui.tour = Tour::start(STATE.get().frame),
        BACK if old.step > 1 => ui.tour.step -= 1,
        NEXT if old.step < 3 => ui.tour.step += 1,
        SKIP | NEXT => {
            if id == NEXT {
                let [ratio, grid, zoom] = old.settings();
                action(ui.overlay, 10);
                action(ui.overlay, 20 + ratio);
                action(ui.overlay, 30 + grid);
                action(ui.overlay, 200 + zoom / 5);
            }
            remember(old, id == NEXT);
            ui.tour = Tour::default();
        }
        73..=75 => {
            motion::animate(
                win,
                126,
                old.selected[old.step - 1] as f32,
                (id - 73) as f32,
                220.,
            );
            ui.tour.selected[old.step - 1] = id - 73;
            for (i, (a, b)) in old.view().into_iter().zip(ui.tour.view()).enumerate() {
                motion::animate(win, 120 + i, a as f32, b as f32, 320.);
            }
        }
        _ => return,
    }
    if ui.tour.step != old.step {
        motion::stop(win);
        motion::animate(win, 124, if id == BACK { -8. } else { 8. }, 0., 220.);
        ui.focus = 0;
        ui.hover = 0;
    }
    UI.set(ui);
    refresh();
}
unsafe fn landscape(c: &Canvas, t: Tour) {
    let dc = c.0;

    // Clip in device coordinates for the current DPI and supersampling scale.
    let mut pts = [POINT { x: 20, y: 74 }, POINT { x: 360, y: 274 }];
    LPtoDP(dc, pts.as_mut_ptr(), 2);
    let radius = (pts[1].x - pts[0].x) / 10;

    let clip = CreateRoundRectRgn(pts[0].x, pts[0].y, pts[1].x, pts[1].y, radius, radius);
    let saved = SaveDC(dc);
    SelectClipRgn(dc, clip);
    c.3.clip_region(clip);
    DeleteObject(clip);
    let fill = |x, y, w, h, r, color| c.block(Area(0, x, y, w, h), r, color);
    for y in 74..275 {
        let color = if y < 203 {
            motion::mix(0xb46124, 0x9ccaff, (y - 74) as f32 / 129.)
        } else {
            motion::mix(0xbb987e, 0x62361e, (y - 203) as f32 / 72.)
        };
        fill(19, y, 343, 2, 0, color);
    }
    fill(174, 142, 32, 32, 16, 0xcdf2ff);
    let poly = |points: &[(i32, i32)], color| {
        let verts: Vec<_> = points.iter().map(|&(x, y)| POINT { x, y }).collect();
        if c.3.polygon(dc, &verts, color) {
            return;
        }
        SetDCBrushColor(dc, color);
        Polygon(dc, verts.as_ptr(), verts.len() as _);
    };
    poly(
        &[
            (18, 155),
            (58, 139),
            (84, 169),
            (111, 158),
            (164, 195),
            (199, 200),
            (253, 162),
            (282, 175),
            (322, 145),
            (366, 157),
            (366, 204),
            (18, 204),
        ],
        0x977071,
    );
    poly(
        &[
            (18, 162),
            (51, 173),
            (72, 167),
            (139, 197),
            (193, 204),
            (18, 204),
        ],
        0x795041,
    );
    poly(
        &[(211, 204), (268, 184), (297, 186), (365, 154), (365, 204)],
        0x714333,
    );
    for i in 0..12 {
        let width = 7 + (i * 13) % 32;
        fill(190 - width / 2 + i % 4, 205 + i * 4, width, 1, 0, 0xb3d7ff);
    }
    poly(
        &[
            (18, 182),
            (82, 201),
            (123, 209),
            (84, 216),
            (167, 238),
            (18, 274),
        ],
        0x512e1b,
    );
    poly(
        &[
            (365, 184),
            (302, 209),
            (271, 220),
            (306, 225),
            (228, 244),
            (365, 266),
        ],
        0x482916,
    );
    poly(&[(18, 211), (110, 245), (218, 276), (18, 276)], 0x311e10);
    poly(&[(365, 224), (319, 235), (177, 276), (365, 276)], 0x311e10);
    if t.step == 3 {
        for (y, plus) in [(153, true), (176, false)] {
            fill(327, y, 18, 18, 9, 0x38291e);
            fill(331, y + 8, 10, 2, 0, TEXT);
            if plus {
                fill(335, y + 4, 2, 10, 0, TEXT);
            }
        }
    }
    let [x, y, w, h] =
        std::array::from_fn(|i| motion::value(120 + i, t.view()[i] as f32).round() as i32);
    let frame = Frame {
        grid: t.settings()[1],
        ..Default::default()
    };
    for &p in frame.lines() {
        fill(x + w * p / 10000, y, 1, h, 0, 0xf5ede9);
        fill(x, y + h * p / 10000, w, 1, 0, 0xf5ede9);
    }
    for a in [x, x + w - 2] {
        fill(a, y, 2, h, 0, 0xffffff);
    }
    for b in [y, y + h - 2] {
        fill(x, b, w, 2, 0, 0xffffff);
    }
    c.3.reset();
    RestoreDC(dc, saved);
}
pub unsafe fn render(c: &Canvas, ui: Panel) {
    let t = ui.tour;
    let i = t.step - 1;
    let text = |y, h, txt: &str, px, weight, color| {
        c.text(Area(0, 12, y, 356, h), txt, px, weight, color, DT_CENTER)
    };
    c.logo(20, 17, 34);
    c.text(
        Area(0, 62, 17, 120, 34),
        "FrameGuide",
        18,
        650,
        TEXT,
        DT_LEFT,
    );
    c.origin(false, 0, 0);
    let center = c.1.extra() / 2;
    let (_, top) = c.1.offset(false, 0);
    SetWindowOrgEx(c.0, -center, -top, null_mut());
    if c.visible(Area(0, 12, 68, 356, 214)) {
        landscape(c, t);
    }

    c.block(Area(0, 20, 61, 340, 3), 2, RULE);
    c.block(Area(0, 20, 61, (340) * t.step as i32 / 3, 3), 2, TINT);
    let (left, top) = c.1.offset(true, 240);
    SetWindowOrgEx(c.0, -left - center, -top, null_mut());
    c.glass(Area(0, 20, 413, 340, 52), 16, TILE);
    let selected = motion::value(126, t.selected[i] as f32);
    c.pill(24. + 112. * selected, 417, 108., 44, 12, TINT);
    c.page_shift();
    text(
        291,
        38,
        ["Choose a format", "Line up the shot", "Leave the HUD out"][i],
        26,
        650,
        TEXT,
    );
    let copy = [
        [
            "Record the full screen. Pick the shape",
            "you want to crop to when you edit.",
        ],
        [
            "Use the grid to position your subject,",
            "or choose Outline for a clear view.",
        ],
        [
            "Zoom in to leave game controls outside",
            "the frame. Your recording stays full size.",
        ],
    ];
    for j in 0..2 {
        text(337 + j * 22, 23, copy[i][j as usize], 15, 400, SOFT);
    }
    SetViewportOrgEx(c.0, 0, 0, null_mut());
    text(482, 24, &format!("Step {} of 3", t.step), 13, 500, SOFT);
    for area in c.1.controls() {
        let id = area.0;
        c.origin(id != SKIP, 240, 0);
        if !c.visible(area) {
            continue;
        }
        let chosen = id == 73 + t.selected[i] || id == NEXT;
        let active = ui.pressed == id;
        let radius = match id {
            BACK | NEXT => 25,
            SKIP => 16,
            _ => 12,
        };
        if ui.focus == id {
            c.focus_ring(area, radius, TINT);
        }
        let heat = motion::value(id, if ui.hover == id { 1. } else { 0. });
        let base = if chosen { TINT } else { TILE };
        let tile = motion::mix(base, TEXT, if active { 0.19 } else { heat * 0.10 });
        if !(73..=75).contains(&id) {
            c.pressed_glass(area, active, radius, tile);
        } else if ui.focus == id || active || (heat > 0. && !chosen) {
            c.block(area, radius, tile);
        }
        let label = match id {
            SKIP => "Skip",
            BACK => "Back",
            NEXT if i == 2 => "Use this frame",
            NEXT => "Continue",
            _ => CHOICES[i][id - 73],
        };
        c.text(
            area,
            label,
            if id == NEXT { 16 } else { 14 },
            600,
            if id == NEXT || ((73..=75).contains(&id) && ((id - 73) as f32 - selected).abs() < 0.45)
            {
                INK
            } else if id == SKIP {
                SOFT
            } else {
                TEXT
            },
            DT_CENTER,
        );
    }
}
#[test]
fn framing() {
    assert_eq!(parse_start("1 20"), Some((1, 20)));
    assert_eq!(parse_start("99 20"), None);
    assert_eq!(parse_start("1 -5"), None);
    assert_eq!(parse_start(""), None);
    let mut t = Tour::start(Frame::default());
    assert_eq!(t.view(), [30, 84, 320, 180]);
    t.selected = [1, 2, 1];
    assert_eq!(t.settings(), [1, 4, 20]);
    assert_eq!(t.view(), [148, 99, 84, 150]);
}
