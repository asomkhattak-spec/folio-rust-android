use eframe::egui::{self, Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Stroke, TextEdit, Vec2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::{SystemTime, UNIX_EPOCH};

const BG: Color32 = Color32::from_rgb(240, 243, 248);
const CARD: Color32 = Color32::from_rgb(255, 255, 255);
const TEXT: Color32 = Color32::from_rgb(32, 33, 36);
const MUTED: Color32 = Color32::from_rgb(95, 99, 104);
const BLUE: Color32 = Color32::from_rgb(26, 115, 232);
const YELLOW: Color32 = Color32::from_rgb(251, 188, 4);
const BORDER: Color32 = Color32::from_rgb(218, 220, 224);

#[derive(Serialize, Deserialize, Clone)]
struct InkStroke {
    #[serde(default)] color: [u8; 3],
    #[serde(default = "def_stroke_w")] width: f32,
    #[serde(default)] points: Vec<[f32; 2]>,
}
fn def_stroke_w() -> f32 { 3.0 }

#[derive(Serialize, Deserialize, Clone)]
struct Note {
    id: String,
    #[serde(default)] title: String,
    #[serde(default)] body: String,
    #[serde(default = "def_tint")] tint: String,
    #[serde(default = "def_kind")] kind: String,
    #[serde(default)] pinned: bool,
    #[serde(default)] archived: bool,
    #[serde(default)] trashed_at: i64,
    #[serde(default)] created_at: i64,
    #[serde(default)] updated_at: i64,
    #[serde(default)] strokes: Vec<InkStroke>,
}
fn def_kind() -> String { "text".into() }
fn def_tint() -> String { "white".into() }
#[derive(Serialize, Deserialize, Default)]
struct StoreFile { #[serde(default)] notes: Vec<Note> }
#[derive(Serialize, Deserialize, Clone)]
struct Settings {
    #[serde(default = "def_provider")] provider: String,
    #[serde(default)] api_key: String,
    #[serde(default = "def_base")] base_url: String,
    #[serde(default = "def_model")] model: String,
    #[serde(default = "def_name")] account_name: String,
}
fn def_provider() -> String { "OpenAI".into() }
fn def_base() -> String { "https://api.openai.com/v1".into() }
fn def_model() -> String { "gpt-4o-mini".into() }
fn def_name() -> String { "Local account".into() }
impl Default for Settings {
    fn default() -> Self { Self { provider: def_provider(), api_key: String::new(), base_url: def_base(), model: def_model(), account_name: def_name() } }
}
const COLORS: &[(&str, &str, Color32)] = &[
    ("white", "White", Color32::from_rgb(255, 255, 255)),
    ("yellow", "Yellow", Color32::from_rgb(255, 248, 185)),
    ("pink", "Pink", Color32::from_rgb(250, 210, 207)),
    ("green", "Green", Color32::from_rgb(206, 234, 214)),
    ("blue", "Blue", Color32::from_rgb(201, 228, 255)),
    ("purple", "Purple", Color32::from_rgb(215, 196, 240)),
    ("orange", "Orange", Color32::from_rgb(253, 217, 181)),
];
#[derive(Clone, Copy, PartialEq)]
enum View { List, Editor, Trash, Archive, Account, Agent, Search, More }
#[derive(Clone, Copy, PartialEq)]
enum Sheet { None, Create }
#[derive(Clone)]
struct SearchHit { title: String, url: String, snippet: String }
enum NetMsg { Agent(String), Search(Vec<SearchHit>), Error(String) }

struct FolioApp {
    dir: PathBuf,
    notes: Vec<Note>,
    settings: Settings,
    view: View,
    sheet: Sheet,
    active: Option<String>,
    title: String,
    body: String,
    query: String,
    status: String,
    agent_input: String,
    agent_log: Vec<(bool, String)>,
    agent_note_ctx: bool,
    search_query: String,
    search_hits: Vec<SearchHit>,
    pending: Option<Receiver<NetMsg>>,
    busy: String,
    sort_by: u8,
    grid: bool,
    brush: [u8; 3],
    brush_w: f32,
    drawing_undo: Vec<Vec<InkStroke>>,
    checklist_new: String,
    current_stroke: Option<InkStroke>,
}

impl FolioApp {
    fn new(cc: &eframe::CreationContext<'_>, dir: PathBuf) -> Self {
        let notes = load_notes(&dir.join("folio_notes.json"));
        let settings = load_settings(&dir.join("folio_settings.json"));
        let mut app = Self {
            dir, notes, settings, view: View::List, sheet: Sheet::None, active: None,
            title: String::new(), body: String::new(), query: String::new(), status: "Saved".into(),
            agent_input: String::new(), agent_log: Vec::new(), agent_note_ctx: true,
            search_query: String::new(), search_hits: Vec::new(), pending: None, busy: String::new(),
            sort_by: 0, grid: true, brush: [32, 33, 36], brush_w: 3.0, drawing_undo: Vec::new(), checklist_new: String::new(), current_stroke: None,
        };
        if app.notes.is_empty() {
            let now = now_ms();
            app.notes.push(Note { id: new_id(now), title: "Welcome to Folio".into(),
                body: "Local notes on your device. No sign-in needed.\n\n- Tap Take a note to write\n- Switch Text, List or Code in the editor\n- Use AI Agent to ask questions\n- Use Web Search and save results as notes".into(),
                tint: "yellow".into(), kind: "text".into(), pinned: true, archived: false, trashed_at: 0, created_at: now, updated_at: now, strokes: Vec::new() });
            app.save();
        }
        app.style(&cc.egui_ctx);
        app
    }
    fn style(&self, ctx: &egui::Context) {
        let mut s = (*ctx.style()).clone();
        s.visuals = egui::Visuals::light();
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = CARD;
        s.visuals.override_text_color = Some(TEXT);
        s.visuals.widgets.noninteractive.bg_fill = CARD;
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        s.visuals.widgets.inactive.bg_fill = CARD;
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        s.visuals.widgets.hovered.bg_fill = Color32::from_rgb(248, 249, 250);
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(180, 184, 190));
        s.visuals.widgets.active.bg_fill = Color32::from_rgb(232, 240, 254);
        s.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(26, 115, 232, 70);
        for w in [&mut s.visuals.widgets.inactive, &mut s.visuals.widgets.hovered, &mut s.visuals.widgets.active, &mut s.visuals.widgets.noninteractive] {
            w.corner_radius = CornerRadius::same(12);
        }
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(17.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(16.0));
        s.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(28.0));
        s.spacing.item_spacing = Vec2::new(10.0, 10.0);
        s.spacing.button_padding = Vec2::new(14.0, 9.0);
        ctx.set_style(s);
    }
    fn save(&mut self) {
        let _ = fs::create_dir_all(&self.dir);
        if let Ok(text) = serde_json::to_string_pretty(&StoreFile { notes: self.notes.clone() }) {
            let tmp = self.dir.join("folio_notes.tmp");
            if fs::write(&tmp, text).is_ok() {
                let _ = fs::rename(&tmp, self.dir.join("folio_notes.json"));
            }
        }
        self.status = "Saved".into();
    }
    fn save_settings(&self) {
        if let Ok(text) = serde_json::to_string_pretty(&self.settings) {
            let _ = fs::write(self.dir.join("folio_settings.json"), text);
        }
    }
    fn open(&mut self, id: String) {
        if let Some(n) = self.notes.iter().find(|n| n.id == id).cloned() {
            self.title = n.title; self.body = n.body; self.active = Some(id); self.view = View::Editor;
        }
    }
    fn sync(&mut self) {
        if let Some(id) = &self.active {
            if let Some(n) = self.notes.iter_mut().find(|n| n.id == *id) {
                if n.title != self.title || n.body != self.body {
                    n.title = self.title.clone(); n.body = self.body.clone(); n.updated_at = now_ms();
                    self.save();
                }
            }
        }
    }
    fn new_note(&mut self, title: &str, body: &str, tint: &str, kind: &str) {
        let now = now_ms();
        let note = Note { id: new_id(now), title: title.into(), body: body.into(), tint: tint.into(), kind: kind.into(),
            pinned: false, archived: false, trashed_at: 0, created_at: now, updated_at: now, strokes: Vec::new() };
        let id = note.id.clone(); self.notes.push(note); self.save(); self.open(id);
    }
    fn tint_color(&self, name: &str) -> Color32 {
        COLORS.iter().find(|(k, _, _)| *k == name).map(|(_, _, c)| *c).unwrap_or(CARD)
    }
    fn visible(&self) -> Vec<Note> {
        let q = self.query.trim().to_lowercase();
        let mut v: Vec<Note> = self.notes.iter().filter(|n| !n.archived && n.trashed_at == 0
            && (q.is_empty() || n.title.to_lowercase().contains(&q) || n.body.to_lowercase().contains(&q))).cloned().collect();
        v.sort_by(|a, b| {
            b.pinned.cmp(&a.pinned).then_with(|| match self.sort_by {
                1 => b.created_at.cmp(&a.created_at),
                2 => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
                _ => b.updated_at.cmp(&a.updated_at),
            })
        });
        v
    }
    fn start_net<F: FnOnce() -> NetMsg + Send + 'static>(&mut self, label: &str, f: F) {
        let (tx, rx) = channel();
        self.pending = Some(rx);
        self.busy = label.into();
        std::thread::spawn(move || { let _ = tx.send(f()); });
    }
    fn poll_net(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(msg) => {
                    self.pending = None; self.busy.clear();
                    match msg {
                        NetMsg::Agent(text) => self.agent_log.push((false, text)),
                        NetMsg::Search(hits) => self.search_hits = hits,
                        NetMsg::Error(e) => {
                            if self.view == View::Agent { self.agent_log.push((false, format!("Error: {}", e))); }
                            else { self.status = format!("Error: {}", e); }
                        }
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
                Err(_) => { self.pending = None; self.busy.clear(); }
            }
        }
    }
    fn send_agent(&mut self) {
        self.send_agent_text(self.agent_input.trim().to_string());
    }
    fn send_agent_text(&mut self, prompt: String) {
        if prompt.trim().is_empty() || self.pending.is_some() { return; }
        let settings = self.settings.clone();
        if settings.api_key.trim().is_empty() {
            self.agent_log.push((false, "Add an API key in Account / AI settings first.".into()));
            return;
        }
        let mut system = String::from("You are Folio Agent, a concise, practical assistant inside a local notes app. Answer helpfully in plain text or Markdown.");
        if self.agent_note_ctx {
            if let Some(id) = &self.active {
                if let Some(n) = self.notes.iter().find(|n| n.id == *id) {
                    system.push_str(&format!("\n\nCurrent note title: {}\nNote content:\n{}", n.title, n.body));
                }
            }
        }
        self.agent_log.push((true, prompt.clone()));
        self.agent_input.clear();
        let history = self.agent_log.clone();
        self.start_net("Thinking…", move || {
            match agent_request(&settings, &system, &history) {
                Ok(t) => NetMsg::Agent(t),
                Err(e) => NetMsg::Error(e),
            }
        });
    }
    fn run_search(&mut self) {
        let q = self.search_query.trim().to_string();
        if q.is_empty() || self.pending.is_some() { return; }
        self.start_net("Searching the web…", move || match web_search(&q) {
            Ok(hits) => NetMsg::Search(hits),
            Err(e) => NetMsg::Error(e),
        });
    }
    fn top_bar(&mut self, ui: &mut egui::Ui, title: &str, back: bool) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            if back {
                if icon_button(ui, "back", false).clicked() { self.view = View::List; }
            } else {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(42.0), egui::Sense::hover());
                paint_icon(ui.painter(), rect, "menu", MUTED);
            }
            ui.add_space(4.0);
            ui.label(RichText::new(title).size(22.0).strong().color(TEXT));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(8.0);
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::click());
                ui.painter().circle_filled(rect.center(), 19.0, Color32::from_rgb(211, 227, 253));
                paint_icon(ui.painter(), rect, "person", Color32::from_rgb(24, 90, 188));
                if resp.clicked() { self.view = View::Account; }
            });
        });
        ui.add_space(4.0);
    }
}

