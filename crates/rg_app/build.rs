//! Gives the Windows executable its icon and version information as resources: Explorer, the
//! taskbar, the Start menu shortcut and the window's title bar show that icon, and the file's
//! properties name the application and its version. Windows builds are made on Windows, whose
//! SDK has the resource compiler; elsewhere there is nothing to do.

#[cfg(not(windows))]
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}

#[cfg(windows)]
fn main() -> std::io::Result<()> {
    const ICON: &str = "icons/windows/app_icon.ico";
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        // GPUI loads the window's icon by resource id 1, the id `set_icon` gives it.
        winresource::WindowsResource::new()
            .set_icon(ICON)
            .set("ProductName", "Resume Generator")
            .set("FileDescription", "Resume Generator")
            .compile_for("resume-generator")?;
    }
    Ok(())
}
