//! Widgets and colors of the dark interface.

use crate::metrics::{delta, Snap};
use eframe::egui::{self, Color32, CursorIcon, RichText, Sense, Stroke, Vec2};

pub const BG: Color32 = Color32::from_rgb(18, 18, 24);
pub const CARD: Color32 = Color32::from_rgb(28, 28, 38);
pub const OFF: Color32 = Color32::from_rgb(70, 72, 90);
pub const ON: Color32 = Color32::from_rgb(0, 214, 143);
pub const ACCENT: Color32 = Color32::from_rgb(124, 92, 255);
pub const MUTED: Color32 = Color32::from_rgb(150, 150, 170);
pub const BAD: Color32 = Color32::from_rgb(255, 120, 120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Panel,
    Compare,
}

impl Tab {
    pub fn name(self) -> &'static str {
        match self {
            Tab::Panel => "panel",
            Tab::Compare => "compare",
        }
    }
}

pub fn apply_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = BG;
    visuals.override_text_color = Some(Color32::from_rgb(225, 225, 240));
    ctx.set_visuals(visuals);
}

fn lighten(c: Color32) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(30),
        c.g().saturating_add(30),
        c.b().saturating_add(30),
    )
}

/// The big round power button. `time` drives the pulsing glow while active or busy.
pub fn power_button(ui: &mut egui::Ui, active: bool, busy: bool, time: f64) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(230.0), Sense::click());
    let color = if busy {
        ACCENT
    } else if active {
        ON
    } else {
        OFF
    };
    let center = rect.center();
    let lit = active || busy;
    let pulse = if lit {
        ((time * 3.0).sin() * 0.5 + 0.5) as f32
    } else {
        0.0
    };
    let painter = ui.painter();

    for i in 1..=7 {
        let radius = 88.0 + i as f32 * (3.0 + pulse * 2.0);
        let alpha = ((if lit { 40.0 } else { 12.0 }) / i as f32 * 1.5) as u8;
        painter.circle_filled(
            center,
            radius,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha),
        );
    }
    let fill = if response.hovered() && !busy {
        lighten(color)
    } else {
        color
    };
    painter.circle_filled(center, 88.0, fill);
    painter.circle_stroke(center, 88.0, Stroke::new(2.0_f32, Color32::from_white_alpha(40)));

    // power symbol
    let arc: Vec<egui::Pos2> = (0..=56)
        .map(|i| {
            let a = (-50.0 + i as f32 * 5.0).to_radians();
            center + Vec2::new(a.cos(), a.sin()) * 34.0
        })
        .collect();
    let stroke = Stroke::new(8.0_f32, Color32::WHITE);
    painter.add(egui::Shape::line(arc, stroke));
    painter.line_segment([center + Vec2::new(0.0, -46.0), center + Vec2::new(0.0, -8.0)], stroke);
    painter.circle_filled(center + Vec2::new(0.0, -46.0), 4.0, Color32::WHITE);

    response.on_hover_cursor(if busy {
        CursorIcon::Wait
    } else {
        CursorIcon::PointingHand
    })
}

/// Status text under the button.
pub fn status_text(active: bool, busy: bool) -> (&'static str, Color32) {
    if busy {
        ("APLICANDO...", ACCENT)
    } else if active {
        ("MODO ATIVO", ON)
    } else {
        ("DESATIVADO", MUTED)
    }
}

pub fn log_card(ui: &mut egui::Ui, lines: &[String]) {
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(10.0)
        .inner_margin(10.0)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .max_height(150.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for line in lines {
                        ui.label(
                            RichText::new(line)
                                .monospace()
                                .size(11.5)
                                .color(Color32::from_rgb(190, 190, 210)),
                        );
                    }
                });
        });
}

/// The "Antes e depois" tab: a table when both measurements exist, a hint otherwise.
pub fn compare_card(ui: &mut egui::Ui, data: Option<(Snap, Snap)>) {
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(10.0)
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match data {
                Some((before, after)) => compare_table(ui, before, after),
                None => {
                    ui.add_space(30.0);
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Sem dados ainda").size(18.0).color(MUTED));
                        ui.label(
                            RichText::new("Ative o modo na aba Painel: o programa mede o sistema antes e depois.")
                                .color(MUTED),
                        );
                    });
                    ui.add_space(30.0);
                }
            }
        });
}

fn compare_table(ui: &mut egui::Ui, before: Snap, after: Snap) {
    egui::Grid::new("compare")
        .num_columns(4)
        .spacing([18.0, 12.0])
        .show(ui, |ui| {
            for header in ["", "Antes", "Depois", "Diferenca"] {
                ui.label(RichText::new(header).color(MUTED).strong());
            }
            ui.end_row();
            row(ui, "RAM usada", before.ram_mb, after.ram_mb, "MB", 0);
            row(ui, "RAM (%)", before.ram_pct, after.ram_pct, "%", 1);
            row(ui, "CPU", before.cpu as f64, after.cpu as f64, "%", 1);
            row(ui, "Processos", before.procs as f64, after.procs as f64, "", 0);
            row(
                ui,
                "Servicos ativos",
                before.services as f64,
                after.services as f64,
                "",
                0,
            );
        });

    ui.add_space(14.0);
    let freed = before.ram_mb - after.ram_mb;
    let (text, color) = if freed >= 0.0 {
        (format!("RAM liberada: {freed:.0} MB"), ON)
    } else {
        (format!("RAM aumentou {:.0} MB", -freed), BAD)
    };
    ui.label(RichText::new(text).size(18.0).strong().color(color));
    ui.add_space(4.0);
    ui.label(
        RichText::new("Medicoes feitas ao ativar o modo (CPU e RAM variam com o uso do PC).")
            .small()
            .color(MUTED),
    );
}

fn row(ui: &mut egui::Ui, name: &str, before: f64, after: f64, unit: &str, decimals: usize) {
    let d = delta(before, after);
    let color = if d.abs < 0.0 {
        ON
    } else if d.abs > 0.0 {
        BAD
    } else {
        MUTED
    };
    ui.label(RichText::new(name).color(MUTED));
    ui.label(format!("{before:.decimals$} {unit}"));
    ui.label(RichText::new(format!("{after:.decimals$} {unit}")).strong());
    ui.label(
        RichText::new(format!("{:+.decimals$} ({:+.0}%)", d.abs, d.pct))
            .color(color)
            .strong(),
    );
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_text_prefers_busy_over_active() {
        assert_eq!(status_text(true, true).0, "APLICANDO...");
        assert_eq!(status_text(true, false).0, "MODO ATIVO");
        assert_eq!(status_text(false, false).0, "DESATIVADO");
    }

    #[test]
    fn tab_names_are_stable_for_the_test_log() {
        assert_eq!(Tab::Panel.name(), "panel");
        assert_eq!(Tab::Compare.name(), "compare");
    }
}
