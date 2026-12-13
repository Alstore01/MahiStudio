// Embed the desktop identity in the GUI executable. The two CLI binaries
// remain console applications, including in portable ZIP distributions.
use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let icon = "../../assets/icons/mahistudio.ico";
    println!("cargo:rerun-if-changed={icon}");
    let icon = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join(icon);
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let script = out.join("mahistudio.rc");
    let version = env!("CARGO_PKG_VERSION");
    let numbers = version.replace('.', ",");
    let icon = icon.to_string_lossy().replace('\\', "/");
    fs::write(
        &script,
        format!(
            r#"
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numbers},0
PRODUCTVERSION {numbers},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "FileDescription", "MahiStudio"
   VALUE "FileVersion", "{version}"
   VALUE "OriginalFilename", "MahiStudio.exe"
   VALUE "ProductName", "MahiStudio"
   VALUE "ProductVersion", "{version}"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#
        ),
    )
    .expect("write Windows resources");
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let resource = out.join(if msvc { "studio.res" } else { "studio.o" });
    let mut cmd = if msvc {
        let mut rc = Command::new("rc.exe");
        rc.args(["/nologo", "/fo"]).arg(&resource).arg(&script);
        rc
    } else {
        let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
        let mut rc = Command::new(
            env::var("WINDRES").unwrap_or_else(|_| format!("{arch}-w64-mingw32-windres")),
        );
        rc.arg("-i")
            .arg(&script)
            .args(["-O", "coff", "-o"])
            .arg(&resource);
        rc
    };
    println!("cargo:rerun-if-env-changed=WINDRES");
    assert!(
        cmd.status().expect("Windows resource compiler").success(),
        "Windows resources failed"
    );
    println!("cargo:rustc-link-arg-bin=mahistudio={}", resource.display());
}
