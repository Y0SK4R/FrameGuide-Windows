use super::*;
use std::time::Instant;
pub const TIMER: usize = 73;
#[derive(Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    start: Instant,
    duration: f32,
}
impl Tween {
    fn sample(self, now: Instant) -> f32 {
        let t = (now.saturating_duration_since(self.start).as_secs_f32() / self.duration).min(1.);
        if t >= 1. {
            return self.to;
        }
        // Critically damped response, normalized to finish at the target.
        let k = 7.0 * t;
        self.from + (self.to - self.from) * (1. - (1. + k) * (-k).exp()) / (1. - 8. * (-7f32).exp())
    }
}
thread_local! {static TRACKS:std::cell::RefCell<[Option<Tween>;128]>=const{std::cell::RefCell::new([None;128])};}
pub fn value(id: usize, fallback: f32) -> f32 {
    TRACKS.with_borrow(|t| t[id].map_or(fallback, |t| t.sample(Instant::now())))
}
pub unsafe fn stop(win: HWND) {
    if !win.is_null() {
        KillTimer(win, TIMER);
    }
    TRACKS.with_borrow_mut(|t| t.fill(None));
}
pub unsafe fn animate(win: HWND, id: usize, from: f32, to: f32, ms: f32) {
    if win.is_null() || IsIconic(win) != 0 {
        return;
    }
    let mut enabled = 0i32;
    if SystemParametersInfoW(
        SPI_GETCLIENTAREAANIMATION,
        0,
        (&mut enabled as *mut i32).cast(),
        0,
    ) == 0
        || enabled == 0
    {
        stop(win);
        return;
    }
    let start = Instant::now();
    TRACKS.with_borrow_mut(|t| {
        let from = t[id].map_or(from, |old| old.sample(start));
        t[id] = Some(Tween {
            from,
            to,
            start,
            duration: ms / 1000.,
        });
    });
    if SetTimer(win, TIMER, 16, None) == 0 {
        stop(win);
    }
}
pub unsafe fn tick(win: HWND) {
    let now = Instant::now();
    let active = TRACKS.with_borrow_mut(|t| {
        for slot in t.iter_mut() {
            if slot.is_some_and(|v| now.duration_since(v.start).as_secs_f32() >= v.duration) {
                *slot = None;
            }
        }
        t.iter().any(Option::is_some)
    });
    if !active || IsIconic(win) != 0 {
        stop(win);
    }
    refresh();
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    [0, 8, 16]
        .into_iter()
        .map(|n| {
            let x = ((a >> n) & 255u32) as f32;
            let y = ((b >> n) & 255u32) as f32;
            ((x + (y - x) * t).round() as u32) << n
        })
        .sum()
}
#[test]
fn response() {
    let start = Instant::now();
    let a = Tween {
        from: 5.,
        to: 25.,
        start,
        duration: 0.24,
    };
    let mut last = 5.;
    for i in 0..=250 {
        let v = a.sample(start + std::time::Duration::from_millis(i));
        assert!(v >= last && v <= 25.);
        last = v;
    }
    assert_eq!(last, 25.);
    assert_eq!(mix(0, 0xffffff, 0.5), 0x808080);
}
