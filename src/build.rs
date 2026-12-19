use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_windows_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits_dir = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(kits_dir) {
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join("x64").join("rc.exe").is_file())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest.join("x64").join("rc.exe"));
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/evlo.ico");
    println!("cargo:rerun-if-changed=assets/evlo.rc");
    println!("cargo:rerun-if-changed=assets/evlo_64.rgba");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "msvc" {
        let res_path = out_dir.join("evlo.res");
        let rc_bin = find_windows_rc().expect("Windows SDK rc.exe not found");
        let status = Command::new(rc_bin)
            .args([
                "/nologo",
                "/fo",
                res_path.to_str().expect("invalid OUT_DIR path"),
                "assets/evlo.rc",
            ])
            .status()
            .expect("failed to execute rc.exe");
        assert!(status.success(), "rc.exe failed to compile assets/evlo.rc");
        println!("cargo:rustc-link-arg-bins={}", res_path.display());
    } else if target_env == "gnu" {
        let obj_path = out_dir.join("evlo_res.o");
        let windres = env::var("WINDRES").unwrap_or_else(|_| "windres".to_string());
        if let Ok(status) = Command::new(windres)
            .args(["assets/evlo.rc", "-O", "coff", "-o"])
            .arg(&obj_path)
            .status()
        {
            if status.success() {
                println!("cargo:rustc-link-arg-bins={}", obj_path.display());
            }
        }
    }
}
