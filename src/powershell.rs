//! Runs the embedded PowerShell script (`scripts/ultramode.ps1`), which does the actual work on Windows.

use crate::paths;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

pub const NO_WINDOW: u32 = 0x0800_0000;

/// The script is compiled into the executable and written next to the saved state before each run.
const SCRIPT: &str = include_str!("../scripts/ultramode.ps1");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Activate,
    Restore,
}

impl Action {
    fn flag(self) -> &'static str {
        match self {
            Action::Activate => "-Activate",
            Action::Restore => "-Restore",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Success,
    /// The script ran but exited with this non-zero code.
    Failed(i32),
    /// PowerShell could not be started at all.
    Error(String),
}

/// True when the current process has administrator rights.
pub fn is_admin() -> bool {
    Command::new("net")
        .arg("session")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Re-opens this program asking Windows for administrator rights (UAC).
pub fn relaunch_as_admin() {
    let Ok(exe) = std::env::current_exe() else { return };
    let command = format!("Start-Process -FilePath '{}' -Verb RunAs", exe.display());
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &command])
        .creation_flags(NO_WINDOW)
        .status();
}

/// Runs `action`, handing every output line (stdout, then stderr prefixed with `[erro]`) to `on_line`.
pub fn run(action: Action, on_line: &mut dyn FnMut(String)) -> Outcome {
    let script = paths::script_file();
    // rewritten every time so it also works if something deleted it since the last run
    if let Some(dir) = script.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&script, SCRIPT) {
        return Outcome::Error(format!("não foi possível gravar o script: {e}"));
    }

    let mut child = match Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg(action.flag())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(NO_WINDOW)
        .spawn()
    {
        Ok(child) => child,
        Err(e) => return Outcome::Error(format!("não foi possível iniciar o PowerShell: {e}")),
    };

    let stderr = child
        .stderr
        .take()
        .map(|mut pipe| std::thread::spawn(move || read_lines(&mut pipe)));
    if let Some(mut pipe) = child.stdout.take() {
        read_lines(&mut pipe).into_iter().for_each(&mut *on_line);
    }
    if let Some(lines) = stderr.and_then(|t| t.join().ok()) {
        lines.into_iter().take(8).for_each(|l| on_line(format!("[erro] {l}")));
    }

    match child.wait() {
        Ok(status) if status.success() => Outcome::Success,
        Ok(status) => Outcome::Failed(status.code().unwrap_or(-1)),
        Err(e) => Outcome::Error(format!("erro ao aguardar o PowerShell: {e}")),
    }
}

fn read_lines(pipe: &mut impl Read) -> Vec<String> {
    let mut raw = Vec::new();
    let _ = pipe.read_to_end(&mut raw);
    String::from_utf8_lossy(&raw)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_map_to_the_script_switches() {
        assert_eq!(Action::Activate.flag(), "-Activate");
        assert_eq!(Action::Restore.flag(), "-Restore");
    }

    #[test]
    fn blank_lines_are_dropped() {
        let mut input: &[u8] = b"  one \r\n\r\n two\r\n   \r\n";
        assert_eq!(read_lines(&mut input), vec!["one", "two"]);
    }

    #[test]
    fn the_script_declares_both_switches() {
        assert!(SCRIPT.contains("[switch]$Activate") && SCRIPT.contains("[switch]$Restore"));
    }
}
