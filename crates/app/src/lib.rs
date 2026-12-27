//! The document viewer: toolbar, scrolling, zoom and tile display.

mod engine;
mod i18n;
mod tiles;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;

use eframe::egui::{
    self, Color32, ColorImage, Key, Modifiers, Pos2, Rect, TextureOptions, Vec2, pos2, vec2,
};
use protocol::{Area, Reply, Request, TILE_PX, TileId};

use engine::Engine;
pub use i18n::Texts;
use tiles::{Cache, TWIPS_PER_POINT};

pub const ENGINE_FLAG: &str = "--engine";

const ZOOM_MIN: f32 = 0.25;
const ZOOM_MAX: f32 = 4.0;
const ZOOM_STEPS: [f32; 11] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0];
/// Tile requests under way at once; more would delay the reaction to scrolling.
const MAX_IN_FLIGHT: usize = 3;
/// Space around the pages, in points.
const MARGIN: f32 = 12.0;
const LINE_STEP: f32 = 60.0;

enum State {
    Empty,
    Loading,
    /// Document size in twips.
    Open((i32, i32)),
    Failed(String),
}

pub struct Viewer {
    ctx: egui::Context,
    texts: Texts,
    program: PathBuf,
    engine: Option<Engine>,
    state: State,
    path: Option<PathBuf>,
    /// Number of the current document in the protocol.
    doc: u32,
    zoom: f32,
    cache: Cache,
    /// Requested tiles; `true` if they changed while on their way.
    in_flight: HashMap<TileId, bool>,
    /// Scroll position and size of the view in the last frame, in points.
    offset: Vec2,
    view: Vec2,
    /// Scroll position to apply in the next frame.
    scroll_to: Option<Vec2>,
    /// Whether every visible tile is current.
    complete: bool,
}

impl Viewer {
    /// `program` is the executable to start as the engine process.
    pub fn new(ctx: &egui::Context, program: PathBuf, texts: Texts) -> Self {
        // Ctrl +/- zoom the document, not the whole user interface.
        ctx.options_mut(|options| options.zoom_with_keyboard = false);
        Self {
            ctx: ctx.clone(),
            texts,
            program,
            engine: None,
            state: State::Empty,
            path: None,
            doc: 0,
            zoom: 1.0,
            cache: Cache::default(),
            in_flight: HashMap::new(),
            offset: Vec2::ZERO,
            view: Vec2::ZERO,
            scroll_to: None,
            complete: false,
        }
    }

    pub fn open(&mut self, path: PathBuf) {
        self.doc += 1;
        self.cache.clear();
        self.in_flight.clear();
        self.scroll_to = Some(Vec2::ZERO);
        self.complete = false;
        let path = std::path::absolute(&path).unwrap_or(path);
        self.path = Some(path.clone());

        if self.engine.is_none() {
            match Engine::start(&self.program, self.ctx.clone()) {
                Ok(engine) => self.engine = Some(engine),
                Err(e) => {
                    self.state = State::Failed(self.texts.with(
                        "error-engine-start",
                        "detail",
                        &e.to_string(),
                    ));
                    return;
                }
            }
        }
        if let Some(engine) = &mut self.engine {
            engine.send(&Request::Open {
                doc: self.doc,
                path,
            });
            self.state = State::Loading;
        }
    }

    /// `true` once a document is shown and nothing visible is missing.
    pub fn is_complete(&self) -> bool {
        matches!(self.state, State::Open(_)) && self.complete
    }

    pub fn error(&self) -> Option<&str> {
        match &self.state {
            State::Failed(message) => Some(message),
            _ => None,
        }
    }

    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    pub fn scroll_offset(&self) -> Vec2 {
        self.offset
    }

    pub fn cached_tiles(&self) -> usize {
        self.cache.len()
    }

    /// Changes the zoom, keeping the point `anchor` of the view in place.
    fn set_zoom(&mut self, zoom: f32, anchor: Vec2) {
        let zoom = zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (zoom - self.zoom).abs() < 0.001 {
            return;
        }
        let current = self.scroll_to.unwrap_or(self.offset);
        let margin = Vec2::splat(MARGIN);
        let new = (current + anchor - margin) * (zoom / self.zoom) + margin - anchor;
        self.scroll_to = Some(new.max(Vec2::ZERO));
        self.zoom = zoom;
    }

    fn zoom_step(&mut self, up: bool) {
        let next = if up {
            ZOOM_STEPS.iter().find(|s| **s > self.zoom + 0.001)
        } else {
            ZOOM_STEPS.iter().rev().find(|s| **s < self.zoom - 0.001)
        };
        if let Some(&next) = next {
            self.set_zoom(next, self.view / 2.0);
        }
    }

    fn fit_width(&mut self) {
        if let State::Open((width, _)) = self.state {
            let available = self.view.x - 2.0 * MARGIN;
            self.set_zoom(available * TWIPS_PER_POINT / width as f32, Vec2::ZERO);
        }
    }

