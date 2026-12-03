//! Platform-neutral display of paths.

use std::path::{Path, PathBuf};

/// `text` naming a path, as govctl displays it: without the Windows
/// extended-length prefix and with `/` as the separator on every platform.
/// Display only; canonical paths used for comparison keep their prefix.
pub fn portable_text(text: String) -> String {
    if cfg!(windows) {
        windows_display(&text)
    } else {
        text
    }
}

/// The Windows display form of `text`; platform-independent so it is tested
/// everywhere.
fn windows_display(text: &str) -> String {
    let plain = if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        text.strip_prefix(r"\\?\").unwrap_or(text).to_string()
    };
    plain.replace('\\', "/")
}

/// `path` as govctl displays it; see [`portable_text`].
pub fn portable(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(portable_text(path.to_string_lossy().into_owned()))
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_display_drops_the_verbatim_prefix_and_uses_forward_slashes() {
        assert_eq!(windows_display(r"\\?\C:\repo\gov"), "C:/repo/gov");
        assert_eq!(
            windows_display(r"\\?\UNC\server\share\gov"),
            "//server/share/gov"
        );
        assert_eq!(
            windows_display(r"gov\adr\ADR-0001.toml"),
            "gov/adr/ADR-0001.toml"
        );
        assert_eq!(windows_display("gov/adr"), "gov/adr");
    }

    #[test]
    fn display_is_native_except_on_windows() {
        let expected = if cfg!(windows) {
            "/tmp/gov/test"
        } else {
            "/tmp/gov\\test"
        };
        assert_eq!(portable_text("/tmp/gov\\test".into()), expected);
        assert_eq!(portable(Path::new("gov/adr")), PathBuf::from("gov/adr"));
    }
}
