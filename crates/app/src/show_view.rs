// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Viewports, pictures and input for the slide show and presenter view.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Color32, ColorImage, Context, CursorIcon, Key, Modifiers, Rect, TextureHandle, TextureId,
    TextureOptions, Ui, pos2, vec2,
};
use protocol::{Request, Slide};

use crate::engine::Engine;
use crate::i18n::Texts;
use crate::show::{
    LayerGeometry, POINTER_IDLE_DELAY, Pointer, Screen, Show, SlideTiming, Step, Transition,
    TransitionGeometry, comb_strip_offset, geometry, presenter_clock_repaint_delay, visible_rects,
};
use crate::state::SlideInfo;

/// A missing reply must not block the single-request queue forever. The
/// helper normally answers in about 0.1 s and has its own five-second timeout.
const PICTURE_REQUEST_TIMEOUT: Duration = Duration::from_secs(6);
const PICTURE_RETRY_DELAY: Duration = Duration::from_secs(1);
const MIN_REPAINT_DELAY: Duration = Duration::from_millis(1);

/// The running show. The pure navigation state is in [`Show`].
pub struct ShowView {
    state: Show,
    infos: Vec<SlideInfo>,
    timings: Vec<SlideTiming>,
    aspect: f32,
    pictures: HashMap<u32, TextureHandle>,
    picture_arrived: HashMap<u32, Instant>,
    picture_painted: HashMap<u32, Instant>,
    /// When each outstanding request was sent. Replies remove their entry;
    /// paint passes expire entries whose engine reply never arrives.
    in_flight: HashMap<u32, Instant>,
    /// Failed or timed-out pictures wait briefly before another request.
    retry_after: HashMap<u32, Instant>,
    queue: Vec<u32>,
    /// Transition source, retained until the replacement can be painted.
    previous: Option<u32>,
    /// Last slide actually submitted to the painter, including on Back.
    last_painted: Option<u32>,
    no_animation_pending: bool,
    no_animation_warned: bool,
    transition_started: f64,
    slide_since: f64,
    started: f64,
    last_pointer: f64,
    typed: String,
    presenter: bool,
    close: bool,
    return_to: Option<u32>,
}

impl ShowView {
    pub fn new(
        slides: &[Slide],
        infos: &[SlideInfo],
        size: (i32, i32),
        start: u32,
        presenter: bool,
    ) -> Self {
        let visible = slides
            .iter()
            .enumerate()
            .filter(|(_, slide)| slide.visible)
            .map(|(part, _)| part as u32);
        let infos = if infos.len() == slides.len() {
            infos.to_vec()
        } else {
            vec![SlideInfo::default(); slides.len()]
        };
        let mut view = Self {
            state: Show::starting_at(visible, start),
            timings: timings(&infos),
            infos,
            aspect: size.0 as f32 / size.1.max(1) as f32,
            pictures: HashMap::new(),
            picture_arrived: HashMap::new(),
            picture_painted: HashMap::new(),
            in_flight: HashMap::new(),
            retry_after: HashMap::new(),
            queue: Vec::new(),
            previous: None,
            last_painted: None,
            no_animation_pending: false,
            no_animation_warned: false,
            transition_started: 0.0,
            slide_since: 0.0,
            started: 0.0,
            last_pointer: 0.0,
            typed: String::new(),
            presenter,
            close: false,
            return_to: Some(start),
        };
        view.queue_no_animation_warning();
        view
    }

    pub fn presenter(&self) -> bool {
        self.presenter
    }

    pub fn close(&self) -> bool {
        self.close
    }

    pub fn return_to(&self) -> Option<u32> {
        self.return_to
    }

    pub fn is_end(&self) -> bool {
        self.state.is_end()
    }

    pub fn position(&self) -> usize {
        self.state.position()
    }

    pub fn screen(&self) -> Screen {
        self.state.screen()
    }

    pub fn pointer(&self) -> Pointer {
        self.state.pointer()
    }

    /// When a clean slide image arrived and when it was last painted.
    pub fn picture_arrived_at(&self, part: u32) -> Option<Instant> {
        self.picture_arrived.get(&part).copied()
    }

    pub fn picture_painted_at(&self, part: u32) -> Option<Instant> {
        self.picture_painted.get(&part).copied()
    }

    pub fn set_info(&mut self, infos: &[SlideInfo]) {
        if infos.len() == self.infos.len() {
            self.timings = timings(infos);
            self.infos = infos.to_vec();
            self.queue_no_animation_warning();
        }
    }

    fn queue_no_animation_warning(&mut self) {
        if !self.no_animation_warned && self.infos.iter().any(|info| !info.effects.is_empty()) {
            self.no_animation_pending = true;
        }
    }

