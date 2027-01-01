#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod frame;
mod panel;
use panel::menu;
mod style;
use frame::*;
use std::{
    cell::Cell,
    ptr::{null, null_mut},
};
use style::*;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const TRAY: u32 = WM_APP + 1;
// Win32 MAKEINTRESOURCEW for the icon group in app.rc.
const APP_ICON: *const u16 = std::ptr::without_provenance(1);
const KEY: u32 = 0x010101;
const KEYS: [u16; 12] = [
    VK_F,
    VK_G,
    VK_R,
    VK_OEM_PLUS,
    VK_OEM_MINUS,
    VK_LEFT,
    VK_RIGHT,
    VK_UP,
    VK_DOWN,
    VK_0,
    VK_M,
    VK_O,
];
#[derive(Default, Clone, Copy)]
struct State {
    tray_off: bool,
    tray_failed: bool,
    taskbar_created: u32,
    previous_grid: usize,
    frame: Frame,
    hidden: bool,
    excluded: bool,
    unavailable: u32,
}
thread_local! {static STATE:Cell<State>=Cell::default();}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn size() -> (i32, i32) {
    (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
}
unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let (w, h) = size();
    draw(dc, w, h, STATE.get().frame);
    EndPaint(hwnd, &ps);
}
unsafe fn draw(dc: HDC, w: i32, h: i32, mut frame: Frame) {
    let [x, y, r, b] = frame.bounds(w, h);
    let brush = GetStockObject(DC_BRUSH) as HBRUSH;
    let rect = |left, top, right, bottom, color| {
        SetDCBrushColor(dc, color);
        FillRect(
            dc,
            &RECT {
                left,
                top,
                right,
                bottom,
            },
            brush,
        );
    };
    rect(0, 0, w, h, KEY);
    let dark = 0x151515;
    let white = 0xfafafa;
    for &t in frame.lines() {
        let a = x + ((r - x) * t + 5000) / 10000;
        let c = y + ((b - y) * t + 5000) / 10000;
        let (mx, my) = if frame.grid == 9 {
            ((r - x + 5) / 10, (b - y + 5) / 10)
        } else {
            (0, 0)
        };
        if !matches!(frame.grid, 5 | 7) {
            rect(a - 1, y + my, a + 2, b - my + my.min(1), dark);
            rect(a, y + my, a + 1, b - my + my.min(1), white);
        }
        if frame.grid != 6 {
            rect(x + mx, c - 1, r - mx + mx.min(1), c + 2, dark);
            rect(x + mx, c, r - mx + mx.min(1), c + 1, white);
        }
    }
    let color = COLORS[frame.style.color].1;
    let width = WIDTHS[frame.style.width];
    rect(x, y, r, y + width, color);
    rect(x, b - width, r, b, color);
    rect(x, y, x + width, b, color);
    rect(r - width, y, r, b, color);
}

