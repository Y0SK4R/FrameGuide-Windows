use super::*;
use std::{fs, path::PathBuf};

// WS_OVERLAPPEDWINDOW includes WS_CAPTION. Windows can paint it during
// transitions even when WM_NCCALCSIZE gives us the entire client area.
pub const STYLE: u32 = WS_POPUP | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
pub const EXTENDED: u32 = WS_EX_TOPMOST | WS_EX_APPWINDOW;

pub unsafe fn dark_caption(win: HWND) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let set = |attribute: i32, value: u32| {
        DwmSetWindowAttribute(
            win,
            attribute as u32,
            (&value as *const u32).cast(),
            size_of_val(&value) as u32,
        );
    };
    // The client owns the entire frame. Leave the system nothing to draw in any
    // state: no border, no shadow that a recording could pick up, no rounding
    // (the window region does that) and no minimize animation of its own.
    set(DWMWA_NCRENDERING_POLICY, DWMNCRP_DISABLED as u32);
    set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND as u32);
    set(DWMWA_TRANSITIONS_FORCEDISABLED, 1);
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
}
// Hide a new window from the compositor until its first paint is ready.
pub unsafe fn cloak(win: HWND, on: bool) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let on = on as i32;
    DwmSetWindowAttribute(win, DWMWA_CLOAK as u32, (&on as *const i32).cast(), 4);
}
// The custom client frame can suppress the system's corner treatment.
pub unsafe fn corners(win: HWND) {
    let mut r = RECT::default();
    if GetWindowRect(win, &mut r) == 0 {
        return;
    }
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let diameter = if IsZoomed(win) != 0 {
        0
    } else {
        24 * dpi(win) / 96
    };
    thread_local! {
        static LAST: std::cell::Cell<Option<(HWND,i32,i32,i32)>> = const { std::cell::Cell::new(None) };
    }
    let key = Some((win, w, h, diameter));
    if LAST.replace(key) == key {
        return;
    }
    let region = if diameter == 0 {
        null_mut()
    } else {
        CreateRoundRectRgn(0, 0, w + 1, h + 1, diameter, diameter)
    };
    // Windows owns the region on success. SetWindowRgn can re-enter WM_SIZE.
    if SetWindowRgn(win, region, 1) == 0 {
        LAST.set(None);
        if !region.is_null() {
            DeleteObject(region);
        }
    }
}
fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("FrameGuide")
            .join("panel-size.txt"),
    )
}
fn parse_size(text: &str) -> (i32, i32) {
    let valid = |v: &str| v.parse::<i32>().ok().filter(|n| (1..=32000).contains(n));
    match text.trim().split_once(' ') {
        Some((a, b)) => valid(a).zip(valid(b)),
        None => valid(text.trim())
            .filter(|n| (50..=200).contains(n))
            .map(|n| (W * n / 100, H * n / 100)),
    }
    .unwrap_or((W, H))
}
pub unsafe fn save(win: HWND) {
    let mut r = RECT::default();
    if IsZoomed(win) != 0 || IsIconic(win) != 0 || GetClientRect(win, &mut r) == 0 {
        return;
    }
    let logical = |n: i32| (n * 96 + dpi(win) / 2) / dpi(win);
    if let Some(p) = path() {
        if let Some(parent) = p.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(p, format!("{} {}", logical(r.right), logical(r.bottom)));
    }
}
pub(super) unsafe fn dpi(win: HWND) -> i32 {
    (GetDpiForWindow(win) as i32).max(96)
}
unsafe fn work_area(pt: POINT) -> RECT {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    if GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
        info.rcWork
    } else {
        let (w, h) = size();
        RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        }
    }
}
// Extend the client area through the caption. Keep native sizing and system commands.
pub unsafe fn client(win: HWND, lp: LPARAM) {
    if IsZoomed(win) != 0 && lp != 0 {
        // RECT is also the first field of NCCALCSIZE_PARAMS.
        let rect = &mut *(lp as *mut RECT);
        *rect = work_area(POINT {
            x: (rect.left + rect.right) / 2,
            y: (rect.top + rect.bottom) / 2,
        });
    }
}
pub unsafe fn hit_test(win: HWND, lp: LPARAM, ui: Panel, w: i32, h: i32) -> LRESULT {
    let mut p = POINT {
        x: lp as i16 as i32,
        y: (lp >> 16) as i16 as i32,
    };
    ScreenToClient(win, &mut p);
    let (x, y) = (p.x, p.y);
    let l = Layout::new(w, h);
    if l.caption_at(x, y, ui) != 0 {
        return HTCLIENT as _;
    }
    if IsZoomed(win) == 0 {
        let b = 6 * dpi(win) / 96;
        let b = if (x < 2 * b || x >= w - 2 * b) && (y < 2 * b || y >= h - 2 * b) {
            2 * b
        } else {
            b
        };
        let edge = match (x < b, x >= w - b, y < b, y >= h - b) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            (true, _, _, _) => HTLEFT,
            (_, true, _, _) => HTRIGHT,
            (_, _, true, _) => HTTOP,
            (_, _, _, true) => HTBOTTOM,
            _ => HTCLIENT,
        };
        if edge != HTCLIENT {
            return edge as _;
        }
    }
    let (a, b) = l.point(x, y, ui);
    if y * l.height / h < 60 && l.hit(a, b) == 0 {
        HTCAPTION as _
    } else {
        HTCLIENT as _
    }
}
pub unsafe fn minimum(win: HWND, info: &mut MINMAXINFO) {
    let d = dpi(win);
    let (x, y) = (320 * d / 96, 506 * d / 96);
    info.ptMinTrackSize = POINT { x, y };
}
unsafe fn place(win: HWND, work: RECT, x: i32, y: i32, width: i32, height: i32) {
    if IsZoomed(win) != 0 || IsIconic(win) != 0 {
        return;
    }
    let w = width.min(work.right - work.left);
    let h = height.min(work.bottom - work.top);
    SetWindowPos(
        win,
        null_mut(),
        x.clamp(work.left, work.right - w),
        y.clamp(work.top, work.bottom - h),
        w,
        h,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
}
pub unsafe fn initial(win: HWND) {
    let mut pt = POINT::default();
    GetCursorPos(&mut pt);
    let work = work_area(pt);
    let (lw, lh) = path()
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|v| parse_size(&v))
        .unwrap_or((W, H));
    let (w, h) = (lw.max(320) * dpi(win) / 96, lh.max(506) * dpi(win) / 96);
    place(win, work, pt.x - w / 2, pt.y - 32, w, h);
}
pub unsafe fn display(win: HWND, r: RECT) {
    let work = work_area(POINT {
        x: (r.left + r.right) / 2,
        y: (r.top + r.bottom) / 2,
    });
    place(win, work, r.left, r.top, r.right - r.left, r.bottom - r.top);
}
pub unsafe fn adjust(win: HWND, step: i32) {
    if IsZoomed(win) != 0 {
        ShowWindow(win, SW_RESTORE);
    }
    let mut r = RECT::default();
    let mut client = RECT::default();
    GetWindowRect(win, &mut r);
    GetClientRect(win, &mut client);
    let work = work_area(POINT {
        x: r.left + 20,
        y: r.top + 20,
    });
    let scaled = |n: i32, default: i32, min: i32| {
        if step == 0 {
            default * dpi(win) / 96
        } else {
            (n * (10 + step) / 10).max(min * dpi(win) / 96)
        }
    };
    let (w, h) = (scaled(client.right, W, 320), scaled(client.bottom, H, 506));
    place(win, work, r.left, r.top, w, h);
    save(win);
}
#[test]
fn frame_and_sizes() {
    assert_eq!(STYLE & WS_CAPTION, 0);
    for flag in [
        WS_POPUP,
        WS_THICKFRAME,
        WS_MINIMIZEBOX,
        WS_MAXIMIZEBOX,
        WS_SYSMENU,
    ] {
        assert_eq!(STYLE & flag, flag);
    }
    assert_eq!(parse_size("150"), (570, 900));
    assert_eq!(parse_size("960 480"), (960, 480));
    assert_eq!(parse_size("bad"), (W, H));
}
