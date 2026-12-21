//! Helpers for the end-to-end tests: they open the real `ultramode.exe` in simulated mode (`ULTRAMODE_DRYRUN`)
//! with an isolated data folder, press the buttons from a script (`ULTRAMODE_SCRIPT`) and read what the program
//! logs (`debug.log`) and writes (`estado.json`). The Windows settings of the machine running the tests are never
//! touched, and no administrator prompt appears.
#![allow(dead_code)]
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// Open windows at the same time. Too many together slow the machine down and cause false alarms.
const MAX_WINDOWS: usize = 4;
static SLOTS: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

pub struct Slot;

impl Slot {
    fn take() -> Slot {
        let mut open = SLOTS.0.lock().unwrap();
        while *open >= MAX_WINDOWS {
            open = SLOTS.1.wait(open).unwrap();
        }
        *open += 1;
        Slot
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        *SLOTS.0.lock().unwrap() -= 1;
        SLOTS.1.notify_one();
    }
}

/// One running instance of the program with its own data folder.
pub struct Run {
    pub child: Child,
    pub data: PathBuf,
    root: PathBuf,
    _slot: Slot,
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = Command::new("taskkill")
            .args(["/PID", &self.child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The windowed tests are skipped on CI runners, which have no graphics card.
pub fn skip() -> bool {
    std::env::var_os("ULTRAMODE_SKIP_GUI_TESTS").is_some()
}

/// Content of a saved state, as the script writes it.
pub const SAVED_STATE: &str = r#"{"plano":"dry-run","planoCriado":null,"servicos":["FakeService"],"regs":[]}"#;

/// Setup that leaves a saved state behind, as if the mode had been left active by a previous run.
pub fn with_saved_state(data: &Path) {
    std::fs::write(data.join("estado.json"), SAVED_STATE).unwrap();
}

pub fn no_setup(_: &Path) {}

pub fn start(name: &str, script: &str) -> Run {
    start_with(name, script, no_setup, &[])
}

pub fn start_with(name: &str, script: &str, setup: impl FnOnce(&Path), env: &[(&str, &str)]) -> Run {
    let root = std::env::temp_dir().join(format!("ultramode-e2e-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let slot = Slot::take();
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    setup(&data);

    let child = Command::new(env!("CARGO_BIN_EXE_ultramode"))
        .env("ULTRAMODE_DATA", &data)
        .env("ULTRAMODE_DRYRUN", "1")
        .env("ULTRAMODE_LOG", "1")
        .env("ULTRAMODE_SCRIPT", script)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("could not open ultramode.exe");
    Run {
        child,
        data,
        root,
        _slot: slot,
    }
}

pub fn read_log(r: &Run) -> String {
    std::fs::read_to_string(r.data.join("debug.log")).unwrap_or_default()
}

pub fn state_exists(r: &Run) -> bool {
    r.data.join("estado.json").exists()
}

/// Waits until `needle` shows up in `debug.log`; fails if the program closes first or the time runs out.
pub fn wait_log(r: &mut Run, needle: &str, secs: u64) -> String {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        let log = read_log(r);
        if log.contains(needle) {
            return log;
        }
        assert!(
            r.child.try_wait().unwrap().is_none(),
            "the program closed before '{needle}':\n{log}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("'{needle}' did not appear within {secs} s:\n{}", read_log(r));
}

/// Waits for the program to exit on its own (e.g. after the `close` step) and returns how it ended.
pub fn wait_exit(r: &mut Run, secs: u64) -> ExitStatus {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if let Some(status) = r.child.try_wait().unwrap() {
            return status;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("the program did not exit within {secs} s:\n{}", read_log(r));
}

/// What the screen looked like after one scripted step (the `act ...` lines of `debug.log`).
#[derive(Debug, Clone, Default)]
pub struct Step {
    pub act: String,
    pub tab: String,
    pub active: bool,
    pub before: bool,
    pub after: bool,
    pub compare: String,
    pub restore_on_exit: bool,
}

pub fn steps(log: &str) -> Vec<Step> {
    log.lines()
        .filter_map(|line| {
            // lines look like "   123 act toggle -> idle | tab=panel | active=true | ..."
            let (_, rest) = line.trim_start().split_once(' ')?;
            let rest = rest.trim_start().strip_prefix("act ")?;
            let (act, fields) = rest.split_once(" -> ")?;
            let mut step = Step {
                act: act.into(),
                ..Step::default()
            };
            for field in fields.split(" | ") {
                match field.split_once('=') {
                    Some(("tab", v)) => step.tab = v.into(),
                    Some(("active", v)) => step.active = v == "true",
                    Some(("before", v)) => step.before = v == "true",
                    Some(("after", v)) => step.after = v == "true",
                    Some(("compare", v)) => step.compare = v.into(),
                    Some(("restore_on_exit", v)) => step.restore_on_exit = v == "true",
                    _ => {}
                }
            }
            Some(step)
        })
        .collect()
}

/// The n-th (0-based) step with this name.
pub fn step_of(all: &[Step], name: &str, n: usize) -> Step {
    all.iter()
        .filter(|s| s.act == name)
        .nth(n)
        .unwrap_or_else(|| panic!("step '{name}' #{n} not found in {all:#?}"))
        .clone()
}

/// Opens the program, runs the script to its end and returns the run with the recorded steps.
pub fn run_script(name: &str, script: &str) -> (Run, Vec<Step>) {
    run_script_with(name, script, no_setup, &[])
}

pub fn run_script_with(name: &str, script: &str, setup: impl FnOnce(&Path), env: &[(&str, &str)]) -> (Run, Vec<Step>) {
    let mut r = start_with(name, script, setup, env);
    let log = wait_log(&mut r, "script done", 90);
    (r, steps(&log))
}
