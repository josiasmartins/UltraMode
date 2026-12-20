#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{self, Color32, CursorIcon, RichText, Sense, Stroke, Vec2};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use sysinfo::{ProcessesToUpdate, System};

const SCRIPT: &str = include_str!("../UltraDesempenho.ps1");
const NO_WINDOW: u32 = 0x0800_0000;

const BG: Color32 = Color32::from_rgb(18, 18, 24);
const CARD: Color32 = Color32::from_rgb(28, 28, 38);
const OFF: Color32 = Color32::from_rgb(70, 72, 90);
const ON: Color32 = Color32::from_rgb(0, 214, 143);
const ACCENT: Color32 = Color32::from_rgb(124, 92, 255);
const MUTED: Color32 = Color32::from_rgb(150, 150, 170);
const BAD: Color32 = Color32::from_rgb(255, 120, 120);

#[derive(Clone, Copy, Default)]
struct Snap {
    ram_mb: f64,
    ram_pct: f64,
    cpu: f32,
    procs: usize,
    services: usize,
}

#[derive(Default)]
struct Shared {
    log: Vec<String>,
    busy: bool,
    active: bool,
    before: Option<Snap>,
    after: Option<Snap>,
}

#[derive(PartialEq)]
enum Tab {
    Painel,
    Comparacao,
}

struct App {
    shared: Arc<Mutex<Shared>>,
    script: PathBuf,
    tab: Tab,
    restore_on_exit: bool,
}

fn state_file() -> PathBuf {
    PathBuf::from(std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".into()))
        .join("UltraDesempenho")
        .join("estado.json")
}

fn is_admin() -> bool {
    Command::new("net")
        .arg("session")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn take_snapshot() -> Snap {
    let mut sys = System::new();
    sys.refresh_cpu_usage();
    let mut total = 0.0f32;
    let n = 4;
    for _ in 0..n {
        std::thread::sleep(Duration::from_millis(500));
        sys.refresh_cpu_usage();
        total += sys.global_cpu_usage();
    }
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let used = sys.used_memory() as f64;
    let tot = sys.total_memory().max(1) as f64;

    let services = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-Service | Where-Object Status -eq 'Running').Count",
        ])
        .creation_flags(NO_WINDOW)
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
        .unwrap_or(0);

    Snap {
        ram_mb: used / 1024.0 / 1024.0,
        ram_pct: used / tot * 100.0,
        cpu: total / n as f32,
        procs: sys.processes().len(),
        services,
    }
}

fn script_path() -> PathBuf {
    state_file().with_file_name("run.ps1")
}

fn ensure_script(script: &PathBuf) {
    if let Some(dir) = script.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(script, SCRIPT);
}

fn run_ps(script: &PathBuf, arg: &str, shared: &Arc<Mutex<Shared>>, ctx: &egui::Context) -> bool {
    ensure_script(script);
    let child = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .arg(arg)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(NO_WINDOW)
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            push(shared, ctx, format!("Erro ao iniciar PowerShell: {e}"));
            return false;
        }
    };
    let err_thread = child.stderr.take().map(|err| {
        let (sh, cx) = (shared.clone(), ctx.clone());
        std::thread::spawn(move || {
            let mut raw = Vec::new();
            let _ = std::io::Read::read_to_end(&mut { err }, &mut raw);
            let txt = String::from_utf8_lossy(&raw).to_string();
            for l in txt.lines().filter(|l| !l.trim().is_empty()).take(8) {
                push(&sh, &cx, format!("[erro] {}", l.trim()));
            }
        })
    });
    if let Some(out) = child.stdout.take() {
        let mut raw = Vec::new();
        let _ = std::io::Read::read_to_end(&mut { out }, &mut raw);
        for line in String::from_utf8_lossy(&raw).lines() {
            if !line.trim().is_empty() {
                push(shared, ctx, line.trim().to_string());
            }
        }
    }
    if let Some(t) = err_thread {
        let _ = t.join();
    }
    match child.wait() {
        Ok(s) if s.success() => true,
        Ok(s) => {
            push(shared, ctx, format!("PowerShell terminou com codigo {}", s.code().unwrap_or(-1)));
            false
        }
        Err(e) => {
            push(shared, ctx, format!("Erro ao aguardar PowerShell: {e}"));
            false
        }
    }
}

