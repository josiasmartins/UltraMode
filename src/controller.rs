//! What the big button does: measure, run the script, measure again.

use crate::metrics::Snap;
use crate::paths;
use crate::powershell::{self, Action, Outcome};
use crate::state::Session;
use std::time::Duration;

/// How long to let Windows settle before the "after" measurement.
const SETTLE: Duration = Duration::from_secs(4);

/// Flips the mode on a worker thread. Ignored while a previous run is still in progress.
pub fn toggle(session: &Session) {
    let activate = session.update(|s| {
        if s.busy {
            None
        } else {
            s.busy = true;
            Some(!s.active)
        }
    });
    let Some(activate) = activate else { return };

    let session = session.clone();
    std::thread::spawn(move || {
        if activate {
            activate_mode(&session);
        } else {
            restore_mode(&session);
        }
        session.update(|s| s.busy = false);
    });
}

fn run_script(session: &Session, action: Action) -> bool {
    match powershell::run(action, &mut |line| session.say(line)) {
        Outcome::Success => true,
        Outcome::Failed(code) => {
            session.say(format!("PowerShell terminou com codigo {code}"));
            false
        }
        Outcome::Error(message) => {
            session.say(message);
            false
        }
    }
}

fn activate_mode(session: &Session) {
    session.say("> Medindo estado atual (ANTES)...");
    let before = Snap::measure();
    session.update(|s| s.before = Some(before));

    session.say("> Ativando modo ultra desempenho...");
    if !run_script(session, Action::Activate) {
        session.say("Falha ao ativar.");
        session.update(|s| s.before = None);
        paths::debug("activate failed");
        return;
    }

    if !paths::dry_run() {
        session.say("> Aguardando o sistema estabilizar...");
        std::thread::sleep(SETTLE);
    }
    session.say("> Medindo estado final (DEPOIS)...");
    let after = Snap::measure();
    session.update(|s| {
        s.after = Some(after);
        s.active = true;
    });
    session.say("Pronto! Veja a aba 'Antes e depois'.");
    paths::debug("activate ok");
}

/// Undoes the mode. Blocking; also used when the window closes. Returns whether it worked.
pub fn restore_mode(session: &Session) -> bool {
    session.say("> Restaurando Windows...");
    if run_script(session, Action::Restore) {
        session.update(|s| s.active = false);
        paths::debug("restore ok");
        true
    } else {
        session.say("Falha ao restaurar.");
        paths::debug("restore failed");
        false
    }
}