fn agent_request(s: &Settings, system: &str, history: &[(bool, String)]) -> Result<String, String> {
    let base = s.base_url.trim_end_matches('/');
    if s.provider == "Anthropic" {
        let msgs: Vec<serde_json::Value> = history.iter().map(|(u, t)| serde_json::json!({"role": if *u { "user" } else { "assistant" }, "content": t})).collect();
        let body = serde_json::json!({"model": s.model, "max_tokens": 900, "system": system, "messages": msgs});
        let resp = ureq::post(&format!("{}/messages", base))
            .set("x-api-key", s.api_key.trim()).set("anthropic-version", "2023-06-01").set("Content-Type", "application/json").send_json(body);
        return match resp {
            Ok(r) => {
                let v: serde_json::Value = r.into_json().map_err(|e| e.to_string())?;
                let mut out = String::new();
                if let Some(arr) = v.pointer("/content").and_then(|x| x.as_array()) {
                    for b in arr { if b.get("type").and_then(|x| x.as_str()) == Some("text") { if let Some(t) = b.get("text").and_then(|x| x.as_str()) { out.push_str(t); } } }
                }
                if out.trim().is_empty() { Err(format!("Anthropic returned an empty response: {}", v)) } else { Ok(out) }
            }
            Err(ureq::Error::Status(code, r)) => { let b = r.into_string().unwrap_or_default(); Err(format!("HTTP {}: {}", code, b.chars().take(180).collect::<String>())) }
            Err(e) => Err(e.to_string()),
        };
    }
    if s.provider == "Gemini" {
        let mut contents = Vec::new();
        for (u, t) in history { contents.push(serde_json::json!({"role": if *u { "user" } else { "model" }, "parts": [{"text": t}]})); }
        let body = serde_json::json!({
            "systemInstruction": {"parts": [{"text": system}]},
            "contents": contents,
            "generationConfig": {"temperature": 0.4, "maxOutputTokens": 900}
        });
        let url = format!("{}/models/{}:generateContent?key={}", base, s.model, s.api_key.trim());
        let resp = ureq::post(&url).set("Content-Type", "application/json").send_json(body);
        return match resp {
            Ok(r) => {
                let v: serde_json::Value = r.into_json().map_err(|e| e.to_string())?;
                let mut out = String::new();
                if let Some(parts) = v.pointer("/candidates/0/content/parts").and_then(|x| x.as_array()) {
                    for p in parts { if let Some(t) = p.get("text").and_then(|x| x.as_str()) { out.push_str(t); } }
                }
                if out.trim().is_empty() { Err(format!("Gemini returned an empty response: {}", v)) } else { Ok(out) }
            }
            Err(ureq::Error::Status(code, r)) => { let b = r.into_string().unwrap_or_default(); Err(format!("HTTP {}: {}", code, b.chars().take(180).collect::<String>())) }
            Err(e) => Err(e.to_string()),
        };
    }
    let url = if base.ends_with("/chat/completions") { base.to_string() } else { format!("{}/chat/completions", base) };
    let mut messages = vec![serde_json::json!({"role": "system", "content": system})];
    for (is_user, text) in history {
        messages.push(serde_json::json!({"role": if *is_user { "user" } else { "assistant" }, "content": text}));
    }
    let body = serde_json::json!({
        "model": s.model,
        "messages": messages,
        "temperature": 0.4, "max_tokens": 900
    });
    let resp = ureq::post(&url).set("Authorization", &format!("Bearer {}", s.api_key.trim()))
        .set("Content-Type", "application/json").send_json(body);
    match resp {
        Ok(r) => {
            let v: serde_json::Value = r.into_json().map_err(|e| e.to_string())?;
            let text = v.pointer("/choices/0/message/content").and_then(|x| x.as_str()).unwrap_or("");
            if text.trim().is_empty() { Err(format!("Provider returned an empty response: {}", v)) } else { Ok(text.to_string()) }
        }
        Err(ureq::Error::Status(code, r)) => {
            let body = r.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<serde_json::Value>(&body).ok()
                .and_then(|v| v.pointer("/error/message").and_then(|x| x.as_str()).map(|s| s.to_string()))
                .unwrap_or_else(|| body.chars().take(180).collect());
            Err(format!("HTTP {}: {}", code, msg))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn web_search(q: &str) -> Result<Vec<SearchHit>, String> {
    let encoded: String = q.bytes().map(|b| match b { b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(), b' ' => "+".into(), _ => format!("%{:02X}", b) }).collect();
    let url = format!("https://lite.duckduckgo.com/lite/?q={}", encoded);
    let body = ureq::get(&url).set("User-Agent", "Mozilla/5.0 (Linux; Android 14) FolioRust/0.2")
        .call().map_err(|e| e.to_string())?.into_string().map_err(|e| e.to_string())?;
    let mut hits = Vec::new();
    let mut rest = body.as_str();
    while let Some(pos) = rest.find("result-link") {
        let after = &rest[pos..];
        let Some(tag_start) = after.find("<a") else { break; };
        let Some(tag_end_rel) = after[tag_start..].find('>') else { break; };
        let tag = &after[tag_start..tag_start + tag_end_rel];
        let href = attr(tag, "href").unwrap_or_default();
        let title_start = tag_start + tag_end_rel + 1;
        let Some(close) = after[title_start..].find("</a>") else { break; };
        let title = strip_tags(&after[title_start..title_start + close]);
        let tail = &after[title_start + close..];
        let snippet = tail.find("result-snippet").map(|p| {
            let s = &tail[p..];
            let start = s.find('>').map(|i| i + 1).unwrap_or(0);
            let end = s[start..].find("</td>").map(|i| start + i).unwrap_or_else(|| s.len().min(start + 220));
            strip_tags(&s[start..end])
        }).unwrap_or_default();
        let link = decode_duck(&href);
        if !title.is_empty() && !link.is_empty() {
            hits.push(SearchHit { title, url: link, snippet });
            if hits.len() >= 8 { break; }
        }
        rest = &after[title_start + close + 4..];
    }
    if hits.is_empty() { return Err("No results found".into()); }
    Ok(hits)
}
fn attr(tag: &str, name: &str) -> Option<String> {
    let pat = format!("{}=", name);
    let p = tag.find(&pat)?;
    let rest = &tag[p + pat.len()..];
    let quote = rest.chars().next()?;
    let rest = &rest[quote.len_utf8()..];
    let end = rest.find(quote)?;
    Some(rest[..end].to_string())
}
fn strip_tags(s: &str) -> String {
    let mut out = String::new(); let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' { in_tag = true; }
        else if ch == '>' { in_tag = false; }
        else if !in_tag { out.push(ch); }
    }
    out.replace("&amp;", "&").replace("&quot;", "\"").replace("&#x27;", "'").replace("&lt;", "<").replace("&gt;", ">").split_whitespace().collect::<Vec<_>>().join(" ")
}
fn decode_duck(url: &str) -> String {
    let u = url.replace("&amp;", "&");
    if let Some(p) = u.find("uddg=") {
        let tail = &u[p + 5..];
        let enc = tail.split('&').next().unwrap_or("");
        let mut out = Vec::new(); let bytes = enc.as_bytes(); let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let Ok(v) = u8::from_str_radix(&enc[i + 1..i + 3], 16) { out.push(v); i += 3; continue; }
            }
            out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] }); i += 1;
        }
        String::from_utf8_lossy(&out).to_string()
    } else if u.starts_with("//") { format!("https:{}", u) } else { u }
}

