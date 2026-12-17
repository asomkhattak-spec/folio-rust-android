use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Stroke, TextEdit, TextStyle, Vec2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone)]
struct Note {
    id: String,
    #[serde(default)] title: String,
    #[serde(default)] body: String,
    #[serde(default)] tint: String,
    #[serde(default = "default_kind")] kind: String,
    #[serde(default)] pinned: bool,
    #[serde(default)] archived: bool,
    #[serde(default)] trashed_at: i64,
    #[serde(default)] created_at: i64,
    #[serde(default)] updated_at: i64,
}
fn default_kind() -> String { "text".into() }

#[derive(Serialize, Deserialize, Default)]
struct StoreFile { #[serde(default)] notes: Vec<Note> }

struct Theme { name: &'static str, accent: Color32, bg_top: Color32, bg_bot: Color32, glow_a: Color32, glow_b: Color32 }
const THEMES: &[Theme] = &[
    Theme { name: "Amber", accent: Color32::from_rgb(255,214,10), bg_top: Color32::from_rgb(21,21,34), bg_bot: Color32::from_rgb(7,7,12), glow_a: Color32::from_rgb(255,214,10), glow_b: Color32::from_rgb(191,90,242) },
    Theme { name: "Aurora", accent: Color32::from_rgb(191,90,242), bg_top: Color32::from_rgb(23,19,42), bg_bot: Color32::from_rgb(6,5,13), glow_a: Color32::from_rgb(191,90,242), glow_b: Color32::from_rgb(100,210,255) },
    Theme { name: "Ocean", accent: Color32::from_rgb(100,210,255), bg_top: Color32::from_rgb(12,27,42), bg_bot: Color32::from_rgb(3,7,13), glow_a: Color32::from_rgb(10,132,255), glow_b: Color32::from_rgb(48,209,88) },
    Theme { name: "Emerald", accent: Color32::from_rgb(48,209,88), bg_top: Color32::from_rgb(14,33,24), bg_bot: Color32::from_rgb(4,9,6), glow_a: Color32::from_rgb(48,209,88), glow_b: Color32::from_rgb(10,132,255) },
    Theme { name: "Rose", accent: Color32::from_rgb(255,107,157), bg_top: Color32::from_rgb(42,20,34), bg_bot: Color32::from_rgb(11,6,11), glow_a: Color32::from_rgb(255,55,95), glow_b: Color32::from_rgb(191,90,242) },
    Theme { name: "Sunset", accent: Color32::from_rgb(255,159,10), bg_top: Color32::from_rgb(43,23,16), bg_bot: Color32::from_rgb(9,5,6), glow_a: Color32::from_rgb(255,159,10), glow_b: Color32::from_rgb(255,55,95) },
    Theme { name: "Cyber", accent: Color32::from_rgb(0,240,255), bg_top: Color32::from_rgb(22,16,43), bg_bot: Color32::from_rgb(4,3,12), glow_a: Color32::from_rgb(255,45,149), glow_b: Color32::from_rgb(0,240,255) },
    Theme { name: "Terminal", accent: Color32::from_rgb(74,246,38), bg_top: Color32::from_rgb(12,23,16), bg_bot: Color32::from_rgb(2,5,3), glow_a: Color32::from_rgb(74,246,38), glow_b: Color32::from_rgb(34,211,238) },
    Theme { name: "Nord", accent: Color32::from_rgb(136,192,208), bg_top: Color32::from_rgb(27,36,48), bg_bot: Color32::from_rgb(8,12,17), glow_a: Color32::from_rgb(136,192,208), glow_b: Color32::from_rgb(129,161,193) },
    Theme { name: "Tokyo", accent: Color32::from_rgb(122,162,247), bg_top: Color32::from_rgb(26,27,46), bg_bot: Color32::from_rgb(7,8,18), glow_a: Color32::from_rgb(122,162,247), glow_b: Color32::from_rgb(187,154,247) },
    Theme { name: "Sakura", accent: Color32::from_rgb(255,183,197), bg_top: Color32::from_rgb(42,22,33), bg_bot: Color32::from_rgb(11,5,9), glow_a: Color32::from_rgb(255,126,182), glow_b: Color32::from_rgb(192,132,252) },
    Theme { name: "Mono", accent: Color32::from_rgb(229,229,234), bg_top: Color32::from_rgb(28,28,32), bg_bot: Color32::from_rgb(6,6,8), glow_a: Color32::from_rgb(142,142,147), glow_b: Color32::from_rgb(209,209,214) },
];
const TINTS: &[(&str, Color32)] = &[
    ("accent", Color32::from_rgb(255,214,10)), ("pink", Color32::from_rgb(255,55,95)),
    ("orange", Color32::from_rgb(255,159,10)), ("yellow", Color32::from_rgb(255,214,10)),
    ("green", Color32::from_rgb(48,209,88)), ("blue", Color32::from_rgb(10,132,255)),
    ("purple", Color32::from_rgb(191,90,242)),
];
#[derive(Clone, Copy, PartialEq)]
enum View { List, Editor, Trash, Themes }
#[derive(Clone, Copy, PartialEq)]
enum Overlay { None, More, Templates }

struct FolioApp {
    path: PathBuf,
    notes: Vec<Note>,
    view: View,
    overlay: Overlay,
    active: Option<String>,
    title: String,
    body: String,
    query: String,
    theme_idx: usize,
    grid: bool,
    status: String,
    last_saved: Option<std::time::Instant>,
}

impl FolioApp {
    fn new(cc: &eframe::CreationContext<'_>, dir: PathBuf) -> Self {
        let path = dir.join("folio_notes.json");
        let notes = load_notes(&path);
        let mut app = Self {
            path, notes, view: View::List, overlay: Overlay::None, active: None,
            title: String::new(), body: String::new(), query: String::new(),
            theme_idx: 0, grid: false, status: "Saved".into(), last_saved: None,
        };
        if app.notes.is_empty() {
            let now = now_ms();
            app.notes.push(Note {
                id: new_id(now), title: "Welcome to Folio".into(),
                body: "A fast, calm notes app rebuilt in Rust.\n\nQuick start:\n- Tap + to write a note\n- Tap ... for templates, themes, archive and trash\n- Everything saves automatically\n- Switch Note / Code / List in the footer".into(),
                tint: "accent".into(), kind: "text".into(), pinned: false, archived: false,
                trashed_at: 0, created_at: now, updated_at: now,
            });
            app.save();
        }
        app.configure(&cc.egui_ctx);
        app
    }
    fn configure(&self, ctx: &egui::Context) {
        let mut style = (*ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::TRANSPARENT;
        style.visuals.window_fill = Color32::from_rgb(22, 22, 32);
        style.visuals.window_stroke = Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 46));
        style.visuals.widgets.noninteractive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 16);
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 46));
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 18);
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 46));
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 30);
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 70));
        style.visuals.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(255, 255, 255, 42);
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(14);
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(14);
        style.visuals.widgets.active.corner_radius = CornerRadius::same(14);
        style.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(16);
        style.visuals.selection.bg_fill = self.theme().accent.gamma_multiply(0.35);
        style.text_styles.insert(TextStyle::Body, FontId::proportional(17.0));
        style.text_styles.insert(TextStyle::Button, FontId::proportional(16.0));
        style.text_styles.insert(TextStyle::Heading, FontId::proportional(30.0));
        style.spacing.item_spacing = Vec2::new(10.0, 10.0);
        style.spacing.button_padding = Vec2::new(14.0, 10.0);
        ctx.set_style(style);
    }
    fn theme(&self) -> &'static Theme { &THEMES[self.theme_idx.min(THEMES.len() - 1)] }
    fn accent(&self) -> Color32 { self.theme().accent }
    fn save(&mut self) {
        if let Some(parent) = self.path.parent() { let _ = fs::create_dir_all(parent); }
        if let Ok(json) = serde_json::to_string_pretty(&StoreFile { notes: self.notes.clone() }) {
            let tmp = self.path.with_extension("tmp");
            if fs::write(&tmp, json).is_ok() && fs::rename(&tmp, &self.path).is_err() {
                let _ = fs::write(&self.path, fs::read(&tmp).unwrap_or_default());
                let _ = fs::remove_file(&tmp);
            }
        }
        self.last_saved = Some(std::time::Instant::now());
        self.status = "Saved".into();
    }
    fn open(&mut self, id: String) {
        if let Some(n) = self.notes.iter().find(|n| n.id == id).cloned() {
            self.title = n.title; self.body = n.body; self.active = Some(id); self.view = View::Editor;
        }
    }
    fn sync_active(&mut self) {
        if let Some(id) = &self.active {
            let now = now_ms();
            if let Some(n) = self.notes.iter_mut().find(|n| n.id == *id) {
                if n.title != self.title || n.body != self.body {
                    n.title = self.title.clone(); n.body = self.body.clone(); n.updated_at = now;
                    self.save();
                }
            }
        }
    }
    fn new_note(&mut self, title: &str, body: &str, tint: &str, kind: &str) {
        let now = now_ms();
        let note = Note { id: new_id(now), title: title.into(), body: body.into(), tint: tint.into(),
            kind: kind.into(), pinned: false, archived: false, trashed_at: 0, created_at: now, updated_at: now };
        let id = note.id.clone(); self.notes.push(note); self.save(); self.open(id);
    }
    fn delete_active(&mut self) {
        if let Some(id) = &self.active {
            if let Some(n) = self.notes.iter_mut().find(|n| n.id == *id) { n.trashed_at = now_ms(); }
            self.active = None; self.view = View::List; self.save();
        }
    }
    fn visible_ids(&self) -> Vec<String> {
        let q = self.query.trim().to_lowercase();
        let mut list: Vec<&Note> = self.notes.iter().filter(|n| !n.archived && n.trashed_at == 0
            && (q.is_empty() || n.title.to_lowercase().contains(&q) || n.body.to_lowercase().contains(&q))).collect();
        list.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.updated_at.cmp(&a.updated_at)));
        list.into_iter().map(|n| n.id.clone()).collect()
    }
    fn tint(&self, name: &str) -> Color32 {
        if name == "accent" { return self.accent(); }
        TINTS.iter().find(|(k, _)| *k == name).map(|(_, c)| *c).unwrap_or(self.accent())
    }
    fn ambient_background(&self, ctx: &egui::Context, ui: &egui::Ui) {
        let rect = ui.max_rect();
        let p = ui.painter();
        let th = self.theme();
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(rect.left_top(), th.bg_top);
        mesh.colored_vertex(rect.right_top(), th.bg_top);
        mesh.colored_vertex(rect.right_bottom(), th.bg_bot);
        mesh.colored_vertex(rect.left_bottom(), th.bg_bot);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
        let t = ctx.input(|i| i.time) as f32;
        glow(p, egui::pos2(rect.left() + 90.0 + t.sin() * 20.0, rect.top() + 100.0), 300.0, th.glow_a);
        glow(p, egui::pos2(rect.right() - 60.0, rect.bottom() - 90.0 + t.cos() * 16.0), 280.0, th.glow_b);
    }
}

