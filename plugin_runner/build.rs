//! Build script for the `kroner_plugin_runner` binary.
//!
//! Release-size optimisation lives in the workspace root `[profile.release]`
//! (profiles are only honoured there). This script handles the Windows shell
//! integration bits that cannot be expressed in `Cargo.toml`:
//!
//! * embeds `assets/icon.ico` into the executable (EXE icon in Explorer /
//!   taskbar) when the icon file is present,
//! * marks the executable as DPI-aware so the UI is not blurry on scaled
//!   displays.
//!
//! Everything is best-effort: a missing icon or a failing resource compile
//! only emits a warning and never breaks the build.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=KRONER_RUNNER_ICON");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let explicit_icon = std::env::var("KRONER_RUNNER_ICON").ok();
    let icon = explicit_icon
        .as_ref()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("../assets/icon.ico"));

    if !icon.is_file() {
        // Only warn when someone explicitly asked for an icon that is missing;
        // a plain `cargo install` from the registry has no icon by design.
        if explicit_icon.is_some() {
            println!(
                "cargo:warning=kroner_plugin_runner: KRONER_RUNNER_ICON points to {} which does not exist",
                icon.display()
            );
        }
        return;
    }

    println!("cargo:rerun-if-changed={}", icon.display());

    let mut res = winresource::WindowsResource::new();
    res.set_icon(icon.to_str().expect("icon path is not valid Unicode"));
    // Mark the process as per-monitor DPI aware (MFA2 | MFA), so egui gets
    // real pixel coordinates on scaled displays.
    res.set_manifest(
        r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2, PerMonitor</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>"#,
    );

    if let Err(e) = res.compile() {
        println!("cargo:warning=kroner_plugin_runner: resource compile failed ({e}) - building without icon/manifest");
    }
}