impl eframe::App for FolioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_net(ctx);
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BG)).show(ctx, |ui| {
            match self.view {
                View::List => self.list_ui(ui),
                View::Editor => self.editor_ui(ui),
                View::Trash => self.trash_ui(ui),
                View::Archive => self.archive_ui(ui),
                View::Account => self.account_ui(ui),
                View::Agent => self.agent_ui(ui),
                View::Search => self.search_ui(ui),
                View::More => self.more_ui(ui),
            }
            self.sheet_ui(ctx);
        });
    }
}

impl FolioApp {
    fn list_ui(&mut self, ui: &mut egui::Ui) {
        let pad = 16.0;
        ui.add_space(pad);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            let (mrect, _) = ui.allocate_exact_size(Vec2::splat(36.0), egui::Sense::hover());
            paint_icon(ui.painter(), mrect, "menu", MUTED);
            ui.add_space(2.0);
            // Keep-style search pill
            let avail = ui.available_width() - 62.0;
            egui::Frame::NONE.fill(CARD).corner_radius(CornerRadius::same(26)).stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (srect, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                        paint_icon(ui.painter(), srect, "search", MUTED);
                        let resp = ui.add(TextEdit::singleline(&mut self.query).hint_text("Search Folio")
                            .frame(false).desired_width(avail).font(FontId::proportional(16.0)));
                        let _ = resp;
                        if !self.query.is_empty() {
                            if icon_button(ui, "close", false).on_hover_text("Clear search").clicked() { self.query.clear(); }
                        }
                    });
                });
            let (arect, aresp) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::click());
            ui.painter().circle_filled(arect.center(), 19.0, Color32::from_rgb(211, 227, 253));
            let initial = self.settings.account_name.chars().next().unwrap_or('L').to_uppercase().next().unwrap_or('L');
            ui.painter().text(arect.center(), egui::Align2::CENTER_CENTER, initial.to_string(), FontId::proportional(16.0), Color32::from_rgb(24, 90, 188));
            if aresp.clicked() { self.view = View::Account; }
        });
        if !self.query.trim().is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(20.0);
                let n = self.visible().len();
                ui.label(RichText::new(format!("{} match{} for \"{}\"", n, if n == 1 { "" } else { "es" }, self.query.trim())).size(12.0).color(MUTED));
            });
            ui.add_space(4.0);
        } else {
            ui.add_space(8.0);
        }
        let notes = self.visible();
        if notes.is_empty() {
            ui.add_space(90.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Notes you add appear here").size(21.0).color(TEXT));
                ui.add_space(18.0);
                ui.label(RichText::new("Tap a draft to get started").size(15.0).color(MUTED));
                ui.add_space(36.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::new(340.0, 190.0), egui::Sense::hover());
                paint_empty_art(ui.painter(), rect.center());
            });
        } else {
            egui::ScrollArea::vertical().id_salt("notes").auto_shrink([false; 2]).show(ui, |ui| {
            let cols: usize = if self.grid { 2 } else { 1 };
            let gap = 10.0;
            let card_w = (ui.available_width() - pad * 2.0 - gap * (cols as f32 - 1.0)) / cols as f32;
            let mut iter = notes.chunks(cols);
            while let Some(row) = iter.next() {
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    for n in row {
                        let title = if n.title.trim().is_empty() { "Untitled".to_string() } else { n.title.clone() };
                        let preview: String = n.body.split_whitespace().take(if cols == 2 { 18 } else { 28 }).collect::<Vec<_>>().join(" ");
                        let resp = egui::Frame::NONE.fill(self.tint_color(&n.tint))
                            .stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::same(13)).show(ui, |ui| {
                                ui.set_width(card_w - 28.0);
                                ui.set_min_height(64.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&title).size(15.5).strong().color(TEXT));
                                    if n.pinned { ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                        paint_icon(ui.painter(), r, "pin", Color32::from_rgb(95, 99, 104));
                                    }); }
                                });
                                if n.kind == "drawing" {
                                    ui.add_space(4.0);
                                    let (rect, _) = ui.allocate_exact_size(Vec2::new(card_w - 30.0, 72.0), egui::Sense::hover());
                                    ui.painter().rect_filled(rect, CornerRadius::same(8), Color32::from_rgb(255, 255, 255));
                                    ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, BORDER), egui::StrokeKind::Inside);
                                    paint_strokes(ui.painter(), rect.shrink(2.0), &n.strokes, 1.0);
                                } else if !preview.is_empty() {
                                    ui.add_space(4.0);
                                    ui.label(RichText::new(preview).size(13.0).color(MUTED));
                                }
                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    let kind = if n.kind == "checklist" { format!("LIST · {}/{}", checklist_done(&n.body), checklist_total(&n.body)) } else if n.kind == "drawing" { format!("DRAWING · {} strokes", n.strokes.len()) } else { n.kind.to_uppercase() };
                                    ui.label(RichText::new(kind).size(9.5).color(Color32::from_rgb(128, 134, 139)));
                                });
                            }).response;
                        if ui.interact(resp.rect, ui.id().with(&n.id), egui::Sense::click()).clicked() { self.open(n.id.clone()); }
                    }
                });
                ui.add_space(gap);
            }
            ui.add_space(74.0);
        });
        }
        // Bottom Take a note bar
        egui::Area::new(egui::Id::new("compose_bar")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -16.0]).show(ui.ctx(), |ui| {
            egui::Frame::NONE.fill(CARD).corner_radius(CornerRadius::same(28)).stroke(Stroke::new(1.0_f32, BORDER))
                .inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_width((ui.ctx().screen_rect().width() - 70.0).min(430.0));
                        if ui.add(egui::Button::new(RichText::new("Take a note...").size(16.0).color(MUTED)).frame(false)).clicked() {
                            self.new_note("", "", "white", "text");
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, "more", false).on_hover_text("More").clicked() { self.view = View::More; }
                            if icon_button(ui, "spark", false).on_hover_text("AI Agent").clicked() { self.view = View::Agent; }
                            if icon_button(ui, "edit", false).on_hover_text("Drawing").clicked() { self.new_note("Drawing", "", "white", "drawing"); }
                            if icon_button(ui, "check", false).on_hover_text("Checklist").clicked() { self.new_note("Checklist", "- [ ] First task\n- [ ] Second task\n", "green", "checklist"); }
                        });
                    });
                });
        });
    }
    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.active.clone() else { self.view = View::List; return; };
        let kind = self.notes.iter().find(|n| n.id == id).map(|n| n.kind.clone()).unwrap_or("text".into());
        let tint_name = self.notes.iter().find(|n| n.id == id).map(|n| n.tint.clone()).unwrap_or("white".into());
        let pinned = self.notes.iter().find(|n| n.id == id).map(|n| n.pinned).unwrap_or(false);
        let pad = 16.0;
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(pad - 4.0);
            if icon_button(ui, "back", false).clicked() { self.sync(); self.view = View::List; return; }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(pad - 4.0);
                if icon_button(ui, "trash", false).on_hover_text("Move to Recycle Bin").clicked() {
                    if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.trashed_at = now_ms(); }
                    self.active = None; self.view = View::List; self.save(); return;
                }
                if icon_button(ui, "archive", false).on_hover_text("Archive").clicked() {
                    if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.archived = true; n.updated_at = now_ms(); }
                    self.save(); self.active = None; self.view = View::List; return;
                }
                if icon_button(ui, "copy", false).on_hover_text("Duplicate").clicked() {
                    self.sync();
                    if let Some(src) = self.notes.iter().find(|n| n.id == id).cloned() {
                        let now = now_ms();
                        let mut copy = src.clone();
                        copy.id = new_id(now + 7);
                        copy.title = format!("{} copy", if src.title.trim().is_empty() { "Untitled" } else { src.title.trim() });
                        copy.pinned = false; copy.archived = false; copy.trashed_at = 0; copy.created_at = now; copy.updated_at = now;
                        let cid = copy.id.clone(); self.notes.push(copy); self.save(); self.open(cid);
                        return;
                    }
                }
                if icon_button(ui, "pin", pinned).on_hover_text("Pin").clicked() {
                    if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.pinned = !n.pinned; }
                    self.save();
                }
                ui.label(RichText::new(&self.status).size(12.0).color(MUTED));
            });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(pad + 4.0);
            for (key, _, color) in COLORS {
                let selected = *key == tint_name;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), egui::Sense::click());
                ui.painter().circle_filled(rect.center(), 10.0, *color);
                ui.painter().circle_stroke(rect.center(), 11.0, Stroke::new(1.0_f32, BORDER));
                if selected { ui.painter().circle_stroke(rect.center(), 13.0, Stroke::new(2.0_f32, BLUE)); }
                if resp.clicked() {
                    if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.tint = (*key).into(); n.updated_at = now_ms(); }
                    self.save();
                }
            }
        });
        ui.add_space(6.0);
        egui::Frame::NONE.fill(self.tint_color(&tint_name)).inner_margin(Margin::symmetric(20, 14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if ui.add(TextEdit::singleline(&mut self.title).hint_text("Title").frame(false).font(FontId::proportional(27.0)).desired_width(f32::INFINITY)).changed() { self.sync(); }
            ui.add_space(6.0);
            if kind == "drawing" {
                let strokes_snapshot = self.notes.iter().find(|n| n.id == id).map(|n| n.strokes.clone()).unwrap_or_default();
                let max_h = (ui.available_height() - 150.0).clamp(200.0, 420.0);
                let available = ui.available_size();
                let (response, painter) = ui.allocate_painter(Vec2::new(available.x, max_h), egui::Sense::click_and_drag());
                let rect = response.rect;
                painter.rect_filled(rect, CornerRadius::same(12), Color32::WHITE);
                painter.rect_stroke(rect, CornerRadius::same(12), Stroke::new(1.0_f32, BORDER), egui::StrokeKind::Inside);
                paint_strokes(&painter, rect.shrink(3.0), &strokes_snapshot, 1.0);
                if response.drag_started() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let n = norm(pos, rect);
                        self.current_stroke = Some(InkStroke { color: self.brush, width: self.brush_w, points: vec![n] });
                    }
                }
                if response.dragged() {
                    if let Some(pos) = response.interact_pointer_pos() {
                        let n = norm(pos, rect);
                        if let Some(s) = &mut self.current_stroke {
                            let last = *s.points.last().unwrap_or(&n);
                            if (last[0] - n[0]).abs() + (last[1] - n[1]).abs() > 0.001 { s.points.push(n); }
                        }
                    }
                }
                if let Some(s) = &self.current_stroke { paint_strokes(&painter, rect.shrink(3.0), std::slice::from_ref(s), 1.0); }
                if response.drag_stopped() {
                    if let Some(stroke) = self.current_stroke.take() {
                        if stroke.points.len() >= 2 {
                            if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
                                n.strokes.push(stroke); n.updated_at = now_ms();
                            }
                            self.save();
                        }
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let swatches = [(32u8,33u8,36u8), (26,115,232), (217,48,37), (24,128,56), (249,171,0), (132,48,206), (255,255,255)];
                    for (r, g, b) in swatches {
                        let selected = self.brush == [r, g, b];
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(24.0, 24.0), egui::Sense::click());
                        ui.painter().circle_filled(rect.center(), 9.0, Color32::from_rgb(r, g, b));
                        if (r, g, b) == (255, 255, 255) { ui.painter().circle_stroke(rect.center(), 9.0, Stroke::new(1.2_f32, BORDER)); }
                        if selected { ui.painter().circle_stroke(rect.center(), 11.5, Stroke::new(2.0_f32, BLUE)); }
                        if resp.clicked() { self.brush = [r, g, b]; }
                    }
                    ui.separator();
                    for (w, label) in [(2.0, "Thin"), (4.0, "Med"), (7.0, "Bold")] {
                        if ui.selectable_label((self.brush_w - w).abs() < 0.1, label).clicked() { self.brush_w = w; }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Clear").clicked() {
                            if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.strokes.clear(); n.updated_at = now_ms(); }
                            self.save();
                        }
                        if ui.button("Undo stroke").clicked() {
                            if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.strokes.pop(); n.updated_at = now_ms(); }
                            self.save();
                        }
                    });
                });
            } else if kind == "checklist" {
                let mut items = parse_checklist_items(&self.body);
                let mut changed = false;
                let mut remove_idx: Option<usize> = None;
                for (i, (done, text)) in items.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if icon_button(ui, if *done { "check" } else { "box" }, *done).clicked() {
                            *done = !*done; changed = true;
                        }
                        let resp = ui.add(TextEdit::singleline(text).frame(false).desired_width(ui.available_width() - 48.0).font(FontId::proportional(17.0)));
                        if resp.changed() { changed = true; }
                        if icon_button(ui, "close", false).clicked() { remove_idx = Some(i); }
                    });
                    ui.add_space(2.0);
                }
                if let Some(i) = remove_idx { if i < items.len() { items.remove(i); changed = true; } }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let resp = ui.add(TextEdit::singleline(&mut self.checklist_new).hint_text("Add item…").frame(false).desired_width(ui.available_width() - 74.0).font(FontId::proportional(16.0)));
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.add(egui::Button::new(RichText::new("+ Add").color(Color32::WHITE)).fill(BLUE)).clicked() || enter {
                        let t = self.checklist_new.trim().to_string();
                        if !t.is_empty() { items.push((false, t)); self.checklist_new.clear(); changed = true; }
                    }
                });
                if items.iter().any(|(done, _)| *done) {
                    if ui.button("Clear completed").clicked() { items.retain(|(done, _)| !*done); changed = true; }
                }
                if changed { self.body = serialize_checklist_items(&items); self.sync(); }
            } else {
                let font = if kind == "code" { FontId::monospace(15.0) } else { FontId::proportional(17.5) };
                egui::ScrollArea::vertical().id_salt("body").max_height((ui.available_height() - 64.0).max(180.0)).show(ui, |ui| {
                    if ui.add(TextEdit::multiline(&mut self.body).hint_text("Note").frame(false).font(font).desired_width(f32::INFINITY).desired_rows(14)).changed() { self.sync(); }
                });
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(pad);
            let kinds = [("text", "text", "Text"), ("checklist", "list", "List"), ("code", "code", "Code"), ("drawing", "edit", "Draw")];
            for (k, icon, label) in kinds {
                let active = kind == k;
                if tool_button(ui, icon, label, active).clicked() {
                    if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) { n.kind = k.into(); n.updated_at = now_ms(); }
                    self.save();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(pad - 4.0);
                if icon_button(ui, "globe", false).on_hover_text("Web search").clicked() { self.view = View::Search; }
                if icon_button(ui, "spark", false).on_hover_text("AI Agent").clicked() { self.view = View::Agent; }
            });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(pad + 2.0);
            let info = if kind == "drawing" {
                format!("{} strokes · Saved locally", self.notes.iter().find(|n| n.id == id).map(|n| n.strokes.len()).unwrap_or(0))
            } else if kind == "checklist" {
                format!("{}/{} done · {:.0}%", checklist_done(&self.body), checklist_total(&self.body).max(1), 100.0 * checklist_done(&self.body) as f32 / checklist_total(&self.body).max(1) as f32)
            } else {
                format!("{} words · {} chars · Saved locally", self.body.split_whitespace().count(), self.body.chars().count())
            };
            ui.label(RichText::new(info).size(11.5).color(MUTED));
        });
    }
    fn trash_ui(&mut self, ui: &mut egui::Ui) {
        self.top_bar(ui, "Recycle Bin", true);
        let trashed: Vec<Note> = self.notes.iter().filter(|n| n.trashed_at > 0).cloned().collect();
        if trashed.is_empty() {
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                paint_icon(ui.painter(), egui::Rect::from_center_size(ui.cursor().min + Vec2::new(180.0, 28.0), Vec2::splat(64.0)), "trash", Color32::from_rgb(190, 193, 198));
                ui.add_space(56.0);
                ui.label(RichText::new("Recycle Bin is empty").size(20.0).color(TEXT));
                ui.label(RichText::new("Deleted notes stay here for 30 days.").size(14.0).color(MUTED));
            });
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for n in trashed {
                egui::Frame::NONE.fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(if n.title.trim().is_empty() { "Untitled" } else { &n.title }).size(16.0).strong());
                    let preview: String = n.body.split_whitespace().take(22).collect::<Vec<_>>().join(" ");
                    if !preview.is_empty() { ui.label(RichText::new(preview).size(13.0).color(MUTED)); }
                    ui.label(RichText::new(format!("{} · deleted {}", n.kind.to_uppercase(), short_date(n.trashed_at))).size(11.0).color(Color32::from_rgb(128, 134, 139)));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("Restore").color(BLUE))).clicked() {
                            if let Some(x) = self.notes.iter_mut().find(|x| x.id == n.id) { x.trashed_at = 0; x.updated_at = now_ms(); }
                            self.save();
                        }
                        if ui.add(egui::Button::new(RichText::new("Delete forever").color(Color32::from_rgb(180, 40, 40)))).clicked() {
                            self.notes.retain(|x| x.id != n.id); self.save();
                        }
                    });
                });
                ui.add_space(10.0);
            }
        });
    }
    fn account_ui(&mut self, ui: &mut egui::Ui) {
        self.top_bar(ui, "Local account", true);
        ui.label(RichText::new("Everything stays on this device — no login, no cloud account.").size(13.0).color(MUTED));
        ui.add_space(10.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::NONE.fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("PROFILE").size(11.0).strong().color(BLUE));
                ui.add_space(4.0);
                ui.horizontal(|ui| { ui.label("Name"); ui.add(TextEdit::singleline(&mut self.settings.account_name).desired_width(220.0)); });
            });
            ui.add_space(12.0);
            egui::Frame::NONE.fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("AI AGENT SETTINGS (OPENAI-COMPATIBLE)").size(11.0).strong().color(BLUE));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label("Provider");
                    for name in ["OpenAI", "Groq", "OpenRouter", "Anthropic", "Gemini", "Custom"] {
                        if ui.selectable_label(self.settings.provider == name, name).clicked() {
                            self.settings.provider = name.into();
                            match name {
                                "OpenAI" => { self.settings.base_url = def_base(); self.settings.model = def_model(); }
                                "Groq" => { self.settings.base_url = "https://api.groq.com/openai/v1".into(); self.settings.model = "llama-3.1-8b-instant".into(); }
                                "OpenRouter" => { self.settings.base_url = "https://openrouter.ai/api/v1".into(); self.settings.model = "openai/gpt-4o-mini".into(); }
                                "Anthropic" => { self.settings.base_url = "https://api.anthropic.com/v1".into(); self.settings.model = "claude-3-5-haiku-latest".into(); }
                                "Gemini" => { self.settings.base_url = "https://generativelanguage.googleapis.com/v1beta".into(); self.settings.model = "gemini-1.5-flash".into(); }
                                _ => {}
                            }
                        }
                    }
                });
                ui.horizontal(|ui| { ui.label("Base URL"); ui.add(TextEdit::singleline(&mut self.settings.base_url).desired_width(280.0)); });
                ui.horizontal(|ui| { ui.label("Model"); ui.add(TextEdit::singleline(&mut self.settings.model).desired_width(280.0)); });
                ui.horizontal(|ui| { ui.label("API key"); ui.add(TextEdit::singleline(&mut self.settings.api_key).password(true).hint_text("sk-...").desired_width(280.0)); });
                ui.label(RichText::new("Saved locally in app-private storage; sent only to your chosen provider.").size(11.5).color(MUTED));
            });
            ui.add_space(12.0);
            if ui.add(egui::Button::new(RichText::new("Save settings").strong().color(Color32::WHITE)).fill(BLUE)).clicked() {
                self.save_settings(); self.status = "Settings saved".into();
            }
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if ui.button("AI Agent").clicked() { self.view = View::Agent; }
                if ui.button("Web Search").clicked() { self.view = View::Search; }
                if ui.button("Recycle Bin").clicked() { self.view = View::Trash; }
                if ui.button("Themes / More").clicked() { self.view = View::More; }
            });
        });
    }
    fn agent_ui(&mut self, ui: &mut egui::Ui) {
        self.top_bar(ui, "AI Agent", true);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} · {}", self.settings.provider, self.settings.model)).size(12.5).color(MUTED));
            if !self.settings.api_key.is_empty() { ui.label(RichText::new("Key saved").size(12.0).color(Color32::from_rgb(24, 128, 56))); }
            if ui.button("Settings").clicked() { self.view = View::Account; }
            if ui.button("Clear").clicked() { self.agent_log.clear(); }
        });
        if self.settings.api_key.trim().is_empty() {
            ui.add_space(14.0);
            egui::Frame::NONE.fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(16)).show(ui, |ui| {
                ui.label(RichText::new("Connect your AI provider").size(18.0).strong());
                ui.label(RichText::new("Add an API key in Account / AI settings to chat with notes. No sign-in is required.").size(13.5).color(MUTED));
                if ui.button("Open settings").clicked() { self.view = View::Account; }
            });
            return;
        }
        if self.active.is_some() {
            ui.checkbox(&mut self.agent_note_ctx, "Include current note as context");
            ui.horizontal_wrapped(|ui| {
                for chip in ["Summarize note", "Improve writing", "Find action items", "Explain code"] {
                    if ui.add(egui::Button::new(RichText::new(chip).size(12.5).color(BLUE)).corner_radius(CornerRadius::same(14))).clicked() {
                        self.send_agent_text(chip.to_string());
                    }
                }
            });
        }
        if let Some((false, last)) = self.agent_log.last().cloned() {
            if !self.busy.is_empty() || last.starts_with("Error:") || last.starts_with("Add an API key") { }
            else {
                if ui.button("Save last reply as note").clicked() {
                    let title = last.lines().next().unwrap_or("Agent reply").chars().take(40).collect::<String>();
                    self.new_note(&title, &last, "blue", "text");
                }
            }
        }
        egui::ScrollArea::vertical().id_salt("chat").max_height(ui.available_height() - 96.0).show(ui, |ui| {
            for (user, text) in &self.agent_log {
                let bg = if *user { Color32::from_rgb(232, 240, 254) } else { CARD };
                let align = if *user { Align::Max } else { Align::Min };
                ui.with_layout(Layout::top_down(align), |ui| {
                    egui::Frame::NONE.fill(bg).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(12)).show(ui, |ui| {
                        ui.set_max_width((ui.available_width() - 10.0).min(520.0));
                        ui.label(RichText::new(text).size(15.0).color(TEXT));
                    });
                });
                ui.add_space(8.0);
            }
            if !self.busy.is_empty() { ui.label(RichText::new(&self.busy).size(13.0).color(MUTED)); }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let w = ui.available_width() - 92.0;
            let resp = ui.add(TextEdit::multiline(&mut self.agent_input).hint_text("Ask about your notes…").desired_width(w).desired_rows(1).font(FontId::proportional(16.0)));
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add(egui::Button::new(RichText::new("Send").strong().color(Color32::WHITE)).fill(BLUE)).clicked() || enter { self.send_agent(); }
        });
    }
    fn search_ui(&mut self, ui: &mut egui::Ui) {
        self.top_bar(ui, "Web Search", true);
        ui.horizontal(|ui| {
            let resp = ui.add(TextEdit::singleline(&mut self.search_query).hint_text("Search the web…").desired_width(ui.available_width() - 148.0).font(FontId::proportional(16.0)));
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !self.search_query.is_empty() && icon_button(ui, "close", false).clicked() { self.search_query.clear(); self.search_hits.clear(); }
            if ui.add(egui::Button::new(RichText::new("Search").strong().color(Color32::WHITE)).fill(BLUE)).clicked() || enter { self.run_search(); }
        });
        if !self.busy.is_empty() { ui.label(RichText::new(&self.busy).size(13.0).color(MUTED)); }
        else if !self.search_hits.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} web results", self.search_hits.len())).size(12.5).color(MUTED));
                if ui.button("Save top 3 as note").clicked() {
                    let mut body = format!("Web search: {}\n\n", self.search_query);
                    for h in self.search_hits.iter().take(3) { body.push_str(&format!("• {}\n{}\n{}\n\n", h.title, h.url, h.snippet)); }
                    self.new_note(&format!("Search · {}", self.search_query), &body, "blue", "text");
                }
            });
        }
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let hits = self.search_hits.clone();
            for hit in hits {
                egui::Frame::NONE.fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(&hit.title).size(16.0).strong().color(BLUE));
                    if !hit.snippet.is_empty() { ui.add_space(3.0); ui.label(RichText::new(&hit.snippet).size(13.5).color(MUTED)); }
                    ui.add_space(3.0);
                    ui.label(RichText::new(&hit.url).size(11.0).color(Color32::from_rgb(128, 134, 139)));
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("Save to note").color(BLUE))).clicked() {
                            let body = format!("{}\n{}\n\n{}", hit.title, hit.url, hit.snippet);
                            self.new_note(&hit.title, &body, "blue", "text");
                        }
                        if ui.button("Copy link").clicked() { ui.ctx().copy_text(hit.url.clone()); }
                    });
                });
                ui.add_space(10.0);
            }
            if ui.button("Open AI Agent").clicked() { self.view = View::Agent; }
        });
    }
    fn more_ui(&mut self, ui: &mut egui::Ui) {
        self.top_bar(ui, "More", true);
        egui::ScrollArea::vertical().show(ui, |ui| {
            let items = [("AI Agent", "Chat with your notes using your API key", View::Agent),
                ("Web Search", "Search the web and save results as notes", View::Search),
                ("Local account", "Profile and AI settings — no login", View::Account),
                ("Archive", "Finished notes hidden from the main feed", View::Archive),
                ("Recycle Bin", "Restore deleted notes (auto-purge after 30 days)", View::Trash)];
            for (title, desc, view) in items {
                let resp = egui::Frame::NONE.fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(16)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(title).size(17.0).strong());
                    ui.label(RichText::new(desc).size(13.0).color(MUTED));
                }).response;
                if ui.interact(resp.rect, ui.id().with(title), egui::Sense::click()).clicked() { self.view = view; }
                ui.add_space(10.0);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(format!("Layout: {}", if self.grid { "Grid" } else { "List" })).clicked() { self.grid = !self.grid; }
                let label = match self.sort_by { 1 => "Sort: Created", 2 => "Sort: Title", _ => "Sort: Edited" };
                if ui.button(label).clicked() { self.sort_by = (self.sort_by + 1) % 3; }
            });
        });
    }

    fn archive_ui(&mut self, ui: &mut egui::Ui) {
        self.top_bar(ui, "Archive", true);
        let archived: Vec<Note> = self.notes.iter().filter(|n| n.archived && n.trashed_at == 0).cloned().collect();
        if archived.is_empty() {
            ui.add_space(50.0);
            ui.vertical_centered(|ui| {
                paint_icon(ui.painter(), egui::Rect::from_center_size(ui.cursor().min + Vec2::new(180.0, 28.0), Vec2::splat(64.0)), "archive", Color32::from_rgb(190, 193, 198));
                ui.add_space(56.0);
                ui.label(RichText::new("Nothing archived").size(20.0).color(TEXT));
                ui.label(RichText::new("Archive finished notes to keep your feed clean.").size(14.0).color(MUTED));
            });
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for n in archived {
                egui::Frame::NONE.fill(self.tint_color(&n.tint)).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(if n.title.trim().is_empty() { "Untitled" } else { &n.title }).size(16.0).strong());
                    let preview: String = n.body.split_whitespace().take(22).collect::<Vec<_>>().join(" ");
                    if !preview.is_empty() { ui.label(RichText::new(preview).size(13.0).color(MUTED)); }
                    ui.label(RichText::new(format!("{} · edited {}", n.kind.to_uppercase(), short_date(n.updated_at))).size(11.0).color(Color32::from_rgb(128, 134, 139)));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add(egui::Button::new(RichText::new("Unarchive").color(BLUE))).clicked() {
                            if let Some(x) = self.notes.iter_mut().find(|x| x.id == n.id) { x.archived = false; x.updated_at = now_ms(); }
                            self.save();
                        }
                        if ui.add(egui::Button::new(RichText::new("Move to Trash").color(Color32::from_rgb(180, 40, 40)))).clicked() {
                            if let Some(x) = self.notes.iter_mut().find(|x| x.id == n.id) { x.archived = false; x.trashed_at = now_ms(); }
                            self.save();
                        }
                    });
                });
                ui.add_space(10.0);
            }
        });
    }
    fn sheet_ui(&mut self, ctx: &egui::Context) {
        if self.sheet == Sheet::None { return; }
        let mut close = false;
        egui::Window::new("create_sheet").title_bar(false).resizable(false).collapsible(false)
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -70.0])
            .frame(egui::Frame::NONE.fill(CARD).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(24)).inner_margin(Margin::same(20)))
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 70.0).clamp(260.0, 420.0));
                ui.label(RichText::new("New note").size(20.0).strong());
                ui.label(RichText::new("Choose what to create").size(12.5).color(MUTED));
                ui.add_space(8.0);
                let options = [("text", "Text", "A simple note", "", "", "white", "text"),
                    ("list", "List", "Checklist with - [ ] tasks", "Checklist", "- [ ] First task\n- [ ] Second task\n- [ ] Third task\n", "green", "checklist"),
                    ("edit", "Drawing", "Sketch with finger or stylus", "Drawing", "", "white", "drawing"),
                    ("code", "Code", "Monospace code note", "Code snippet", "// Write code here\n\nfn main() {\n    println!(\"Hello, Folio\");\n}\n", "blue", "code"),
                    ("spark", "AI Agent", "Chat with your notes", "", "", "white", "agent"),
                    ("globe", "Web Search", "Search the web and save results", "", "", "white", "search"),
                    ("list", "Daily log", "A fresh log for today", "Daily log", "## Done\n- \n\n## In progress\n- \n\n## Tomorrow\n- [ ] \n", "yellow", "text"),
                    ("box", "Bug report", "Repro, expected, actual", "Bug report", "## Summary\n\n## Steps\n1. \n\n## Expected\n\n## Actual\n", "pink", "text"),
                    ("person", "Meeting notes", "Agenda, decisions, actions", "Meeting notes", "## Attendees\n- \n\n## Agenda\n- \n\n## Action items\n- [ ] \n", "purple", "text")];
                let cell_w = (ui.available_width() - 8.0) / 2.0;
                egui::ScrollArea::vertical().id_salt("create_grid").max_height(ctx.screen_rect().height() * 0.52).show(ui, |ui| {
                    for pair in options.chunks(2) {
                        ui.horizontal(|ui| {
                            for (icon, name, desc, title, body, tint, kind) in pair {
                                let resp = egui::Frame::NONE.fill(Color32::from_rgb(248, 249, 250)).stroke(Stroke::new(1.0_f32, BORDER)).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(10)).show(ui, |ui| {
                                    ui.set_width(cell_w - 22.0);
                                    ui.set_min_height(68.0);
                                    let (irect, _) = ui.allocate_exact_size(Vec2::splat(30.0), egui::Sense::hover());
                                    ui.painter().circle_filled(irect.center(), 15.0, Color32::from_rgb(232, 240, 254));
                                    paint_icon(ui.painter(), irect, icon, BLUE);
                                    ui.add_space(3.0);
                                    ui.label(RichText::new(*name).size(14.0).strong());
                                    ui.label(RichText::new(*desc).size(10.5).color(MUTED));
                                }).response;
                                if ui.interact(resp.rect, ui.id().with(("opt", *name)), egui::Sense::click()).clicked() {
                                    match *kind {
                                        "agent" => self.view = View::Agent,
                                        "search" => self.view = View::Search,
                                        _ => self.new_note(title, body, tint, kind),
                                    }
                                    close = true;
                                }
                            }
                        });
                        ui.add_space(8.0);
                    }
                });
            });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { close = true; }
        if close { self.sheet = Sheet::None; }
    }
}