    /// Returns the M6.3 fallback warning once per show, including when the
    /// metadata was already cached at start or arrives in repeated replies.
    pub fn take_no_animation_warning(&mut self) -> bool {
        if !self.no_animation_pending {
            return false;
        }
        self.no_animation_pending = false;
        self.no_animation_warned = true;
        true
    }

    pub fn arrived(&mut self, ctx: &Context, part: u32, width: u32, height: u32, pixels: &[u8]) {
        self.in_flight.remove(&part);
        let size = [width as usize, height as usize];
        let expected = size[0]
            .checked_mul(size[1])
            .and_then(|pixels| pixels.checked_mul(4));
        if width == 0 || height == 0 || expected != Some(pixels.len()) {
            if self.pictures.contains_key(&part) {
                // A malformed replacement must not discard a usable texture.
                self.retry_after.remove(&part);
            } else {
                self.retry_after
                    .insert(part, Instant::now() + PICTURE_RETRY_DELAY);
            }
            return;
        }
        let image = ColorImage::from_rgba_unmultiplied(size, pixels);
        let texture = ctx.load_texture("show-slide", image, TextureOptions::LINEAR);
        self.pictures.insert(part, texture);
        self.picture_arrived.insert(part, Instant::now());
        self.retry_after.remove(&part);
        while self.pictures.len() > 5 {
            let keep = self.retained_candidates();
            let old = self
                .pictures
                .keys()
                .find(|candidate| !keep.contains(candidate))
                .copied();
            let Some(old) = old else { break };
            self.pictures.remove(&old);
            self.picture_arrived.remove(&old);
            self.picture_painted.remove(&old);
        }
    }

    fn candidates(&self) -> Vec<u32> {
        let slides = self.state.slides();
        let at = self.state.position();
        let mut result = Vec::new();
        for part in [at, at.saturating_add(1), at.saturating_sub(1)] {
            if let Some(&slide) = slides.get(part)
                && !result.contains(&slide)
            {
                result.push(slide);
            }
        }
        result
    }

    /// Cache retention also protects the visible fallback during a jump whose
    /// old slide is no longer adjacent to the new current position.
    fn retained_candidates(&self) -> Vec<u32> {
        let mut result = self.candidates();
        for part in [self.previous, self.last_painted].into_iter().flatten() {
            if !result.contains(&part) {
                result.push(part);
            }
        }
        result
    }

    fn step(&mut self, step: Step, now: f64) {
        let old = self.state.current();
        let forward = matches!(step, Step::Next | Step::First | Step::Last | Step::To(_));
        if !self.state.step(step) {
            self.close = true;
        }
        let new = self.state.current();
        if new.is_some() {
            self.return_to = new;
        } else if old.is_some() {
            self.return_to = old;
        }
        if old != new {
            self.slide_since = now;
            self.previous = if forward { old } else { None };
            self.transition_started = now;
            if new.is_none() {
                self.previous = None;
            }
        }
        if matches!(step, Step::Back) {
            self.previous = None;
        }
    }