fn glow(p: &egui::Painter, center: egui::Pos2, radius: f32, color: Color32) {
    for i in (1..=14).rev() {
        let f = i as f32 / 14.0;
        let alpha = ((1.0 - f).powi(2) * 26.0) as u8;
        p.circle_filled(center, radius * f, Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha));
    }
}

impl eframe::App for FolioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(ts) = self.last_saved {
            if ts.elapsed().as_millis() > 450 && self.status != "Saved" { self.status = "Saved".into(); }
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui| {
            self.ambient_background(ctx, ui);
            match self.view {
                View::List => self.list_ui(ui),
                View::Editor => self.editor_ui(ui),
                View::Trash => self.trash_ui(ui),
                View::Themes => self.themes_ui(ui),
            }
            self.overlay_ui(ctx);
        });
    }
}

impl FolioApp {
    fn list_ui(&mut self, ui: &mut egui::Ui) {
        let pad = 18.0;
        ui.add_space(pad);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.label(RichText::new("Folio").size(34.0).strong().color(Color32::from_rgb(248, 248, 252)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(pad - 6.0);
                if ui.add(egui::Button::new(RichText::new("+").size(24.0).strong().color(Color32::from_rgb(23, 23, 30)))
                    .fill(self.accent()).corner_radius(CornerRadius::same(24)).min_size(Vec2::splat(48.0))).clicked() {
                    self.new_note("", "", "accent", "text");
                }
                if ui.add(egui::Button::new(RichText::new("...").size(18.0).strong()).corner_radius(CornerRadius::same(24)).min_size(Vec2::splat(44.0))).clicked() {
                    self.overlay = Overlay::More;
                }
            });
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            let w = ui.available_width() - pad;
            let resp = ui.add(TextEdit::singleline(&mut self.query).hint_text("Search notes")
                .font(FontId::proportional(16.0)).desired_width(w).margin(Margin::symmetric(14, 10))
                .background_color(Color32::from_rgba_unmultiplied(255, 255, 255, 16)));
            let _ = resp;
        });
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(pad + 2.0);
            let count = self.visible_ids().len();
            ui.label(RichText::new(format!("{} NOTE{}", count, if count == 1 { "" } else { "S" })).size(11.0).strong().color(Color32::from_rgb(140, 140, 160)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(pad);
                ui.label(RichText::new(format!("LIST · {}", if self.theme_idx < THEMES.len() { THEMES[self.theme_idx].name.to_uppercase() } else { String::new() })).size(10.0).color(Color32::from_rgb(120, 120, 140)));
            });
        });
        ui.add_space(6.0);
        let ids = self.visible_ids();
        if ids.is_empty() {
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("No notes yet").size(26.0).strong());
                ui.add_space(6.0);
                ui.label(RichText::new("Tap + to write your first note.").size(15.0).color(Color32::from_rgb(143, 143, 163)));
            });
            return;
        }
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            for id in ids {
                let Some(note) = self.notes.iter().find(|n| n.id == id).cloned() else { continue; };
                let accent = self.accent();
                let tint = self.tint(&note.tint);
                ui.horizontal(|ui| { ui.add_space(pad); });
                let avail = ui.available_width() - pad * 2.0;
                let frame = egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 18))
                    .stroke(Stroke::new(1.2_f32, if note.pinned { tint.gamma_multiply(0.65) } else { Color32::from_rgba_unmultiplied(255, 255, 255, 46) }))
                    .corner_radius(CornerRadius::same(22))
                    .inner_margin(Margin::symmetric(18, 15));
                let resp = ui.allocate_ui_with_layout(Vec2::new(avail, 0.0), Layout::top_down(Align::LEFT), |ui| {
                    frame.show(ui, |ui| {
                        ui.set_width(avail - 40.0);
                        ui.horizontal(|ui| {
                            ui.painter().circle_filled(ui.cursor().min + Vec2::new(4.0, 10.0), 4.0, tint);
                            ui.add_space(14.0);
                            let title = if note.title.trim().is_empty() { "Untitled" } else { note.title.trim() };
                            ui.label(RichText::new(title).size(17.0).strong().color(Color32::from_rgb(240, 240, 248)));
                            if note.pinned {
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new("PINNED").size(10.0).strong().color(tint));
                                });
                            }
                        });
                        let preview: String = note.body.split_whitespace().take(24).collect::<Vec<_>>().join(" ");
                        if !preview.is_empty() {
                            ui.add_space(5.0);
                            ui.label(RichText::new(preview).size(14.0).color(Color32::from_rgb(158, 158, 178)));
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{}  |  {}", note.kind.to_uppercase(), "saved")).size(11.0).color(Color32::from_rgb(120, 120, 140)));
                        });
                    });
                }).response;
                if ui.interact(resp.rect, ui.id().with(&id), egui::Sense::click()).clicked() { self.open(id); }
                ui.add_space(10.0);
            }
            ui.add_space(24.0);
        });
    }
    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        let pad = 18.0;
        let accent = self.accent();
        let Some(id) = self.active.clone() else { self.view = View::List; return; };
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.add_space(pad - 4.0);
            if ui.add(egui::Button::new(RichText::new("<").size(22.0).strong()).corner_radius(CornerRadius::same(22)).min_size(Vec2::splat(44.0))).clicked() {
                self.sync_active(); self.active = None; self.view = View::List; return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(pad - 6.0);
                if ui.add(egui::Button::new(RichText::new("Trash").size(12.0)).corner_radius(CornerRadius::same(18)).min_size(Vec2::new(60.0, 38.0))).clicked() {
                    self.delete_active(); return;
                }
                if ui.add(egui::Button::new(RichText::new(if self.notes.iter().any(|n| n.id == id && n.pinned) { "Pinned" } else { "Pin" }).size(12.0)).corner_radius(CornerRadius::same(18)).min_size(Vec2::new(60.0, 38.0))).clicked() {
                    if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.pinned = !n.pinned; }
                    self.save();
                }
                ui.label(RichText::new(&self.status).size(12.0).color(Color32::from_rgb(150, 150, 170)));
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            let current_kind = self.notes.iter().find(|n| n.id == id).map(|n| n.kind.clone()).unwrap_or("text".into());
            let kind_label = match current_kind.as_str() { "code" => "</> Code", "checklist" => "[x] List", _ => "Aa Note" };
            if ui.add(egui::Button::new(RichText::new(kind_label).size(12.0).strong().color(accent)).corner_radius(CornerRadius::same(14))
                .fill(Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 28))).clicked() {
                let next = match current_kind.as_str() { "text" => "code", "code" => "checklist", _ => "text" };
                if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.kind = next.into(); n.updated_at = now_ms(); }
                self.save();
            }
            for (key, _) in TINTS.iter() {
                let chosen = self.notes.iter().find(|n| n.id == id).map(|n| n.tint == *key).unwrap_or(false);
                let color = self.tint(key);
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(24.0, 28.0), egui::Sense::click());
                ui.painter().circle_filled(rect.center(), if chosen { 9.0 } else { 6.0 }, color);
                if chosen { ui.painter().circle_stroke(rect.center(), 11.0, Stroke::new(1.6_f32, color)); }
                if resp.clicked() {
                    if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.tint = (*key).into(); n.updated_at = now_ms(); }
                    self.save();
                }
            }
        });
        ui.add_space(10.0);
        let kind = self.notes.iter().find(|n| n.id == id).map(|n| n.kind.clone()).unwrap_or("text".into());
        let frame = egui::Frame::NONE.fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
            .stroke(Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 50)))
            .corner_radius(CornerRadius::same(24)).inner_margin(Margin::same(20));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width() - 0.0);
            let title_edit = TextEdit::singleline(&mut self.title).hint_text("Title").font(FontId::proportional(30.0))
                .frame(false).desired_width(f32::INFINITY).text_color(Color32::from_rgb(248, 248, 252));
            if ui.add(title_edit).changed() { self.sync_active(); }
            ui.add_space(8.0);
            let font = if kind == "code" { FontId::monospace(15.0) } else { FontId::proportional(17.0) };
            egui::ScrollArea::vertical().id_salt("editor").max_height(ui.available_height() - 70.0).show(ui, |ui| {
                let body_edit = TextEdit::multiline(&mut self.body).hint_text("Start writing...").font(font)
                    .frame(false).desired_width(f32::INFINITY).desired_rows(14).text_color(Color32::from_rgb(216, 216, 232));
                if ui.add(body_edit).changed() { self.sync_active(); }
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            ui.label(RichText::new(format!("{} words · {} chars", self.body.split_whitespace().count(), self.body.chars().count())).size(12.0).color(Color32::from_rgb(130, 130, 150)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(pad);
                ui.label(RichText::new("Auto-saved").size(12.0).color(Color32::from_rgb(130, 130, 150)));
            });
        });
    }
    fn trash_ui(&mut self, ui: &mut egui::Ui) {
        let pad = 18.0;
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(pad - 4.0);
            if ui.button("<  Back").clicked() { self.view = View::List; }
            ui.label(RichText::new("Recycle Bin").size(24.0).strong());
        });
        ui.add_space(12.0);
        let trashed: Vec<Note> = self.notes.iter().filter(|n| n.trashed_at > 0).cloned().collect();
        egui::ScrollArea::vertical().show(ui, |ui| {
            if trashed.is_empty() { ui.add_space(40.0); ui.vertical_centered(|ui| { ui.label("Recycle Bin is empty"); }); }
            for note in trashed {
                let title = if note.title.trim().is_empty() { "Untitled".to_string() } else { note.title.clone() };
                egui::Frame::NONE.fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
                    .stroke(Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 46)))
                    .corner_radius(CornerRadius::same(20)).inner_margin(Margin::same(16)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(title).size(16.0).strong());
                        ui.horizontal(|ui| {
                            if ui.button("Restore").clicked() {
                                if let Some(n) = self.notes.iter_mut().find(|n| n.id == note.id) { n.trashed_at = 0; }
                                self.save();
                            }
                            if ui.button("Delete forever").clicked() {
                                self.notes.retain(|n| n.id != note.id);
                                self.save();
                            }
                        });
                    });
                ui.add_space(10.0);
            }
        });
    }
    fn themes_ui(&mut self, ui: &mut egui::Ui) {
        let pad = 18.0;
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(pad - 4.0);
            if ui.button("<  Back").clicked() { self.view = View::List; }
            ui.label(RichText::new("Themes").size(24.0).strong());
        });
        ui.add_space(12.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (i, th) in THEMES.iter().enumerate() {
                let selected = i == self.theme_idx;
                let resp = egui::Frame::NONE
                    .fill(Color32::from_rgb(th.bg_top.r(), th.bg_top.g(), th.bg_top.b()))
                    .stroke(Stroke::new(if selected { 2.0_f32 } else { 1.2_f32 }, if selected { th.accent } else { Color32::from_rgba_unmultiplied(255, 255, 255, 46) }))
                    .corner_radius(CornerRadius::same(20)).inner_margin(Margin::same(16)).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.painter().circle_filled(ui.cursor().min + Vec2::new(8.0, 10.0), 8.0, th.accent);
                            ui.add_space(22.0);
                            ui.label(RichText::new(th.name).size(16.0).strong().color(Color32::from_rgb(246, 246, 251)));
                            if selected { ui.with_layout(Layout::right_to_left(Align::Center), |ui| { ui.label(RichText::new("✓").color(th.accent).strong()); }); }
                        });
                    }).response;
                if ui.interact(resp.rect, ui.id().with(("theme", i)), egui::Sense::click()).clicked() {
                    self.theme_idx = i;
                    self.configure(ui.ctx());
                }
                ui.add_space(10.0);
            }
        });
    }
    fn overlay_ui(&mut self, ctx: &egui::Context) {
        if self.overlay == Overlay::None { return; }
        let accent = self.accent();
        let mut close = false;
        egui::Window::new("")
            .title_bar(false).resizable(false).collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::popup(&ctx.style()).fill(Color32::from_rgb(23, 23, 34)).stroke(Stroke::new(1.4_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 66))).corner_radius(CornerRadius::same(24)).inner_margin(Margin::same(20)))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 70.0).clamp(260.0, 420.0));
                if self.overlay == Overlay::More {
                    ui.label(RichText::new("Notes").size(22.0).strong());
                    ui.label(RichText::new("Everything in one place").size(12.0).color(Color32::from_rgb(150, 150, 170)));
                    ui.add_space(10.0);
                    ui.label(RichText::new("CREATE").size(10.0).strong().color(accent));
                    if menu_row(ui, "Templates", "Meeting notes, checklist, bug report…") { self.overlay = Overlay::Templates; }
                    if menu_row(ui, "Themes", "Glass color palettes") { self.overlay = Overlay::None; self.view = View::Themes; }
                    ui.add_space(6.0);
                    ui.label(RichText::new("ORGANIZE").size(10.0).strong().color(accent));
                    if menu_row(ui, "Recycle Bin", &format!("{} deleted notes", self.notes.iter().filter(|n| n.trashed_at > 0).count())) { self.overlay = Overlay::None; self.view = View::Trash; }
                    ui.add_space(6.0);
                    ui.label(RichText::new("EXTRAS").size(10.0).strong().color(accent));
                    if menu_row(ui, "Close", "") { close = true; }
                } else {
                    ui.label(RichText::new("New note").size(22.0).strong());
                    ui.label(RichText::new("Start from a template").size(12.0).color(Color32::from_rgb(150, 150, 170)));
                    ui.add_space(10.0);
                    if menu_row(ui, "Blank note", "Start empty") { self.new_note("", "", "accent", "text"); close = true; }
                    if menu_row(ui, "Checklist", "Track tasks with - [ ] items") { self.new_note("Checklist", "- [ ] First task\n- [ ] Second task\n- [ ] Third task\n", "green", "checklist"); close = true; }
                    if menu_row(ui, "Code snippet", "Monospace code note") { self.new_note("Code snippet", "// Write code here\n\nfn main() {\n    println!(\"Hello, Folio\");\n}\n", "blue", "code"); }
                    if menu_row(ui, "Bug report", "Repro, expected, actual") { self.new_note("Bug report", "## Summary\n\n## Steps\n1. \n\n## Expected\n\n## Actual\n", "pink", "text"); }
                    if menu_row(ui, "Meeting notes", "Agenda, decisions, actions") { self.new_note("Meeting notes", "## Attendees\n- \n\n## Agenda\n- \n\n## Action items\n- [ ] \n", "purple", "text"); }
                    if menu_row(ui, "Daily log", "Done, in progress, tomorrow") { self.new_note("Daily log", "## Done\n- \n\n## In progress\n- \n\n## Tomorrow\n- [ ] \n", "green", "text"); }
                }
            });
        if close { self.overlay = Overlay::None; }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.overlay = Overlay::None; }
    }
}

