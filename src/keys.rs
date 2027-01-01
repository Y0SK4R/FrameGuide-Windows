use super::*;
pub const LABELS: [&str; 12] = [
    "Show / hide guides",
    "Next guide",
    "Next format",
    "Zoom in",
    "Zoom out",
    "Move left",
    "Move right",
    "Move up",
    "Move down",
    "Reset framing",
    "Toggle panel",
    "Outline only",
];
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Binding(pub u32, pub u16);
impl Binding {
    fn valid(self) -> bool {
        let Self(m, k) = self;
        self == Self::default()
            || (m <= 7
                && ((VK_F1..=VK_F24).contains(&k) && k != VK_F12
                    || (m & (MOD_ALT | MOD_CONTROL) != 0
                        && matches!(k,VK_A..=VK_Z|VK_0..=VK_9|VK_NUMPAD0..=VK_NUMPAD9|VK_LEFT..=VK_DOWN|VK_OEM_PLUS|VK_OEM_MINUS|VK_ADD|VK_SUBTRACT|VK_HOME|VK_END|VK_PRIOR|VK_NEXT|VK_INSERT|VK_SPACE))))
    }
    pub fn label(self) -> String {
        let Self(m, k) = self;
        let mut out = String::new();
        for (mask, name) in [
            (MOD_CONTROL, "Ctrl + "),
            (MOD_ALT, "Alt + "),
            (MOD_SHIFT, "Shift + "),
        ] {
            if m & mask != 0 {
                out.push_str(name);
            }
        }
        let name = match k {
            0 => "Unassigned",
            VK_LEFT => "Left",
            VK_RIGHT => "Right",
            VK_UP => "Up",
            VK_DOWN => "Down",
            VK_OEM_PLUS => "Plus",
            VK_OEM_MINUS => "Minus",
            VK_ADD => "Num +",
            VK_SUBTRACT => "Num -",
            VK_HOME => "Home",
            VK_END => "End",
            VK_PRIOR => "PgUp",
            VK_NEXT => "PgDn",
            VK_INSERT => "Insert",
            VK_SPACE => "Space",
            VK_F1..=VK_F24 => return format!("{out}F{}", k - VK_F1 + 1),
            VK_NUMPAD0..=VK_NUMPAD9 => return format!("{out}Num {}", k - VK_NUMPAD0),
            _ => return format!("{out}{}", char::from(k as u8)),
        };
        out + name
    }
}
type Map = [Binding; 12];
fn defaults() -> Map {
    KEYS.map(|k| Binding(MOD_CONTROL | MOD_ALT, k))
}
#[derive(Clone, Copy)]
pub struct Settings {
    pub map: Map,
    pub failed: [bool; 12],
    pub editing: Option<usize>,
    pub notice: &'static str,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            map: defaults(),
            failed: [false; 12],
            editing: None,
            notice: "",
        }
    }
}
thread_local! {pub static CONFIG:Cell<Settings>=Cell::default();}
fn path() -> Option<std::path::PathBuf> {
    Some(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("FrameGuide")
            .join("shortcuts.txt"),
    )
}
fn encode(map: Map) -> String {
    map.iter()
        .map(|Binding(m, k)| format!("{m} {k}\n"))
        .collect()
}
fn decode(s: &str) -> Option<Map> {
    let mut lines = s.lines();
    let mut map = [Binding::default(); 12];
    for i in 0..map.len() {
        let (m, k) = lines.next()?.split_once(' ')?;
        let b = Binding(m.parse().ok()?, k.parse().ok()?);
        if !b.valid() || b.1 != 0 && map[..i].contains(&b) {
            return None;
        }
        map[i] = b;
    }
    lines.next().is_none().then_some(map)
}
unsafe fn register(hwnd: HWND, i: usize, Binding(m, k): Binding) -> bool {
    let flags = if (3..=8).contains(&i) {
        m
    } else {
        m | MOD_NOREPEAT
    };
    k == 0 || RegisterHotKey(hwnd, i as i32 + 1, flags, k.into()) != 0
}
unsafe fn apply(hwnd: HWND, map: Map, initial: bool) {
    let old = CONFIG.get();
    if !initial {
        for i in 1..=12 {
            UnregisterHotKey(hwnd, i);
        }
    }
    let mut next = Settings {
        map,
        ..Default::default()
    };
    for (i, b) in map.into_iter().enumerate() {
        next.failed[i] = !register(hwnd, i, b);
    }
    if !initial {
        if next
            .failed
            .iter()
            .enumerate()
            .any(|(i, fail)| *fail && (map[i] != old.map[i] || !old.failed[i]))
        {
            for i in 1..=12 {
                UnregisterHotKey(hwnd, i);
            }
            next = Settings {
                map: old.map,
                notice: "Shortcut unavailable. Try another combination.",
                ..Default::default()
            };
            for (i, b) in old.map.into_iter().enumerate() {
                next.failed[i] = !register(hwnd, i, b);
            }
        } else {
            next.notice = if path()
                .and_then(|p| {
                    std::fs::create_dir_all(p.parent()?).ok()?;
                    std::fs::write(p, encode(map)).ok()
                })
                .is_some()
            {
                "Saved"
            } else {
                "Applied for this session only"
            };
        }
    }
    CONFIG.set(next);
    panel::refresh();
}
pub unsafe fn load(hwnd: HWND) {
    let map = path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| decode(&s))
        .unwrap_or_else(defaults);
    apply(hwnd, map, true);
}
pub fn listen(editing: Option<usize>) {
    let mut c = CONFIG.get();
    c.editing = editing;
    c.notice = "";
    CONFIG.set(c);
}
pub unsafe fn reset(hwnd: HWND) {
    apply(hwnd, defaults(), false);
}
pub unsafe fn assign(hwnd: HWND, b: Binding) {
    let mut c = CONFIG.get();
    let Some(i) = c.editing else { return };
    if !b.valid() {
        c.notice = "Use Ctrl or Alt with a key, or a function key.";
    } else if let Some((j, _)) = c
        .map
        .iter()
        .enumerate()
        .find(|(j, k)| *j != i && b.1 != 0 && **k == b)
    {
        c.notice = LABELS[j];
    } else {
        c.map[i] = b;
        apply(hwnd, c.map, false);
        return;
    }
    CONFIG.set(c);
    panel::refresh();
}
pub unsafe fn capture(hwnd: HWND, key: u16) {
    match key {
        VK_CONTROL | VK_MENU | VK_SHIFT | VK_LWIN | VK_RWIN => (),
        VK_ESCAPE => {
            listen(None);
            panel::refresh();
        }
        VK_BACK | VK_DELETE => assign(hwnd, Binding::default()),
        _ => {
            let mut mods = 0;
            for (vk, m) in [
                (VK_CONTROL, MOD_CONTROL),
                (VK_MENU, MOD_ALT),
                (VK_SHIFT, MOD_SHIFT),
            ] {
                if GetKeyState(vk.into()) < 0 {
                    mods |= m;
                }
            }
            assign(hwnd, Binding(mods, key));
        }
    }
}
#[test]
fn mappings() {
    let mut map = defaults();
    map[0] = Binding(0, VK_F6);
    map[1] = Binding::default();
    map[2] = Binding::default();
    assert_eq!(decode(&encode(map)), Some(map));
    assert_eq!(map[0].label(), "F6");
    assert_eq!(map[10].label(), "Ctrl + Alt + M");
    assert!(!Binding(0, VK_A).valid());
    assert!(!Binding(0, VK_F12).valid());
    assert!(Binding(MOD_CONTROL | MOD_SHIFT, VK_K).valid());
    map[2] = map[0];
    assert!(decode(&encode(map)).is_none());
    assert!(decode("1 2").is_none());
}
