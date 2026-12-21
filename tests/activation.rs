//! Turning the mode on: state, measurements, log and the "before and after" tab.
mod common;
use common::*;

#[test]
fn e2e_activating_saves_the_state_and_marks_the_mode_active() {
    if skip() {
        return;
    }
    let (r, st) = run_script("act-basic", "toggle");
    let s = step_of(&st, "toggle", 0);
    assert!(s.active, "{s:?}");
    assert!(state_exists(&r), "estado.json must exist while the mode is on");
    let log = read_log(&r);
    assert!(log.contains("activate ok"), "{log}");
}

#[test]
fn e2e_activating_measures_before_and_after() {
    if skip() {
        return;
    }
    let (r, st) = run_script("act-measure", "toggle");
    let s = step_of(&st, "toggle", 0);
    assert!(s.before && s.after, "both measurements are recorded: {s:?}");
    let log = read_log(&r);
    let before = log.find("Medindo estado atual (ANTES)").expect(&log);
    let run = log.find("Ativando modo ultra desempenho").expect(&log);
    let after = log.find("Medindo estado final (DEPOIS)").expect(&log);
    assert!(before < run && run < after, "measure, activate, measure again:\n{log}");
}

#[test]
fn e2e_the_log_shows_what_the_script_did() {
    if skip() {
        return;
    }
    let (r, _) = run_script("act-log", "toggle");
    let log = read_log(&r);
    assert!(
        log.contains("[OK] (simulacao)"),
        "script output reaches the screen log:\n{log}"
    );
    assert!(log.contains("Pronto! Veja a aba 'Antes e depois'."), "{log}");
}

#[test]
fn e2e_the_comparison_tab_shows_a_table_after_activating() {
    if skip() {
        return;
    }
    let (_r, st) = run_script("act-compare", "compare,panel,toggle,compare");
    assert_eq!(step_of(&st, "compare", 0).compare, "empty", "nothing to compare yet");
    let s = step_of(&st, "compare", 1);
    assert_eq!(s.compare, "table", "{s:?}");
    assert_eq!(s.tab, "compare");
}

#[test]
fn e2e_activating_over_a_stale_state_replaces_it() {
    if skip() {
        return;
    }
    // the program starts "active" from a leftover state: the first click turns it off, the second on again
    let (r, st) = run_script_with("act-stale", "toggle,toggle", with_saved_state, &[]);
    assert!(!step_of(&st, "toggle", 0).active);
    let second = step_of(&st, "toggle", 1);
    assert!(second.active && second.before && second.after, "{second:?}");
    assert!(state_exists(&r));
}

#[test]
fn e2e_the_script_is_rewritten_if_it_disappears() {
    if skip() {
        return;
    }
    // first run extracts run.ps1; the second activation must work even if it was deleted in between
    let mut r = start("act-rewrite", "toggle,wait,wait,toggle,wait,wait,toggle");
    wait_log(&mut r, "act toggle -> idle", 60);
    let _ = std::fs::remove_file(r.data.join("run.ps1"));
    let log = wait_log(&mut r, "script done", 90);
    let st = steps(&log);
    assert!(step_of(&st, "toggle", 2).active, "{st:#?}");
}