fn menu_row(ui: &mut egui::Ui, title: &str, subtitle: &str) -> bool {
    let resp = egui::Frame::NONE.fill(Color32::from_rgba_unmultiplied(255, 255, 255, 18))
        .stroke(Stroke::new(1.2_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 48)))
        .corner_radius(CornerRadius::same(16)).inner_margin(Margin::symmetric(14, 11))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(15.0).strong());
            if !subtitle.is_empty() { ui.label(RichText::new(subtitle).size(11.5).color(Color32::from_rgb(150, 150, 170))); }
        }).response;
    let clicked = ui.interact(resp.rect, ui.id().with(title), egui::Sense::click()).clicked();
    ui.add_space(6.0);
    clicked
}

fn load_notes(path: &Path) -> Vec<Note> {
    if let Ok(text) = fs::read_to_string(path) {
        if let Ok(file) = serde_json::from_str::<StoreFile>(&text) { return file.notes; }
    }
    Vec::new()
}
fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}
fn new_id(now: i64) -> String { format!("n-{}-{}", now, (now * 7919) % 100000) }

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    let dir = app.internal_data_path().map(|p| p.to_path_buf()).unwrap_or_else(std::env::temp_dir);
    let options = eframe::NativeOptions {
        android_app: Some(app),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let _ = eframe::run_native("Folio Rust", options, Box::new(move |cc| {
        Ok(Box::new(FolioApp::new(cc, dir)))
    }));
}
