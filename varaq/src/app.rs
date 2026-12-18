//! Varaq interfeysi: asboblar paneli, sahifa eskizlari, asosiy ko'rish oynasi,
//! qidiruv va dialoglar.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, ColorImage, CornerRadius, Id, Key, KeyboardShortcut, Modifiers, Pos2,
    Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2,
};
use pdfium_render::prelude::Pdfium;

use crate::document::{Document, NormRect, OpenError, SearchHit};

const MIN_ZOOM: f32 = 0.1;
const MAX_ZOOM: f32 = 8.0;
const PAGE_GAP: f32 = 16.0;
const VIEW_MARGIN: f32 = 24.0;
const THUMB_WIDTH: f32 = 110.0;
/// Bitta kadrda render qilinadigan sahifalar soni: UI qotib qolmasligi uchun.
const RENDERS_PER_FRAME: usize = 2;

const BG_COLOR: Color32 = Color32::from_rgb(0x3a, 0x3d, 0x42);
const ACCENT: Color32 = Color32::from_rgb(0x2f, 0x7d, 0xf6);
const HIT_COLOR: Color32 = Color32::from_rgba_premultiplied(120, 100, 0, 90);
const HIT_CURRENT: Color32 = Color32::from_rgba_premultiplied(180, 80, 0, 130);

const SC_OPEN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
const SC_SAVE: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
const SC_SAVE_AS: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::S);
const SC_UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const SC_REDO: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
const SC_REDO_Y: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);
const SC_FIND: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
const SC_ZOOM_IN: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Equals);
const SC_ZOOM_IN_PLUS: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Plus);
const SC_ZOOM_OUT: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Minus);
const SC_ZOOM_RESET: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Num0);

/// Menyu ichida tanlangan, menyu yopilgandan keyin bajariladigan amal.
type Deferred = Box<dyn FnOnce(&mut VaraqApp)>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Select,
    Highlight,
}

/// Saqlanmagan o'zgarishlar bo'lsa, tasdiqdan keyin bajariladigan amal.
enum PendingAction {
    Open(PathBuf),
    Close,
    Quit,
}

struct PasswordPrompt {
    path: PathBuf,
    input: String,
    wrong: bool,
}

#[derive(Default)]
struct SearchState {
    open: bool,
    focus: bool,
    query: String,
    match_case: bool,
    hits: Vec<SearchHit>,
    current: usize,
    /// Natijalar qaysi so'rov va hujjat versiyasi uchun hisoblangan.
    done_for: Option<(String, bool, u64)>,
}

/// Render qilingan sahifalar uchun GPU tekstura keshi.
#[derive(Default)]
struct TextureCache {
    revision: u64,
    entries: HashMap<usize, (u32, TextureHandle)>,
}

impl TextureCache {
    fn sync(&mut self, revision: u64) {
        if self.revision != revision {
            self.entries.clear();
            self.revision = revision;
        }
    }

    fn retain_near(&mut self, visible: &[usize], radius: usize) {
        if visible.is_empty() {
            return;
        }
        let lo = visible
            .iter()
            .min()
            .copied()
            .unwrap_or(0)
            .saturating_sub(radius);
        let hi = visible.iter().max().copied().unwrap_or(0) + radius;
        self.entries.retain(|&page, _| page >= lo && page <= hi);
    }
}

struct Status {
    text: String,
    error: bool,
    at: Instant,
}

pub struct VaraqApp {
    pdfium: &'static Pdfium,
    doc: Option<Document>,
    zoom: f32,
    fit_width: bool,
    current_page: usize,
    page_input: String,
    scroll_to_page: Option<usize>,
    /// Qidiruv natijasiga o'tishda aynan shu joyni ko'rsatish uchun.
    scroll_to_norm_y: Option<f32>,
    view_cache: TextureCache,
    thumb_cache: TextureCache,
    show_thumbs: bool,
    tool: Tool,
    drag: Option<(usize, Pos2)>,
    search: SearchState,
    status: Option<Status>,
    password: Option<PasswordPrompt>,
    confirm: Option<PendingAction>,
    allow_close: bool,
    renders_left: usize,
}

