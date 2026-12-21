//! Turning the mode off with the same button.
mod common;
use common::*;

#[test]
fn e2e_the_second_click_restores_and_removes_the_saved_state() {
    if skip() {
        return;
    }
    let (r, st) = run_script("off-basic", "toggle,toggle");
    assert!(step_of(&st, "toggle", 0).active);
    let off = step_of(&st, "toggle", 1);
    assert!(!off.active, "{off:?}");
    assert!(!state_exists(&r), "estado.json is removed once restored");
    let log = read_log(&r);
    assert!(log.contains("restore ok"), "{log}");
    assert!(log.contains("Restaurando Windows"), "{log}");
}

#[test]
fn e2e_the_comparison_is_kept_after_turning_the_mode_off() {
    if skip() {
        return;
    }
    let (_r, st) = run_script("off-keeps-cmp", "toggle,toggle,compare");
    let s = step_of(&st, "compare", 0);
    assert_eq!(s.compare, "table", "the last measurement stays visible: {s:?}");
}

#[test]
fn e2e_it_can_be_turned_on_and_off_several_times() {
    if skip() {
        return;
    }
    let (r, st) = run_script("off-cycles", "toggle,toggle,toggle,toggle");
    let on: Vec<bool> = (0..4).map(|n| step_of(&st, "toggle", n).active).collect();
    assert_eq!(on, [true, false, true, false]);
    assert!(!state_exists(&r));
}

#[test]
fn e2e_restoring_from_a_leftover_state_works() {
    if skip() {
        return;
    }
    // the program was closed with the mode on: next time it opens active, and one click puts everything back
    let (r, st) = run_script_with("off-leftover", "toggle", with_saved_state, &[]);
    assert!(!step_of(&st, "toggle", 0).active);
    assert!(!state_exists(&r));
}