fn paint_strokes(painter: &egui::Painter, rect: egui::Rect, strokes: &[InkStroke], alpha: f32) {
    for s in strokes {
        if s.points.len() < 2 { continue; }
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        let color = Color32::from_rgba_unmultiplied(s.color[0], s.color[1], s.color[2], a);
        let width = (s.width * rect.height() / 220.0).clamp(1.2, 7.0);
        for w in s.points.windows(2) {
            let p1 = rect.min + egui::vec2(w[0][0] * rect.width(), w[0][1] * rect.height());
            let p2 = rect.min + egui::vec2(w[1][0] * rect.width(), w[1][1] * rect.height());
            painter.line_segment([p1, p2], Stroke::new(width, color));
        }
    }
}
fn norm(pos: egui::Pos2, rect: egui::Rect) -> [f32; 2] {
    [((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0),
     ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0)]
}
fn parse_checklist_items(body: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    for raw in body.lines() {
        let t = raw.trim();
        if t.is_empty() { continue; }
        if t.starts_with("- [x]") || t.starts_with("- [X]") || t.starts_with("* [x]") || t.starts_with("* [X]") {
            out.push((true, t[5..].trim().to_string()));
        } else if t.starts_with("- [ ]") || t.starts_with("* [ ]") {
            out.push((false, t[5..].trim().to_string()));
        } else {
            out.push((false, t.trim_start_matches("- ").trim_start_matches("* ").to_string()));
        }
    }
    out
}
fn serialize_checklist_items(items: &[(bool, String)]) -> String {
    items.iter().map(|(d, t)| format!("- [{}] {}", if *d { "x" } else { " " }, t)).collect::<Vec<_>>().join("\n")
}
fn checklist_done(body: &str) -> usize { parse_checklist_items(body).iter().filter(|(d, _)| *d).count() }
fn checklist_total(body: &str) -> usize { parse_checklist_items(body).len() }