fn push(shared: &Arc<Mutex<Shared>>, ctx: &egui::Context, line: String) {
    shared.lock().unwrap().log.push(line);
    ctx.request_repaint();
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = BG;
        v.override_text_color = Some(Color32::from_rgb(225, 225, 240));
        cc.egui_ctx.set_visuals(v);

        // Fora do %TEMP%: o modo limpa a pasta temporaria e apagaria o proprio script.
        let script = script_path();
        ensure_script(&script);

        let mut sh = Shared::default();
        sh.active = state_file().exists();
        sh.log.push(if sh.active {
            "Modo ja estava ativo (estado salvo encontrado).".into()
        } else {
            "Pronto. Clique no botao para ativar.".into()
        });
        App {
            shared: Arc::new(Mutex::new(sh)),
            script,
            tab: Tab::Painel,
            restore_on_exit: true,
        }
    }

    fn toggle(&self, ctx: &egui::Context) {
        let shared = self.shared.clone();
        let script = self.script.clone();
        let ctx = ctx.clone();
        let ativar = {
            let mut s = shared.lock().unwrap();
            if s.busy {
                return;
            }
            s.busy = true;
            !s.active
        };
        std::thread::spawn(move || {
            if ativar {
                push(&shared, &ctx, "> Medindo estado atual (ANTES)...".into());
                let before = take_snapshot();
                shared.lock().unwrap().before = Some(before);
                push(&shared, &ctx, "> Ativando modo ultra desempenho...".into());
                let ok = run_ps(&script, "-Ativar", &shared, &ctx);
                if ok {
                    push(&shared, &ctx, "> Aguardando o sistema estabilizar...".into());
                    std::thread::sleep(Duration::from_secs(4));
                    push(&shared, &ctx, "> Medindo estado final (DEPOIS)...".into());
                    let after = take_snapshot();
                    let mut s = shared.lock().unwrap();
                    s.after = Some(after);
                    s.active = true;
                    s.log.push("Pronto! Veja a aba 'Antes e depois'.".into());
                } else {
                    push(&shared, &ctx, "Falha ao ativar.".into());
                }
            } else {
                push(&shared, &ctx, "> Restaurando Windows...".into());
                if run_ps(&script, "-Restaurar", &shared, &ctx) {
                    shared.lock().unwrap().active = false;
                } else {
                    push(&shared, &ctx, "Falha ao restaurar.".into());
                }
            }
            shared.lock().unwrap().busy = false;
            ctx.request_repaint();
        });
    }
}

fn lighten(c: Color32) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(30),
        c.g().saturating_add(30),
        c.b().saturating_add(30),
    )
}

fn power_button(ui: &mut egui::Ui, active: bool, busy: bool, t: f64) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(230.0), Sense::click());
    let c = if busy { ACCENT } else if active { ON } else { OFF };
    let center = rect.center();
    let pulse = if active || busy { ((t * 3.0).sin() * 0.5 + 0.5) as f32 } else { 0.0 };
    let p = ui.painter();
    for i in 1..=7 {
        let r = 88.0 + i as f32 * (3.0 + pulse * 2.0);
        let a = ((if active || busy { 40.0 } else { 12.0 }) / i as f32 * 1.5) as u8;
        p.circle_filled(center, r, Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a));
    }
    let fill = if resp.hovered() && !busy { lighten(c) } else { c };
    p.circle_filled(center, 88.0, fill);
    p.circle_stroke(center, 88.0, Stroke::new(2.0_f32, Color32::from_white_alpha(40)));

    let pts: Vec<egui::Pos2> = (0..=56)
        .map(|i| {
            let a = (-50.0 + i as f32 * 5.0).to_radians();
            center + Vec2::new(a.cos(), a.sin()) * 34.0
        })
        .collect();
    let st = Stroke::new(8.0_f32, Color32::WHITE);
    p.add(egui::Shape::line(pts, st));
    p.line_segment([center + Vec2::new(0.0, -46.0), center + Vec2::new(0.0, -8.0)], st);
    p.circle_filled(center + Vec2::new(0.0, -46.0), 4.0, Color32::WHITE);
    resp
}