    fn input(&mut self, ui: &Ui, now: f64, mouse: bool) {
        let events = ui.input(|input| input.events.clone());
        for event in events {
            match event {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if modifiers.matches_exact(Modifiers::COMMAND) {
                        match key {
                            Key::L => self.state.set_pointer(crate::show::Pointer::Laser),
                            Key::H => self.state.set_pointer(crate::show::Pointer::Hidden),
                            Key::A => self.state.set_pointer(crate::show::Pointer::Auto),
                            _ => {}
                        }
                        continue;
                    }
                    if !modifiers.matches_exact(Modifiers::NONE) {
                        continue;
                    }
                    let digit = match key {
                        Key::Num0 => Some(0),
                        Key::Num1 => Some(1),
                        Key::Num2 => Some(2),
                        Key::Num3 => Some(3),
                        Key::Num4 => Some(4),
                        Key::Num5 => Some(5),
                        Key::Num6 => Some(6),
                        Key::Num7 => Some(7),
                        Key::Num8 => Some(8),
                        Key::Num9 => Some(9),
                        _ => None,
                    };
                    if let Some(digit) = digit {
                        self.typed.push(char::from(b'0' + digit));
                        continue;
                    }
                    if key == Key::Enter && !self.typed.is_empty() {
                        let number = self.typed.parse::<usize>().unwrap_or(0);
                        self.typed.clear();
                        if number > 0 {
                            self.step(Step::To(number - 1), now);
                        }
                        continue;
                    }
                    let step = match key {
                        Key::N
                        | Key::Enter
                        | Key::PageDown
                        | Key::ArrowRight
                        | Key::ArrowDown
                        | Key::Space => Some(Step::Next),
                        Key::P | Key::PageUp | Key::ArrowLeft | Key::ArrowUp | Key::Backspace => {
                            Some(Step::Back)
                        }
                        Key::Home => Some(Step::First),
                        Key::End => Some(Step::Last),
                        Key::B | Key::Period => Some(Step::Black),
                        Key::W | Key::Comma => Some(Step::White),
                        Key::Escape => Some(Step::End),
                        _ => None,
                    };
                    if let Some(step) = step {
                        self.step(step, now);
                    }
                }
                egui::Event::PointerMoved(_) => self.last_pointer = now,
                egui::Event::PointerButton {
                    pressed: true,
                    button: egui::PointerButton::Primary,
                    ..
                } if mouse => self.step(Step::Next, now),
                egui::Event::MouseWheel { delta, .. } if mouse && delta.y != 0.0 => {
                    self.step(
                        if delta.y < 0.0 {
                            Step::Next
                        } else {
                            Step::Back
                        },
                        now,
                    );
                }
                _ => {}
            }
        }
        if mouse {
            // Embedded viewports share the root input queue. The show runs
            // first, so consume its keys before the presenter sees them too.
            // Native viewports have independent queues and are unaffected.
            ui.input_mut(|input| {
                input
                    .events
                    .retain(|event| !matches!(event, egui::Event::Key { .. }));
            });
        }
        if ui.input(|input| input.viewport().close_requested()) {
            self.close = true;
        }
    }

    fn automatic(&mut self, now: f64) {
        let Some(part) = self.state.current() else {
            return;
        };
        let elapsed = elapsed_since(now, self.slide_since);
        if self
            .timings
            .get(part as usize)
            .is_some_and(|timing| timing.is_due(elapsed))
        {
            self.step(Step::Next, now);
        }
    }

    fn expire_picture_requests(&mut self, now: Instant) {
        let expired: Vec<u32> = self
            .in_flight
            .iter()
            .filter(|(_, sent)| now.saturating_duration_since(**sent) >= PICTURE_REQUEST_TIMEOUT)
            .map(|(&part, _)| part)
            .collect();
        for part in expired {
            self.in_flight.remove(&part);
            if self.pictures.contains_key(&part) {
                self.retry_after.remove(&part);
            } else {
                self.retry_after.insert(part, now + PICTURE_RETRY_DELAY);
            }
        }
    }

    fn picture_repaint_delay(&self, now: Instant) -> Option<Duration> {
        let requested = self.in_flight.values().map(|sent| {
            PICTURE_REQUEST_TIMEOUT.saturating_sub(now.saturating_duration_since(*sent))
        });
        let retries = self
            .retry_after
            .values()
            .map(|due| due.saturating_duration_since(now));
        requested
            .chain(retries)
            .filter(|wait| !wait.is_zero())
            .min()
    }

    fn preload(&mut self, ui: &Ui, rect: Rect, engine: Option<&mut Engine>, doc: u32) {
        let now = Instant::now();
        let candidates = self.candidates();
        self.retry_after
            .retain(|part, _| candidates.contains(part) && !self.pictures.contains_key(part));
        self.queue.retain(|part| {
            candidates.contains(part)
                && !self.pictures.contains_key(part)
                && !self.in_flight.contains_key(part)
        });
        for &part in &candidates {
            if !self.pictures.contains_key(&part)
                && !self.in_flight.contains_key(&part)
                && !self.queue.contains(&part)
            {
                self.queue.push(part);
            }
        }
        if !self.in_flight.is_empty() {
            return;
        }
        // A cooling-down failure must not head-of-line block other slides.
        let next = self
            .queue
            .iter()
            .position(|part| self.retry_after.get(part).is_none_or(|due| *due <= now));
        let Some(index) = next else { return };
        let Some(engine) = engine else { return };
        let part = self.queue.remove(index);
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        engine.send(&Request::Picture {
            doc,
            part,
            width: pixels.x.round().max(1.0) as u32,
            height: pixels.y.round().max(1.0) as u32,
        });
        self.in_flight.insert(part, now);
        self.retry_after.remove(&part);
    }

    fn schedule_idle(&self, ui: &Ui, now: f64, presenter_clock: bool) {
        let mut next = None;
        if let Some(part) = self.state.current() {
            let elapsed = elapsed_since(now, self.slide_since);
            next = earlier(
                next,
                self.timings
                    .get(part as usize)
                    .and_then(|timing| timing.advance_repaint_delay(elapsed)),
            );
        }
        next = earlier(
            next,
            self.state
                .pointer()
                .hide_repaint_delay(elapsed_since(now, self.last_pointer)),
        );
        if presenter_clock {
            next = earlier(
                next,
                Some(presenter_clock_repaint_delay(elapsed_since(
                    now,
                    self.started,
                ))),
            );
        }
        next = earlier(next, self.picture_repaint_delay(Instant::now()));
        if let Some(wait) = next {
            ui.ctx().request_repaint_after(wait.max(MIN_REPAINT_DELAY));
        }
    }

    pub fn paint_show(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        engine: Option<&mut Engine>,
        doc: u32,
    ) {
        let now = ui.input(|input| input.time);
        if self.started == 0.0 {
            self.started = now;
            self.slide_since = now;
            self.last_pointer = now;
        }
        self.input(ui, now, true);
        self.automatic(now);
        self.expire_picture_requests(Instant::now());
        // Early color/end screens still need their outstanding deadlines.
        self.schedule_idle(ui, now, false);
        let available = ui.available_rect_before_wrap();
        ui.painter().rect_filled(available, 0.0, Color32::BLACK);
        if self.state.is_end() {
            ui.centered_and_justified(|ui| {
                ui.colored_label(Color32::WHITE, texts.get("show-end"));
            });
            self.paint_pointer(ui, now);
            return;
        }
        match self.state.screen() {
            Screen::Black => {
                ui.painter().rect_filled(available, 0.0, Color32::BLACK);
                self.paint_pointer(ui, now);
                return;
            }
            Screen::White => {
                ui.painter().rect_filled(available, 0.0, Color32::WHITE);
                self.paint_pointer(ui, now);
                return;
            }
            Screen::Slide => {}
        }
        let rect = slide_rect(available, self.aspect);
        self.preload(ui, rect, engine, doc);
        // Include a request first sent by this pass in the idle deadlines.
        self.schedule_idle(ui, now, false);
        let current_part = self.state.current();
        let current = current_part.and_then(|part| self.texture(part));
        let previous = self.previous.and_then(|part| self.texture(part));
        let info = current_part.and_then(|part| self.infos.get(part as usize));
        let duration = info.map_or(0.0, |info| info.transition_duration).max(0.01) as f64;
        let kind = info.map_or(Transition::None, transition);
        let kind = if kind.is_fade_fallback() {
            Transition::Fade
        } else {
            kind
        };
        let t = ((now - self.transition_started) / duration).clamp(0.0, 1.0) as f32;
        let painted = if let (Some(old), Some(new)) = (previous, current)
            && self.previous.is_some()
            && t < 1.0
        {
            let geometry = geometry(rect, kind, t);
            let visible = visible_rects(rect, kind, t);
            let new_visible = geometry.new.opacity > 0.0 && !visible.is_empty();
            let old_visible = geometry.old.opacity > 0.0 && !geometry.old.clips.is_empty();
            paint_transition(ui, rect, old, new, kind, t, &geometry, &visible);
            ui.ctx().request_repaint();
            if new_visible {
                current_part
            } else if old_visible {
                self.previous
            } else {
                None
            }
        } else {
            // Keep the transition source while the current picture is missing.
            // Once current exists, this still image is its actual replacement.
            if current.is_some() {
                self.previous = None;
            }
            if let Some((part, new)) = self.current_or_retained() {
                paint_layer(
                    ui,
                    rect,
                    new,
                    &LayerGeometry {
                        offset: vec2(0.0, 0.0),
                        opacity: 1.0,
                        clips: vec![rect],
                    },
                );
                Some(part)
            } else {
                None
            }
        };
        if let Some(part) = painted {
            self.mark_painted(part);
        }
        self.paint_pointer(ui, now);
    }

    pub fn paint_presenter(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        engine: Option<&mut Engine>,
        doc: u32,
    ) {
        let now = ui.input(|input| input.time);
        if self.started == 0.0 {
            self.started = now;
            self.slide_since = now;
            self.last_pointer = now;
        }
        self.input(ui, now, false);
        self.automatic(now);
        self.expire_picture_requests(Instant::now());
        let elapsed = (now - self.started).max(0.0) as u64;
        let elapsed = format!("{:02}:{:02}", elapsed / 60, elapsed % 60);
        let wall_clock = utc_clock(SystemTime::now());
        if let Some((_, delay)) = &wall_clock {
            ui.ctx()
                .request_repaint_after((*delay).max(MIN_REPAINT_DELAY));
        }
        ui.horizontal(|ui| {
            ui.strong(texts.with("show-elapsed", "time", &elapsed));
            if let Some((clock, _)) = &wall_clock {
                ui.strong(texts.with("show-wall-clock", "time", clock));
            }
            if ui.button(texts.get("show-back")).clicked() {
                self.step(Step::Back, now);
            }
            if ui.button(texts.get("show-next")).clicked() {
                self.step(Step::Next, now);
            }
        });
        ui.separator();
        let available = ui.available_rect_before_wrap();
        let left = Rect::from_min_max(
            available.min,
            pos2(available.min.x + available.width() * 0.68, available.max.y),
        );
        let right = Rect::from_min_max(pos2(left.max.x + 8.0, available.min.y), available.max);
        let current_rect = slide_rect(left, self.aspect);
        self.preload(ui, current_rect, engine, doc);
        ui.painter().rect_filled(left, 0.0, Color32::BLACK);
        if let Some((part, texture)) = self.current_or_retained() {
            paint_layer(
                ui,
                current_rect,
                texture,
                &LayerGeometry {
                    offset: vec2(0.0, 0.0),
                    opacity: 1.0,
                    clips: vec![current_rect],
                },
            );
            self.mark_painted(part);
        }
        let next = self.state.slides().get(self.state.position() + 1).copied();
        let next_rect = slide_rect(
            Rect::from_min_size(right.min, vec2(right.width(), right.width() * 0.56)),
            self.aspect,
        );
        if let Some(texture) = next.and_then(|part| self.texture(part)) {
            paint_layer(
                ui,
                next_rect,
                texture,
                &LayerGeometry {
                    offset: vec2(0.0, 0.0),
                    opacity: 1.0,
                    clips: vec![next_rect],
                },
            );
        }
        let notes = self
            .state
            .current()
            .and_then(|part| self.infos.get(part as usize))
            .map(|info| info.notes.clone())
            .unwrap_or_default();
        let mut notes_rect = right;
        notes_rect.min.y = (next_rect.max.y + 8.0).min(right.max.y);
        ui.scope_builder(egui::UiBuilder::new().max_rect(notes_rect), |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.strong(texts.get("show-notes"));
                ui.label(notes);
            });
        });
        // Buttons and preload above may have changed every deadline.
        self.schedule_idle(ui, now, true);
    }

    fn texture(&self, part: u32) -> Option<TextureId> {
        self.pictures.get(&part).map(TextureHandle::id)
    }

    fn current_or_retained(&self) -> Option<(u32, TextureId)> {
        for part in [self.state.current(), self.last_painted, self.previous]
            .into_iter()
            .flatten()
        {
            if let Some(texture) = self.texture(part) {
                return Some((part, texture));
            }
        }
        None
    }

    fn mark_painted(&mut self, part: u32) {
        let now = Instant::now();
        self.last_painted = Some(part);
        self.picture_painted.insert(part, now);
    }

    fn paint_pointer(&self, ui: &Ui, now: f64) {
        match self.state.pointer() {
            crate::show::Pointer::Hidden => ui.ctx().set_cursor_icon(CursorIcon::None),
            crate::show::Pointer::Auto
                if now - self.last_pointer >= POINTER_IDLE_DELAY.as_secs_f64() =>
            {
                ui.ctx().set_cursor_icon(CursorIcon::None);
            }
            crate::show::Pointer::Auto => ui.ctx().set_cursor_icon(CursorIcon::Default),
            crate::show::Pointer::Laser => {
                ui.ctx().set_cursor_icon(CursorIcon::None);
                if let Some(pointer) = ui.input(|input| input.pointer.hover_pos()) {
                    ui.painter().circle(
                        pointer,
                        6.0,
                        Color32::RED,
                        egui::Stroke::new(1.0, Color32::RED),
                    );
                }
            }
        }
    }
}

