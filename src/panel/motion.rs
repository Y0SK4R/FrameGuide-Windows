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
        self.from + (self.to - self.from) * (1. - (1. - t).powi(5))
    }
}
thread_local! {static TRACKS:std::cell::RefCell<[Option<Tween>;256]>=const{std::cell::RefCell::new([None;256])};}
thread_local! {
    static FRAME_TIME:Cell<Instant>=Cell::new(Instant::now());
    static RUNNING:Cell<bool>=const{Cell::new(false)};
}
pub fn begin_frame() {
    FRAME_TIME.set(Instant::now());
}
pub fn pressure_amount(id: usize, pressed: bool) -> f32 {
    if pressed { 2. } else { value(128 + id, 0.) }
}
pub fn pressure(id: usize, pressed: bool) -> i32 {
    pressure_amount(id, pressed).round() as i32
}
pub fn value(id: usize, fallback: f32) -> f32 {
    TRACKS.with_borrow(|t| t[id].map_or(fallback, |t| t.sample(FRAME_TIME.get())))
}
pub fn cancel(id: usize) {
    TRACKS.with_borrow_mut(|t| t[id] = None);
}
pub fn running() -> bool {
    RUNNING.get()
}
pub unsafe fn stop(win: HWND) {
    redraw::release();
    if RUNNING.replace(false) && !win.is_null() {
        KillTimer(win, TIMER);
    }
    TRACKS.with_borrow_mut(|t| t.fill(None));
}
pub unsafe fn animate(win: HWND, id: usize, from: f32, to: f32, ms: f32) {
    if settings::reduce_motion() || win.is_null() || IsIconic(win) != 0 {
        return;
    }
    let mut enabled = 0i32;
    if !RUNNING.get()
        && (SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        ) == 0
            || enabled == 0)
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
    // Starting another tween must not postpone the next frame.
    if !RUNNING.replace(true) && SetTimer(win, TIMER, 15, None) == 0 {
        stop(win);
    }
}
pub unsafe fn tick(win: HWND) {
    let now = Instant::now();
    let active = TRACKS.with_borrow_mut(|t| {
        // Include the last frame of each tween before retiring its slot.
        redraw::invalidate(
            t.iter()
                .enumerate()
                .filter_map(|(i, t)| t.is_some().then_some(i)),
            false,
        );
        for slot in t.iter_mut() {
            if slot.is_some_and(|v| now.duration_since(v.start).as_secs_f32() >= v.duration) {
                *slot = None;
            }
        }
        t.iter().any(Option::is_some)
    });
    if IsIconic(win) != 0 {
        stop(win);
    } else if !active && RUNNING.replace(false) {
        KillTimer(win, TIMER);
        // A page switch can retire a tween whose control no longer exists.
        if UI.get().pressed < 110 && GetUpdateRect(win, null_mut(), 0) == 0 {
            redraw::release();
        }
    }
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
