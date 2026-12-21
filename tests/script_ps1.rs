//! The PowerShell script on its own, in simulated mode: no window, no administrator, nothing on the system changes.
//! These run on CI too.
use std::path::PathBuf;
use std::process::Command;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/ultramode.ps1");

struct Data(PathBuf);

impl Data {
    fn new(name: &str) -> Data {
        let dir = std::env::temp_dir().join(format!("ultramode-ps1-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Data(dir)
    }

    fn state(&self) -> PathBuf {
        self.0.join("estado.json")
    }

    /// Runs the script with these switches; returns (exit code, output).
    fn run(&self, args: &[&str], env: &[(&str, &str)]) -> (i32, String) {
        let out = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", SCRIPT])
            .args(args)
            .env("ULTRAMODE_DATA", &self.0)
            .env("ULTRAMODE_DRYRUN", "1")
            .envs(env.iter().copied())
            .output()
            .expect("powershell did not start");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).to_string(),
        )
    }
}

impl Drop for Data {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_script_has_no_syntax_errors() {
    let check = format!(
        "$e = $null; [void][System.Management.Automation.Language.Parser]::ParseFile('{SCRIPT}', [ref]$null, [ref]$e); \
         $e | ForEach-Object {{ $_.Message + ' (line ' + $_.Extent.StartLineNumber + ')' }}; exit $e.Count"
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", &check])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn activating_saves_a_state_file() {
    let d = Data::new("activate");
    let (code, out) = d.run(&["-Activate"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(d.state().exists());
    let json = std::fs::read_to_string(d.state()).unwrap();
    for key in ["plano", "planoCriado", "servicos", "regs"] {
        assert!(json.contains(key), "state has `{key}`:\n{json}");
    }
    assert!(out.contains("(simulacao)"), "{out}");
}

#[test]
fn restoring_removes_the_state_file() {
    let d = Data::new("restore");
    d.run(&["-Activate"], &[]);
    let (code, out) = d.run(&["-Restore"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!d.state().exists());
    assert!(out.contains("Windows restaurado"), "{out}");
}

#[test]
fn restoring_with_nothing_saved_is_harmless() {
    let d = Data::new("nothing");
    let (code, out) = d.run(&["-Restore"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Nada para restaurar"), "{out}");
}

#[test]
fn activating_twice_restores_first() {
    let d = Data::new("twice");
    d.run(&["-Activate"], &[]);
    let (code, out) = d.run(&["-Activate"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Ja existe um estado salvo"), "{out}");
    assert!(d.state().exists(), "active again at the end");
}

#[test]
fn running_without_a_switch_prints_the_usage_and_exits_with_2() {
    let d = Data::new("usage");
    let (code, out) = d.run(&[], &[]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("Uso:"), "{out}");
}

#[test]
fn an_injected_failure_exits_with_1_and_changes_nothing() {
    let d = Data::new("fail-act");
    let (code, out) = d.run(&["-Activate"], &[("ULTRAMODE_FAIL", "activate")]);
    assert_eq!(code, 1, "{out}");
    assert!(!d.state().exists());

    d.run(&["-Activate"], &[]);
    let (code, _) = d.run(&["-Restore"], &[("ULTRAMODE_FAIL", "restore")]);
    assert_eq!(code, 1);
    assert!(d.state().exists(), "a failed restore keeps the state");
}

#[test]
fn a_once_only_failure_works_on_the_second_try() {
    let d = Data::new("once");
    let env = [("ULTRAMODE_FAIL", "activate-once")];
    assert_eq!(d.run(&["-Activate"], &env).0, 1);
    assert_eq!(d.run(&["-Activate"], &env).0, 0);
    assert!(d.state().exists());
}