fn utc_clock(now: SystemTime) -> Option<(String, Duration)> {
    let elapsed = now.duration_since(UNIX_EPOCH).ok()?;
    let seconds = elapsed.as_secs() % 86_400;
    let text = format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60
    );
    Some((text, presenter_clock_repaint_delay(elapsed)))
}

fn elapsed_since(now: f64, since: f64) -> Duration {
    let seconds = now - since;
    if !seconds.is_finite() || seconds <= 0.0 {
        Duration::ZERO
    } else {
        Duration::try_from_secs_f64(seconds).unwrap_or(Duration::MAX)
    }
}

fn earlier(current: Option<Duration>, next: Option<Duration>) -> Option<Duration> {
    match (current, next) {
        (Some(current), Some(next)) => Some(current.min(next)),
        _ => current.or(next),
    }
}

fn timings(infos: &[SlideInfo]) -> Vec<SlideTiming> {
    infos
        .iter()
        .map(|info| {
            if info.change == 1 {
                SlideTiming::automatic(Duration::from_secs(info.duration.max(0) as u64))
            } else {
                SlideTiming::manual()
            }
        })
        .collect()
}

fn slide_rect(available: Rect, aspect: f32) -> Rect {
    let mut size = available.size();
    if size.x / size.y > aspect {
        size.x = size.y * aspect;
    } else {
        size.y = size.x / aspect.max(0.001);
    }
    Rect::from_center_size(available.center(), size)
}

