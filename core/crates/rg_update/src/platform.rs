use std::fmt;

/// An operating system the application is packaged for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// A disk image with the application bundle.
    Macos,
    /// A per-user installer.
    Windows,
    /// An `AppImage` for x86-64.
    Linux,
}

impl Platform {
    /// The platform named like Dart's `Platform.operatingSystem` or Rust's
    /// `std::env::consts::OS` (`macos`, `windows`, `linux`); `None` for any other.
    pub fn from_system(system: &str) -> Option<Self> {
        match system {
            "macos" => Some(Self::Macos),
            "windows" => Some(Self::Windows),
            "linux" => Some(Self::Linux),
            _ => None,
        }
    }

    /// The name people use for it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Macos => "macOS",
            Self::Windows => "Windows",
            Self::Linux => "Linux",
        }
    }
}

impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The file name of the package of `version` for `platform`, as the packaging scripts name it:
/// `Resume-Generator-1.2.0-macos.dmg`, `...-windows-setup.exe`, `...-linux-x86_64.AppImage`.
pub fn package_name(platform: Platform, version: &str) -> String {
    let suffix = match platform {
        Platform::Macos => "macos.dmg",
        Platform::Windows => "windows-setup.exe",
        Platform::Linux => "linux-x86_64.AppImage",
    };
    format!("Resume-Generator-{version}-{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_platform_has_its_own_package_name() {
        assert_eq!(
            package_name(Platform::Macos, "1.2.0"),
            "Resume-Generator-1.2.0-macos.dmg"
        );
        assert_eq!(
            package_name(Platform::Windows, "1.2.0"),
            "Resume-Generator-1.2.0-windows-setup.exe"
        );
        assert_eq!(
            package_name(Platform::Linux, "1.2.0"),
            "Resume-Generator-1.2.0-linux-x86_64.AppImage"
        );
    }

    #[test]
    fn platforms_are_read_from_system_names() {
        assert_eq!(Platform::from_system("macos"), Some(Platform::Macos));
        assert_eq!(Platform::from_system("windows"), Some(Platform::Windows));
        assert_eq!(Platform::from_system("linux"), Some(Platform::Linux));
        assert_eq!(Platform::from_system("android"), None);
    }
}
