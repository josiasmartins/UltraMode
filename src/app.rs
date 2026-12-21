//! The window: header, tabs, power button, log and comparison.

use crate::script::{Cmd, Driver, Next};
use crate::state::{Session, Shared};
use crate::ui::{self, Tab};
use crate::{controller, paths};
use eframe::egui::{self, Color32, RichText};
use std::time::Duration;

pub struct App {
    session: Session,
    tab: Tab,
    restore_on_exit: bool,
    script: Option<Driver>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::apply_theme(&cc.egui_ctx);

        let active = paths::state_file().exists();
        let session = Session::new(cc.egui_ctx.clone(), active);
        session.say(if active {
            "Modo ja estava ativo (estado salvo encontrado)."
        } else {
            "Pronto. Clique no botao para ativar."
        });
        paths::debug(format!("ready active={active}"));

        App {
            session,
            tab: Tab::Panel,
            restore_on_exit: true,
            script: Driver::from_env(),
        }
    }

    /// Writes the state of the screen after a scripted step (`act <step> -> ...`) for the tests to read.
    fn log_step(&self, step: &str, view: &Shared) {
        let compare = if view.before.is_some() && view.after.is_some() {
            "table"
        } else {
            "empty"
        };
        paths::debug(format!(
            "act {step} -> idle | tab={} | active={} | before={} | after={} | compare={compare} | restore_on_exit={}",
            self.tab.name(),
            view.active,
            view.before.is_some(),
            view.after.is_some(),
            self.restore_on_exit,
        ));
    }

    /// Advances the `ULTRAMODE_SCRIPT` button script by at most one step per frame.
    fn drive_script(&mut self, ctx: &egui::Context, view: &Shared) {
        let Some(mut driver) = self.script.take() else { return };
        ctx.request_repaint_after(Duration::from_millis(50));

        if !view.busy {
            if let Some(step) = driver.pending.take() {
                self.log_step(&step, &self.session.view());
            }
            match driver.next() {
                Next::Run(step, Cmd::Toggle) => {
                    controller::toggle(&self.session);
                    driver.pending = Some(step);
                }
                Next::Run(step, Cmd::Show(tab)) => {
                    self.tab = tab;
                    self.log_step(&step, view);
                }
                Next::Run(step, Cmd::RestoreOnExit(on)) => {
                    self.restore_on_exit = on;
                    self.log_step(&step, view);
                }
                Next::Run(step, Cmd::Close) => {
                    self.log_step(&step, view);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                Next::Run(_, Cmd::Wait) | Next::Idle => {}
                Next::Finished => paths::debug("script done"),
            }
        }
        self.script = Some(driver);
    }

    fn panel_tab(&mut self, ui: &mut egui::Ui, view: &Shared, time: f64) {
        ui.vertical_centered(|ui| {
            if ui::power_button(ui, view.active, view.busy, time).clicked() && !view.busy {
                controller::toggle(&self.session);
            }
            ui.add_space(6.0);
            let (text, color) = ui::status_text(view.active, view.busy);
            ui.label(RichText::new(text).size(18.0).strong().color(color));
            ui.add_space(8.0);
        });
        ui::log_card(ui, &view.log);
        ui.add_space(6.0);
        ui.checkbox(&mut self.restore_on_exit, "Restaurar o Windows ao fechar o programa");
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let view = self.session.view();
        self.drive_script(ctx, &view);
        if view.busy || view.active {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        let time = ctx.input(|i| i.time);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(ui::BG).inner_margin(20.0))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("ULTRA DESEMPENHO")
                            .size(26.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.label(RichText::new("Windows leve, so o essencial ativo").color(ui::MUTED));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(110.0);
                        ui.selectable_value(&mut self.tab, Tab::Panel, "  Painel  ");
                        ui.selectable_value(&mut self.tab, Tab::Compare, "  Antes e depois  ");
                    });
                    ui.add_space(10.0);
                });

                match self.tab {
                    Tab::Panel => self.panel_tab(ui, &view, time),
                    Tab::Compare => ui::compare_card(ui, view.before.zip(view.after)),
                }
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let active = self.session.view().active;
        paths::debug(format!("on_exit active={active} restore={}", self.restore_on_exit));
        if active && self.restore_on_exit {
            controller::restore_mode(&self.session);
        }
        paths::debug("exit done");
    }
}
