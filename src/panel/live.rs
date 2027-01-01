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
    let Area(_, x, y, w, h) = areas().into_iter().find(|a| a.0 == id).unwrap();
    let pos = (((y + h / 2) * r.bottom / H) << 16) | ((x + w / 2) * r.right / W);
    SendMessageW(win, WM_LBUTTONDOWN, 1, pos as _);
    SendMessageW(win, WM_LBUTTONUP, 0, pos as _);
    pump(340);
}
#[test]
#[ignore = "opens a real control panel and requires isolated settings"]
fn walkthrough() {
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
        assert_eq!(UI.get().tour.step, 1);
        click(74);
        click(tour::NEXT);
        click(tour::BACK);
        assert_eq!(UI.get().tour.step, 1);
        click(tour::NEXT);
        click(75);
        click(tour::NEXT);
        click(74);
        assert_eq!(STATE.get().frame.ratio, 0);
        click(tour::NEXT);
        let f = STATE.get().frame;
        assert_eq!((f.ratio, f.grid, f.zoom), (1, 4, 20));
        assert_eq!(startup(), (1, 20));
        assert!(!tour::first_run());
        click(tour::HELP);
        click(73);
        click(tour::SKIP);
        assert_eq!(STATE.get().frame.ratio, 1);
        assert_eq!(startup(), (1, 20));
        click(104);
        assert!(UI.get().shortcuts);
        click(106);
        click(102);
        assert_ne!(IsIconic(win), 0);
        menu(overlay);
        pump(320);
        assert_eq!(IsIconic(win), 0);
        DestroyWindow(win);
        DestroyWindow(overlay);
    }
}
