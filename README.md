# FrameGuide

Line up a vertical clip, keep a game HUD out of shot, or frame a landscape recording using the rule of thirds. FrameGuide draws click-through guides over your primary Windows display while you play.

[![Download FrameGuide for Windows x64](docs/download.svg)](https://github.com/Y0SK4R/FrameGuide-Windows/releases/latest/download/FrameGuide.exe)

**Windows 11 · x64 · Portable** &nbsp; [Direct .exe download](https://github.com/Y0SK4R/FrameGuide-Windows/releases/latest/download/FrameGuide.exe) · [Release notes and checksum](https://github.com/Y0SK4R/FrameGuide-Windows/releases/latest)

![Illustration of full-width, vertical, and zoomed framing guides over the same landscape](docs/framing.svg)

## Your first shot

1. Download **FrameGuide.exe** and double-click it. No installer, Rust toolchain, or OBS plugin is needed.
2. Pick a format and grid from the menu that opens at your pointer. Reopen it with **Ctrl + Alt + M** or click the blue viewfinder in the Windows system tray.
3. Zoom in to make room for movement, then use **Ctrl + Alt + Arrow keys** to position your frame. For a vertical clip, choose **9:16** and move the guides left or right to follow your subject.
4. Open the menu to see the frame size and crop values. Use **Quit FrameGuide** in the menu when you're done.

FrameGuide only draws guides. It doesn't record your screen, change OBS settings, collect analytics, or need an internet connection.

## Match the frame in OBS

For an uncropped **Display Capture** source at your primary monitor's native resolution, open **Transform → Edit Transform** in OBS. Copy the four values from the FrameGuide menu into the corresponding crop fields.

| FrameGuide | L | T | R | B |
| --- | ---: | ---: | ---: | ---: |
| OBS crop field | Left | Top | Right | Bottom |
| Example in pixels | 480 | 270 | 480 | 270 |

On a 1920 × 1080 display, this example gives you a centered 960 × 540 shot at 200% zoom. Fit the cropped source to a matching canvas. Game Capture and Window Capture may use different coordinates.

> **Before recording**, close the menu and check a short test clip. FrameGuide asks Windows to exclude the guides from capture, but results depend on your capture method. If the guides appear, hide them with **Ctrl + Alt + F** after framing.

## Shortcuts

Hold **Ctrl + Alt** and press a key below.

| Key | Action |
| --- | --- |
| **M** | Open the menu and view crop values |
| **F** | Hide or show the guides |
| **R** | Cycle 16:9, 9:16, 1:1, 4:5, 4:3 and 21:9 |
| **G** | Cycle thirds, center cross, golden ratio, quarters and frame only |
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