impl VaraqApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        pdfium: &'static Pdfium,
        initial: Option<PathBuf>,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        // Ctrl+g'ildirak hujjatni kattalashtirishi kerak, butun UI'ni emas.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        ctx.set_visuals(egui::Visuals::dark());

        let mut app = Self {
            pdfium,
            doc: None,
            zoom: 1.0,
            fit_width: true,
            current_page: 0,
            page_input: "1".into(),
            scroll_to_page: None,
            scroll_to_norm_y: None,
            view_cache: TextureCache::default(),
            thumb_cache: TextureCache::default(),
            show_thumbs: true,
            tool: Tool::Select,
            drag: None,
            search: SearchState::default(),
            status: None,
            password: None,
            confirm: None,
            allow_close: false,
            renders_left: RENDERS_PER_FRAME,
        };
        if let Some(path) = initial {
            app.open_path(path, None);
        }
        app
    }

    // ------------------------------------------------------------- yordamchi

    fn info(&mut self, text: impl Into<String>) {
        self.status = Some(Status {
            text: text.into(),
            error: false,
            at: Instant::now(),
        });
    }

    fn error(&mut self, text: impl Into<String>) {
        self.status = Some(Status {
            text: text.into(),
            error: true,
            at: Instant::now(),
        });
    }

    fn report<T>(&mut self, result: anyhow::Result<T>, ok: &str) -> Option<T> {
        match result {
            Ok(v) => {
                if !ok.is_empty() {
                    self.info(ok);
                }
                Some(v)
            }
            Err(e) => {
                self.error(format!("{e:#}"));
                None
            }
        }
    }

    fn is_dirty(&self) -> bool {
        self.doc.as_ref().is_some_and(Document::is_dirty)
    }

    fn go_to_page(&mut self, page: usize) {
        if let Some(doc) = &self.doc {
            let page = page.min(doc.page_count().saturating_sub(1));
            self.current_page = page;
            self.page_input = (page + 1).to_string();
            self.scroll_to_page = Some(page);
            self.scroll_to_norm_y = None;
        }
    }

    // ---------------------------------------------------------- fayl amallari

    fn request(&mut self, action: PendingAction) {
        if self.is_dirty() {
            self.confirm = Some(action);
        } else {
            self.perform(action);
        }
    }

    fn perform(&mut self, action: PendingAction) {
        match action {
            PendingAction::Open(path) => self.open_path(path, None),
            PendingAction::Close => {
                self.doc = None;
                self.search = SearchState::default();
            }
            PendingAction::Quit => self.allow_close = true,
        }
    }

    fn open_dialog(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF hujjat", &["pdf", "PDF"])
            .pick_file()
        {
            self.request(PendingAction::Open(path));
        }
    }

    fn open_path(&mut self, path: PathBuf, password: Option<&str>) {
        match Document::open(self.pdfium, &path, password) {
            Ok(doc) => {
                let pages = doc.page_count();
                self.doc = Some(doc);
                self.current_page = 0;
                self.page_input = "1".into();
                self.scroll_to_page = Some(0);
                self.fit_width = true;
                self.search.hits.clear();
                self.search.done_for = None;
                self.password = None;
                self.info(format!("Ochildi: {} ({pages} sahifa)", path.display()));
            }
            Err(OpenError::NeedsPassword) => {
                let wrong = password.is_some();
                self.password = Some(PasswordPrompt {
                    path,
                    input: String::new(),
                    wrong,
                });
            }
            Err(e) => self.error(e.to_string()),
        }
    }

    fn save(&mut self) {
        let Some(doc) = &mut self.doc else { return };
        if doc.path().is_none() {
            return self.save_as();
        }
        let r = doc.save();
        self.report(r, "Saqlandi");
    }

    fn save_as(&mut self) {
        let Some(doc) = &mut self.doc else { return };
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF hujjat", &["pdf"])
            .set_file_name(doc.title())
            .save_file()
        else {
            return;
        };
        let path = ensure_pdf_extension(path);
        let r = doc.save_as(&path);
        self.report(r, &format!("Saqlandi: {}", path.display()));
    }

    fn insert_pdf(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF hujjat", &["pdf", "PDF"])
            .pick_file()
        else {
            return;
        };
        let at = self.current_page + 1;
        let Some(doc) = &mut self.doc else { return };
        let r = doc.insert_from_file(&path, at);
        if let Some(n) = self.report(r, "") {
            self.info(format!("{n} sahifa qo'shildi"));
            self.go_to_page(at);
        }
    }

    fn extract_page(&mut self, page: usize) {
        let Some(doc) = &self.doc else { return };
        let stem = doc.title().trim_end_matches(".pdf").to_owned();
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF hujjat", &["pdf"])
            .set_file_name(format!("{stem}-sahifa-{}.pdf", page + 1))
            .save_file()
        else {
            return;
        };
        let path = ensure_pdf_extension(path);
        let r = doc.extract_pages(&[page], &path);
        self.report(r, &format!("Sahifa ajratib olindi: {}", path.display()));
    }

    fn copy_page_text(&mut self, ctx: &egui::Context, page: usize) {
        let Some(doc) = &self.doc else { return };
        let r = doc.page_text(page);
        if let Some(text) = self.report(r, "Sahifa matni nusxalandi") {
            ctx.copy_text(text);
        }
    }

    // ------------------------------------------------------ sahifa amallari

    fn page_op(&mut self, f: impl FnOnce(&mut Document) -> anyhow::Result<()>, ok: &str) {
        let Some(doc) = &mut self.doc else { return };
        let r = f(doc);
        self.report(r, ok);
        if let Some(doc) = &self.doc {
            let last = doc.page_count().saturating_sub(1);
            if self.current_page > last {
                self.current_page = last;
            }
            self.page_input = (self.current_page + 1).to_string();
        }
    }

    fn rotate(&mut self, page: usize, turns: i32) {
        self.page_op(|d| d.rotate(page, turns), "");
    }

    fn delete_page(&mut self, page: usize) {
        self.page_op(
            |d| d.delete_page(page),
            &format!("{}-sahifa o'chirildi", page + 1),
        );
    }

    fn move_page(&mut self, from: usize, to: usize) {
        self.page_op(|d| d.move_page(from, to), "");
        self.go_to_page(to);
    }

    fn insert_blank(&mut self, after: usize) {
        self.page_op(|d| d.insert_blank_page(after), "Bo'sh sahifa qo'shildi");
    }

    fn undo(&mut self) {
        self.page_op(Document::undo, "");
    }

    fn redo(&mut self) {
        self.page_op(Document::redo, "");
    }

    // --------------------------------------------------------------- qidiruv

    fn run_search_if_needed(&mut self) {
        let Some(doc) = &self.doc else { return };
        let key = (
            self.search.query.clone(),
            self.search.match_case,
            doc.revision(),
        );
        if self.search.done_for.as_ref() == Some(&key) {
            return;
        }
        self.search.hits = doc.search(&self.search.query, self.search.match_case);
        self.search.done_for = Some(key);
        // Joriy sahifadan keyingi birinchi natijadan boshlaymiz.
        self.search.current = self
            .search
            .hits
            .iter()
            .position(|h| h.page >= self.current_page)
            .unwrap_or(0);
        self.show_current_hit();
    }

    fn step_hit(&mut self, forward: bool) {
        let n = self.search.hits.len();
        if n == 0 {
            return;
        }
        self.search.current = if forward {
            (self.search.current + 1) % n
        } else {
            (self.search.current + n - 1) % n
        };
        self.show_current_hit();
    }

    fn show_current_hit(&mut self) {
        if let Some(hit) = self.search.hits.get(self.search.current) {
            let page = hit.page;
            let y = hit.rects.first().map(|r| r.min_y).unwrap_or(0.0);
            self.current_page = page;
            self.page_input = (page + 1).to_string();
            self.scroll_to_page = Some(page);
            self.scroll_to_norm_y = Some(y);
        }
    }

    fn highlight_hits(&mut self) {
        let Some(doc) = &mut self.doc else { return };
        let mut by_page: HashMap<usize, Vec<NormRect>> = HashMap::new();
        for hit in &self.search.hits {
            by_page
                .entry(hit.page)
                .or_default()
                .extend(hit.rects.iter().copied());
        }
        let mut pages: Vec<_> = by_page.into_iter().collect();
        pages.sort_by_key(|(p, _)| *p);
        let count = pages.len();
        let mut result = Ok(());
        for (page, rects) in pages {
            if let Err(e) = doc.add_highlight(page, &rects) {
                result = Err(e);
                break;
            }
        }
        self.report(result, &format!("{count} sahifada natijalar belgilandi"));
    }

    // -------------------------------------------------------------- kiritish

    fn handle_input(&mut self, ctx: &egui::Context) {
        // Fayllarni oynaga tashlab ochish.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if let Some(path) = dropped.into_iter().find(|p| is_pdf(p)) {
            self.request(PendingAction::Open(path));
        }

        // Oynani yopish: saqlanmagan o'zgarishlar bo'lsa, so'raymiz.
        if ctx.input(|i| i.viewport().close_requested()) && self.is_dirty() && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm = Some(PendingAction::Quit);
        }
        if self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        if self.password.is_some() || self.confirm.is_some() {
            return;
        }

        let sc = |s: &KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(s));
        // Uzunroq kombinatsiyalar birinchi tekshiriladi.
        if sc(&SC_SAVE_AS) {
            self.save_as();
        } else if sc(&SC_SAVE) {
            self.save();
        }
        if sc(&SC_OPEN) {
            self.open_dialog();
        }
        if sc(&SC_REDO) || sc(&SC_REDO_Y) {
            self.redo();
        } else if sc(&SC_UNDO) {
            self.undo();
        }
        if sc(&SC_FIND) && self.doc.is_some() {
            self.search.open = true;
            self.search.focus = true;
        }
        if sc(&SC_ZOOM_IN) || sc(&SC_ZOOM_IN_PLUS) {
            self.set_zoom(self.zoom * 1.25);
        }
        if sc(&SC_ZOOM_OUT) {
            self.set_zoom(self.zoom / 1.25);
        }
        if sc(&SC_ZOOM_RESET) {
            self.set_zoom(1.0);
        }

        // Ctrl+g'ildirak yoki sensorli panelda chimchilash.
        let zoom_delta = ctx.input(|i| i.zoom_delta());
        if (zoom_delta - 1.0).abs() > f32::EPSILON {
            self.set_zoom(self.zoom * zoom_delta);
        }

        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let pressed = |k: Key| ctx.input(|i| i.key_pressed(k));
        if pressed(Key::PageDown) {
            self.go_to_page(self.current_page + 1);
        }
        if pressed(Key::PageUp) {
            self.go_to_page(self.current_page.saturating_sub(1));
        }
        if pressed(Key::Home) {
            self.go_to_page(0);
        }
        if pressed(Key::End) {
            self.go_to_page(usize::MAX);
        }
        if pressed(Key::Escape) {
            if self.search.open {
                self.search.open = false;
            } else {
                self.tool = Tool::Select;
            }
        }
    }

    fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.fit_width = false;
        // Kattalashtirgandan keyin ham joriy sahifada qolamiz.
        self.scroll_to_page = Some(self.current_page);
    }

    // ------------------------------------------------------------------ UI

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let has_doc = self.doc.is_some();
        let can_undo = self.doc.as_ref().is_some_and(Document::can_undo);
        let can_redo = self.doc.as_ref().is_some_and(Document::can_redo);
        let page_count = self.doc.as_ref().map_or(0, Document::page_count);

        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Fayl", |ui| {
                if ui
                    .add(
                        egui::Button::new("Ochish…")
                            .shortcut_text(ui.ctx().format_shortcut(&SC_OPEN)),
                    )
                    .clicked()
                {
                    self.open_dialog();
                }
                ui.add_enabled_ui(has_doc, |ui| {
                    if ui
                        .add(
                            egui::Button::new("Saqlash")
                                .shortcut_text(ui.ctx().format_shortcut(&SC_SAVE)),
                        )
                        .clicked()
                    {
                        self.save();
                    }
                    if ui
                        .add(
                            egui::Button::new("Boshqa nomda saqlash…")
                                .shortcut_text(ui.ctx().format_shortcut(&SC_SAVE_AS)),
                        )
                        .clicked()
                    {
                        self.save_as();
                    }
                    ui.separator();
                    if ui.button("Boshqa PDF'ni qo'shish…").clicked() {
                        self.insert_pdf();
                    }
                    if ui.button("Joriy sahifani alohida saqlash…").clicked() {
                        self.extract_page(self.current_page);
                    }
                    ui.separator();
                    if ui.button("Yopish").clicked() {
                        self.request(PendingAction::Close);
                    }
                });
                ui.separator();
                if ui.button("Chiqish").clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.add_enabled_ui(has_doc, |ui| {
                ui.menu_button("Tahrirlash", |ui| {
                    if ui
                        .add_enabled(
                            can_undo,
                            egui::Button::new("Bekor qilish")
                                .shortcut_text(ui.ctx().format_shortcut(&SC_UNDO)),
                        )
                        .clicked()
                    {
                        self.undo();
                    }
                    if ui
                        .add_enabled(
                            can_redo,
                            egui::Button::new("Qaytarish")
                                .shortcut_text(ui.ctx().format_shortcut(&SC_REDO)),
                        )
                        .clicked()
                    {
                        self.redo();
                    }
                    ui.separator();
                    if ui
                        .add(
                            egui::Button::new("Qidirish")
                                .shortcut_text(ui.ctx().format_shortcut(&SC_FIND)),
                        )
                        .clicked()
                    {
                        self.search.open = true;
                        self.search.focus = true;
                    }
                    if ui.button("Sahifa matnini nusxalash").clicked() {
                        let ctx = ui.ctx().clone();
                        self.copy_page_text(&ctx, self.current_page);
                    }
                });
                ui.menu_button("Sahifa", |ui| {
                    let p = self.current_page;
                    if ui.button("Chapga burish").clicked() {
                        self.rotate(p, -1);
                    }
                    if ui.button("O'ngga burish").clicked() {
                        self.rotate(p, 1);
                    }
                    ui.separator();
                    if ui
                        .add_enabled(p > 0, egui::Button::new("Yuqoriga surish"))
                        .clicked()
                    {
                        self.move_page(p, p - 1);
                    }
                    if ui
                        .add_enabled(p + 1 < page_count, egui::Button::new("Pastga surish"))
                        .clicked()
                    {
                        self.move_page(p, p + 1);
                    }
                    ui.separator();
                    if ui.button("Bo'sh sahifa qo'shish").clicked() {
                        self.insert_blank(p);
                    }
                    if ui
                        .add_enabled(page_count > 1, egui::Button::new("Sahifani o'chirish"))
                        .clicked()
                    {
                        self.delete_page(p);
                    }
                });
                ui.menu_button("Ko'rinish", |ui| {
                    ui.checkbox(&mut self.show_thumbs, "Sahifa eskizlari");
                    ui.separator();
                    if ui.button("Kattalashtirish").clicked() {
                        self.set_zoom(self.zoom * 1.25);
                    }
                    if ui.button("Kichiklashtirish").clicked() {
                        self.set_zoom(self.zoom / 1.25);
                    }
                    if ui.button("Haqiqiy o'lcham (100%)").clicked() {
                        self.set_zoom(1.0);
                    }
                    if ui.button("Kenglik bo'yicha").clicked() {
                        self.fit_width = true;
                    }
                });
            });
        });

        ui.add_space(2.0);
        ui.horizontal(|ui| {
            if ui
                .button("📂 Ochish")
                .on_hover_text("PDF faylni ochish")
                .clicked()
            {
                self.open_dialog();
            }
            ui.add_enabled_ui(has_doc, |ui| {
                if ui.button("💾 Saqlash").clicked() {
                    self.save();
                }
                ui.separator();
                if ui
                    .add_enabled(can_undo, egui::Button::new("⟲"))
                    .on_hover_text("Bekor qilish")
                    .clicked()
                {
                    self.undo();
                }
                if ui
                    .add_enabled(can_redo, egui::Button::new("⟳"))
                    .on_hover_text("Qaytarish")
                    .clicked()
                {
                    self.redo();
                }
                ui.separator();

                // Sahifalar bo'ylab harakat.
                if ui.button("◀").on_hover_text("Oldingi sahifa").clicked() {
                    self.go_to_page(self.current_page.saturating_sub(1));
                }
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.page_input)
                        .desired_width(36.0)
                        .align(egui::Align2::CENTER_CENTER),
                );
                if resp.lost_focus()
                    && ui.input(|i| i.key_pressed(Key::Enter))
                    && let Ok(n) = self.page_input.trim().parse::<usize>()
                {
                    self.go_to_page(n.saturating_sub(1));
                }
                if !resp.has_focus() {
                    self.page_input = (self.current_page + 1).to_string();
                }
                ui.label(format!("/ {page_count}"));
                if ui.button("▶").on_hover_text("Keyingi sahifa").clicked() {
                    self.go_to_page(self.current_page + 1);
                }
                ui.separator();

                // Masshtab.
                if ui.button("−").on_hover_text("Kichiklashtirish").clicked() {
                    self.set_zoom(self.zoom / 1.25);
                }
                ui.label(format!("{:.0}%", self.zoom * 100.0));
                if ui.button("+").on_hover_text("Kattalashtirish").clicked() {
                    self.set_zoom(self.zoom * 1.25);
                }
                if ui
                    .selectable_label(self.fit_width, "↔ Kenglik")
                    .on_hover_text("Sahifani oyna kengligiga moslash")
                    .clicked()
                {
                    self.fit_width = true;
                }
                ui.separator();

                // Sahifa amallari.
                let p = self.current_page;
                if ui
                    .button("↺")
                    .on_hover_text("Sahifani chapga burish")
                    .clicked()
                {
                    self.rotate(p, -1);
                }
                if ui
                    .button("↻")
                    .on_hover_text("Sahifani o'ngga burish")
                    .clicked()
                {
                    self.rotate(p, 1);
                }
                if ui
                    .add_enabled(page_count > 1, egui::Button::new("🗑"))
                    .on_hover_text("Sahifani o'chirish")
                    .clicked()
                {
                    self.delete_page(p);
                }
                if ui
                    .button("➕ PDF")
                    .on_hover_text("Boshqa PDF sahifalarini shu joyga qo'shish")
                    .clicked()
                {
                    self.insert_pdf();
                }
                ui.separator();

                // Asboblar.
                ui.selectable_value(&mut self.tool, Tool::Select, "🖐 Tanlash");
                ui.selectable_value(&mut self.tool, Tool::Highlight, "🖍 Belgilash")
                    .on_hover_text(
                        "Sahifada sohani sichqoncha bilan chizib, sariq marker bilan belgilang",
                    );
                ui.separator();
                if ui
                    .selectable_label(self.search.open, "🔍 Qidirish")
                    .clicked()
                {
                    self.search.open = !self.search.open;
                    self.search.focus = self.search.open;
                }
            });
        });
        ui.add_space(2.0);
    }

    fn search_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Qidirish:");
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.search.query)
                    .hint_text("Matnni kiriting…")
                    .desired_width(260.0),
            );
            if self.search.focus {
                resp.request_focus();
                self.search.focus = false;
            }
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.checkbox(&mut self.search.match_case, "Aa")
                .on_hover_text("Katta-kichik harflarni farqlash");

            if enter {
                let fresh = self.search.done_for.as_ref().is_none_or(|(q, c, _)| {
                    q != &self.search.query || *c != self.search.match_case
                });
                if fresh {
                    self.run_search_if_needed();
                } else {
                    let back = ui.input(|i| i.modifiers.shift);
                    self.step_hit(!back);
                }
                resp.request_focus();
            }
            if ui.button("Topish").clicked() {
                self.run_search_if_needed();
            }
            let n = self.search.hits.len();
            if ui.add_enabled(n > 0, egui::Button::new("▲")).clicked() {
                self.step_hit(false);
            }
            if ui.add_enabled(n > 0, egui::Button::new("▼")).clicked() {
                self.step_hit(true);
            }
            if self.search.done_for.is_some() {
                if n == 0 {
                    ui.colored_label(Color32::from_rgb(230, 120, 120), "Topilmadi");
                } else {
                    ui.label(format!("{} / {n}", self.search.current + 1));
                    if ui.button("🖍 Hammasini belgilash").clicked() {
                        self.highlight_hits();
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui.button("✖").clicked() {
                    self.search.open = false;
                }
            });
        });
        // Hujjat o'zgarsa, natijalarni qayta hisoblaymiz.
        if let (Some(doc), Some((_, _, rev))) = (&self.doc, &self.search.done_for)
            && doc.revision() != *rev
        {
            self.run_search_if_needed();
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(doc) = &self.doc {
                let (w, h) = doc.page_size(self.current_page);
                ui.label(format!(
                    "Sahifa {} / {}   ·   {:.0} × {:.0} mm",
                    self.current_page + 1,
                    doc.page_count(),
                    w / 72.0 * 25.4,
                    h / 72.0 * 25.4
                ));
                if doc.is_dirty() {
                    ui.label("·");
                    ui.colored_label(Color32::from_rgb(240, 190, 90), "Saqlanmagan o'zgarishlar");
                }
            } else {
                ui.label("Hujjat ochilmagan");
            }
            if let Some(status) = &self.status
                && status.at.elapsed() < Duration::from_secs(8)
            {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let color = if status.error {
                        Color32::from_rgb(240, 110, 110)
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.colored_label(color, &status.text);
                });
            }
        });
    }

    fn thumbnails(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = &self.doc else { return };
        self.thumb_cache.sync(doc.revision());
        let count = doc.page_count();
        let ppp = ui.ctx().pixels_per_point();

        let mut action: Option<Deferred> = None;
        let mut clicked = None;
        let mut visible = Vec::new();

        // Har bir eskiz balandligi: rasm + raqam uchun joy.
        let heights: Vec<f32> = (0..count)
            .map(|i| {
                let (w, h) = doc.page_size(i);
                THUMB_WIDTH * h / w.max(1.0) + 28.0
            })
            .collect();
        let total: f32 = heights.iter().sum::<f32>() + 8.0;

        let scroll_target = self.scroll_to_page;
        let mut area = egui::ScrollArea::vertical()
            .id_salt("thumbs")
            .auto_shrink([false, false]);
        if let Some(target) = scroll_target {
            // Joriy sahifa eskizini ko'rinadigan joyga keltiramiz.
            let y: f32 = heights[..target.min(count)].iter().sum();
            let view_h = ui.available_height();
            let current = ui
                .ctx()
                .data(|d| d.get_temp::<f32>(Id::unique("thumbs_offset")))
                .unwrap_or(0.0);
            if y < current || y + heights.get(target).copied().unwrap_or(0.0) > current + view_h {
                area = area.vertical_scroll_offset((y - 20.0).max(0.0));
            }
        }

        let output = area.show_viewport(ui, |ui, viewport| {
            let width = ui.available_width();
            let (full, _) = ui.allocate_exact_size(Vec2::new(width, total), Sense::hover());
            let mut y = full.top() + 4.0;
            for (i, h) in heights.iter().copied().enumerate() {
                let slot = Rect::from_min_size(Pos2::new(full.left(), y), Vec2::new(width, h));
                y += h;
                if slot.max.y < full.top() + viewport.min.y
                    || slot.min.y > full.top() + viewport.max.y
                {
                    continue;
                }
                visible.push(i);
                let img_h = h - 28.0;
                let img = Rect::from_min_size(
                    Pos2::new(slot.center().x - THUMB_WIDTH / 2.0, slot.top() + 6.0),
                    Vec2::new(THUMB_WIDTH, img_h),
                );
                let resp = ui.interact(slot, ui.scope_id().with(("thumb", i)), Sense::click());
                let selected = i == self.current_page;
                if selected {
                    ui.painter().rect_filled(
                        slot.shrink(2.0),
                        CornerRadius::same(4),
                        ACCENT.gamma_multiply(0.35),
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(
                        slot.shrink(2.0),
                        CornerRadius::same(4),
                        Color32::from_white_alpha(12),
                    );
                }
                let px_w = (THUMB_WIDTH * ppp).round() as u32;
                let px_h = (img_h * ppp).round() as u32;
                draw_page(
                    ui,
                    doc,
                    &mut self.thumb_cache,
                    i,
                    img,
                    px_w,
                    px_h,
                    &mut self.renders_left,
                );
                ui.painter().text(
                    Pos2::new(slot.center().x, img.bottom() + 11.0),
                    egui::Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    egui::FontId::proportional(12.0),
                    if selected {
                        Color32::WHITE
                    } else {
                        Color32::GRAY
                    },
                );
                if resp.clicked() {
                    clicked = Some(i);
                }
                resp.context_menu(|ui| {
                    if ui.button("Chapga burish").clicked() {
                        action = Some(Box::new(move |s: &mut Self| s.rotate(i, -1)));
                    }
                    if ui.button("O'ngga burish").clicked() {
                        action = Some(Box::new(move |s: &mut Self| s.rotate(i, 1)));
                    }
                    ui.separator();
                    if ui
                        .add_enabled(i > 0, egui::Button::new("Yuqoriga surish"))
                        .clicked()
                    {
                        action = Some(Box::new(move |s: &mut Self| s.move_page(i, i - 1)));
                    }
                    if ui
                        .add_enabled(i + 1 < count, egui::Button::new("Pastga surish"))
                        .clicked()
                    {
                        action = Some(Box::new(move |s: &mut Self| s.move_page(i, i + 1)));
                    }
                    ui.separator();
                    if ui.button("Keyin bo'sh sahifa qo'shish").clicked() {
                        action = Some(Box::new(move |s: &mut Self| s.insert_blank(i)));
                    }
                    if ui.button("Alohida PDF qilib saqlash…").clicked() {
                        action = Some(Box::new(move |s: &mut Self| s.extract_page(i)));
                    }
                    ui.separator();
                    if ui
                        .add_enabled(count > 1, egui::Button::new("O'chirish"))
                        .clicked()
                    {
                        action = Some(Box::new(move |s: &mut Self| s.delete_page(i)));
                    }
                });
            }
        });
        ui.ctx().data_mut(|d| {
            d.insert_temp(Id::unique("thumbs_offset"), output.state.clamped_offset().y)
        });
        self.thumb_cache.retain_near(&visible, 20);

        if let Some(i) = clicked {
            self.go_to_page(i);
        }
        if let Some(f) = action {
            f(self);
        }
    }

    fn page_view(&mut self, ui: &mut egui::Ui) {
        let Some(doc) = &self.doc else {
            self.welcome(ui);
            return;
        };
        self.view_cache.sync(doc.revision());
        let count = doc.page_count();
        let ppp = ui.ctx().pixels_per_point();

        // "Kenglik bo'yicha" rejimida masshtab oyna kengligidan hisoblanadi.
        let avail_w = ui.available_width() - 2.0 * VIEW_MARGIN - 16.0;
        let max_page_w = (0..count)
            .map(|i| doc.page_size(i).0)
            .fold(1.0_f32, f32::max);
        if self.fit_width && avail_w > 50.0 {
            self.zoom = (avail_w / max_page_w).clamp(MIN_ZOOM, MAX_ZOOM);
        }
        let zoom = self.zoom;

        // Sahifalarning vertikal joylashuvi.
        let mut tops = Vec::with_capacity(count);
        let mut y = VIEW_MARGIN;
        for i in 0..count {
            tops.push(y);
            y += doc.page_size(i).1 * zoom + PAGE_GAP;
        }
        let total_h = y - PAGE_GAP + VIEW_MARGIN;
        let total_w = max_page_w * zoom + 2.0 * VIEW_MARGIN;

        let mut area = egui::ScrollArea::both()
            .id_salt("pages")
            .auto_shrink([false, false]);
        if let Some(page) = self.scroll_to_page.take() {
            let page = page.min(count.saturating_sub(1));
            let extra = self
                .scroll_to_norm_y
                .take()
                .map(|ny| (ny * doc.page_size(page).1 * zoom - 80.0).max(0.0))
                .unwrap_or(0.0);
            area = area.vertical_scroll_offset((tops[page] - VIEW_MARGIN / 2.0 + extra).max(0.0));
        }

        let tool = self.tool;
        let mut new_current = None;
        let mut finished_drag: Option<(usize, NormRect)> = None;
        let mut visible = Vec::new();
        let hits = &self.search.hits;
        let current_hit = self.search.current;
        let search_open = self.search.open;

        egui::Frame::new().fill(BG_COLOR).show(ui, |ui| {
            area.show_viewport(ui, |ui, viewport| {
                let width = ui.available_width().max(total_w);
                let (full, _) = ui.allocate_exact_size(Vec2::new(width, total_h), Sense::hover());
                let probe_y = viewport.min.y + viewport.height() * 0.35;

                for (i, &top) in tops.iter().enumerate() {
                    let (pw, ph) = doc.page_size(i);
                    let size = Vec2::new(pw * zoom, ph * zoom);
                    if top <= probe_y && probe_y <= top + size.y + PAGE_GAP {
                        new_current = Some(i);
                    }
                    if top + size.y < viewport.min.y || top > viewport.max.y {
                        continue;
                    }
                    visible.push(i);
                    let rect = Rect::from_min_size(
                        Pos2::new(full.left() + (width - size.x) / 2.0, full.top() + top),
                        size,
                    );
                    // Soya.
                    ui.painter().rect_filled(
                        rect.translate(Vec2::new(0.0, 3.0)).expand(1.0),
                        CornerRadius::same(2),
                        Color32::from_black_alpha(90),
                    );
                    let px_w = (size.x * ppp).round() as u32;
                    let px_h = (size.y * ppp).round() as u32;
                    draw_page(
                        ui,
                        doc,
                        &mut self.view_cache,
                        i,
                        rect,
                        px_w,
                        px_h,
                        &mut self.renders_left,
                    );

                    // Qidiruv natijalari.
                    if search_open {
                        for (k, hit) in hits.iter().enumerate().filter(|(_, h)| h.page == i) {
                            let color = if k == current_hit {
                                HIT_CURRENT
                            } else {
                                HIT_COLOR
                            };
                            for r in &hit.rects {
                                ui.painter().rect_filled(
                                    norm_to_screen(rect, r).expand(1.0),
                                    CornerRadius::same(1),
                                    color,
                                );
                            }
                        }
                    }

                    // Sichqoncha bilan ishlash.
                    let sense = if tool == Tool::Highlight {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    };
                    let resp = ui.interact(rect, ui.scope_id().with(("page", i)), sense);
                    if tool == Tool::Highlight {
                        resp.clone().on_hover_cursor(egui::CursorIcon::Crosshair);
                        if resp.drag_started()
                            && let Some(p) = resp.interact_pointer_pos()
                        {
                            self.drag = Some((i, screen_to_norm(rect, p)));
                        }
                        if let (Some((dp, start)), Some(p)) =
                            (self.drag, resp.interact_pointer_pos())
                            && dp == i
                        {
                            let sel = NormRect::from_points((start.x, start.y), {
                                let e = screen_to_norm(rect, p);
                                (e.x, e.y)
                            });
                            ui.painter().rect(
                                norm_to_screen(rect, &sel),
                                CornerRadius::ZERO,
                                Color32::from_rgba_unmultiplied(255, 221, 0, 70),
                                Stroke::new(1.0, Color32::from_rgb(230, 180, 0)),
                                egui::StrokeKind::Inside,
                            );
                            if resp.drag_stopped() {
                                finished_drag = Some((i, sel));
                            }
                        }
                    }
                    if resp.clicked() {
                        new_current = Some(i);
                    }
                }
            });
        });
        self.view_cache.retain_near(&visible, 2);

        if let Some(i) = new_current
            && i != self.current_page
        {
            self.current_page = i;
        }
        if let Some((page, sel)) = finished_drag {
            self.drag = None;
            if !sel.is_tiny() {
                self.page_op(|d| d.add_highlight(page, &[sel]), "Belgilandi");
            }
        }
        if ui.input(|i| i.pointer.any_released()) {
            self.drag = None;
        }
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.painter()
            .rect_filled(ui.max_rect(), CornerRadius::ZERO, BG_COLOR);
        egui::Frame::new().show(ui, |ui| {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.3);
                    ui.heading(egui::RichText::new("Varaq").size(42.0).strong());
                    ui.label("PDF hujjatlarni ko'rish va tahrirlash");
                    ui.add_space(18.0);
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("📂  PDF faylni ochish").size(16.0),
                            )
                            .min_size(Vec2::new(220.0, 40.0)),
                        )
                        .clicked()
                    {
                        self.open_dialog();
                    }
                    ui.add_space(8.0);
                    ui.weak("yoki faylni shu oynaga sudrab tashlang");
                });
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(prompt) = &mut self.password {
            let mut submit = None;
            let mut cancel = false;
            egui::Modal::new(Id::unique("password")).show(ctx, |ui| {
                ui.set_width(340.0);
                ui.heading("Parol kerak");
                ui.label(format!(
                    "\"{}\" parol bilan himoyalangan.",
                    prompt
                        .path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                ));
                if prompt.wrong {
                    ui.colored_label(
                        Color32::from_rgb(240, 110, 110),
                        "Parol noto'g'ri, qayta urinib ko'ring.",
                    );
                }
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut prompt.input)
                        .password(true)
                        .desired_width(f32::INFINITY),
                );
                if ui.memory(|m| m.focused().is_none()) {
                    resp.request_focus();
                }
                // Modal ochiq paytida Enter har doim "Ochish" degani.
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Ochish").clicked() || enter {
                        submit = Some((prompt.path.clone(), prompt.input.clone()));
                    }
                    if ui.button("Bekor qilish").clicked() {
                        cancel = true;
                    }
                });
            });
            if let Some((path, pw)) = submit {
                self.open_path(path, Some(&pw));
            } else if cancel {
                self.password = None;
            }
        }

        if let Some(action) = &self.confirm {
            let what = match action {
                PendingAction::Quit => "Dasturdan chiqishdan",
                PendingAction::Open(_) => "Boshqa faylni ochishdan",
                PendingAction::Close => "Hujjatni yopishdan",
            };
            let mut choice = None;
            egui::Modal::new(Id::unique("confirm")).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.heading("Saqlanmagan o'zgarishlar");
                ui.label(format!("{what} oldin o'zgarishlarni saqlaysizmi?"));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Saqlash").clicked() {
                        choice = Some(0);
                    }
                    if ui.button("Saqlamaslik").clicked() {
                        choice = Some(1);
                    }
                    if ui.button("Bekor qilish").clicked() {
                        choice = Some(2);
                    }
                });
            });
            match choice {
                Some(0) => {
                    self.save();
                    if !self.is_dirty() {
                        let action = self.confirm.take().expect("bor");
                        self.perform(action);
                    }
                }
                Some(1) => {
                    // O'zgarishlar tashlab yuboriladi.
                    let action = self.confirm.take().expect("bor");
                    self.perform(action);
                }
                Some(_) => self.confirm = None,
                None => {}
            }
        }
    }

    fn update_title(&self, ctx: &egui::Context) {
        let title = match &self.doc {
            Some(doc) => format!(
                "{}{} — Varaq",
                doc.title(),
                if doc.is_dirty() { " •" } else { "" }
            ),
            None => "Varaq".to_owned(),
        };
        let current = ctx.input(|i| i.viewport().title.clone());
        if current.as_deref() != Some(title.as_str()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
    }
}