#[allow(clippy::too_many_arguments)]
fn paint_transition(
    ui: &Ui,
    rect: Rect,
    old: TextureId,
    new: TextureId,
    kind: Transition,
    t: f32,
    geometry: &TransitionGeometry,
    visible: &[Rect],
) {
    if kind == Transition::Comb {
        paint_layer(ui, rect, old, &geometry.old);
        for (strip, &clip) in visible.iter().enumerate() {
            let layer = LayerGeometry {
                offset: comb_strip_offset(rect, strip, t),
                clips: vec![clip],
                ..geometry.new.clone()
            };
            paint_layer(ui, rect, new, &layer);
        }
        return;
    }
    let new_layer = LayerGeometry {
        clips: visible.to_vec(),
        ..geometry.new.clone()
    };
    if geometry.old_on_top {
        paint_layer(ui, rect, new, &new_layer);
        paint_layer(ui, rect, old, &geometry.old);
    } else {
        paint_layer(ui, rect, old, &geometry.old);
        paint_layer(ui, rect, new, &new_layer);
    }
}

fn paint_layer(ui: &Ui, rect: Rect, texture: TextureId, layer: &LayerGeometry) {
    if layer.opacity <= 0.0 {
        return;
    }
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let color = Color32::from_white_alpha((layer.opacity.clamp(0.0, 1.0) * 255.0) as u8);
    for &clip in &layer.clips {
        let painter = ui.painter().with_clip_rect(clip);
        painter.image(texture, rect.translate(layer.offset), uv, color);
    }
}