fn paint_icon(painter: &egui::Painter, rect: egui::Rect, icon: &str, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.28;
    let st = Stroke::new(2.0_f32, color);
    match icon {
        "menu" => { for i in -1..=1 { let y = c.y + i as f32 * r * 0.7; painter.line_segment([egui::pos2(c.x - r, y), egui::pos2(c.x + r, y)], st); } }
        "search" => { painter.circle_stroke(egui::pos2(c.x - r * 0.2, c.y - r * 0.2), r * 0.75, st); painter.line_segment([egui::pos2(c.x + r * 0.35, c.y + r * 0.35), egui::pos2(c.x + r * 0.95, c.y + r * 0.95)], st); }
        "back" => { painter.line_segment([egui::pos2(c.x + r * 0.4, c.y - r * 0.8), egui::pos2(c.x - r * 0.4, c.y)], st); painter.line_segment([egui::pos2(c.x - r * 0.4, c.y), egui::pos2(c.x + r * 0.4, c.y + r * 0.8)], st); painter.line_segment([egui::pos2(c.x - r * 0.4, c.y), egui::pos2(c.x + r, c.y)], st); }
        "plus" => { painter.line_segment([egui::pos2(c.x - r, c.y), egui::pos2(c.x + r, c.y)], st); painter.line_segment([egui::pos2(c.x, c.y - r), egui::pos2(c.x, c.y + r)], st); }
        "check" => { painter.line_segment([egui::pos2(c.x - r * 0.85, c.y), egui::pos2(c.x - r * 0.15, c.y + r * 0.65)], st); painter.line_segment([egui::pos2(c.x - r * 0.15, c.y + r * 0.65), egui::pos2(c.x + r * 0.9, c.y - r * 0.65)], st); }
        "pin" => { painter.circle_stroke(egui::pos2(c.x, c.y - r * 0.45), r * 0.55, st); painter.line_segment([egui::pos2(c.x, c.y + r * 0.1), egui::pos2(c.x, c.y + r)], st); }
        "trash" => { painter.line_segment([egui::pos2(c.x - r, c.y - r * 0.6), egui::pos2(c.x + r, c.y - r * 0.6)], st); painter.line_segment([egui::pos2(c.x - r * 0.5, c.y - r * 0.6), egui::pos2(c.x - r * 0.5, c.y - r)], st); painter.line_segment([egui::pos2(c.x - r * 0.5, c.y - r), egui::pos2(c.x + r * 0.5, c.y - r)], st); painter.line_segment([egui::pos2(c.x + r * 0.5, c.y - r), egui::pos2(c.x + r * 0.5, c.y - r * 0.6)], st); painter.line_segment([egui::pos2(c.x - r * 0.75, c.y - r * 0.6), egui::pos2(c.x - r * 0.55, c.y + r)], st); painter.line_segment([egui::pos2(c.x - r * 0.55, c.y + r), egui::pos2(c.x + r * 0.55, c.y + r)], st); painter.line_segment([egui::pos2(c.x + r * 0.55, c.y + r), egui::pos2(c.x + r * 0.75, c.y - r * 0.6)], st); }
        "archive" => { let box_rect = egui::Rect::from_min_max(egui::pos2(c.x - r, c.y - r * 0.8), egui::pos2(c.x + r, c.y - r * 0.1)); painter.rect_stroke(box_rect, CornerRadius::same(2), st, egui::StrokeKind::Inside); painter.rect_stroke(egui::Rect::from_min_max(egui::pos2(c.x - r * 0.8, c.y - r * 0.1), egui::pos2(c.x + r * 0.8, c.y + r)), CornerRadius::same(2), st, egui::StrokeKind::Inside); painter.line_segment([egui::pos2(c.x - r * 0.35, c.y + r * 0.35), egui::pos2(c.x + r * 0.35, c.y + r * 0.35)], st); }
        "copy" => { painter.rect_stroke(egui::Rect::from_min_max(egui::pos2(c.x - r * 0.9, c.y - r * 0.9), egui::pos2(c.x + r * 0.35, c.y + r * 0.35)), CornerRadius::same(2), st, egui::StrokeKind::Inside); painter.rect_stroke(egui::Rect::from_min_max(egui::pos2(c.x - r * 0.35, c.y - r * 0.35), egui::pos2(c.x + r * 0.9, c.y + r * 0.9)), CornerRadius::same(2), st, egui::StrokeKind::Inside); }
        "edit" => { painter.line_segment([egui::pos2(c.x - r * 0.8, c.y + r * 0.8), egui::pos2(c.x + r * 0.65, c.y - r * 0.65)], st); painter.line_segment([egui::pos2(c.x + r * 0.25, c.y - r * 0.95), egui::pos2(c.x + r * 0.95, c.y - r * 0.25)], st); painter.line_segment([egui::pos2(c.x - r * 0.8, c.y + r * 0.8), egui::pos2(c.x - r * 0.2, c.y + r * 0.65)], st); }
        "globe" => { painter.circle_stroke(c, r * 0.95, st); painter.line_segment([egui::pos2(c.x - r * 0.95, c.y), egui::pos2(c.x + r * 0.95, c.y)], st); painter.line_segment([egui::pos2(c.x, c.y - r * 0.95), egui::pos2(c.x, c.y + r * 0.95)], st); painter.circle_stroke(c, r * 0.5, Stroke::new(1.4_f32, color)); }
        "spark" => { let p = |x: f32, y: f32| egui::pos2(c.x + x * r, c.y + y * r); painter.line_segment([p(0.0, -1.0), p(0.0, 1.0)], st); painter.line_segment([p(-1.0, 0.0), p(1.0, 0.0)], st); painter.line_segment([p(-0.55, -0.55), p(0.55, 0.55)], Stroke::new(1.4_f32, color)); painter.line_segment([p(0.55, -0.55), p(-0.55, 0.55)], Stroke::new(1.4_f32, color)); }
        "more" => { for i in -1..=1 { painter.circle_filled(egui::pos2(c.x + i as f32 * r * 0.65, c.y), r * 0.17, color); } }
        "close" => { painter.line_segment([egui::pos2(c.x - r * 0.7, c.y - r * 0.7), egui::pos2(c.x + r * 0.7, c.y + r * 0.7)], st); painter.line_segment([egui::pos2(c.x + r * 0.7, c.y - r * 0.7), egui::pos2(c.x - r * 0.7, c.y + r * 0.7)], st); }
        "grid" => { for ix in -1..=1 { for iy in [-1.0_f32, 1.0_f32] { let rr = egui::Rect::from_center_size(egui::pos2(c.x + ix as f32 * r * 0.55, c.y + iy * r * 0.55), Vec2::splat(r * 0.42)); painter.rect_filled(rr, CornerRadius::same(1), color); } } }
        "list" => { for i in [-0.7_f32, 0.0, 0.7] { painter.line_segment([egui::pos2(c.x - r * 0.7, c.y + i * r), egui::pos2(c.x + r * 0.9, c.y + i * r)], st); painter.circle_filled(egui::pos2(c.x - r * 0.95, c.y + i * r), 1.3, color); } }
        "person" => { painter.circle_stroke(egui::pos2(c.x, c.y - r * 0.35), r * 0.45, st); painter.line_segment([egui::pos2(c.x - r * 0.75, c.y + r * 0.85), egui::pos2(c.x - r * 0.5, c.y + r * 0.15)], st); painter.line_segment([egui::pos2(c.x - r * 0.5, c.y + r * 0.15), egui::pos2(c.x + r * 0.5, c.y + r * 0.15)], st); painter.line_segment([egui::pos2(c.x + r * 0.5, c.y + r * 0.15), egui::pos2(c.x + r * 0.75, c.y + r * 0.85)], st); }
        "text" => { painter.line_segment([egui::pos2(c.x - r, c.y - r * 0.6), egui::pos2(c.x + r, c.y - r * 0.6)], st); painter.line_segment([egui::pos2(c.x - r, c.y), egui::pos2(c.x + r, c.y)], st); painter.line_segment([egui::pos2(c.x - r, c.y + r * 0.6), egui::pos2(c.x + r * 0.3, c.y + r * 0.6)], st); }
        "code" => { painter.line_segment([egui::pos2(c.x - r * 0.35, c.y - r * 0.65), egui::pos2(c.x - r, c.y)], st); painter.line_segment([egui::pos2(c.x - r, c.y), egui::pos2(c.x - r * 0.35, c.y + r * 0.65)], st); painter.line_segment([egui::pos2(c.x + r * 0.35, c.y - r * 0.65), egui::pos2(c.x + r, c.y)], st); painter.line_segment([egui::pos2(c.x + r, c.y), egui::pos2(c.x + r * 0.35, c.y + r * 0.65)], st); painter.line_segment([egui::pos2(c.x + r * 0.2, c.y - r * 0.8), egui::pos2(c.x - r * 0.2, c.y + r * 0.8)], st); }
        "box" => { painter.rect_stroke(egui::Rect::from_center_size(c, Vec2::splat(r * 1.5)), CornerRadius::same(3), st, egui::StrokeKind::Inside); }
        "image" => { painter.rect_stroke(egui::Rect::from_center_size(c, Vec2::new(r * 2.0, r * 1.6)), CornerRadius::same(2), st, egui::StrokeKind::Inside); painter.circle_filled(egui::pos2(c.x - r * 0.4, c.y - r * 0.35), r * 0.18, color); painter.line_segment([egui::pos2(c.x - r * 0.8, c.y + r * 0.5), egui::pos2(c.x - r * 0.1, c.y - r * 0.1)], st); painter.line_segment([egui::pos2(c.x - r * 0.1, c.y - r * 0.1), egui::pos2(c.x + r * 0.8, c.y + r * 0.5)], st); }
        "audio" => { painter.line_segment([egui::pos2(c.x - r * 0.5, c.y - r * 0.25), egui::pos2(c.x - r * 0.5, c.y + r * 0.25)], st); painter.line_segment([egui::pos2(c.x - r * 0.5, c.y - r * 0.25), egui::pos2(c.x + r * 0.1, c.y - r * 0.5)], st); painter.line_segment([egui::pos2(c.x + r * 0.1, c.y - r * 0.5), egui::pos2(c.x + r * 0.1, c.y + r * 0.5)], st); painter.line_segment([egui::pos2(c.x - r * 0.5, c.y + r * 0.25), egui::pos2(c.x + r * 0.1, c.y + r * 0.5)], st); painter.circle_stroke(egui::pos2(c.x - r * 0.65, c.y + r * 0.55), r * 0.28, st); }
        _ => { painter.circle_stroke(c, r * 0.7, st); }
    }
}

