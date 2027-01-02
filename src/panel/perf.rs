//! Opt-in, offscreen panel benchmark. Run alone in an optimized test process.
use super::*;

// Composite only the pixels Windows would copy during WM_PAINT.
unsafe fn composite(w: i32, h: i32, ui: Panel, old: Option<usize>, keep: bool, screen: &mut [u32]) {
    let damage = || match old {
        Some(id) => Layout::new(w, h).damage(ui, [id, ui.hover], true),
        None => redraw::Damage::rect(redraw::full(w, h)),
    };
    let clip = damage();
    let r = clip.bounds;
    let mut painted = false;
    draw(w, h, ui, damage(), keep, |dc| {
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as _;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = -h;
        let mut pixels = vec![0u32; (w * h) as usize];
        let bitmap = GetCurrentObject(dc, OBJ_BITMAP as _);
        let spare = CreateBitmap(1, 1, 1, 1, null());
        SelectObject(dc, spare);
        let rows = GetDIBits(
            dc,
            bitmap,
            0,
            h as _,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        SelectObject(dc, bitmap);
        DeleteObject(spare);
        assert_eq!(rows, h);
        for y in r.top..r.bottom {
            let range = (y * w + r.left) as usize..(y * w + r.right) as usize;
            if old.is_none() {
                screen[range.clone()].copy_from_slice(&pixels[range]);
                continue;
            }
            for i in range {
                let x = i as i32 % w;
                if screen[i] != pixels[i]
                    && clip.intersects(RECT {
                        left: x,
                        top: y,
                        right: x + 1,
                        bottom: y + 1,
                    })
                {
                    screen[i] = pixels[i];
                }
            }
        }
        painted = true;
    });
    assert!(painted);
}

#[test]
fn partial_matches_complete() {
    let _session = smooth::Session::start();
    unsafe {
        for (w, h) in [(320, 506), (700, 600), (720, 600), (760, 380)] {
            let mut ui = Panel::default();
            UI.set(ui);
            let mut result = vec![0; (w * h) as usize];
            let mut expected = result.clone();
            composite(w, h, ui, None, true, &mut result);
            for id in [31, 32, 39, 45, 111, 14, 0] {
                let old = ui.hover;
                ui.hover = id;
                UI.set(ui);
                composite(w, h, ui, Some(old), true, &mut result);
                composite(w, h, ui, None, false, &mut expected);
                if let Some(i) = result
                    .iter()
                    .zip(&expected)
                    .position(|(a, b)| (a ^ b) & 0xffffff != 0)
                {
                    panic!(
                        "{w}x{h} {old}->{id} at {},{}: {:x} != {:x}",
                        i % w as usize,
                        i / w as usize,
                        result[i],
                        expected[i]
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "requires isolated LOCALAPPDATA"]
fn save_on_release() {
    let root = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
    assert!(
        root.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("frameguide-smoke-")
    );
    let path = root.join("FrameGuide/appearance.txt");
    assert!(!path.exists());
    STATE.set(State {
        hidden: true,
        ..Default::default()
    });
    unsafe {
        for id in [61, 62, 63, 64, 65] {
            apply_action(null_mut(), id, true);
        }
        assert!(!path.exists());
        flush_style();
        assert_eq!(Style::load().0.width, 5);
        for id in [84, 83, 82] {
            apply_action(null_mut(), id, true);
        }
        assert_ne!(Style::load().0.opacity, 2);
        flush_style();
        assert_eq!(Style::load().0.opacity, 2);
        assert!(!STYLE_PENDING.get());
        action(null_mut(), 86);
        assert_eq!(Style::load().0.opacity, 6);
    }
}
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Default)]
struct Counters {
    bytes: u32,
    faults: u32,
    peak: usize,
    working: usize,
    other: [usize; 6],
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> HANDLE;
    fn GetProcessTimes(
        p: HANDLE,
        created: *mut FILETIME,
        exit: *mut FILETIME,
        kernel: *mut FILETIME,
        user: *mut FILETIME,
    ) -> i32;
    fn K32GetProcessMemoryInfo(p: HANDLE, c: *mut Counters, n: u32) -> i32;
}
fn sample() -> (f64, f64) {
    unsafe {
        let mut c = Counters::default();
        let p = GetCurrentProcess();
        assert_ne!(
            K32GetProcessMemoryInfo(p, &mut c, size_of::<Counters>() as u32),
            0
        );
        let [mut a, mut b, mut k, mut u] = [FILETIME::default(); 4];
        assert_ne!(GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u), 0);
        let ticks = |v: FILETIME| ((v.dwHighDateTime as u64) << 32) + v.dwLowDateTime as u64;
        (
            (ticks(k) + ticks(u)) as f64 / 1e7,
            c.working as f64 / 1048576.,
        )
    }
}
#[test]
#[ignore = "isolated offscreen performance measurement"]
fn motion_cost() {
    let _session = smooth::Session::start();
    let mut ui = Panel::default();
    for (w, h, count) in [(700, 600, 160), (3840, 2160, 40)] {
        let mut times = Vec::new();
        let render = |ui: Panel| unsafe {
            let dirty = if ui.hover == 0 {
                redraw::Damage::rect(redraw::full(w, h))
            } else {
                Layout::new(w, h).damage(ui, [31, 32], true)
            };
            draw(w, h, ui, dirty, ui.hover != 0, |_| {
                GdiFlush();
            });
        };
        for _ in 0..4 {
            render(ui);
        }
        let (cpu, rest) = sample();
        let start = Instant::now();
        let mut active = 0f64;
        for i in 0..count {
            let t = Instant::now();
            ui.hover = 31 + i % 2;
            render(ui);
            times.push(t.elapsed().as_secs_f64() * 1000.);
            active = active.max(sample().1);
            std::thread::sleep(Duration::from_millis(15).saturating_sub(t.elapsed()));
        }
        let busy = (sample().0 - cpu) * 100. / start.elapsed().as_secs_f64();
        ui.hover = 0;
        render(ui);
        let (idle, after) = sample();
        let t = Instant::now();
        std::thread::sleep(Duration::from_millis(500));
        let idle = (sample().0 - idle) * 100. / t.elapsed().as_secs_f64();
        times.sort_by(f64::total_cmp);
        println!(
            "{w}x{h}: CPU (one core) {busy:.2}% idle {idle:.2}% working MiB {rest:.2}/{active:.2}/{after:.2} median {:.3} ms p95 {:.3} ms",
            times[count / 2],
            times[count * 95 / 100]
        );
    }
}
// A page slide repaints everything, so this is the slowest frame.
#[test]
#[ignore = "isolated offscreen performance measurement"]
fn page_cost() {
    let _session = smooth::Session::start();
    for (w, h) in [(380, 600), (700, 600), (1600, 900), (3840, 2160)] {
        for (name, ui) in [
            ("main", Panel::default()),
            (
                "settings",
                Panel {
                    settings: true,
                    ..Panel::default()
                },
            ),
            (
                "keys",
                Panel {
                    shortcuts: true,
                    ..Panel::default()
                },
            ),
        ] {
            UI.set(ui);
            let mut t = Vec::new();
            for i in 0..24 {
                let s = Instant::now();
                unsafe {
                    draw(
                        w,
                        h,
                        ui,
                        redraw::Damage::rect(redraw::full(w, h)),
                        true,
                        |_| {
                            GdiFlush();
                        },
                    )
                };
                if i > 3 {
                    t.push(s.elapsed().as_secs_f64() * 1000.);
                }
            }
            t.sort_by(f64::total_cmp);
            println!("{w}x{h} {name}: median {:.2} p95 {:.2} ms", t[10], t[18]);
        }
    }
}
