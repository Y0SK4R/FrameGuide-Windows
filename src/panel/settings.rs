use super::*;
use std::{fs, path::PathBuf};

pub const OPEN: usize = 108;
pub const BACK: usize = 97;
pub const PAGE: usize = 5;
pub const RESTORE: usize = 91;
const HIDDEN: usize = 92;
const TRAY_TOGGLE: usize = 93;
const REDUCE: usize = 94;
const RESET: usize = 95;
const REPLAY: usize = 96;
// Motion slots for the toggle knobs, one per row from RESTORE to REDUCE.
pub const SLOT: usize = 251;
const ROW: i32 = 60;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
struct Preferences {
    remember: bool,
    hidden: bool,
    reduce: bool,
    frame: Option<[i32; 4]>,
}
thread_local! {
    static PREFS:Cell<Preferences>=Cell::default();
    static UNSAVED:Cell<bool>=const{Cell::new(false)};
}
fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("FrameGuide/preferences.txt"))
}
impl Preferences {
    fn decode(s: &str) -> Option<Self> {
        let mut it = s.split_whitespace();
        if it.next()? != "v1" {
            return None;
        }
        let mut flag = || match it.next()? {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
        let (remember, hidden, reduce) = (flag()?, flag()?, flag()?);
        let frame = if remember {
            let mut n = || it.next()?.parse::<i32>().ok();
            let [r, z, x, y] = [n()?, n()?, n()?, n()?];
            if r as usize >= RATIOS.len()
                || !(0..=300).contains(&z)
                || z % 5 != 0
                || x.unsigned_abs() > 100000
                || y.unsigned_abs() > 100000
            {
                return None;
            }
            Some([r, z, x, y])
        } else {
            None
        };
        Some(Self {
            remember,
            hidden,
            reduce,
            frame,
        })
    }
    fn encode(self) -> String {
        let mut s = format!(
            "v1 {} {} {}",
            self.remember as u8, self.hidden as u8, self.reduce as u8
        );
        if let Some([r, z, x, y]) = self.frame {
            s.push_str(&format!(" {r} {z} {x} {y}"));
        }
        s
    }
}
pub fn load(f: &mut Frame) -> bool {
    let p = path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| Preferences::decode(&s))
        .unwrap_or_default();
    PREFS.set(p);
    if let Some([r, z, x, y]) = p.frame {
        f.ratio = r as usize;
        f.zoom = z;
        f.dx = x;
        f.dy = y;
    }
    p.hidden
}
pub fn reduce_motion() -> bool {
    PREFS.get().reduce
}
fn save(mut p: Preferences) {
    let f = STATE.get().frame;
    p.frame = p.remember.then_some([f.ratio as i32, f.zoom, f.dx, f.dy]);
    PREFS.set(p);
    let saved = path().is_some_and(|file| {
        fs::create_dir_all(file.parent().unwrap())
            .and_then(|_| fs::write(file, p.encode()))
            .is_ok()
    });
    UNSAVED.set(!saved);
}
pub fn on_exit() {
    let p = PREFS.get();
    if p.remember || UNSAVED.get() {
        save(p);
    }
}
// The two groups sit 216 apart, which lines them up in the split view.
pub(super) fn controls() -> Vec<Area> {
    (0..6)
        .map(|i| {
            Area(
                RESTORE + i,
                16,
                104 + i as i32 / 3 * 216 + i as i32 % 3 * ROW,
                348,
                ROW,
            )
        })
        .chain([Area(BACK, 258, 541, 106, 38)])
        .collect()
}
fn is_on(id: usize) -> Option<bool> {
    let p = PREFS.get();
    match id {
        RESTORE => Some(p.remember),
        HIDDEN => Some(p.hidden),
        TRAY_TOGGLE => Some(tray_on(STATE.get())),
        REDUCE => Some(p.reduce),
        _ => None,
    }
}
pub(super) unsafe fn select(mut ui: Panel, id: usize) {
    let win = ui.window;
    let mut p = PREFS.get();
    let before = is_on(id);
    match id {
        OPEN | BACK | REPLAY => {
            ui.settings = id == OPEN;
            ui.hover = 0;
            // Keyboard users return to the button they opened the page with.
            ui.focus = if id == BACK && ui.focus != 0 { OPEN } else { 0 };
            UI.set(ui);
            if id == REPLAY {
                tour::choose(ui, tour::HELP);
                return;
            }
            motion::animate(win, 124, if ui.settings { 8. } else { -8. }, 0., 220.);
        }
        RESTORE | HIDDEN | REDUCE => {
            match id {
                RESTORE => p.remember = !p.remember,
                HIDDEN => p.hidden = !p.hidden,
                _ => p.reduce = !p.reduce,
            }
            save(p);
            if p.reduce {
                motion::stop(win);
            }
        }
        TRAY_TOGGLE => action(ui.overlay, 103),
        RESET => sizing::adjust(win, 0),
        _ => return,
    }
    if let (Some(a), Some(b)) = (before, is_on(id)) {
        motion::animate(win, SLOT + id - RESTORE, f32::from(a), f32::from(b), 180.);
    }
    refresh();
}
pub(super) unsafe fn render(c: &Canvas, ui: Panel, s: State, accent: u32) {
    let extra = c.1.extra();
    c.page_shift();
    c.origin(false, 0, c.1.lift(RESTORE));
    c.text(Area(0, 20, 16, 210, 30), "Settings", 23, 700, TEXT, DT_LEFT);
    let (label, color) = if UNSAVED.get() {
        ("Could not save preferences", 0x79c5ff)
    } else if !s.excluded {
        ("May be recorded", 0x79c5ff)
    } else {
        ("Changes save automatically.", SOFT)
    };
    let weight = if color == SOFT { 400 } else { 700 };
    c.text(
        Area(0, 20, 48, 340 + extra, 20),
        label,
        13,
        weight,
        color,
        DT_LEFT,
    );
    for area in c.1.controls() {
        let Area(id, x, y, w, h) = area;
        c.origin(id >= REDUCE, 216, c.1.lift(id));
        if matches!(id, RESTORE | REDUCE) {
            let title = if id == RESTORE { "Behavior" } else { "Panel" };
            c.text(Area(0, 20, y - 24, 200, 22), title, 14, 600, TEXT, DT_LEFT);
            c.glass(Area(0, x, y, w, 3 * ROW), 16, TILE);
        }
        if !c.visible(area) {
            continue;
        }
        let heat = motion::value(id, if ui.hover == id { 1. } else { 0. });
        let pressed = ui.pressed == id;
        let lit = |base| motion::mix(base, TEXT, if pressed { 0.19 } else { heat * 0.1 });
        if id == BACK {
            if ui.focus == id {
                c.focus_ring(area, 19, accent);
            }
            c.pressed_glass(area, pressed, 19, lit(accent));
            c.text(area, "Back", 14, 600, INK, DT_CENTER);
            continue;
        }
        if !matches!(id, RESTORE | REDUCE) {
            c.block(Area(0, 30, y, w - 28, 1), 0, RULE);
        }
        // The highlight follows the card: radius 16 minus 5 of padding.
        let inner = Area(0, x + 5, y + 5, w - 10, h - 10);
        if ui.focus == id {
            c.focus_ring(inner, 11, accent);
        }
        if ui.focus == id || pressed || heat > 0. {
            c.block(inner, 11, lit(TILE));
        }
        let (title, detail) = match id {
            RESTORE => (
                "Remember framing",
                "Restore ratio, zoom and position on launch",
            ),
            HIDDEN => (
                "Start with guides hidden",
                "Show the guides when you’re ready",
            ),
            TRAY_TOGGLE if s.tray_failed => ("Keep in tray", "Tray failed · Retry"),
            TRAY_TOGGLE => ("Keep in tray", "Show FrameGuide next to the clock"),
            REDUCE => ("Reduce motion", "Skip transitions between pages and states"),
            RESET => ("Panel size", "Return to the compact window"),
            _ => ("Walkthrough", "Practice framing a recording"),
        };
        let failed = id == TRAY_TOGGLE && s.tray_failed;
        c.text(
            Area(0, x + 14, y + 9, w - 84, 22),
            title,
            14,
            600,
            TEXT,
            DT_LEFT,
        );
        c.text(
            Area(0, x + 14, y + 30, w - 84, 20),
            detail,
            13,
            400,
            if failed { 0x79c5ff } else { SOFT },
            DT_LEFT,
        );
        if let Some(on) = is_on(id) {
            c.toggle(x + w - 56, y + 19, SLOT + id - RESTORE, on, accent);
        } else {
            c.text(
                Area(0, x + w - 84, y, 70, h),
                if id == RESET { "Reset" } else { "Replay" },
                14,
                600,
                accent,
                DT_RIGHT,
            );
        }
    }
    // Keep the version at the far left, opposite Back.
    c.origin(false, 0, c.1.lift(BACK) - if c.1.wide { 216 } else { 0 });
    let arch = if cfg!(target_arch = "x86") {
        "x86"
    } else {
        "x64"
    };
    c.text(
        Area(0, 20, 541, 220, 38),
        &format!("FrameGuide {}  ·  {arch}", env!("CARGO_PKG_VERSION")),
        13,
        400,
        SOFT,
        DT_LEFT,
    );
}
#[test]
fn settings_roundtrip() {
    let p = Preferences {
        remember: true,
        hidden: true,
        reduce: true,
        frame: Some([2, 120, -32, 48]),
    };
    assert_eq!(Preferences::decode(&p.encode()), Some(p));
    for invalid in [
        "v1 1 0 0 99 0 0 0",
        "v1 1 1 1 0 4 10 0",
        "v1 1 0",
        "v1 1 0 0 0 0 -2147483648 0",
    ] {
        assert_eq!(Preferences::decode(invalid), None);
    }
}