fn compare_row(ui: &mut egui::Ui, name: &str, b: f64, a: f64, unit: &str, dec: usize) {
    let diff = a - b;
    let pct = if b.abs() > f64::EPSILON { diff / b * 100.0 } else { 0.0 };
    let col = if diff < 0.0 { ON } else if diff > 0.0 { BAD } else { MUTED };
    ui.label(RichText::new(name).color(MUTED));
    ui.label(format!("{:.*} {}", dec, b, unit));
    ui.label(RichText::new(format!("{:.*} {}", dec, a, unit)).strong());
    ui.label(RichText::new(format!("{:+.*} ({:+.0}%)", dec, diff, pct)).color(col).strong());
    ui.end_row();
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        let (busy, active, before, after, log) = {
            let s = self.shared.lock().unwrap();
            (s.busy, s.active, s.before, s.after, s.log.clone())
        };
        if busy || active {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        let t = ctx.input(|i| i.time);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(20.0))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("ULTRA DESEMPENHO").size(26.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new("Windows leve, so o essencial ativo").color(MUTED));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.add_space(110.0);
                        ui.selectable_value(&mut self.tab, Tab::Painel, "  Painel  ");
                        ui.selectable_value(&mut self.tab, Tab::Comparacao, "  Antes e depois  ");
                    });
                    ui.add_space(10.0);
                });

                match self.tab {
                    Tab::Painel => {
                        ui.vertical_centered(|ui| {
                            let r = power_button(ui, active, busy, t)
                                .on_hover_cursor(if busy { CursorIcon::Wait } else { CursorIcon::PointingHand });
                            if r.clicked() && !busy {
                                self.toggle(ctx);
                            }
                            ui.add_space(6.0);
                            let (txt, col) = if busy {
                                ("APLICANDO...", ACCENT)
                            } else if active {
                                ("MODO ATIVO", ON)
                            } else {
                                ("DESATIVADO", MUTED)
                            };
                            ui.label(RichText::new(txt).size(18.0).strong().color(col));
                            ui.add_space(8.0);
                        });
                        egui::Frame::new().fill(CARD).corner_radius(10.0).inner_margin(10.0).show(ui, |ui| {
                            egui::ScrollArea::vertical().stick_to_bottom(true).max_height(150.0).show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for l in &log {
                                    ui.label(RichText::new(l).monospace().size(11.5).color(Color32::from_rgb(190, 190, 210)));
                                }
                            });
                        });
                        ui.add_space(6.0);
                        ui.checkbox(&mut self.restore_on_exit, "Restaurar o Windows ao fechar o programa");
                    }
                    Tab::Comparacao => {
                        egui::Frame::new().fill(CARD).corner_radius(10.0).inner_margin(14.0).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match (before, after) {
                                (Some(b), Some(a)) => {
                                    egui::Grid::new("cmp").num_columns(4).spacing([18.0, 12.0]).show(ui, |ui| {
                                        for h in ["", "Antes", "Depois", "Diferenca"] {
                                            ui.label(RichText::new(h).color(MUTED).strong());
                                        }
                                        ui.end_row();
                                        compare_row(ui, "RAM usada", b.ram_mb, a.ram_mb, "MB", 0);
                                        compare_row(ui, "RAM (%)", b.ram_pct, a.ram_pct, "%", 1);
                                        compare_row(ui, "CPU", b.cpu as f64, a.cpu as f64, "%", 1);
                                        compare_row(ui, "Processos", b.procs as f64, a.procs as f64, "", 0);
                                        compare_row(ui, "Servicos ativos", b.services as f64, a.services as f64, "", 0);
                                    });
                                    ui.add_space(14.0);
                                    let freed = b.ram_mb - a.ram_mb;
                                    ui.label(
                                        RichText::new(if freed >= 0.0 {
                                            format!("RAM liberada: {:.0} MB", freed)
                                        } else {
                                            format!("RAM aumentou {:.0} MB", -freed)
                                        })
                                        .size(18.0)
                                        .strong()
                                        .color(if freed >= 0.0 { ON } else { BAD }),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(RichText::new("Medicoes feitas ao ativar o modo (CPU e RAM variam com o uso do PC).").small().color(MUTED));
                                }
                                _ => {
                                    ui.add_space(30.0);
                                    ui.vertical_centered(|ui| {
                                        ui.label(RichText::new("Sem dados ainda").size(18.0).color(MUTED));
                                        ui.label(RichText::new("Ative o modo na aba Painel: o programa mede o sistema antes e depois.").color(MUTED));
                                    });
                                    ui.add_space(30.0);
                                }
                            }
                        });
                    }
                }
            });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let active = self.shared.lock().unwrap().active;
        if active && self.restore_on_exit {
            ensure_script(&self.script);
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(&self.script)
                .arg("-Restaurar")
                .creation_flags(NO_WINDOW)
                .status();
        }
        let _ = std::fs::remove_file(&self.script);
    }
}

