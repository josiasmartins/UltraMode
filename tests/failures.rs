//! When the script fails (`ULTRAMODE_FAIL` makes it fail on purpose): the screen must stay truthful and recoverable.
mod common;
use common::*;

#[test]
fn e2e_a_failed_activation_leaves_the_mode_off() {
    if skip() {
        return;
    }
    let (r, st) = run_script_with(
        "fail-act",
        "toggle,compare",
        no_setup,
        &[("ULTRAMODE_FAIL", "activate")],
    );
    let s = step_of(&st, "toggle", 0);
    assert!(!s.active && !s.before && !s.after, "{s:?}");
    assert!(!state_exists(&r));
    let log = read_log(&r);
    assert!(
        log.contains("Falha simulada (activate)"),
        "the script's message is shown:\n{log}"
    );
    assert!(log.contains("PowerShell terminou com codigo 1"), "{log}");
    assert!(log.contains("Falha ao ativar."), "{log}");
    assert_eq!(
        step_of(&st, "compare", 0).compare,
        "empty",
        "no half-finished comparison"
    );
}

#[test]
fn e2e_a_failed_restore_keeps_the_mode_on() {
    if skip() {
        return;
    }
    let (r, st) = run_script_with("fail-off", "toggle", with_saved_state, &[("ULTRAMODE_FAIL", "restore")]);
    let s = step_of(&st, "toggle", 0);
    assert!(s.active, "still on, because nothing was restored: {s:?}");
    assert!(
        state_exists(&r),
        "the saved state is kept so a later try can still undo everything"
    );
    let log = read_log(&r);
    assert!(log.contains("Falha ao restaurar."), "{log}");
    assert!(log.contains("restore failed"), "{log}");
}

#[test]
fn e2e_trying_again_after_a_failure_works() {
    if skip() {
        return;
    }
    let (r, st) = run_script_with(
        "fail-retry",
        "toggle,toggle",
        no_setup,
        &[("ULTRAMODE_FAIL", "activate-once")],
    );
    assert!(!step_of(&st, "toggle", 0).active, "first attempt fails");
    let second = step_of(&st, "toggle", 1);
    assert!(
        second.active && second.before && second.after,
        "second attempt works: {second:?}"
    );
    assert!(state_exists(&r));
}

#[test]
fn e2e_a_failed_restore_can_be_retried() {
    if skip() {
        return;
    }
    let (r, st) = run_script_with(
        "fail-off-retry",
        "toggle,toggle",
        with_saved_state,
        &[("ULTRAMODE_FAIL", "restore-once")],
    );
    assert!(step_of(&st, "toggle", 0).active, "first restore fails");
    assert!(!step_of(&st, "toggle", 1).active, "second restore works");
    assert!(!state_exists(&r));
}

#[test]
fn e2e_the_program_still_closes_when_the_automatic_restore_fails() {
    if skip() {
        return;
    }
    let mut r = start_with("fail-exit", "toggle,close", no_setup, &[("ULTRAMODE_FAIL", "restore")]);
    let status = wait_exit(&mut r, 90);
    assert!(status.success(), "{status:?}");
    let log = read_log(&r);
    assert!(log.contains("restore failed"), "{log}");
    assert!(state_exists(&r), "the state stays so the next start can restore it");
}
