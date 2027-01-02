//! Opt-in Windows smoke test. Use an empty directory as LOCALAPPDATA.
use super::*;

unsafe fn pump(ms: u64) {
    let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
    while std::time::Instant::now() < end {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        std::thread::sleep(std::time::Duration::from_millis(6));
    }
}
unsafe fn click(id: usize) {
    let win = UI.get().window;
    let mut r = RECT::default();
    GetClientRect(win, &mut r);
    if (13..=15).contains(&id) {
        let Area(_, a, b, w, h) = Layout::new(r.right, r.bottom).caption_button(id, UI.get());
        let (x, y) = (a + w / 2, b + h / 2);
        let pos = ((y << 16) | x) as isize;
        let mut p = POINT { x, y };
        ClientToScreen(win, &mut p);
        assert_eq!(
            SendMessageW(win, WM_NCHITTEST, 0, ((p.y << 16) | (p.x & 65535)) as isize),
            HTCLIENT as isize
        );
        SendMessageW(win, WM_LBUTTONDOWN, 1, pos);
        SendMessageW(win, WM_LBUTTONUP, 0, pos);
        pump(80);
        return;
    }
    let layout = Layout::new(r.right, r.bottom);
    let area = layout.controls().find(|a| a.0 == id).unwrap();
    let Area(_, x, y, w, h) = area;
    let (right, split) = Layout::side(UI.get(), area);
    let (a, b) = layout.offset(right, split);
    let pos = (((y + h / 2 + b + layout.lift(id)) * r.bottom / layout.height) << 16)
        | ((x + w / 2 + a) * r.right / layout.width);
    SendMessageW(win, WM_LBUTTONDOWN, 1, pos as _);
    SendMessageW(win, WM_LBUTTONUP, 0, pos as _);
    pump(110);
}
unsafe fn check_shape(win: HWND) {
    let region = CreateRectRgn(0, 0, 0, 0);
    let mut r = RECT::default();
    assert_eq!(GetWindowLongW(win, GWL_STYLE) as u32 & WS_CAPTION, 0);
    GetWindowRect(win, &mut r);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    assert_ne!(GetWindowRgn(win, region), 0);
    for (x, y) in [(0, 0), (0, h - 1), (w - 1, 0), (w - 1, h - 1)] {
        assert_eq!(PtInRegion(region, x, y), 0);
    }
    assert_ne!(PtInRegion(region, w / 2, h / 2), 0);
    DeleteObject(region);
}
// Read the whole window, including the area the system frame would use.
unsafe fn pixels(win: HWND) -> Vec<u32> {
    let mut r = RECT::default();
    GetClientRect(win, &mut r);
    let dc = GetWindowDC(win);
    let mem = CreateCompatibleDC(dc);
    let bitmap = CreateCompatibleBitmap(dc, r.right, r.bottom);
    let old = SelectObject(mem, bitmap);
    BitBlt(mem, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
    // Skip the corners, which lie outside the window region.
    let out = (0..r.bottom)
        .step_by(3)
        .flat_map(|y| (0..r.right).step_by(3).map(move |x| (x, y)))
        .filter(|&(x, y)| x.min(r.right - 1 - x) + y.min(r.bottom - 1 - y) > 24)
        .map(|(x, y)| GetPixel(mem, x, y))
        .collect();
    SelectObject(mem, old);
    DeleteObject(bitmap);
    DeleteDC(mem);
    ReleaseDC(win, dc);
    out
}
unsafe fn settle(win: HWND) -> Vec<u32> {
    for _ in 0..60 {
        pump(15);
        if !motion::running() {
            break;
        }
    }
    refresh();
    UpdateWindow(win);
    pixels(win)
}
// Every state must show our own finished pixels before control returns to the
// message loop. Anything else is a blank flash or the legacy system frame.
unsafe fn check_frame(win: HWND, other: HWND) {
    let system_frame = || {
        let mut on = 1i32;
        windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
            win,
            windows_sys::Win32::Graphics::Dwm::DWMWA_NCRENDERING_ENABLED as u32,
            (&mut on as *mut i32).cast(),
            4,
        );
        on != 0
    };
    let recorded = |w: HWND| {
        let mut affinity = 0;
        GetWindowDisplayAffinity(w, &mut affinity);
        let shadow = GetClassLongW(w, GCL_STYLE) & CS_DROPSHADOW != 0;
        affinity != WDA_EXCLUDEFROMCAPTURE || shadow
    };
    assert!(!recorded(win), "the panel can show up in recordings");
    let resting = settle(win);
    for (step, run) in [
        (
            "blur",
            &(|| {
                SetActiveWindow(other);
            }) as &dyn Fn(),
        ),
        ("focus", &|| {
            SetActiveWindow(win);
        }),
        ("disable", &|| {
            EnableWindow(win, 0);
            EnableWindow(win, 1);
        }),
        ("frame", &|| {
            SetWindowPos(
                win,
                null_mut(),
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }),
        ("restore", &|| {
            ShowWindow(win, SW_MINIMIZE);
            ShowWindow(win, SW_RESTORE);
        }),
    ] {
        run();
        assert!(!system_frame(), "{step}: system frame is on");
        let now = pixels(win);
        let wrong = now.iter().zip(&resting).filter(|(a, b)| a != b).count();
        assert_eq!(wrong, 0, "{step} changed the panel");
    }
    ShowWindow(win, SW_MAXIMIZE);
    assert!(!system_frame(), "maximized: system frame is on");
    let first = pixels(win);
    assert!(first == settle(win), "maximize showed an unfinished frame");
    ShowWindow(win, SW_RESTORE);
    let first = pixels(win);
    assert!(first == settle(win), "restore showed an unfinished frame");
}
#[test]
#[ignore = "opens a real control panel and requires isolated settings"]
fn walkthrough() {
    let _drawing = smooth::Session::start();
    let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    assert!(
        root.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("frameguide-smoke-")
    );
    assert!(tour::first_run());
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let overlay = CreateWindowExW(
            WS_EX_LAYERED,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!overlay.is_null());
        STATE.set(State {
            hidden: true,
            excluded: true,
            ..Default::default()
        });
        menu(overlay);
        let win = UI.get().window;
        assert!(!win.is_null());
        pump(380);
        assert_eq!(GetClassLongW(win, GCL_STYLE) & CS_DROPSHADOW, 0);
        assert!(STATE.get().excluded);
        let zoom = STATE.get().frame.zoom;
        let mut r = RECT::default();
        GetClientRect(win, &mut r);
        let mut outer = RECT::default();
        GetWindowRect(win, &mut outer);
        let (l, t, bottom, right) = (
            outer.left + 2,
            outer.top + 2,
            outer.bottom - 3,
            outer.right - 3,
        );
        assert_eq!(
            (outer.right - outer.left, outer.bottom - outer.top),
            (r.right, r.bottom)
        );
        let title = ((outer.top + 18) << 16) | ((outer.left + r.right / 3) & 65535);
        assert_eq!(
            SendMessageW(win, WM_NCHITTEST, 0, title as isize),
            HTCAPTION as isize
        );
        let (mx, my) = ((l + right) / 2, (t + bottom) / 2);
        for (x, y, expected) in [
            (l, my, HTLEFT),
            (right, my, HTRIGHT),
            (mx, t, HTTOP),
            (mx, bottom, HTBOTTOM),
            (l, t, HTTOPLEFT),
            (right, t, HTTOPRIGHT),
            (l, bottom, HTBOTTOMLEFT),
            (right, bottom, HTBOTTOMRIGHT),
        ] {
            let pos = ((y << 16) | (x & 65535)) as isize;
            assert_eq!(SendMessageW(win, WM_NCHITTEST, 0, pos), expected as isize);
        }
        SetWindowPos(
            win,
            null_mut(),
            0,
            0,
            outer.right - outer.left - 30,
            outer.bottom - outer.top - 42,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        SendMessageW(win, WM_EXITSIZEMOVE, 0, 0);
        pump(100);
        let mut after = RECT::default();
        GetClientRect(win, &mut after);
        assert!(after.bottom < r.bottom);
        assert!(root.join("FrameGuide/panel-size.txt").is_file());
        sizing::initial(win);
        GetClientRect(win, &mut r);
        assert!((r.bottom - after.bottom).abs() <= 10);
        assert_eq!(STATE.get().frame.zoom, zoom);
        assert_eq!(UI.get().tour.step, 1);
        let key = |v: u16| {
            SendMessageW(win, WM_KEYDOWN, v as usize, 0);
        };
        let tab_to = |target| {
            for _ in 0..18 {
                key(VK_TAB);
                if UI.get().focus == target {
                    return;
                }
            }
            panic!("unreachable control {target}");
        };
        tab_to(74);
        key(VK_RETURN);
        key(VK_RIGHT);
        key(VK_LEFT);
        assert_eq!(UI.get().tour.step, 1);
        key(VK_RIGHT);
        tab_to(75);
        key(VK_RETURN);
        key(VK_RIGHT);
        tab_to(74);
        key(VK_RETURN);
        assert_eq!(STATE.get().frame.ratio, 0);
        key(VK_RIGHT);
        let f = STATE.get().frame;
        assert_eq!((f.ratio, f.grid, f.zoom), (1, 4, 20));
        assert_eq!(startup(), (1, 20));
        assert!(!tour::first_run());
        click(settings::OPEN);
        assert!(UI.get().settings);
        // Arrow keys walk the rows, Space toggles, Escape returns to the button.
        key(VK_DOWN);
        key(VK_DOWN);
        assert_eq!(UI.get().focus, 92);
        key(VK_UP);
        assert_eq!(UI.get().focus, 91);
        settle(win);
        key(VK_SPACE);
        assert!(motion::running(), "the toggle knob slides");
        key(VK_SPACE);
        key(VK_ESCAPE);
        assert!(!UI.get().settings && UI.get().focus == settings::OPEN);
        click(settings::OPEN);
        click(94);
        assert!(settings::reduce_motion() && !motion::running());
        click(94);
        click(91);
        click(92);
        let mut restored = Frame::default();
        assert!(settings::load(&mut restored));
        assert_eq!((restored.ratio, restored.zoom), (1, 20));
        click(96);
        click(73);
        click(tour::SKIP);
        assert_eq!(STATE.get().frame.ratio, 1);
        assert_eq!(startup(), (1, 20));
        SetWindowPos(
            win,
            null_mut(),
            0,
            0,
            700,
            600,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        pump(150);
        check_shape(win);
        // Exercise activation without sending clicks to any other application.
        // Windows may immediately reactivate the panel if there is no target.
        assert_ne!(SetLayeredWindowAttributes(overlay, 0, 0, LWA_ALPHA), 0);
        ShowWindow(overlay, SW_SHOWNOACTIVATE);
        for _ in 0..3 {
            SetActiveWindow(overlay);
            pump(45);
            assert_eq!(GetActiveWindow(), overlay);
            SetActiveWindow(win);
            pump(45);
            assert_eq!(GetActiveWindow(), win);
            check_shape(win);
        }
        check_frame(win, overlay);
        ShowWindow(overlay, SW_HIDE);
        click(25);
        click(39);
        assert_eq!((STATE.get().frame.ratio, STATE.get().frame.grid), (5, 9));
        tab_to(25);
        key(VK_RIGHT);
        assert_eq!(STATE.get().frame.ratio, 0);
        tab_to(39);
        key(VK_RIGHT);
        assert_eq!(STATE.get().frame.grid, 0);
        tab_to(40);
        for _ in 0..10 {
            key(VK_RIGHT);
        }
        assert_eq!(STATE.get().frame.style.color, 0);
        tab_to(110);
        key(VK_RIGHT);
        tab_to(104);
        key(VK_RETURN);
        assert!(UI.get().shortcuts);
        tab_to(106);
        key(VK_RETURN);
        assert!(!UI.get().shortcuts);
        pump(260);
        GetClientRect(win, &mut r);
        let l = Layout::new(r.right, r.bottom);
        for id in 110..=112 {
            let Area(_, x, y, w, h) = l.controls().find(|a| a.0 == id).unwrap();
            let (a, b) = l.offset(true, 240);
            let p = |x: i32| {
                (((y + h / 2 + b + l.lift(id)) * r.bottom / l.height) << 16
                    | ((x + a) * r.right / l.width)) as isize
            };
            SendMessageW(win, WM_LBUTTONDOWN, 1, p(x + 10));
            SendMessageW(win, WM_MOUSEMOVE, 1, p(x + w * 2 / 5));
            assert_eq!(UI.get().pressed, id);
            assert!((0.30..0.46).contains(&UI.get().drag));
            SendMessageW(win, WM_LBUTTONUP, 0, p(x + w - 10));
            assert_eq!(UI.get().pressed, 0);
            assert_eq!(fraction(STATE.get().frame, id), 1.);
        }
        // ReleaseCapture may enqueue a final hover change under the real cursor.
        for _ in 0..40 {
            pump(20);
            if !motion::running() {
                break;
            }
        }
        assert!(!motion::running());
        click(102);
        assert_ne!(IsIconic(win), 0);
        menu(overlay);
        pump(320);
        assert_eq!(IsIconic(win), 0);
        click(14);
        pump(180);
        assert_ne!(IsZoomed(win), 0);
        click(14);
        pump(120);
        assert_eq!(IsZoomed(win), 0);
        check_shape(win);
        click(13);
        assert_ne!(IsIconic(win), 0);
        SendMessageW(win, WM_SYSCOMMAND, SC_RESTORE as usize, 0);
        pump(130);
        click(15);
        assert_eq!(IsWindow(win), 0);
        assert_eq!(IsWindow(overlay), 0);
    }
}