#[test]
fn offscreen_guides() {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let bitmap = CreateBitmap(960, 540, 1, 32, null());
        let old = SelectObject(dc, bitmap);
        assert!(!old.is_null());
        draw(dc, 960, 540, Frame::default());
        assert_eq!(GetPixel(dc, 0, 0), 0xffffff);
        assert_eq!(GetPixel(dc, 320, 80), 0xfafafa);
        assert_eq!(GetPixel(dc, 400, 360), 0xfafafa);
        assert_eq!(GetPixel(dc, 480, 270), KEY);
        draw(
            dc,
            960,
            540,
            Frame {
                grid: 1,
                zoom: 100,
                ..Frame::default()
            },
        );
        assert_eq!(GetPixel(dc, 0, 0), KEY);
        assert_eq!(GetPixel(dc, 480, 270), 0xfafafa);
        for (color, &(_, rgb)) in COLORS.iter().enumerate() {
            assert_ne!(rgb, KEY);
            for (width, &t) in WIDTHS.iter().enumerate() {
                draw(
                    dc,
                    960,
                    540,
                    Frame {
                        grid: 4,
                        style: Style {
                            color,
                            width,
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                );
                for (x, y) in [
                    (t - 1, 250),
                    (960 - t, 250),
                    (450, t - 1),
                    (450, 540 - t),
                    (0, 0),
                ] {
                    assert_eq!(GetPixel(dc, x, y), rgb);
                }
                for (x, y) in [
                    (t, 250),
                    (959 - t, 250),
                    (450, t),
                    (450, 539 - t),
                    (320, 180),
                    (480, 270),
                ] {
                    assert_eq!(GetPixel(dc, x, y), KEY);
                }
            }
        }
        for (grid, x, y, other_x, other_y) in [
            (5, 50, 180, 320, 60),
            (6, 320, 60, 50, 180),
            (7, 30, 270, 480, 30),
            (8, 192, 40, 320, 60),
            (9, 96, 100, 96, 20),
        ] {
            draw(
                dc,
                960,
                540,
                Frame {
                    grid,
                    ..Default::default()
                },
            );
            assert_eq!(GetPixel(dc, x, y), 0xfafafa);
            assert_eq!(GetPixel(dc, other_x, other_y), KEY);
        }
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
    }
}
unsafe fn action(hwnd: HWND, id: usize) {
    let mut s = STATE.get();
    let before = s.frame;
    let f = &mut s.frame;
    match id {
        1 => s.hidden = !s.hidden,
        2 => f.grid = (f.grid + 1) % GRIDS.len(),
        3 => f.ratio = (f.ratio + 1) % RATIOS.len(),
        4 => f.zoom += 5,
        5 => f.zoom -= 5,
        6 => f.dx -= 8,
        7 => f.dx += 8,
        8 => f.dy -= 8,
        9 => f.dy += 8,
        10 => {
            f.zoom = 0;
            f.dx = 0;
            f.dy = 0;
        }
        11 => return menu(hwnd),
        12 => f.grid = if f.grid == 4 { s.previous_grid } else { 4 },
        40..=49 => f.style.color = id - 40,
        60..=66 => f.style.width = id - 60,
        80..=90 => f.style.opacity = id - 80,
        20..=25 => f.ratio = id - 20,
        30..=39 => f.grid = id - 30,
        103 => {
            if s.tray_off || s.tray_failed {
                s.tray_failed = !tray(hwnd, NIM_ADD);
                s.tray_off = false;
            } else {
                tray(hwnd, NIM_DELETE);
                s.tray_off = true;
            }
        }
        200..=260 => f.zoom = (id as i32 - 200) * 5,
        99 => {
            DestroyWindow(hwnd);
            return;
        }
        _ => {}
    }
    if f.grid == 4 && before.grid != 4 {
        s.previous_grid = before.grid;
    }
    if before.style != f.style || before.grid != f.grid || id == 103 {
        f.style.save(f.grid, s.tray_off);
    }
    let (w, h) = size();
    f.bounds(w, h);
    STATE.set(s);
    panel::refresh();
    if before.style.opacity != s.frame.style.opacity {
        SetLayeredWindowAttributes(hwnd, KEY, s.frame.style.alpha(), LWA_COLORKEY | LWA_ALPHA);
    }
    if s.hidden {
        ShowWindow(hwnd, SW_HIDE);
    } else {
        SetWindowPos(
            hwnd,
            panel::above_overlay(),
            0,
            0,
            w,
            h,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        InvalidateRect(hwnd, null(), 0);
    }
}
unsafe fn tray(hwnd: HWND, op: u32) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: LoadIconW(GetModuleHandleW(null()), APP_ICON),
        ..Default::default()
    };
    let tip = wide("FrameGuide  •  Ctrl+Alt+M");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    Shell_NotifyIconW(op, &data) != 0
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_HOTKEY => action(hwnd, wp),
        WM_DISPLAYCHANGE => action(hwnd, 0),
        msg if msg != 0 && msg == STATE.get().taskbar_created => {
            let mut s = STATE.get();
            if !s.tray_off {
                s.tray_failed = !tray(hwnd, NIM_ADD);
                STATE.set(s);
                panel::refresh();
            }
        }
        TRAY if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP) => menu(hwnd),
        WM_DESTROY => {
            tray(hwnd, NIM_DELETE);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    0
}
fn main() {
    // All window handles and callbacks stay on the UI thread.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = wide("FrameGuide.Overlay.v1");
        let old = FindWindowW(name.as_ptr(), null());
        if !old.is_null() {
            PostMessageW(old, TRAY, 0, WM_LBUTTONUP as isize);
            return;
        }
        let wc = WNDCLASSW {
            hIcon: LoadIconW(GetModuleHandleW(null()), APP_ICON),
            hInstance: GetModuleHandleW(null()),
            lpszClassName: name.as_ptr(),
            lpfnWndProc: Some(proc),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let (w, h) = size();
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            name.as_ptr(),
            wide("FrameGuide").as_ptr(),
            WS_POPUP,
            0,
            0,
            w,
            h,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        let (style, grid, tray_off) = Style::load();
        if hwnd.is_null()
            || SetLayeredWindowAttributes(hwnd, KEY, style.alpha(), LWA_COLORKEY | LWA_ALPHA) == 0
        {
            MessageBoxW(
                null_mut(),
                wide("Could not start the overlay.").as_ptr(),
                wide("FrameGuide").as_ptr(),
                MB_ICONERROR,
            );
            return;
        }
        let mut s = State {
            tray_off,
            tray_failed: !tray_off && !tray(hwnd, NIM_ADD),
            taskbar_created: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            frame: Frame {
                style,
                grid,
                ..Default::default()
            },
            excluded: SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) != 0,
            ..Default::default()
        };
        for (i, key) in KEYS.iter().enumerate() {
            let repeat = if (3..=8).contains(&i) {
                0
            } else {
                MOD_NOREPEAT
            };
            if RegisterHotKey(
                hwnd,
                i as i32 + 1,
                MOD_CONTROL | MOD_ALT | repeat,
                *key as u32,
            ) == 0
            {
                s.unavailable += 1;
            }
        }
        STATE.set(s);
        action(hwnd, 0);
        PostMessageW(hwnd, TRAY, 0, WM_LBUTTONUP as isize);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
