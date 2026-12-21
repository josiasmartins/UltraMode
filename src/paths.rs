//! Where UltraMode keeps its files, plus the environment switches used by the end-to-end tests.
//!
//! | Variable           | Effect                                                              |
//! |--------------------|---------------------------------------------------------------------|
//! | `ULTRAMODE_DATA`   | use this folder instead of `%ProgramData%\UltraDesempenho`          |
//! | `ULTRAMODE_DRYRUN` | simulate: no admin prompt, the script never touches the system      |
//! | `ULTRAMODE_LOG`    | write `debug.log` in the data folder                                |
//! | `ULTRAMODE_SCRIPT` | press buttons from a script (see [`crate::script`])                 |

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Instant;

pub const ENV_DATA: &str = "ULTRAMODE_DATA";
pub const ENV_DRYRUN: &str = "ULTRAMODE_DRYRUN";
pub const ENV_LOG: &str = "ULTRAMODE_LOG";
pub const ENV_SCRIPT: &str = "ULTRAMODE_SCRIPT";

fn resolve_data_dir(custom: Option<OsString>, program_data: Option<OsString>) -> PathBuf {
    match custom {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(program_data.unwrap_or_else(|| "C:\\ProgramData".into())).join("UltraDesempenho"),
    }
}

/// Folder with the saved state, the extracted script and the debug log.
pub fn data_dir() -> PathBuf {
    resolve_data_dir(std::env::var_os(ENV_DATA), std::env::var_os("ProgramData"))
}

/// Saved original settings; it exists exactly while the mode is active.
pub fn state_file() -> PathBuf {
    data_dir().join("estado.json")
}

/// Copy of the embedded PowerShell script, rewritten before every run.
pub fn script_file() -> PathBuf {
    data_dir().join("run.ps1")
}

pub fn log_file() -> PathBuf {
    data_dir().join("debug.log")
}

pub fn dry_run() -> bool {
    std::env::var_os(ENV_DRYRUN).is_some()
}

fn logging() -> bool {
    std::env::var_os(ENV_LOG).is_some()
}

/// Appends a line to `debug.log` (only when `ULTRAMODE_LOG` is set). The tests read it to see what the app did.
pub fn debug(message: impl AsRef<str>) {
    static START: OnceLock<Instant> = OnceLock::new();
    if !logging() {
        return;
    }
    let ms = START.get_or_init(Instant::now).elapsed().as_millis();
    let _ = std::fs::create_dir_all(data_dir());
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(log_file()) {
        let _ = writeln!(file, "{ms:>6} {}", message.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_defaults_to_program_data() {
        let dir = resolve_data_dir(None, Some("D:\\PD".into()));
        assert_eq!(dir, PathBuf::from("D:\\PD").join("UltraDesempenho"));
    }

    #[test]
    fn data_dir_falls_back_when_program_data_is_missing() {
        let dir = resolve_data_dir(None, None);
        assert_eq!(dir, PathBuf::from("C:\\ProgramData").join("UltraDesempenho"));
    }

    #[test]
    fn custom_data_dir_wins_and_empty_is_ignored() {
        assert_eq!(
            resolve_data_dir(Some("X:\\mine".into()), None),
            PathBuf::from("X:\\mine")
        );
        assert_eq!(
            resolve_data_dir(Some("".into()), Some("D:\\PD".into())),
            PathBuf::from("D:\\PD").join("UltraDesempenho")
        );
    }
}