impl eframe::App for VaraqApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.renders_left = RENDERS_PER_FRAME;
        self.handle_input(&ctx);

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        if self.search.open && self.doc.is_some() {
            egui::Panel::top("search").show(ui, |ui| self.search_bar(ui));
        }
        egui::Panel::bottom("status").show(ui, |ui| self.status_bar(ui));
        if self.show_thumbs && self.doc.is_some() {
            egui::Panel::left("thumbs")
                .resizable(false)
                .exact_size(THUMB_WIDTH + 36.0)
                .show(ui, |ui| self.thumbnails(ui));
        }
        egui::CentralPanel::no_frame().show(ui, |ui| self.page_view(ui));

        self.dialogs(&ctx);
        self.update_title(&ctx);

        // Render qilinmay qolgan sahifalar bo'lsa, keyingi kadrda davom etamiz.
        if self.renders_left == 0 {
            ctx.request_repaint();
        }
        if let Some(status) = &self.status {
            let left = Duration::from_secs(8).saturating_sub(status.at.elapsed());
            if !left.is_zero() {
                ctx.request_repaint_after(left);
            }
        }
    }
}

/// Sahifani keshdagi teksturadan chizadi; kerak bo'lsa (va kadr limiti
/// tugamagan bo'lsa) qayta render qiladi.
#[allow(clippy::too_many_arguments)]
fn draw_page(
    ui: &egui::Ui,
    doc: &Document,
    cache: &mut TextureCache,
    index: usize,
    rect: Rect,
    px_w: u32,
    px_h: u32,
    renders_left: &mut usize,
) {
    let fresh = cache.entries.get(&index).is_some_and(|(w, _)| *w == px_w);
    if !fresh && *renders_left > 0 {
        *renders_left -= 1;
        match doc.render(index, px_w, px_h) {
            Ok(img) => {
                let image = ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba);
                let tex = ui.ctx().load_texture(
                    format!("page-{index}-{px_w}"),
                    image,
                    TextureOptions::LINEAR,
                );
                cache.entries.insert(index, (px_w, tex));
            }
            Err(e) => {
                log::warn!("{}-sahifa render qilinmadi: {e:#}", index + 1);
            }
        }
    }
    match cache.entries.get(&index) {
        Some((_, tex)) => {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
        }
        None => {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "…",
                egui::FontId::proportional(18.0),
                Color32::GRAY,
            );
        }
    }
}

fn norm_to_screen(page: Rect, r: &NormRect) -> Rect {
    Rect::from_min_max(
        Pos2::new(
            page.left() + r.min_x * page.width(),
            page.top() + r.min_y * page.height(),
        ),
        Pos2::new(
            page.left() + r.max_x * page.width(),
            page.top() + r.max_y * page.height(),
        ),
    )
}

fn screen_to_norm(page: Rect, p: Pos2) -> Pos2 {
    Pos2::new(
        ((p.x - page.left()) / page.width()).clamp(0.0, 1.0),
        ((p.y - page.top()) / page.height()).clamp(0.0, 1.0),
    )
}

fn is_pdf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

fn ensure_pdf_extension(path: PathBuf) -> PathBuf {
    if is_pdf(&path) {
        path
    } else {
        path.with_extension("pdf")
    }
}
