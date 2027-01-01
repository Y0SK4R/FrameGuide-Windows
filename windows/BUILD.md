# Windows packages

Build on Windows x64 with Rust MSVC, the Windows SDK, and NSIS 3.11. From the repository root run the following in PowerShell with makensis on PATH.

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
New-Item -ItemType Directory -Force target/dist
Copy-Item target/release/frameguide.exe target/dist/FrameGuide.exe
makensis /V2 windows/setup.nsi
Get-FileHash target/dist/FrameGuide.exe,target/dist/FrameGuide-Setup.exe -Algorithm SHA256
```

Only publish the two named executables alongside LICENSE. The installer embeds the same app binary, creates a current-user Start shortcut and registers a per-user uninstaller. Neither program requires administrator privileges.

For a local test with no Start menu or uninstall registry changes, build with `makensis /V2 /DISOLATED_BUILD windows/setup.nsi`. Run Setup-Test.exe in an empty test directory. It creates an Isolated subfolder containing the app, license, shortcut and uninstaller. Keep that test package out of releases.
