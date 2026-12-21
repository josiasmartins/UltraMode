//! Opening the program: initial state, tabs and the isolated data folder.
mod common;
use common::*;

#[test]
fn e2e_starts_inactive_when_there_is_no_saved_state() {
    if skip() {
        return;
    }
    let (r, st) = run_script("start-off", "panel");
    let log = read_log(&r);
    assert!(log.contains("ready active=false"), "{log}");
    assert!(log.contains("Pronto. Clique no botao para ativar."), "{log}");
    let s = step_of(&st, "panel", 0);
    assert!(!s.active && !s.before && !s.after, "{s:?}");
    assert!(!state_exists(&r));
}

#[test]
fn e2e_starts_active_when_a_saved_state_exists() {
    if skip() {
        return;
    }
    let (r, st) = run_script_with("start-on", "panel", with_saved_state, &[]);
    let log = read_log(&r);
    assert!(log.contains("ready active=true"), "{log}");
    assert!(log.contains("Modo ja estava ativo"), "{log}");
    assert!(step_of(&st, "panel", 0).active);
}

#[test]
fn e2e_the_comparison_tab_starts_empty() {
    if skip() {
        return;
    }
    let (_r, st) = run_script("cmp-empty", "compare");
    let s = step_of(&st, "compare", 0);
    assert_eq!(s.tab, "compare");
    assert_eq!(s.compare, "empty", "{s:?}");
}

#[test]
fn e2e_tabs_can_be_switched_back_and_forth() {
    if skip() {
        return;
    }
    let (_r, st) = run_script("tabs", "compare,panel,compare");
    assert_eq!(step_of(&st, "compare", 0).tab, "compare");
    assert_eq!(step_of(&st, "panel", 0).tab, "panel");
    assert_eq!(step_of(&st, "compare", 1).tab, "compare");
}

#[test]
fn e2e_restore_on_exit_is_ticked_by_default_and_can_be_changed() {
    if skip() {
        return;
    }
    let (_r, st) = run_script("exit-flag", "panel,exit-restore-off,exit-restore-on");
    assert!(step_of(&st, "panel", 0).restore_on_exit, "ticked by default");
    assert!(!step_of(&st, "exit-restore-off", 0).restore_on_exit);
    assert!(step_of(&st, "exit-restore-on", 0).restore_on_exit);
}

#[test]
fn e2e_everything_stays_inside_the_data_folder() {
    if skip() {
        return;
    }
    let (r, _) = run_script("isolated", "toggle");
    assert!(r.data.join("debug.log").exists());
    assert!(
        r.data.join("run.ps1").exists(),
        "the script is extracted next to the state"
    );
    assert!(state_exists(&r));
}
