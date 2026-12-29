use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    for path in ["pinshot.rc", "src/Pinshot.ico", "src/app.manifest"] {
        println!("cargo:rerun-if-changed={path}");
    }
    let bin = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join(r"Windows Kits\10\bin");
    let rc = fs::read_dir(&bin)
        .unwrap()
        .flatten()
        .map(|f| f.path().join(r"x64\rc.exe"))
        .filter(|p| p.exists())
        .max()
        .unwrap();
    let sdk = rc.parent().unwrap().parent().unwrap().file_name().unwrap();
    let include = bin.parent().unwrap().join("Include").join(sdk);
    let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("pinshot.res");
    let version = env!("CARGO_PKG_VERSION");
    let numeric = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    assert!(Command::new(rc)
        .arg("/nologo")
        .arg("/i")
        .arg(include.join("um"))
        .arg("/i")
        .arg(include.join("shared"))
        .arg(format!("/dPINSHOT_VERSION={numeric}"))
        .arg(format!("/dPINSHOT_VERSION_TEXT=\"{version}\""))
        .arg("/fo")
        .arg(&res)
        .arg("pinshot.rc")
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", res.display());
    println!("cargo:rustc-link-arg=/MANIFEST:NO");
}
