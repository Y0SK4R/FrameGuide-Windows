pub const RATIOS: [(&str, i32, i32); 6] = [
    ("16:9   Landscape", 16, 9),
    ("9:16   Vertical", 9, 16),
    ("1:1   Square", 1, 1),
    ("4:5   Portrait", 4, 5),
    ("4:3   Classic", 4, 3),
    ("21:9   Wide", 21, 9),
];
pub const GRIDS: [&str; 10] = [
    "Rule of thirds",
    "Center cross",
    "Golden ratio",
    "Quarters",
    "Outline only",
    "Horizontal thirds",
    "Vertical thirds",
    "Horizon",
    "Fifths",
    "10% inset",
];
#[derive(Default, Clone, Copy)]
pub struct Frame {
    pub style: crate::style::Style,
    pub ratio: usize,
    pub grid: usize,
    pub zoom: i32,
    pub dx: i32,
    pub dy: i32,
}
impl Frame {
    pub fn bounds(&mut self, w: i32, h: i32) -> [i32; 4] {
        let (_, a, b) = RATIOS[self.ratio];
        self.zoom = self.zoom.clamp(0, 300);
        let units = (w * b).min(h * a) * 100 / ((100 + self.zoom) * a * b);
        let (fw, fh) = (units * a, units * b);
        let x = ((w - fw) / 2 + self.dx).clamp(0, w - fw);
        let y = ((h - fh) / 2 + self.dy).clamp(0, h - fh);
        self.dx = x - (w - fw) / 2;
        self.dy = y - (h - fh) / 2;
        [x, y, x + fw, y + fh]
    }
    pub fn lines(self) -> &'static [i32] {
        match self.grid {
            0 | 5 | 6 => &[3333, 6667],
            1 | 7 => &[5000],
            2 => &[3820, 6180],
            3 => &[2500, 5000, 7500],
            8 => &[2000, 4000, 6000, 8000],
            9 => &[1000, 9000],
            _ => &[],
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn landscape() {
        let mut f = Frame::default();
        assert_eq!(f.bounds(1920, 1080), [0, 0, 1920, 1080]);
        f.zoom = 100;
        assert_eq!(f.bounds(1920, 1080), [480, 270, 1440, 810]);
    }
    #[test]
    fn vertical() {
        let mut f = Frame {
            ratio: 1,
            ..Frame::default()
        };
        assert_eq!(f.bounds(1920, 1080), [658, 4, 1261, 1076]);
    }
    #[test]
    fn ratios_and_edges() {
        for (ratio, &(_, a, b)) in RATIOS.iter().enumerate() {
            for zoom in [-10, 0, 50, 300, 400] {
                let mut f = Frame {
                    ratio,
                    zoom,
                    dx: 8000,
                    dy: -8000,
                    ..Frame::default()
                };
                let [x, y, r, d] = f.bounds(2560, 1440);
                assert_eq!((r, y), (2560, 0));
                assert!(x >= 0 && d <= 1440 && d > 0);
                assert_eq!((r - x) * b, (d - y) * a);
                f.dx -= 1;
                assert!(f.bounds(2560, 1440)[0] >= x - 1);
            }
        }
    }
}
