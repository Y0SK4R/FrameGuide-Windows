# FrameGuide

**Record in widescreen. Frame for vertical. Crop in your editor.**

FrameGuide puts a click-through viewfinder over your primary Windows display. Choose **9:16** to see which part of your gameplay will fit a vertical video while you record the full **16:9** shot. Keep the action inside the guides and use the same footage for a full-length video and a Short.

[![Download FrameGuide for Windows x64](docs/download.svg)](https://github.com/Y0SK4R/FrameGuide-Windows/releases/latest/download/FrameGuide.exe)

**Windows 11 · x64 · Portable** &nbsp; [Direct .exe download](https://github.com/Y0SK4R/FrameGuide-Windows/releases/latest/download/FrameGuide.exe) · [Release notes and checksum](https://github.com/Y0SK4R/FrameGuide-Windows/releases/latest)

## Your first shot

![A red 9:16 guide frames the approaching jet from nose to wingtip in a widescreen recording](docs/vertical.svg)

**9:16 · Outline only · 100% zoom**

The vertical guide sits slightly right of center to keep the entire jet in the shot. The original recording still includes the full airfield.

1. **Open FrameGuide.exe.** Choose **9:16 Vertical** from the menu. Press **Ctrl + Alt + M** to reopen it or click the blue viewfinder in the system tray.
2. **Set up the shot.** Leave the frame centered for an easy center crop later. Pick **Rule of thirds** to help position your subject, or **Outline only** for a clear view.
3. **Record the full screen as usual.** Keep your subject and any important text inside the vertical frame. For example, if you're filming a plane landing, keep both wingtips inside the guides as it approaches.
4. **Crop when you edit.** Create a 9:16 timeline in your editor (for example, 1080 × 1920). Add the widescreen clip, scale it to fill the height, then slide it left or right until the shot matches what you framed. Use position keyframes if the subject moves out of frame.

> **Check a short test clip first.** FrameGuide asks Windows to keep the overlay out of recordings. If the lines show up in your footage, line up the shot and press **Ctrl + Alt + F** to hide them before recording.

## Line up a widescreen shot

![A rule-of-thirds grid over a row of aircraft, with open sky above and space ahead of the planes](docs/thirds.svg)

**16:9 · Rule of thirds · 100% zoom**

The aircraft noses follow the lower third, leaving open space in the direction they face. Press **Ctrl + Alt + O** to switch between the grid and a clean outline.

## Keep the HUD out of a widescreen edit

![A red 16:9 outline at 120% zoom leaves the top-left icons and both right-side zoom buttons outside the frame](docs/zoom-120.svg)

**16:9 · Outline only · 120% zoom**

Choose **16:9**, press **Ctrl + Alt + 0** to reset, then press **Ctrl + Alt + Plus** four times. The red outline shows what will stay in the edit. Both zoom buttons and the top-left icons fall outside it. In your editor, zoom in until the outlined area fills the canvas.

Moving or resizing the guides only changes what you see on screen. FrameGuide doesn't record video, change your recorder settings, or save framing data to your footage. It works offline and collects no analytics.

## Floating controls

![FrameGuide floating panel with format buttons, guide previews, colors and sliders](docs/panel.png)

Drag the title bar to move the panel. Pick a format, hover over a guide icon to read its name and drag the sliders to see changes live. **Reset** centers the frame and resets zoom.

**Done**, **Esc** or the minus button minimizes the controls to the Windows taskbar. The guides stay in place. Click FrameGuide on the taskbar or press **Ctrl + Alt + M** to bring the panel back.

**Show in system tray** starts on. Switch it off to remove the tray icon while keeping the taskbar button. FrameGuide remembers your choice. Windows may put the icon in the tray overflow. Choose **Quit** to exit completely.

## Choose a guide

| Top row, left to right | Bottom row, left to right |
| --- | --- |
| **Rule of thirds** lines up your subject with an intersection. | **Horizontal thirds** helps place a horizon high or low. |
| **Center cross** marks the exact middle of your shot. | **Vertical thirds** leaves room for motion to the left or right. |
| **Golden ratio** moves the intersections closer to center. | **Horizon** gives you a single level reference across the middle. |
| **Quarters** divides the shot into a 4×4 grid. | **Fifths** uses a finer 5×5 grid. |
| **Outline only** keeps the inside clear. | **10% inset** marks an inner box for titles and important details. |

Use **Tab** and **Shift + Tab** to move between controls, **Space** to select a button and the arrow keys to adjust a focused slider.

## Customize the outline

Press **Ctrl + Alt + O** to hide all interior lines. Press it again to bring back the previous grid. Open **Ctrl + Alt + M** to adjust the appearance.

| Setting | Choices |
| --- | --- |
| Outline color | White, light gray, black, sky blue, cyan, green, yellow, orange, red or pink |
| Thickness | 1, 2, 3, 4, 5, 6 or 8 pixels |
| Overlay opacity | 10% to 100%, including the grid when visible |

Try **white, 1 px, 50%** for a subtle guide or **yellow, 4 px, 100%** against a busy scene. FrameGuide saves these settings and the selected grid locally in `%LOCALAPPDATA%\FrameGuide\appearance.txt`.

## Shortcuts

Hold **Ctrl + Alt** and press a key below.

| Key | Action |
| --- | --- |
| **M** | Toggle the floating panel |
| **F** | Hide or show the guides |
| **O** | Toggle outline only |
| **R** | Cycle 16:9, 9:16, 1:1, 4:5, 4:3 and 21:9 |
| **G** | Cycle all ten guides |
| **+ / −** | Zoom from 100% to 400% in 5-point steps |
| **Arrows** | Move the frame 8 pixels |
| **0** | Reset zoom and center the frame |

## Troubleshooting

- **Can't see guides over a game?** Try borderless or windowed mode. Exclusive fullscreen can cover overlays.
- **The frame won't move?** It stays inside the display. Zoom in first if it already fills the screen.
- **Windows shows an unfamiliar app warning?** This build is unsigned. Check the source and compare the file's SHA-256 hash with the release notes before deciding whether to run it.

<details>
<summary>Build from source</summary>

Use Windows x64 with Rust (stable MSVC, edition 2024), Visual Studio C++ build tools and the Windows SDK resource compiler.

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
```

The output is `target/release/frameguide.exe`. The Rust app uses Win32 and GDI and waits for window messages between updates.

</details>
