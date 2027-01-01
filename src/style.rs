use crate::frame::GRIDS;
use std::{fs, path::PathBuf};

// COLORREF stores red in the low byte.
pub const COLORS: [(&str, u32); 10] = [
    ("White", 0xffffff),
    ("Light gray", 0xc8c8c8),
    ("Black", 0),
    ("Sky blue", 0xffa64d),
    ("Cyan", 0xffed00),
    ("Green", 0x60ff30),
    ("Yellow", 0x00eaff),
    ("Orange", 0x008cff),
    ("Red", 0x3030ff),
    ("Pink", 0xb454ff),
];
pub const WIDTHS: [i32; 7] = [1, 2, 3, 4, 5, 6, 8];
pub const OPACITY: [u16; 11] = [10, 20, 30, 40, 50, 60, 70, 75, 80, 90, 100];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    pub color: usize,
    pub width: usize,
    pub opacity: usize,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            color: 0,
            width: 1,
            opacity: 7,
        }
    }
}
impl Style {
    pub fn alpha(self) -> u8 {
        ((OPACITY[self.opacity] * 255 + 50) / 100) as u8
    }
    fn path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("FrameGuide")
                .join("appearance.txt"),
        )
    }
    fn decode(s: &str) -> Option<(Self, usize, bool)> {
        let mut parts = s.split_whitespace();
        let mut next = || parts.next()?.parse::<usize>().ok();
        let (color, width, opacity, grid) = (next()?, next()?, next()?, next()?);
        let tray_off = next() == Some(1);
        COLORS.get(color)?;
        WIDTHS.get(width)?;
        OPACITY.get(opacity)?;
        GRIDS.get(grid)?;
        Some((
            Self {
                color,
                width,
                opacity,
            },
            grid,
            tray_off,
        ))
    }
    pub fn load() -> (Self, usize, bool) {
        Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| Self::decode(&s))
            .unwrap_or_default()
    }
    pub fn save(self, grid: usize, tray_off: bool) {
        if let Some(path) = Self::path() {
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(
                path,
                format!(
                    "{} {} {} {} {}",
                    self.color,
                    self.width,
                    self.opacity,
                    grid,
                    u8::from(tray_off)
                ),
            );
        }
    }
}
#[test]
fn settings_bounds() {
    assert_eq!(Style::decode("0 1 7 4"), Some((Style::default(), 4, false)));
    assert_eq!(
        Style::decode("0 1 7 9 1"),
        Some((Style::default(), 9, true))
    );
    for bad in ["", "0 1 2", "10 0 0 0", "1 7 1 1", "0 0 11 1", "0 0 0 10"] {
        assert!(Style::decode(bad).is_none())
    }
    let levels = std::array::from_fn::<_, 11, _>(|opacity| {
        Style {
            opacity,
            ..Default::default()
        }
        .alpha()
    });
    assert_eq!(levels, [26, 51, 77, 102, 128, 153, 179, 191, 204, 230, 255]);
}
