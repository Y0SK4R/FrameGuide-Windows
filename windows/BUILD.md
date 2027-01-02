# Windows packages

The standard build produces the x64 app. For an x86 package, use the Rust `i686-pc-windows-msvc` target with the MSVC x86 libraries. Run these commands after creating `target/dist`.

```powershell
cargo test --locked --target i686-pc-windows-msvc
cargo clippy --locked --target i686-pc-windows-msvc --all-targets -- -D warnings
cargo build --release --locked --target i686-pc-windows-msvc
Copy-Item target/i686-pc-windows-msvc/release/frameguide.exe target/dist/FrameGuide-x86.exe
makensis /V2 /DFRAMEGUIDE_X86 windows/setup.nsi
```

This produces `FrameGuide-Setup-x86.exe`. NSIS uses a 32-bit installer launcher for both packages. Verify the architecture of the embedded app.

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
