use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// The `webview2-com-sys` build script extracts `WebView2Loader.dll` into its own
/// OUT_DIR, but the loader must sit next to the final `.exe` at runtime.
/// This build script copies the matching architecture's DLL next to the executable.
fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    // OUT_DIR = <target>/<profile>/build/host-<hash>/out  ->  <target>/<profile>
    let profile_dir = out_dir
        .ancestors()
        .nth(3)
        .expect("cannot resolve target/profile dir");

    let dll = find_loader_dll(&out_dir).or_else(|| find_loader_dll_in_build(profile_dir));

    if let Some(dll) = dll {
        let dest = profile_dir.join("WebView2Loader.dll");
        if fs::copy(&dll, &dest).is_ok() {
            println!("cargo:rerun-if-changed={}", dll.display());
        }
    }
    // Never fail the build: without WebView2 the app still runs, only WebView
    // panels are unavailable at spawn time.
}

/// Prefer the arch subdirectory inside webview2-com-sys's OUT_DIR (this build's
/// own dependency), falling back to any build script output in the target dir.
fn find_loader_dll(out_dir: &Path) -> Option<PathBuf> {
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else if cfg!(target_arch = "x86") {
        "x86"
    } else {
        "x64"
    };

    // webview2-com-sys puts OUT_DIR itself into its out/<arch>/ directory.
    let candidate = out_dir.join(arch).join("WebView2Loader.dll");
    if candidate.exists() {
        return Some(candidate);
    }
    find_loader_dll_in_build(out_dir.ancestors().nth(2)?)
}

fn find_loader_dll_in_build(build_dir: &Path) -> Option<PathBuf> {
    // build_dir = <target>/<profile>/build  when called with ancestors(2)
    let build_dir = if build_dir.file_name()? == "out" {
        build_dir.ancestors().nth(2)?
    } else {
        build_dir
    };
    let mut hits: Vec<PathBuf> = glob_like(&build_dir);
    hits.sort();
    hits.pop()
}

fn glob_like(build_dir: &Path) -> Vec<PathBuf> {
    let arch_dir = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else if cfg!(target_arch = "x86") {
        "x86"
    } else {
        "x64"
    };
    let mut results = Vec::new();
    if let Ok(entries) = fs::read_dir(build_dir) {
        for entry in entries.flatten() {
            if entry
                .file_name()
                .to_str()
                .is_some_and(|n| n.starts_with("webview2-com-sys-"))
            {
                let candidate = entry.path().join("out").join(arch_dir).join("WebView2Loader.dll");
                if candidate.exists() {
                    results.push(candidate);
                }
            }
        }
    }
    results
}
