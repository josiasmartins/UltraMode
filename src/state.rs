//! State shared between the UI thread and the worker thread that runs the PowerShell script.

use crate::metrics::Snap;
use crate::paths;
use eframe::egui;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, Default)]
pub struct Shared {
    /// Lines shown in the log card.
    pub log: Vec<String>,
    /// A script run is in progress; the button is locked.
    pub busy: bool,
    /// The mode is on (a saved state exists).
    pub active: bool,
    pub before: Option<Snap>,
    pub after: Option<Snap>,
}

/// Cheap-to-clone handle to the shared state; it wakes the UI whenever something changes.
#[derive(Clone)]
pub struct Session {
    inner: Arc<Mutex<Shared>>,
    ctx: egui::Context,
}

impl Session {
    pub fn new(ctx: egui::Context, active: bool) -> Self {
        let shared = Shared {
            active,
            ..Shared::default()
        };
        Session {
            inner: Arc::new(Mutex::new(shared)),
            ctx,
        }
    }

    /// Runs `f` with exclusive access to the state, then asks for a repaint.
    pub fn update<R>(&self, f: impl FnOnce(&mut Shared) -> R) -> R {
        let result = f(&mut self.inner.lock().unwrap());
        self.ctx.request_repaint();
        result
    }

    /// A copy of the state for one UI frame.
    pub fn view(&self) -> Shared {
        self.inner.lock().unwrap().clone()
    }

    /// Adds a line to the log card (and to `debug.log` when logging is on).
    pub fn say(&self, line: impl Into<String>) {
        let line = line.into();
        paths::debug(format!("log {line}"));
        self.update(|s| s.log.push(line));
    }
}
