//! Closing the window: "restore when closing" on and off.
mod common;
use common::*;

#[test]
fn e2e_closing_restores_the_windows_when_the_option_is_on() {
    if skip() {
        return;
    }
    let mut r = start("exit-on", "toggle,close");
    let status = wait_exit(&mut r, 90);
    assert!(status.success(), "{status:?}");
    let log = read_log(&r);
    assert!(log.contains("on_exit active=true restore=true"), "{log}");
    assert!(log.contains("restore ok"), "{log}");
    assert!(!state_exists(&r), "the saved state is gone after the automatic restore");
}

#[test]
fn e2e_closing_keeps_the_mode_when_the_option_is_off() {
    if skip() {
        return;
    }
    let mut r = start("exit-off", "toggle,exit-restore-off,close");
    wait_exit(&mut r, 90);
    let log = read_log(&r);
    assert!(log.contains("on_exit active=true restore=false"), "{log}");
    assert!(!log.contains("restore ok"), "{log}");
    assert!(
        state_exists(&r),
        "the mode stays on; the state is kept for the next time"
    );
}

#[test]
fn e2e_closing_while_inactive_runs_no_restore() {
    if skip() {
        return;
    }
    let mut r = start("exit-idle", "panel,close");
    wait_exit(&mut r, 60);
    let log = read_log(&r);
    assert!(log.contains("on_exit active=false restore=true"), "{log}");
    assert!(!log.contains("Restaurando Windows"), "{log}");
    assert!(log.contains("exit done"), "{log}");
}

#[test]
fn e2e_a_mode_left_on_is_found_again_on_the_next_start() {
    if skip() {
        return;
    }
    let mut first = start("exit-reopen", "toggle,exit-restore-off,close");
    wait_exit(&mut first, 90);
    let data = first.data.clone();
    assert!(data.join("estado.json").exists());

    // second start on the same folder: it opens active and one click restores
    let saved = std::fs::read_to_string(data.join("estado.json")).unwrap();
    let (r, st) = run_script_with(
        "exit-reopen2",
        "panel,toggle",
        move |d| std::fs::write(d.join("estado.json"), &saved).unwrap(),
        &[],
    );
    assert!(step_of(&st, "panel", 0).active, "reopened as active");
    assert!(!step_of(&st, "toggle", 0).active);
    assert!(!state_exists(&r));
}
