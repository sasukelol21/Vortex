use std::path::PathBuf;
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where").arg("rc.exe").output() {
        if out.status.success() {
            if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(line.trim());
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(entries) = std::fs::read_dir(&kits) {
        let mut versions: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        versions.sort();
        if let Some(latest) = versions.pop() {
            return Some(latest);
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/vortex.rc");
    println!("cargo:rerun-if-changed=assets/vortex.ico");
    println!("cargo:rerun-if-changed=assets/vortex_icon_64.png");

    #[cfg(target_os = "windows")]
    {
        if let Some(rc) = find_rc_exe() {
            let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
            let res_path = out_dir.join("vortex.res");
            let status = Command::new(&rc)
                .args(["/nologo", "/fo"])
                .arg(&res_path)
                .arg("assets/vortex.rc")
                .status();
            if let Ok(st) = status {
                if st.success() && res_path.is_file() {
                    println!("cargo:rustc-link-arg-bin=vortex={}", res_path.display());
                }
            }
        }
    }
}
