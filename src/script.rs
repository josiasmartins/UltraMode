//! A button script for the end-to-end tests (`ULTRAMODE_SCRIPT`), e.g. `toggle,compare,close`.
//!
//! | Token                                | Does                                                    |
//! |--------------------------------------|---------------------------------------------------------|
//! | `toggle`                             | clicks the big power button and waits for it to finish  |
//! | `panel` / `compare`                  | opens that tab                                          |
//! | `exit-restore-on` / `exit-restore-off` | ticks / unticks "restore when closing"                |
//! | `wait`                               | pauses for a moment without pressing anything           |
//! | `close`                              | closes the window (the same path as the X button)       |
//!
//! After each step the app writes `act <token> -> ...` to `debug.log`, and `script done` after the last one.

use crate::paths;
use crate::ui::Tab;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const WAIT_STEP: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Toggle,
    Show(Tab),
    RestoreOnExit(bool),
    Wait,
    Close,
}

pub fn parse(token: &str) -> Option<Cmd> {
    Some(match token.trim().to_lowercase().as_str() {
        "toggle" => Cmd::Toggle,
        "panel" => Cmd::Show(Tab::Panel),
        "compare" => Cmd::Show(Tab::Compare),
        "exit-restore-on" => Cmd::RestoreOnExit(true),
        "exit-restore-off" => Cmd::RestoreOnExit(false),
        "wait" => Cmd::Wait,
        "close" => Cmd::Close,
        _ => return None,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// Nothing to do this frame (pausing, or the script is over).
    Idle,
    /// Run this command now.
    Run(String, Cmd),
    /// The last command just finished; the caller logs `script done`.
    Finished,
}

pub struct Driver {
    queue: VecDeque<(String, Cmd)>,
    /// A `toggle` that has started and whose result has not been logged yet.
    pub pending: Option<String>,
    resume_at: Option<Instant>,
    finished: bool,
}

impl Driver {
    pub fn from_env() -> Option<Driver> {
        std::env::var(paths::ENV_SCRIPT).ok().map(|text| Driver::new(&text))
    }

    /// Unknown tokens are ignored.
    pub fn new(text: &str) -> Driver {
        let queue = text
            .split(',')
            .map(str::trim)
            .filter_map(|token| parse(token).map(|cmd| (token.to_string(), cmd)))
            .collect();
        Driver {
            queue,
            pending: None,
            resume_at: None,
            finished: false,
        }
    }

    pub fn next(&mut self) -> Next {
        if self.resume_at.is_some_and(|t| Instant::now() < t) {
            return Next::Idle;
        }
        match self.queue.pop_front() {
            Some((_, Cmd::Wait)) => {
                self.resume_at = Some(Instant::now() + WAIT_STEP);
                Next::Idle
            }
            Some((name, cmd)) => Next::Run(name, cmd),
            None if !self.finished => {
                self.finished = true;
                Next::Finished
            }
            None => Next::Idle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_token_maps_to_a_command() {
        for token in [
            "toggle",
            "panel",
            "compare",
            "exit-restore-on",
            "exit-restore-off",
            "wait",
            "close",
        ] {
            assert!(parse(token).is_some(), "{token}");
        }
        assert_eq!(parse(" TOGGLE "), Some(Cmd::Toggle));
        assert!(parse("xyz").is_none());
    }

    #[test]
    fn the_driver_runs_in_order_ignores_unknown_tokens_and_finishes_once() {
        let mut d = Driver::new("toggle, nonsense ,compare");
        assert_eq!(d.next(), Next::Run("toggle".into(), Cmd::Toggle));
        assert_eq!(d.next(), Next::Run("compare".into(), Cmd::Show(Tab::Compare)));
        assert_eq!(d.next(), Next::Finished);
        assert_eq!(d.next(), Next::Idle);
    }

    #[test]
    fn wait_pauses_the_script() {
        let mut d = Driver::new("wait,panel");
        assert_eq!(d.next(), Next::Idle);
        assert_eq!(d.next(), Next::Idle, "still inside the pause");
        std::thread::sleep(WAIT_STEP + Duration::from_millis(50));
        assert_eq!(d.next(), Next::Run("panel".into(), Cmd::Show(Tab::Panel)));
    }
}