/// Icone da janela/barra de tarefas: circulo verde com simbolo de ligar.
fn make_icon() -> egui::IconData {
    let n = 64usize;
    let c = n as f32 / 2.0;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let (px, py) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let d = (px * px + py * py).sqrt();
            let circle = (c - 2.0 - d + 0.5).clamp(0.0, 1.0);
            // simbolo: anel com abertura no topo + barra vertical
            let ang = py.atan2(px).to_degrees(); // 0 = direita, -90 = topo
            let in_gap = ang > -130.0 && ang < -50.0;
            let ring = if in_gap { 0.0 } else { (4.0 - (d - 14.0).abs() + 0.5).clamp(0.0, 1.0) };
            let bar = if py < -3.0 && py > -26.0 { (3.0 - px.abs() + 0.5).clamp(0.0, 1.0) } else { 0.0 };
            let sym = ring.max(bar);
            let t = (y as f32 / n as f32).clamp(0.0, 1.0);
            let (r, g, b) = (0.0, 230.0 - 80.0 * t, 150.0 - 40.0 * t);
            let i = (y * n + x) * 4;
            rgba[i] = (r + (255.0 - r) * sym) as u8;
            rgba[i + 1] = (g + (255.0 - g) * sym) as u8;
            rgba[i + 2] = (b + (255.0 - b) * sym) as u8;
            rgba[i + 3] = (circle * 255.0) as u8;
        }
    }
    egui::IconData { rgba, width: n as u32, height: n as u32 }
}

fn main() -> eframe::Result {
    if !is_admin() {
        // Reabre a si mesmo pedindo permissao de administrador (UAC)
        if let Ok(exe) = std::env::current_exe() {
            let cmd = format!("Start-Process -FilePath '{}' -Verb RunAs", exe.display());
            let _ = Command::new("powershell")
                .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cmd])
                .creation_flags(NO_WINDOW)
                .status();
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(std::sync::Arc::new(make_icon()))
            .with_title("Modo Ultra Desempenho")
            .with_inner_size([460.0, 640.0])
            .with_resizable(false),
        ..Default::default()
    };
    eframe::run_native("Modo Ultra Desempenho", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}


