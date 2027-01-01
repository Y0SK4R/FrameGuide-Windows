use super::*;
#[cfg(test)]
mod live;
mod motion;
mod tour;
pub(crate) use tour::startup;
const W: i32 = 380;
const H: i32 = 600;
const BG: u32 = 0x1c1918;
const TILE: u32 = 0x393431;
const TEXT: u32 = 0xfaf8f7;
const SOFT: u32 = 0xc6bdb9;
const BLUE: u32 = 0xe36c04;
const TINT: u32 = 0xffb65f;
const TRACK: i32 = 164;
const START: i32 = 122;
const SLIDERS: [i32; 3] = [378, 418, 458];
#[derive(Clone, Copy, Default)]
struct Panel {
    tour: tour::Tour,
    shortcuts: bool,
    window: HWND,
    overlay: HWND,
    hover: usize,
    pressed: usize,
    focus: usize,
}
thread_local! {static UI:Cell<Panel>=Cell::default();}
#[derive(Clone, Copy)]
struct Area(usize, i32, i32, i32, i32);
fn areas() -> Vec<Area> {
    if UI.get().tour.step > 0 {
        return tour::controls(UI.get().tour.step);
    }
    if UI.get().shortcuts {
        let mut list: Vec<_> = (0..12)
            .map(|i| Area(50 + i, 18, 76 + 36 * i as i32, 344, 32))
            .collect();
        list.extend([Area(105, 18, 545, 154, 38), Area(106, 256, 545, 106, 38)]);
        return list;
    }
    let mut v = vec![
        Area(tour::HELP, 215, 17, 32, 32),
        Area(1, 254, 17, 64, 32),
        Area(101, 326, 17, 34, 32),
    ];
    for i in 0..6 {
        v.push(Area(20 + i, 20 + i as i32 * 58, 99, 50, 34));
    }
    for i in 0..GRIDS.len() {
        v.push(Area(
            30 + i,
            20 + (i as i32 % 5) * 69,
            181 + (i as i32 / 5) * 52,
            64,
            46,
        ));
    }
    for i in 0..10 {
        v.push(Area(40 + i, 19 + i as i32 * 35, 317, 28, 32));
    }
    for (i, y) in SLIDERS.iter().enumerate() {
        v.push(Area(110 + i, START - 10, *y - 16, TRACK + 20, 32));
    }
    v.extend([
        Area(103, 18, 490, 344, 34),
        Area(104, 18, 541, 101, 39),
        Area(10, 126, 541, 70, 39),
        Area(99, 203, 541, 60, 39),
        Area(102, 270, 541, 92, 39),
    ]);
    v
}
fn hit(x: i32, y: i32) -> usize {
    areas()
        .into_iter()
        .find(|&Area(_, a, b, w, h)| x >= a && x < a + w && y >= b && y < b + h)
        .map_or(0, |a| a.0)
}
fn slide(id: usize, x: i32) -> usize {
    let (base, n) = match id {
        110 => (60, 6),
        111 => (80, 10),
        _ => (200, 60),
    };
    base + (((x - START).clamp(0, TRACK) * n + TRACK / 2) / TRACK) as usize
}
struct Canvas(HDC);
impl Canvas {
    unsafe fn block(&self, area: Area, r: i32, color: u32) {
        let Area(_, x, y, w, h) = area;
        SetDCBrushColor(self.0, color);
        RoundRect(self.0, x, y, x + w + 1, y + h + 1, r * 2, r * 2);
    }
    unsafe fn text(&self, area: Area, label: &str, px: i32, weight: u32, color: u32, align: u32) {
        let Area(_, x, y, w, h) = area;
        let font = CreateFontW(
            -px,
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as _,
            0,
            0,
            ANTIALIASED_QUALITY as _,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let old = SelectObject(self.0, font);
        SetTextColor(self.0, color);
        DrawTextW(
            self.0,
            wide(label).as_ptr(),
            -1,
            &mut RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            },
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | align,
        );
        SelectObject(self.0, old);
        DeleteObject(font);
    }
    unsafe fn render(&self, mut s: State, ui: Panel) {
        let dc = self.0;
        let save = SaveDC(dc);
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(NULL_PEN));
        SetBkMode(dc, TRANSPARENT as _);
        let fill = |x, y, w, h, r, c| self.block(Area(0, x, y, w, h), r, c);
        let label = |x, y, w, t: &str| self.text(Area(0, x, y, w, 22), t, 14, 600, TEXT, DT_LEFT);
        let note = |y, t: &str| self.text(Area(0, 120, y, 240, 22), t, 13, 400, SOFT, DT_RIGHT);
        fill(0, 0, W, H, 0, BG);
        if ui.tour.step > 0 {
            tour::render(self, ui);
            RestoreDC(dc, save);
            return;
        }
        let dy = motion::value(124, 0.).round() as i32;
        if dy != 0 {
            SetWindowOrgEx(dc, 0, -dy, null_mut());
        }
        let config = keys::CONFIG.get();
        let unavailable = config.failed.iter().filter(|v| **v).count();
        if ui.shortcuts {
            self.text(
                Area(0, 20, 12, 340, 30),
                "Keyboard shortcuts",
                20,
                650,
                TEXT,
                DT_LEFT,
            );
            self.text(
                Area(0, 20, 41, 344, 22),
                if config.editing.is_some() {
                    "Press keys · Delete to clear · Esc to cancel"
                } else {
                    "Select an action to change its global shortcut."
                },
                13,
                400,
                SOFT,
                DT_LEFT,
            );
            for area in areas() {
                let Area(id, x, y, w, h) = area;
                let focus = ui.focus == id;
                let hot = ui.hover == id || ui.pressed == id;
                if focus {
                    fill(x - 2, y - 2, w + 4, h + 4, 10, TINT);
                }
                let editing = config.editing.map(|i| i + 50) == Some(id);
                self.block(
                    area,
                    8,
                    if editing || id == 106 {
                        BLUE
                    } else if hot {
                        0x494440
                    } else {
                        TILE
                    },
                );
                if id >= 105 {
                    self.text(
                        area,
                        if id == 105 {
                            "Restore defaults"
                        } else {
                            "Back"
                        },
                        14,
                        600,
                        TEXT,
                        DT_CENTER,
                    );
                } else {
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
                        Area(0, x + 146, y, w - 156, h),
                        &key,
                        13,
                        500,
                        if config.failed[i] {
                            0x9595ff
                        } else if editing {
                            TEXT
                        } else {
                            TINT
                        },
                        DT_RIGHT,
                    );
                }
            }
            let msg = if keys::LABELS.contains(&config.notice) {
                format!("Already used by {}", config.notice)
            } else if config.notice.is_empty() && unavailable > 0 {
                "Red shortcuts are unavailable.".into()
            } else {
                config.notice.to_string()
            };
            self.text(Area(0, 15, 508, 350, 30), &msg, 13, 500, TEXT, DT_CENTER);
            RestoreDC(dc, save);
            return;
        }
        let icon = LoadIconW(GetModuleHandleW(null()), APP_ICON);
        DrawIconEx(dc, 18, 14, icon, 38, 38, 0, null_mut(), DI_NORMAL);
        self.text(
            Area(0, 64, 10, 178, 26),
            "FrameGuide",
            19,
            650,
            TEXT,
            DT_LEFT,
        );
        let (w, h) = if cfg!(test) { (1920, 1080) } else { size() };
        let [x, y, r, b] = s.frame.bounds(w, h);
        let status = if !s.excluded {
            "Check capture settings".to_string()
        } else if unavailable > 0 {
            format!("{} shortcuts unavailable", unavailable)
        } else {
            format!("{} × {} px", r - x, b - y)
        };
        self.text(Area(0, 65, 33, 185, 20), &status, 12, 400, SOFT, DT_LEFT);
        fill(20, 63, 340, 1, 0, 0x383333);
        fill(16, 95, 348, 42, 15, 0x292524);
        fill(13, 356, 354, 125, 18, 0x292524);
        let f = s.frame;
        let style = f.style;
        label(20, 72, 90, "Format");
        note(72, RATIOS[f.ratio].0.split_whitespace().last().unwrap());
        label(20, 152, 90, "Guides");
        let hint = if ui.focus != 0 { ui.focus } else { ui.hover };
        note(
            152,
            GRIDS[if (30..40).contains(&hint) {
                hint - 30
            } else {
                f.grid
            }],
        );
        label(20, 290, 110, "Outline color");
        note(
            290,
            COLORS[if (40..50).contains(&hint) {
                hint - 40
            } else {
                style.color
            }]
            .0,
        );
        fill(20, 483, 340, 1, 0, 0x403c3a);
        for area in areas() {
            let Area(id, x, y, w, h) = area;
            let over = ui.hover == id;
            let active = ui.pressed == id;
            let selected = id == 20 + f.ratio || id == 30 + f.grid || id == 102;
            let hover = motion::value(id, if over { 1. } else { 0. });
            let base = if selected {
                BLUE
            } else if (20..26).contains(&id) {
                0x292524
            } else if id == 99 {
                BG
            } else {
                TILE
            };
            let tile = if active {
                0x94511b
            } else {
                motion::mix(base, 0xffffff, hover * 0.10)
            };
            if ui.focus == id {
                fill(x - 3, y - 3, w + 6, h + 6, 12, TINT);
                fill(x - 1, y - 1, w + 2, h + 2, 10, BG);
            }
            let button = |t: &str, px, fg| {
                let d = if active { 1 } else { 0 };
                self.block(
                    Area(id, x + d, y + d, w - 2 * d, h - 2 * d),
                    if id == 101 || id == tour::HELP {
                        16
                    } else {
                        11
                    },
                    tile,
                );
                self.text(area, t, px, 600, fg, DT_CENTER);
            };
            match id {
                tour::HELP => button("?", 16, TEXT),
                1 => button(if s.hidden { "Show" } else { "Hide" }, 13, TEXT),
                101 => button("−", 22, TEXT),
                103 => {
                    self.block(area, 10, if over || active { tile } else { BG });
                    label(
                        22,
                        496,
                        270,
                        if s.tray_failed {
                            "Tray unavailable · Retry"
                        } else {
                            "Show in system tray"
                        },
                    );
                    let on = !s.tray_off && !s.tray_failed;
                    fill(316, 496, 42, 22, 11, if on { BLUE } else { 0x615c58 });
                    fill(
                        motion::value(125, if on { 338. } else { 318. }).round() as i32,
                        498,
                        18,
                        18,
                        9,
                        TEXT,
                    );
                }
                102 => button("Done", 15, TEXT),
                104 => button("Shortcuts", 14, TEXT),
                10 => button("Reset", 14, TEXT),
                99 => button("Quit", 14, 0xbab4ff),
                20..=25 => button(
                    RATIOS[id - 20].0.split_whitespace().next().unwrap(),
                    14,
                    TEXT,
                ),
                30..=39 => {
                    self.block(area, 10, tile);
                    let (a, b) = (x + 14, y + 11);
                    let ink = if selected { TEXT } else { 0xe4dbd8 };
                    fill(a, b, 36, 24, 4, ink);
                    fill(a + 2, b + 2, 32, 20, 2, tile);
                    if id == 32 {
                        self.text(area, "φ", 18, 600, ink, DT_CENTER);
                    } else if id == 39 {
                        fill(a + 5, b + 4, 26, 16, 1, ink);
                        fill(a + 6, b + 5, 24, 14, 1, tile);
                    } else {
                        for &p in (Frame {
                            grid: id - 30,
                            ..Default::default()
                        })
                        .lines()
                        {
                            if !matches!(id, 35 | 37) {
                                fill(a + 36 * p / 10000, b, 1, 24, 0, ink);
                            }
                            if id != 36 {
                                fill(a, b + 24 * p / 10000, 36, 1, 0, ink);
                            }
                        }
                    }
                }
                40..=49 => {
                    let chosen = id == 40 + style.color;
                    if chosen || over {
                        fill(x - 1, y + 1, 30, 30, 15, if chosen { TINT } else { SOFT });
                        fill(x + 1, y + 3, 26, 26, 13, BG);
                    }
                    fill(x + 3, y + 5, 22, 22, 11, COLORS[id - 40].1);
                }
                110..=112 => {
                    let i = id - 110;
                    let cy = SLIDERS[i];
                    let (pos, n, value) = match i {
                        0 => (style.width as i32, 6, format!("{} px", WIDTHS[style.width])),
                        1 => (
                            style.opacity as i32,
                            10,
                            format!("{}%", OPACITY[style.opacity]),
                        ),
                        _ => (f.zoom / 5, 60, format!("{}%", 100 + f.zoom)),
                    };
                    label(20, cy - 11, 92, ["Thickness", "Opacity", "Zoom"][i]);
                    let p = (TRACK * pos + n / 2) / n;
                    fill(START, cy - 3, TRACK, 6, 3, 0x514b47);
                    if p > 0 {
                        fill(START, cy - 3, p, 6, 3, 0xff890f);
                    }
                    let rad = if active {
                        11
                    } else {
                        8 + (2. * hover).round() as i32
                    };
                    fill(START + p - rad, cy - rad, 2 * rad, 2 * rad, rad, TEXT);
                    self.text(
                        Area(0, 301, cy - 13, 59, 26),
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

unsafe fn surface(width: i32, height: i32, ui: Panel, mut output: impl FnMut(HDC)) {
    let display = GetDC(null_mut());
    let dc = CreateCompatibleDC(display);
    let bmp = CreateCompatibleBitmap(display, width * 2, height * 2);
    let result = CreateCompatibleDC(display);
    let small = CreateCompatibleBitmap(display, width, height);
    let prev = SelectObject(result, small);
    ReleaseDC(null_mut(), display);
    let old = SelectObject(dc, bmp);
    let saved = SaveDC(dc);
    SetMapMode(dc, MM_ANISOTROPIC);
    SetWindowExtEx(dc, W, H, null_mut());
    SetViewportExtEx(dc, width * 2, height * 2, null_mut());
    Canvas(dc).render(STATE.get(), ui);
    RestoreDC(dc, saved);
    SetStretchBltMode(result, HALFTONE);
    SetBrushOrgEx(result, 0, 0, null_mut());
    StretchBlt(
        result,
        0,
        0,
        width,
        height,
        dc,
        0,
        0,
        width * 2,
        height * 2,
        SRCCOPY,
    );
    output(result);
    SelectObject(result, prev);
    DeleteObject(small);
    DeleteDC(result);
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}
pub unsafe fn above_overlay() -> HWND {
    let win = UI.get().window;
    if !win.is_null() && IsWindowVisible(win) != 0 && IsIconic(win) == 0 {
        win
    } else {
        HWND_TOPMOST
    }
}
pub unsafe fn refresh() {
    let win = UI.get().window;
    if !win.is_null() {
        InvalidateRect(win, null(), 0);
    }
}
unsafe fn close(win: HWND) {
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
unsafe fn choose(win: HWND, id: usize) {
    let mut ui = UI.get();
    if ui.tour.step > 0 || id == tour::HELP {
        tour::choose(ui, id);
        return;
    }
    match id {
        104 | 106 => {
            motion::animate(win, 124, if id == 104 { 12. } else { -12. }, 0., 240.);
            keys::listen(None);
            ui.shortcuts = id == 104;
            ui.hover = 0;
            ui.focus = 0;
            UI.set(ui);
            refresh();
            return;
        }
        50..=61 => {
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
        let on = !STATE.get().tray_off;
        motion::animate(
            win,
            125,
            if on { 338. } else { 318. },
            if on { 318. } else { 338. },
            220.,
        );
    }
    if id == 101 || id == 102 {
        close(win);
    } else if id != 0 {
        action(UI.get().overlay, id);
    }
}
unsafe fn resize(win: HWND) {
    let dpi = GetDpiForWindow(win) as i32;
    let mut work = RECT::default();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
    let scale = dpi
        .min((work.bottom - work.top - 12) * 96 / H)
        .min((work.right - work.left - 12) * 96 / W)
        .max(48);
    let (w, h) = (W * scale / 96, H * scale / 96);
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let x = (pt.x - w / 2).clamp(work.left, (work.right - w).max(work.left));
    let y = (pt.y - 32).clamp(work.top, (work.bottom - h).max(work.top));
    SetWindowPos(win, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
    let radius = 40 * scale / 96;
    SetWindowRgn(
        win,
        CreateRoundRectRgn(0, 0, w + 1, h + 1, radius, radius),
        1,
    );
}
pub unsafe fn menu(overlay: HWND) {
    let win = UI.get().window;
    if !win.is_null() && IsWindowVisible(win) != 0 && IsIconic(win) == 0 {
        close(win);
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
            style: CS_DROPSHADOW,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            startup_error("register the control panel");
        }
        win = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_APPWINDOW,
            name.as_ptr(),
            wide("FrameGuide").as_ptr(),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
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
        SetWindowDisplayAffinity(win, WDA_EXCLUDEFROMCAPTURE);
    }
    if IsIconic(win) != 0 {
        ShowWindow(win, SW_RESTORE);
    } else if IsWindowVisible(win) == 0 {
        resize(win);
        ShowWindow(win, SW_SHOW);
    }
    motion::animate(win, 124, 12., 0., 260.);
    SetForegroundWindow(win);
    SetFocus(win);
    refresh();
}
unsafe extern "system" fn events(win: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let mut ui = UI.get();
    let mut rc = RECT::default();
    GetClientRect(win, &mut rc);
    let (w, h) = (rc.right.max(1), rc.bottom.max(1));
    let (x, y) = (
        (lp as i16 as i32) * W / w,
        ((lp >> 16) as i16 as i32) * H / h,
    );
    match msg {
        WM_TIMER if wp == motion::TIMER => motion::tick(win),
        WM_SETTINGCHANGE => {
            motion::stop(win);
            refresh();
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(win, &mut ps);
            surface(w, h, ui, |mem| {
                BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            });
            EndPaint(win, &ps);
        }
        WM_CLOSE => close(win),
        0x02a3 => {
            // WM_MOUSELEAVE
            if ui.hover != 0 {
                motion::animate(win, ui.hover, 1., 0., 170.);
            }
            ui.hover = 0;
            UI.set(ui);
            refresh();
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let id = hit(x, y);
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
                    motion::animate(win, id, 0., 1., 160.);
                }
            }
            if msg == WM_LBUTTONDOWN {
                if y < 64 && id == 0 {
                    return DefWindowProcW(
                        win,
                        WM_NCLBUTTONDOWN,
                        HTCAPTION as _,
                        GetMessagePos() as isize,
                    );
                }
                ui.focus = 0;
                ui.pressed = id;
                SetCapture(win);
            }
            if msg == WM_LBUTTONUP {
                ui.pressed = 0;
            }
            UI.set(ui);
            if msg == WM_LBUTTONUP {
                ReleaseCapture();
                if old.pressed == id && id < 110 {
                    choose(win, id);
                }
            } else if ui.pressed >= 110 {
                let f = STATE.get().frame;
                let next = slide(ui.pressed, x);
                if next != 60 + f.style.width
                    && next != 80 + f.style.opacity
                    && next != 200 + f.zoom as usize / 5
                {
                    choose(win, next);
                }
            }
            if old.hover != id || msg != WM_MOUSEMOVE {
                refresh();
            }
            if id != 0 {
                SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            }
        }
        WM_CAPTURECHANGED => {
            ui.pressed = 0;
            UI.set(ui);
            refresh();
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
            VK_ESCAPE if ui.tour.step > 0 => choose(win, tour::SKIP),
            VK_RETURN if ui.tour.step > 0 && ui.focus == 0 && lp & (1 << 30) == 0 => {
                choose(win, tour::NEXT)
            }
            VK_RIGHT if ui.tour.step > 0 => choose(win, tour::NEXT),
            VK_LEFT if ui.tour.step > 0 => choose(win, tour::BACK),
            VK_ESCAPE if ui.shortcuts => choose(win, 106),
            VK_ESCAPE => close(win),
            VK_TAB => {
                let all = areas();
                let n = all.len();
                let back = GetKeyState(VK_SHIFT as i32) < 0;
                let i = all.iter().position(|a| a.0 == ui.focus).map_or(
                    if back { n - 1 } else { 0 },
                    |i| {
                        if back { (i + n - 1) % n } else { (i + 1) % n }
                    },
                );
                ui.focus = all[i].0;
                UI.set(ui);
                refresh();
            }
            VK_SPACE | VK_RETURN if ui.focus < 110 && lp & (1 << 30) == 0 => choose(win, ui.focus),
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN if !ui.shortcuts && ui.tour.step == 0 => {
                let f = STATE.get().frame;
                let d = if wp as u16 == VK_LEFT || wp as u16 == VK_DOWN {
                    -1
                } else {
                    1
                };
                let id = match ui.focus {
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
#[test]
fn controls() {
    for Area(id, x, y, w, h) in areas() {
        assert_eq!(hit(x + w / 2, y + h / 2), id);
    }
    for (id, low, high) in [(110, 60, 66), (111, 80, 90), (112, 200, 260)] {
        assert_eq!(slide(id, -100), low);
        assert_eq!(slide(id, 500), high);
    }
}
#[test]
fn preview() {
    unsafe {
        STATE.set(State {
            excluded: true,
            ..Default::default()
        });
        for page in 0..5 {
            let shortcuts = page == 1;
            let mut tour = tour::Tour::default();
            if page >= 2 {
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
                shortcuts,
                ..Default::default()
            });
            for Area(id, x, y, w, h) in areas() {
                assert_eq!(hit(x + w / 2, y + h / 2), id);
            }
            surface(W, H, UI.get(), |dc| {
                if page == 0 {
                    assert_eq!(GetPixel(dc, 33, 333), 0xffffff);
                }
                if std::env::var_os("FRAMEGUIDE_PREVIEW").is_some() {
                    let mut bytes = Vec::new();
                    for y in 0..H {
                        for x in 0..W {
                            bytes.extend_from_slice(&GetPixel(dc, x, y).to_le_bytes()[..3]);
                        }
                    }
                    std::fs::write(
                        [
                            "target/panel.rgb",
                            "target/shortcuts.rgb",
                            "target/welcome.rgb",
                            "target/guides.rgb",
                            "target/zoom.rgb",
                        ][page],
                        bytes,
                    )
                    .unwrap();
                }
            });
        }
        UI.set(Panel::default());
    }
}
