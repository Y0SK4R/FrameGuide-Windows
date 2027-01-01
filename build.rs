use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=windows/FrameGuide.ico");
    println!("cargo:rerun-if-changed=windows/app.rc");
    println!("cargo:rerun-if-changed=windows/app.manifest");
    println!("cargo:rustc-link-arg=/MANIFEST:NO");
    let version = env!("CARGO_PKG_VERSION");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app.res");
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap_or_default())
        .join(r"Windows Kits\10\bin");
    let rc = sdk
        .read_dir()
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join(r"x64\rc.exe"))
        .filter(|path| path.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let result = Command::new(rc)
        .current_dir("windows")
        .arg(format!("/dVERSION_NUMBERS={},0", version.replace('.', ",")))
        .arg(format!("/dVERSION_TEXT=\"{version}\""))
        .args(["/nologo", "/fo"])
        .arg(&out)
        .arg("app.rc")
        .status()
        .expect("Windows SDK resource compiler required");
    assert!(result.success(), "Icon compilation failed");
    println!("cargo:rustc-link-arg={}", out.display());
}