    fn receive(&mut self) {
        loop {
            let Some(engine) = &self.engine else { return };
            let reply = match engine.replies.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.engine = None;
                    self.in_flight.clear();
                    if !matches!(self.state, State::Failed(_)) {
                        self.state = State::Failed(self.texts.get("error-engine-stopped"));
                    }
                    return;
                }
            };
            self.handle(reply);
        }
    }

    fn handle(&mut self, reply: Reply) {
        match reply {
            Reply::Ready => {}
            Reply::Fatal { message } => {
                self.state =
                    State::Failed(self.texts.with("error-engine-start", "detail", &message));
            }
            Reply::Opened { doc, width, height } | Reply::Resized { doc, width, height }
                if doc == self.doc =>
            {
                self.state = State::Open((width, height));
            }
            Reply::Failed { doc, message } if doc == self.doc => {
                self.state = State::Failed(self.texts.with("error-open", "detail", &message));
            }
            Reply::Tile { doc, tile, pixels } if doc == self.doc => {
                let stale = self.in_flight.remove(&tile).unwrap_or(false);
                let size = [TILE_PX as usize; 2];
                if pixels.len() == size[0] * size[1] * 4 {
                    let image = ColorImage::from_rgba_premultiplied(size, &pixels);
                    let texture = self.ctx.load_texture("tile", image, TextureOptions::LINEAR);
                    self.cache.insert(tile, texture, stale);
                }
            }
            Reply::Invalidated { doc, area } if doc == self.doc => {
                self.cache.invalidate(area);
                for (tile, changed) in &mut self.in_flight {
                    *changed |= area.is_none_or(|a| tiles::overlaps(a, tiles::area(*tile)));
                }
            }
            // Replies for a document that has been replaced.
            _ => {}
        }
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        let command = |key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
        let plain = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));

        if command(Key::O) {
            self.choose_file();
        }
        if command(Key::Plus) || command(Key::Equals) {
            self.zoom_step(true);
        }
        if command(Key::Minus) {
            self.zoom_step(false);
        }
        if command(Key::Num0) {
            self.set_zoom(1.0, self.view / 2.0);
        }

        let page = (self.view.y - LINE_STEP).max(LINE_STEP);
        let mut by = Vec2::ZERO;
        for (key, step) in [
            (Key::PageDown, vec2(0.0, page)),
            (Key::PageUp, vec2(0.0, -page)),
            (Key::ArrowDown, vec2(0.0, LINE_STEP)),
            (Key::ArrowUp, vec2(0.0, -LINE_STEP)),
            (Key::ArrowRight, vec2(LINE_STEP, 0.0)),
            (Key::ArrowLeft, vec2(-LINE_STEP, 0.0)),
            (Key::End, vec2(0.0, 1e9)),
            (Key::Home, vec2(0.0, -1e9)),
        ] {
            if plain(key) {
                by += step;
            }
        }
        if by != Vec2::ZERO {
            // The scroll area limits this to the content.
            let current = self.scroll_to.unwrap_or(self.offset);
            self.scroll_to = Some((current + by).max(Vec2::ZERO));
        }
    }

    fn choose_file(&mut self) {
        let extensions = ["odt", "fodt", "docx", "doc", "rtf", "txt"];
        let chosen = rfd::FileDialog::new()
            .add_filter(self.texts.get("filter-text"), &extensions)
            .add_filter(self.texts.get("filter-all"), &["*"])
            .pick_file();
        if let Some(path) = chosen {
            self.open(path);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(self.texts.get("open")).clicked() {
                self.choose_file();
            }
            ui.separator();
            let open = matches!(self.state, State::Open(_));
            ui.add_enabled_ui(open, |ui| {
                if ui
                    .button("−")
                    .on_hover_text(self.texts.get("zoom-out-hint"))
                    .clicked()
                {
                    self.zoom_step(false);
                }
                let percent = self.texts.with(
                    "zoom-value",
                    "percent",
                    &format!("{:.0}", self.zoom * 100.0),
                );
                if ui
                    .button(percent)
                    .on_hover_text(self.texts.get("zoom-reset-hint"))
                    .clicked()
                {
                    self.set_zoom(1.0, self.view / 2.0);
                }
                if ui
                    .button("+")
                    .on_hover_text(self.texts.get("zoom-in-hint"))
                    .clicked()
                {
                    self.zoom_step(true);
                }
                if ui.button(self.texts.get("fit-width")).clicked() {
                    self.fit_width();
                }
            });
            ui.separator();
            if let Some(name) = self.path.as_deref().and_then(Path::file_name) {
                ui.label(name.to_string_lossy());
            }
        });
    }

    fn document(&mut self, ui: &mut egui::Ui, size: (i32, i32)) {
        let points_per_twip = self.zoom / TWIPS_PER_POINT;
        let page = vec2(size.0 as f32, size.1 as f32) * points_per_twip;
        let content = page + Vec2::splat(2.0 * MARGIN);

        let mut area = egui::ScrollArea::both().auto_shrink(false);
        if let Some(offset) = self.scroll_to.take() {
            let limit = (content - ui.available_size()).max(Vec2::ZERO);
            area = area.scroll_offset(offset.min(limit));
        }
        let output = area.show(ui, |ui| {
            let view = ui.clip_rect();
            let (response, painter) =
                ui.allocate_painter(content.max(ui.available_size()), egui::Sense::hover());
            // Centre the pages while they are narrower than the view.
            let spare = ((response.rect.width() - content.x) / 2.0).max(0.0);
            let origin = response.rect.min + vec2(spare + MARGIN, MARGIN);
            self.paint_tiles(ui, &painter, origin, view, size);
        });
        self.offset = output.state.clamped_offset();
        self.view = output.inner_rect.size();
    }

    fn paint_tiles(
        &mut self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        origin: Pos2,
        view: Rect,
        size: (i32, i32),
    ) {
        let points_per_twip = self.zoom / TWIPS_PER_POINT;
        let on_screen = |area: Area| {
            Rect::from_min_size(
                origin + vec2(area.x as f32, area.y as f32) * points_per_twip,
                vec2(area.width as f32, area.height as f32) * points_per_twip,
            )
        };
        let twips = |points: f32| (points / points_per_twip) as i32;
        let visible = Area {
            x: twips(view.min.x - origin.x),
            y: twips(view.min.y - origin.y),
            width: twips(view.width()) + 1,
            height: twips(view.height()) + 1,
        };
        let scale = tiles::scale(self.zoom, ui.ctx().pixels_per_point());
        let wanted = tiles::covering(scale, visible, size);

        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        // Tiles reach past the document edge; cut them off there.
        let document = on_screen(Area {
            x: 0,
            y: 0,
            width: size.0,
            height: size.1,
        });
        let painter = painter.with_clip_rect(document.intersect(view));
        if wanted.iter().any(|tile| self.cache.get(*tile).is_none()) {
            for (tile, entry) in self.cache.other_scales(scale) {
                let rect = on_screen(tiles::area(tile));
                if rect.intersects(view) {
                    painter.image(entry.texture.id(), rect, uv, Color32::WHITE);
                }
            }
        }
        let mut complete = true;
        for &tile in &wanted {
            match self.cache.get(tile) {
                Some(entry) => {
                    painter.image(
                        entry.texture.id(),
                        on_screen(tiles::area(tile)),
                        uv,
                        Color32::WHITE,
                    );
                    complete &= !entry.stale;
                }
                None => complete = false,
            }
        }
        self.complete = complete;

        // Visible tiles first, then one screen further down.
        let below = Area {
            y: visible.y.saturating_add(visible.height),
            ..visible
        };
        let ahead = tiles::covering(scale, below, size);
        for tile in wanted.into_iter().chain(ahead) {
            if self.in_flight.len() >= MAX_IN_FLIGHT {
                break;
            }
            let current = self.cache.get(tile).is_some_and(|entry| !entry.stale);
            if current || self.in_flight.contains_key(&tile) {
                continue;
            }
            if let Some(engine) = &mut self.engine {
                let area = tiles::area(tile);
                engine.send(&Request::Tile {
                    doc: self.doc,
                    tile,
                    area,
                });
                self.in_flight.insert(tile, false);
            }
        }
    }

    /// Draws the whole viewer into `ui`.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.receive();

        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = dropped {
            self.open(path);
        }
        self.keyboard(&ctx);
        // Ctrl + mouse wheel or pinch, anchored at the pointer.
        let zoom = ctx.input(|i| i.zoom_delta());
        if zoom != 1.0 && matches!(self.state, State::Open(_)) {
            let area = ui.available_rect_before_wrap();
            let pointer = ctx.input(|i| i.pointer.hover_pos());
            let anchor = pointer.map_or(self.view / 2.0, |p| p - (area.max - self.view));
            self.set_zoom(self.zoom * zoom, anchor.max(Vec2::ZERO));
        }

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        let background = egui::Frame::new().fill(ui.visuals().extreme_bg_color);
        egui::CentralPanel::default()
            .frame(background)
            .show(ui, |ui| match &self.state {
                State::Empty => {
                    ui.centered_and_justified(|ui| {
                        ui.label(self.texts.get("open-hint"));
                    });
                }
                State::Loading => {
                    ui.centered_and_justified(|ui| ui.spinner());
                }
                State::Failed(message) => {
                    ui.centered_and_justified(|ui| {
                        ui.colored_label(ui.visuals().error_fg_color, message);
                    });
                }
                &State::Open(size) => self.document(ui, size),
            });
    }
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
