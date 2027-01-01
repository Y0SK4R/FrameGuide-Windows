#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod frame;
use frame::*;
use std::{
    cell::Cell,
    ptr::{null, null_mut},
};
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
const KEYS: [u16; 11] = [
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
];
#[derive(Default, Clone, Copy)]
struct State {
    frame: Frame,
    hidden: bool,
    excluded: bool,
    unavailable: u32,
    menu_open: bool,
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
    let blue = 0xffa64d;
    for &t in frame.lines() {
        let a = x + ((r - x) * t + 5000) / 10000;
        let c = y + ((b - y) * t + 5000) / 10000;
        rect(a - 1, y, a + 2, b, dark);
        rect(a, y, a + 1, b, white);
        rect(x, c - 1, r, c + 2, dark);
        rect(x, c, r, c + 1, white);
    }
    for i in [x, r - 2] {
        rect(i, y, i + 2, b, dark);
        rect(i, y, i + 1, b, white);
    }
    for j in [y, b - 2] {
        rect(x, j, r, j + 2, dark);
        rect(x, j, r, j + 1, white);
    }
    for (i, u) in [(x, x), (r - 4, r - 24)] {
        for (j, v) in [(y, y), (b - 4, b - 24)] {
            rect(i, v, i + 4, v + 24, blue);
            rect(u, j, u + 24, j + 4, blue);
        }
    }
}

#[test]
fn offscreen_guides() {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let bitmap = CreateBitmap(960, 540, 1, 32, null());
        let old = SelectObject(dc, bitmap);
        assert!(!old.is_null());
        draw(dc, 960, 540, Frame::default());
        assert_eq!(GetPixel(dc, 0, 0), 0xffa64d);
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
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
    }
}
unsafe fn menu(hwnd: HWND) {
    let mut s = STATE.get();
    if s.menu_open {
        return;
    }
    s.menu_open = true;
    STATE.set(s);
    let m = CreatePopupMenu();
    let item = |id: usize, label: &str, checked: bool| {
        let flags = if id == 0 {
            MF_GRAYED
        } else if checked {
            MF_CHECKED
        } else {
            MF_STRING
        };
        AppendMenuW(m, flags, id, wide(label).as_ptr());
    };
    let sep = || {
        AppendMenuW(m, MF_SEPARATOR, 0, null());
    };
    let (w, h) = size();
    let [x, y, r, b] = s.frame.bounds(w, h);
    item(
        0,
        &format!(
            "FrameGuide     {} × {}     {}%",
            r - x,
            b - y,
            100 + s.frame.zoom
        ),
        false,
    );
    item(
        0,
        &format!(
            "OBS crop    L {}    T {}    R {}    B {}",
            x,
            y,
            w - r,
            h - b
        ),
        false,
    );
    if !s.excluded {
        item(0, "Capture exclusion unavailable", false);
    }
    if s.unavailable != 0 {
        item(
            0,
            &format!("{} shortcuts already in use", s.unavailable),
            false,
        );
    }
    sep();
    item(
        1,
        if s.hidden {
            "Show guides\tCtrl+Alt+F"
        } else {
            "Hide guides\tCtrl+Alt+F"
        },
        false,
    );
    for (i, (label, _, _)) in RATIOS.iter().enumerate() {
        item(20 + i, label, i == s.frame.ratio);
    }
    sep();
    for (i, label) in GRIDS.iter().enumerate() {
        item(30 + i, label, i == s.frame.grid);
    }
    sep();
    item(4, "Zoom in\tCtrl+Alt+Plus", false);
    item(5, "Zoom out\tCtrl+Alt+Minus", false);
    item(0, "Move frame\tCtrl+Alt+Arrows", false);
    item(10, "Reset position and zoom\tCtrl+Alt+0", false);
    sep();
    item(99, "Quit FrameGuide", false);
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let id = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(m);
    PostMessageW(hwnd, WM_NULL, 0, 0);
    let mut current = STATE.get();
    current.menu_open = false;
    STATE.set(current);
    if id != 0 {
        action(hwnd, id as usize);
    }
}
unsafe fn action(hwnd: HWND, id: usize) {
    let mut s = STATE.get();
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
        20..=25 => f.ratio = id - 20,
        30..=34 => f.grid = id - 30,
        99 => {
            DestroyWindow(hwnd);
            return;
        }
        _ => {}
    }
    let (w, h) = size();
    f.bounds(w, h);
    STATE.set(s);
    if s.hidden {
        ShowWindow(hwnd, SW_HIDE);
    } else {
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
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
        if hwnd.is_null()
            || SetLayeredWindowAttributes(hwnd, KEY, 195, LWA_COLORKEY | LWA_ALPHA) == 0
            || !tray(hwnd, NIM_ADD)
        {
            MessageBoxW(
                null_mut(),
                wide("Could not start the overlay or add its tray icon.").as_ptr(),
                wide("FrameGuide").as_ptr(),
                MB_ICONERROR,
            );
            return;
        }
        let mut s = State {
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
