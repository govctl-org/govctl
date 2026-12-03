//! Platform-neutral display of paths.

use std::path::{Path, PathBuf};

/// `text` naming a path, as govctl displays it: without the Windows
/// extended-length prefix and with `/` as the separator on every platform.
/// Display only; canonical paths used for comparison keep their prefix.
pub fn portable_text(text: String) -> String {
    if !cfg!(windows) {
        return text;
    }
    let plain = if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        text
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

    #[cfg(windows)]
    #[test]
    fn windows_paths_drop_the_verbatim_prefix_and_use_forward_slashes() {
        assert_eq!(portable_text(r"\\?\C:\repo\gov".into()), "C:/repo/gov");
        assert_eq!(
            portable_text(r"\\?\UNC\server\share\gov".into()),
            "//server/share/gov"
        );
        assert_eq!(
            portable(Path::new(r"gov\adr\ADR-0001.toml")),
            PathBuf::from("gov/adr/ADR-0001.toml")
        );
    }

    #[test]
    fn unix_paths_are_unchanged() {
        assert_eq!(
            portable_text("/tmp/gov\\test".into()),
            if cfg!(windows) {
                "/tmp/gov/test"
            } else {
                "/tmp/gov\\test"
            }
        );
        assert_eq!(portable(Path::new("gov/adr")), PathBuf::from("gov/adr"));
    }
}
