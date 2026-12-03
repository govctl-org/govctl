//! Platform-neutral path handling for paths govctl shows or compares.

use std::io;
use std::path::{Path, PathBuf};

/// [`std::fs::canonicalize`] without the Windows extended-length prefix, so
/// paths in messages read `C:\repo` instead of `\\?\C:\repo`.
pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    std::fs::canonicalize(path).map(simplify)
}

/// Drop the `\\?\` prefix from a drive path when the remaining path is an
/// ordinary absolute path that Windows accepts without it.
pub fn simplify(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(rest) = path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
            let bytes = rest.as_bytes();
            let drive_path = bytes.len() >= 3
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && bytes[2] == b'\\';
            // MAX_PATH; longer paths need the prefix to stay usable.
            if drive_path && rest.len() < 260 {
                return PathBuf::from(rest);
            }
        }
    }
    path
}

/// `text` naming a path, with `/` as the separator on every platform.
pub fn portable_text(text: String) -> String {
    if cfg!(windows) {
        text.replace('\\', "/")
    } else {
        text
    }
}

/// `path` for display, with `/` as the separator on every platform.
pub fn portable(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().replace('\\', "/"))
    } else {
        path.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn windows_paths_lose_the_verbatim_prefix_and_use_forward_slashes() {
        assert_eq!(
            simplify(PathBuf::from(r"\\?\C:\repo\gov")),
            PathBuf::from(r"C:\repo\gov")
        );
        assert_eq!(
            simplify(PathBuf::from(r"\\?\UNC\server\share")),
            PathBuf::from(r"\\?\UNC\server\share")
        );
        assert_eq!(
            portable(Path::new(r"gov\adr\ADR-0001.toml")),
            PathBuf::from("gov/adr/ADR-0001.toml")
        );
    }

    #[test]
    fn unix_paths_are_unchanged() {
        assert_eq!(
            simplify(PathBuf::from("/repo/gov")),
            PathBuf::from("/repo/gov")
        );
        assert_eq!(portable(Path::new("gov/adr")), PathBuf::from("gov/adr"));
    }
}