fn transition(info: &SlideInfo) -> Transition {
    match (info.transition_type, info.transition_subtype) {
        (0, 0) => Transition::None,
        (37, 101) => Transition::Fade,
        (37, 104) => Transition::ThroughBlack,
        (35, 99) => Transition::Push,
        (35, 100) => Transition::PushUp,
        (36, 99) if info.transition_direction => Transition::Cover,
        (36, 99) => Transition::Uncover,
        (1, 1) => Transition::Wipe,
        (1, 104) => Transition::Cut,
        (4, 13) => Transition::Split,
        (40, 0) => Transition::Dissolve,
        (39, 108) => Transition::Checkerboard,
        (38, 13) => Transition::RandomBars,
        (41, 13) => Transition::Blinds,
        (23, 107) => Transition::Clock,
        (17, 27) => Transition::Shape,
        (12, 25) => Transition::Box,
        (35, 110) => Transition::Comb,
        _ => Transition::Fade,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use eframe::egui::{FullOutput, RawInput, ViewportId};

    use super::*;
    use crate::state::Effect;

    fn slides(count: usize) -> Vec<Slide> {
        (0..count)
            .map(|part| Slide {
                name: String::new(),
                hash: format!("slide-{part}"),
                visible: true,
                selected: part == 0,
            })
            .collect()
    }

    fn input(now: f64) -> RawInput {
        RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))),
            time: Some(now),
            ..RawInput::default()
        }
    }

    fn frame(
        show: &mut ShowView,
        ctx: &Context,
        texts: &Texts,
        now: f64,
        presenter: bool,
    ) -> FullOutput {
        let mut output = ctx.run_ui(input(now), |ui| {
            if presenter {
                show.paint_presenter(ui, texts, None, 0);
            } else {
                show.paint_show(ui, texts, None, 0);
            }
        });
        output.textures_delta.clear();
        output
    }

    fn idle_frame(show: &ShowView, ctx: &Context, now: f64, clock: bool) -> FullOutput {
        let mut output = ctx.run_ui(input(now), |ui| show.schedule_idle(ui, now, clock));
        output.textures_delta.clear();
        output
    }

    fn repaint_delay(output: &FullOutput) -> Duration {
        output
            .viewport_output
            .get(&ViewportId::ROOT)
            .expect("root viewport output")
            .repaint_delay
    }

    fn output_textures(output: &FullOutput) -> HashSet<TextureId> {
        fn visit(shape: &egui::Shape, textures: &mut HashSet<TextureId>) {
            match shape {
                egui::Shape::Mesh(mesh) => {
                    textures.insert(mesh.texture_id);
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        visit(shape, textures);
                    }
                }
                _ => {}
            }
        }

        let mut textures = HashSet::new();
        for clipped in &output.shapes {
            visit(&clipped.shape, &mut textures);
        }
        textures
    }

    fn collect_meshes<'a>(shape: &'a egui::Shape, meshes: &mut Vec<&'a egui::Mesh>) {
        match shape {
            egui::Shape::Mesh(mesh) => meshes.push(mesh),
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_meshes(shape, meshes);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn comb_paints_ten_strips_with_alternating_texture_offsets() {
        let ctx = Context::default();
        ctx.options_mut(|options| options.sync_window_theme = false);
        let old = ctx.load_texture(
            "comb-old",
            ColorImage::new([1, 1], vec![Color32::RED]),
            TextureOptions::NEAREST,
        );
        let new = ctx.load_texture(
            "comb-new",
            ColorImage::new([1, 1], vec![Color32::BLUE]),
            TextureOptions::NEAREST,
        );
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(400.0, 300.0));
        let t = 0.25;
        let geometry = geometry(rect, Transition::Comb, t);
        let visible = visible_rects(rect, Transition::Comb, t);
        assert_eq!(visible.len(), 10);
        let mut output = ctx.run_ui(input(1.0), |ui| {
            paint_transition(
                ui,
                rect,
                old.id(),
                new.id(),
                Transition::Comb,
                t,
                &geometry,
                &visible,
            );
        });
        output.textures_delta.clear();
        let mut meshes = Vec::new();
        for clipped in &output.shapes {
            collect_meshes(&clipped.shape, &mut meshes);
        }
        let new_meshes: Vec<_> = meshes
            .into_iter()
            .filter(|mesh| mesh.texture_id == new.id())
            .collect();
        assert_eq!(new_meshes.len(), 10);

        let remaining = rect.width() / 10.0 * (1.0 - crate::show::smooth(t));
        let mut offsets = Vec::new();
        for (strip, mesh) in new_meshes.into_iter().enumerate() {
            let left = mesh
                .vertices
                .iter()
                .map(|vertex| vertex.pos.x)
                .fold(f32::INFINITY, f32::min);
            let expected = if strip % 2 == 0 {
                rect.left() - remaining
            } else {
                rect.left() + remaining
            };
            assert!(
                (left - expected).abs() < 0.001,
                "strip {strip}: left {left}, expected {expected}"
            );
            offsets.push(left - rect.left());
        }
        assert!(offsets[0] < 0.0 && offsets[1] > 0.0);
        assert_ne!(offsets[0], offsets[1]);
    }

    #[test]
    fn closing_from_the_end_screen_keeps_the_last_slide() {
        let slides = slides(1);
        let mut show = ShowView::new(&slides, &[], (19_200, 10_800), 0, false);
        show.step(Step::Next, 1.0);
        assert!(show.is_end());
        assert_eq!(show.return_to(), Some(0));
        show.step(Step::Next, 2.0);
        assert!(show.close());
        assert_eq!(show.return_to(), Some(0));
    }

    #[test]
    fn push_subtypes_have_distinct_directions() {
        let mut info = SlideInfo {
            transition_type: 35,
            transition_subtype: 99,
            ..SlideInfo::default()
        };
        assert_eq!(transition(&info), Transition::Push);
        info.transition_subtype = 100;
        assert_eq!(transition(&info), Transition::PushUp);
    }

    #[test]
    fn missing_replacement_keeps_the_old_texture_until_the_new_one_paints() {
        let slides = slides(2);
        let ctx = Context::default();
        let texts = Texts::new("en");
        let mut show = ShowView::new(&slides, &[], (19_200, 10_800), 0, false);
        show.arrived(&ctx, 0, 1, 1, &[255; 4]);
        let old = show.texture(0).expect("first texture");
        let output = frame(&mut show, &ctx, &texts, 1.0, false);
        assert!(output_textures(&output).contains(&old));
        assert_eq!(show.last_painted, Some(0));

        show.step(Step::Next, 1.0);
        let output = frame(&mut show, &ctx, &texts, 1.1, false);
        assert!(
            output_textures(&output).contains(&old),
            "the old slide disappeared while its replacement was missing"
        );
        assert_eq!(show.previous, Some(0));
        assert_eq!(show.last_painted, Some(0));
        assert_eq!(show.picture_painted_at(1), None);

        show.arrived(&ctx, 1, 1, 1, &[255; 4]);
        let new = show.texture(1).expect("replacement texture");
        let output = frame(&mut show, &ctx, &texts, 1.2, false);
        let textures = output_textures(&output);
        assert!(textures.contains(&new));
        assert!(!textures.contains(&old));
        assert_eq!(show.previous, None);
        assert_eq!(show.last_painted, Some(1));
        assert!(show.picture_painted_at(1).is_some());
    }

    #[test]
    fn missing_back_target_also_keeps_the_last_painted_texture() {
        let slides = slides(2);
        let ctx = Context::default();
        let texts = Texts::new("en");
        let mut show = ShowView::new(&slides, &[], (19_200, 10_800), 0, false);
        show.arrived(&ctx, 0, 1, 1, &[255; 4]);
        show.arrived(&ctx, 1, 1, 1, &[255; 4]);
        let first = show.texture(0).expect("first texture");
        let second = show.texture(1).expect("second texture");
        frame(&mut show, &ctx, &texts, 1.0, false);
        show.step(Step::Next, 1.0);
        frame(&mut show, &ctx, &texts, 1.1, false);
        assert_eq!(show.last_painted, Some(1));

        show.pictures.remove(&0);
        show.step(Step::Back, 2.0);
        let output = frame(&mut show, &ctx, &texts, 2.1, false);
        let textures = output_textures(&output);
        assert!(textures.contains(&second));
        assert!(!textures.contains(&first));
        assert_eq!(show.previous, None);
        assert_eq!(show.last_painted, Some(1));
    }

    #[test]
    fn cache_retention_protects_the_fallback_during_a_jump() {
        let slides = slides(8);
        let ctx = Context::default();
        let texts = Texts::new("en");
        let mut show = ShowView::new(&slides, &[], (19_200, 10_800), 0, false);
        for part in 0..5 {
            show.arrived(&ctx, part, 1, 1, &[255; 4]);
        }
        frame(&mut show, &ctx, &texts, 1.0, false);
        show.step(Step::Last, 1.0);
        for part in 5..8 {
            show.arrived(&ctx, part, 1, 1, &[255; 4]);
        }
        assert!(
            show.pictures.contains_key(&0),
            "cache eviction discarded the visible fallback before slide 7 painted"
        );
        assert_eq!(show.last_painted, Some(0));
        assert_eq!(show.previous, Some(0));
        assert!(show.pictures.len() <= 5);
    }

    #[test]
    fn failed_and_missing_picture_replies_become_retryable() {
        let slides = slides(2);
        let ctx = Context::default();
        let mut show = ShowView::new(&slides, &[], (19_200, 10_800), 0, false);
        let now = Instant::now();

        show.in_flight.insert(0, now);
        show.arrived(&ctx, 0, 2, 2, &[0; 4]);
        assert!(!show.in_flight.contains_key(&0));
        assert!(!show.pictures.contains_key(&0));
        assert!(show.retry_after.contains_key(&0));

        show.in_flight.insert(1, now - PICTURE_REQUEST_TIMEOUT);
        show.expire_picture_requests(now);
        assert!(!show.in_flight.contains_key(&1));
        assert_eq!(show.picture_repaint_delay(now), Some(PICTURE_RETRY_DELAY));

        show.arrived(&ctx, 1, 1, 1, &[255; 4]);
        assert!(!show.retry_after.contains_key(&1));
        let valid = show.texture(1);
        show.arrived(&ctx, 1, 1, 1, &[]);
        assert_eq!(show.texture(1), valid, "bad reply replaced a valid texture");
        assert!(!show.retry_after.contains_key(&1));
    }

    #[test]
    fn utc_wall_clock_wraps_and_schedules_the_next_second() {
        let (text, _) = utc_clock(UNIX_EPOCH + Duration::from_secs(3_661)).expect("UTC time");
        assert_eq!(text, "01:01:01");
        let (text, _) = utc_clock(UNIX_EPOCH + Duration::from_secs(86_400)).expect("next day");
        assert_eq!(text, "00:00:00");
        let (_, delay) = utc_clock(UNIX_EPOCH + Duration::from_millis(1_250)).expect("Fraction");
        assert_eq!(delay, Duration::from_millis(750));
        assert!(utc_clock(UNIX_EPOCH - Duration::from_secs(1)).is_none());
    }

    #[test]
    fn idle_view_schedules_advance_pointer_and_presenter_clock() {
        let slides = slides(2);
        let infos = vec![
            SlideInfo {
                change: 1,
                duration: 4,
                ..SlideInfo::default()
            },
            SlideInfo::default(),
        ];
        let ctx = Context::default();
        let mut show = ShowView::new(&slides, &infos, (19_200, 10_800), 0, true);
        show.started = 10.0;
        show.slide_since = 10.0;
        show.last_pointer = 10.0;

        // egui 0.37 synchronizes the native theme on the first pass and sends
        // an immediate viewport repaint for that command. This test measures
        // only the deadlines requested by ShowView.
        ctx.options_mut(|options| options.sync_window_theme = false);
        // Consume egui's intentional initial immediate repaint before
        // measuring the deadlines requested by ShowView.
        let _ = idle_frame(&show, &ctx, 10.0, false);
        let output = idle_frame(&show, &ctx, 10.0, false);
        assert_eq!(repaint_delay(&output), POINTER_IDLE_DELAY);

        show.slide_since = 7.0;
        let output = idle_frame(&show, &ctx, 10.0, false);
        assert_eq!(repaint_delay(&output), Duration::from_secs(1));

        show.slide_since = 10.0;
        let output = idle_frame(&show, &ctx, 10.0, true);
        assert_eq!(repaint_delay(&output), Duration::from_secs(1));
    }

    #[test]
    fn no_animation_warning_is_emitted_once_per_show() {
        let slides = slides(1);
        let infos = vec![SlideInfo {
            effects: vec![Effect::default()],
            ..SlideInfo::default()
        }];
        let mut cached = ShowView::new(&slides, &infos, (19_200, 10_800), 0, false);
        assert!(cached.take_no_animation_warning());
        assert!(!cached.take_no_animation_warning());
        cached.set_info(&infos);
        assert!(!cached.take_no_animation_warning());

        let mut late = ShowView::new(&slides, &[], (19_200, 10_800), 0, false);
        assert!(!late.take_no_animation_warning());
        late.set_info(&infos);
        assert!(late.take_no_animation_warning());
        late.set_info(&infos);
        assert!(!late.take_no_animation_warning());

        let mut next_show = ShowView::new(&slides, &infos, (19_200, 10_800), 0, false);
        assert!(next_show.take_no_animation_warning());
    }
}