fn icon_button(ui: &mut egui::Ui, icon: &str, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(42.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    if resp.hovered() || active {
        painter.circle_filled(rect.center(), 20.0, if active { Color32::from_rgb(232, 240, 254) } else { Color32::from_rgb(232, 234, 237) });
    }
    paint_icon(&painter, rect, icon, if active { BLUE } else { MUTED });
    resp
}

fn tool_button(ui: &mut egui::Ui, icon: &str, label: &str, active: bool) -> egui::Response {
    let text_w = label.chars().count() as f32 * 7.5;
    let w = 28.0 + text_w + 12.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 36.0), egui::Sense::click());
    let painter = ui.painter_at(rect);
    if active { painter.rect_filled(rect, CornerRadius::same(14), Color32::from_rgb(232, 240, 254)); }
    else if resp.hovered() { painter.rect_filled(rect, CornerRadius::same(14), Color32::from_rgb(240, 242, 245)); }
    let col = if active { BLUE } else { MUTED };
    paint_icon(&painter, egui::Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(24.0)), icon, col);
    painter.text(egui::pos2(rect.left() + 32.0, rect.center().y), egui::Align2::LEFT_CENTER, label, FontId::proportional(13.0), col);
    resp
}

fn paint_empty_art(painter: &egui::Painter, center: egui::Pos2) {
    // Keep-style colorful empty illustration: purple card + blue tab + yellow strip.
    let card = |min: egui::Pos2, size: Vec2, color: Color32, radius: u8| {
        painter.rect_filled(egui::Rect::from_min_size(min, size), CornerRadius::same(radius), color);
        painter.rect_stroke(egui::Rect::from_min_size(min, size), CornerRadius::same(radius), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 18)), egui::StrokeKind::Inside);
    };
    let x = center.x;
    let y = center.y;
    card(egui::pos2(x - 128.0, y - 66.0), Vec2::new(180.0, 126.0), Color32::from_rgb(211, 191, 219), 10);
    card(egui::pos2(x + 44.0, y + 2.0), Vec2::new(86.0, 84.0), Color32::from_rgb(211, 227, 253), 10);
    card(egui::pos2(x - 144.0, y + 68.0), Vec2::new(276.0, 46.0), Color32::from_rgb(255, 248, 185), 10);
    let line = Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(80, 60, 100, 90));
    for i in 0..3 {
        let yy = y - 36.0 + i as f32 * 20.0;
        painter.line_segment([egui::pos2(x - 108.0, yy), egui::pos2(x - 108.0 + 120.0 - i as f32 * 18.0, yy)], line);
    }
    let bar = Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(80, 90, 130, 80));
    painter.line_segment([egui::pos2(x + 58.0, y + 30.0), egui::pos2(x + 112.0, y + 30.0)], bar);
    painter.line_segment([egui::pos2(x + 58.0, y + 46.0), egui::pos2(x + 96.0, y + 46.0)], bar);
    painter.line_segment([egui::pos2(x - 120.0, y + 91.0), egui::pos2(x - 20.0, y + 91.0)], Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(120, 100, 40, 85)));
}

fn load_notes(path: &Path) -> Vec<Note> {
    fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<StoreFile>(&t).ok()).map(|f| f.notes).unwrap_or_default()
}
fn load_settings(path: &Path) -> Settings {
    fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()).unwrap_or_default()
}
fn short_date(ms: i64) -> String {
    let days = ((now_ms() - ms).max(0)) / 86_400_000;
    if days == 0 { "today".into() } else if days == 1 { "yesterday".into() } else { format!("{}d ago", days) }
}
fn now_ms() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
fn new_id(now: i64) -> String { format!("n-{}-{}", now, (now * 7919) % 100000) }

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: android_activity::AndroidApp) {
    let dir = app.internal_data_path().map(|p| p.to_path_buf()).unwrap_or_else(std::env::temp_dir);
    let options = eframe::NativeOptions { android_app: Some(app), renderer: eframe::Renderer::Glow, ..Default::default() };
    let _ = eframe::run_native("Folio Rust", options, Box::new(move |cc| Ok(Box::new(FolioApp::new(cc, dir)))));
}
