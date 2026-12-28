// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pure slide-show state and transition geometry.
//!
//! This module deliberately contains no viewport, texture, input, or engine
//! code. `Show::new` receives only the visible document slide indices, in show
//! order. Transition times passed to the geometry functions are unsmoothed and
//! are eased here, so callers all get the same motion.

use std::time::Duration;

use eframe::egui::{Rect, Vec2, pos2, vec2};

/// What is displayed instead of, or over, the current slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Slide,
    Black,
    White,
}

/// How long the automatic pointer may be idle before it is hidden.
pub const POINTER_IDLE_DELAY: Duration = Duration::from_secs(3);

/// How the mouse pointer is presented.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    Auto,
    Hidden,
    Laser,
}

impl Pointer {
    /// Time until the automatic pointer must be hidden, or `None` when this
    /// frame already handles the deadline or the pointer mode has no deadline.
    pub fn hide_repaint_delay(self, idle: Duration) -> Option<Duration> {
        match self {
            Self::Auto if idle < POINTER_IDLE_DELAY => Some(POINTER_IDLE_DELAY - idle),
            _ => None,
        }
    }
}

/// A presentation command, independent of the key or mouse event that caused it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Next,
    Back,
    First,
    Last,
    /// A zero-based slide number in the document, not in the filtered show.
    To(usize),
    Black,
    White,
    End,
}

/// The pure state of a slide show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    /// Visible document slide indices, in show order; hidden slides are absent.
    slides: Vec<u32>,
    /// Index into `slides`; `slides.len()` is the black end screen.
    at: usize,
    screen: Screen,
    pointer: Pointer,
}

impl Show {
    /// Starts at the first visible slide. An empty show starts at its end screen.
    pub fn new(slides: impl IntoIterator<Item = u32>) -> Self {
        let slides: Vec<u32> = slides.into_iter().collect();
        let screen = if slides.is_empty() {
            Screen::Black
        } else {
            Screen::Slide
        };
        Self {
            slides,
            at: 0,
            screen,
            pointer: Pointer::Auto,
        }
    }

    /// Starts at `document_slide` when it is visible, otherwise at the first slide.
    pub fn starting_at(slides: impl IntoIterator<Item = u32>, document_slide: u32) -> Self {
        let mut show = Self::new(slides);
        show.go_to_document(document_slide);
        show
    }

    /// The visible document slide indices supplied to the constructor.
    pub fn slides(&self) -> &[u32] {
        &self.slides
    }

    /// The filtered-show position. This equals `slides().len()` at the end screen.
    pub fn position(&self) -> usize {
        self.at
    }

    /// The current document slide index, or `None` at the end screen.
    pub fn current(&self) -> Option<u32> {
        self.slides.get(self.at).copied()
    }

    pub fn is_end(&self) -> bool {
        self.at == self.slides.len()
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn pointer(&self) -> Pointer {
        self.pointer
    }

    pub fn set_pointer(&mut self, pointer: Pointer) {
        self.pointer = pointer;
    }

    /// Applies a command. `false` means that the presentation should close.
    ///
    /// Moving beyond the last slide first enters the end screen and returns
    /// `true`; another `Next` returns `false`. `To` uses document numbering and
    /// therefore does nothing for hidden or out-of-range slide numbers.
    pub fn step(&mut self, step: Step) -> bool {
        match step {
            Step::Next => {
                if self.is_end() {
                    return false;
                }
                self.at += 1;
                self.screen = if self.is_end() {
                    Screen::Black
                } else {
                    Screen::Slide
                };
            }
            Step::Back => {
                if self.is_end() {
                    if !self.slides.is_empty() {
                        self.at -= 1;
                        self.screen = Screen::Slide;
                    }
                } else if self.at > 0 {
                    self.at -= 1;
                    self.screen = Screen::Slide;
                }
                // At the first slide, Back is a complete no-op.
            }
            Step::First => {
                if !self.slides.is_empty() {
                    self.show_position(0);
                }
            }
            Step::Last => {
                if let Some(last) = self.slides.len().checked_sub(1) {
                    self.show_position(last);
                }
            }
            Step::To(document_slide) => {
                if let Ok(document_slide) = u32::try_from(document_slide) {
                    self.go_to_document(document_slide);
                }
            }
            Step::Black => self.toggle_screen(Screen::Black),
            Step::White => self.toggle_screen(Screen::White),
            Step::End => return false,
        }
        true
    }

    fn show_position(&mut self, at: usize) {
        self.at = at;
        self.screen = Screen::Slide;
    }

    fn go_to_document(&mut self, document_slide: u32) {
        if let Some(at) = self
            .slides
            .iter()
            .position(|&slide| slide == document_slide)
        {
            self.show_position(at);
        }
    }

    fn toggle_screen(&mut self, screen: Screen) {
        // The end screen is always black, rather than a toggleable overlay.
        if self.is_end() {
            return;
        }
        self.screen = if self.screen == screen {
            Screen::Slide
        } else {
            screen
        };
    }
}

/// Automatic-advance metadata for one slide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlideTiming {
    pub automatic: bool,
    pub delay: Duration,
}

impl SlideTiming {
    pub const fn manual() -> Self {
        Self {
            automatic: false,
            delay: Duration::ZERO,
        }
    }

    pub const fn automatic(delay: Duration) -> Self {
        Self {
            automatic: true,
            delay,
        }
    }

    /// Whether `Next` is due after `elapsed` on the current slide.
    pub fn is_due(self, elapsed: Duration) -> bool {
        self.automatic && elapsed >= self.delay
    }

    /// Time until an idle view must repaint to apply automatic advance.
    /// A due timing needs no further deadline because this frame advances it.
    pub fn advance_repaint_delay(self, elapsed: Duration) -> Option<Duration> {
        if self.automatic && elapsed < self.delay {
            Some(self.delay - elapsed)
        } else {
            None
        }
    }
}

impl Default for SlideTiming {
    fn default() -> Self {
        Self::manual()
    }
}

/// Time until the presenter clock's displayed whole second changes.
pub fn presenter_clock_repaint_delay(elapsed: Duration) -> Duration {
    let subsecond = u64::from(elapsed.subsec_nanos());
    if subsecond == 0 {
        Duration::from_secs(1)
    } else {
        Duration::from_nanos(1_000_000_000 - subsecond)
    }
}

/// Transitions with deterministic geometry in this module.
///
/// `Dissolve`, `Clock`, and `Shape` intentionally use `Fade` geometry until
/// they receive dedicated implementations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transition {
    None,
    Cut,
    Fade,
    ThroughBlack,
    Push,
    PushUp,
    Cover,
    Uncover,
    Wipe,
    Split,
    Box,
    Blinds,
    RandomBars,
    Checkerboard,
    Comb,
    Dissolve,
    Clock,
    Shape,
}

impl Transition {
    pub const fn is_fade_fallback(self) -> bool {
        matches!(self, Self::Dissolve | Self::Clock | Self::Shape)
    }
}

/// Geometry for one of the two images in a transition.
///
/// Paint the image at `rect.translate(offset)`, clipped to each rectangle in
/// `clips`, with `opacity`. The clips are in screen coordinates, not image
/// coordinates. Empty clips and zero opacity both mean that nothing is visible.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerGeometry {
    pub offset: Vec2,
    pub opacity: f32,
    pub clips: Vec<Rect>,
}

/// The complete deterministic geometry for a transition at one instant.
#[derive(Debug, Clone, PartialEq)]
pub struct TransitionGeometry {
    pub old: LayerGeometry,
    pub new: LayerGeometry,
    /// `Uncover` paints the old image after the new one; all others paint old
    /// first and new second. `ThroughBlack` is composited over a black background.
    pub old_on_top: bool,
}

/// Smooths a linear time in `0..=1` with `t²(3 - 2t)`.
///
/// Values outside the interval are clamped. NaN is treated as zero so geometry
/// remains deterministic even for invalid elapsed-time metadata.
pub fn smooth(t: f32) -> f32 {
    let t = if t.is_nan() { 0.0 } else { t.clamp(0.0, 1.0) };
    t * t * (3.0 - 2.0 * t)
}

/// Returns layer offsets, opacities, clips, and paint order at linear time `t`.
pub fn geometry(rect: Rect, transition: Transition, t: f32) -> TransitionGeometry {
    geometry_at(rect, transition, smooth(t))
}

/// Returns the visible screen rectangles of the new image at linear time `t`.
///
/// Animated transitions have no visible new image at `t = 0` and exactly the
/// whole `rect` at `t = 1`. `None` and `Cut` are the intentional exception at
/// zero: they show the new image immediately. Fade-like transitions have a
/// full-size clip at intermediate times and use opacity for their partial
/// visibility; zero-opacity clips are omitted here.
pub fn visible_rects(rect: Rect, transition: Transition, t: f32) -> Vec<Rect> {
    layer_clips(geometry(rect, transition, t).new.clips, rect)
}

fn geometry_at(rect: Rect, transition: Transition, t: f32) -> TransitionGeometry {
    let width = rect.width();
    let height = rect.height();
    let still = vec2(0.0, 0.0);
    let full = || vec![rect];
    let old_still = || LayerGeometry {
        offset: still,
        opacity: 1.0,
        clips: full(),
    };
    let new_still = |opacity, clips| LayerGeometry {
        offset: still,
        opacity,
        clips,
    };

    let mut result = match transition {
        Transition::None | Transition::Cut => TransitionGeometry {
            old: LayerGeometry {
                offset: still,
                opacity: 0.0,
                clips: Vec::new(),
            },
            new: new_still(1.0, full()),
            old_on_top: false,
        },
        Transition::Fade | Transition::Dissolve | Transition::Clock | Transition::Shape => {
            TransitionGeometry {
                old: old_still(),
                new: new_still(t, full()),
                old_on_top: false,
            }
        }
        Transition::ThroughBlack => {
            let (old_opacity, new_opacity) = if t <= 0.5 {
                (1.0 - 2.0 * t, 0.0)
            } else {
                (0.0, 2.0 * t - 1.0)
            };
            TransitionGeometry {
                old: LayerGeometry {
                    offset: still,
                    opacity: old_opacity,
                    clips: full(),
                },
                new: new_still(new_opacity, full()),
                old_on_top: false,
            }
        }
        Transition::Push => TransitionGeometry {
            old: LayerGeometry {
                offset: vec2(-t * width, 0.0),
                opacity: 1.0,
                clips: full(),
            },
            new: LayerGeometry {
                offset: vec2((1.0 - t) * width, 0.0),
                opacity: 1.0,
                clips: right_strip(rect, t),
            },
            old_on_top: false,
        },
        Transition::PushUp => TransitionGeometry {
            old: LayerGeometry {
                offset: vec2(0.0, -t * height),
                opacity: 1.0,
                clips: full(),
            },
            new: LayerGeometry {
                offset: vec2(0.0, (1.0 - t) * height),
                opacity: 1.0,
                clips: bottom_strip(rect, t),
            },
            old_on_top: false,
        },
        Transition::Cover => TransitionGeometry {
            old: old_still(),
            new: LayerGeometry {
                offset: vec2((1.0 - t) * width, 0.0),
                opacity: 1.0,
                clips: right_strip(rect, t),
            },
            old_on_top: false,
        },
        Transition::Uncover => TransitionGeometry {
            old: LayerGeometry {
                offset: vec2(-t * width, 0.0),
                opacity: 1.0,
                clips: full(),
            },
            new: new_still(1.0, right_strip(rect, t)),
            old_on_top: true,
        },
        Transition::Wipe => TransitionGeometry {
            old: old_still(),
            new: new_still(1.0, left_strip(rect, t)),
            old_on_top: false,
        },
        Transition::Split => TransitionGeometry {
            old: old_still(),
            new: new_still(
                1.0,
                positive(vec![fraction_rect(
                    rect,
                    0.5 - t / 2.0,
                    0.0,
                    0.5 + t / 2.0,
                    1.0,
                )]),
            ),
            old_on_top: false,
        },
        Transition::Box => TransitionGeometry {
            old: old_still(),
            new: new_still(
                1.0,
                positive(vec![fraction_rect(
                    rect,
                    0.5 - t / 2.0,
                    0.5 - t / 2.0,
                    0.5 + t / 2.0,
                    0.5 + t / 2.0,
                )]),
            ),
            old_on_top: false,
        },
        Transition::Blinds => TransitionGeometry {
            old: old_still(),
            new: new_still(1.0, comb_strips(rect, 8, t, false)),
            old_on_top: false,
        },
        Transition::RandomBars => TransitionGeometry {
            old: old_still(),
            new: new_still(
                1.0,
                (0..40)
                    .filter(|&strip| t >= random_bar_threshold(strip))
                    .map(|strip| vertical_strip(rect, strip, 40))
                    .collect(),
            ),
            old_on_top: false,
        },
        Transition::Checkerboard => TransitionGeometry {
            old: old_still(),
            new: new_still(1.0, checkerboard(rect, t)),
            old_on_top: false,
        },
        Transition::Comb => TransitionGeometry {
            old: old_still(),
            new: new_still(1.0, comb_strips(rect, COMB_STRIPS, t, true)),
            old_on_top: false,
        },
    };

    // Make the endpoint contract exact, including for patterns made of many
    // rectangles. Immediate transitions are the sole exception at t = 0.
    if t <= 0.0 && !matches!(transition, Transition::None | Transition::Cut) {
        result.new.clips.clear();
    }
    if t >= 1.0 {
        result.new.clips = full();
    }
    if result.old.opacity <= 0.0 {
        result.old.clips.clear();
    }
    if result.new.opacity <= 0.0 {
        result.new.clips.clear();
    }

    result
}

fn layer_clips(clips: Vec<Rect>, rect: Rect) -> Vec<Rect> {
    clips
        .into_iter()
        .map(|clip| clip.intersect(rect))
        .filter(|clip| clip.is_positive())
        .collect()
}

fn positive(clips: Vec<Rect>) -> Vec<Rect> {
    clips
        .into_iter()
        .filter(|clip| clip.is_positive())
        .collect()
}

fn fraction_rect(rect: Rect, left: f32, top: f32, right: f32, bottom: f32) -> Rect {
    Rect::from_min_max(
        pos2(
            rect.left() + left * rect.width(),
            rect.top() + top * rect.height(),
        ),
        pos2(
            rect.left() + right * rect.width(),
            rect.top() + bottom * rect.height(),
        ),
    )
}

fn left_strip(rect: Rect, t: f32) -> Vec<Rect> {
    if t >= 1.0 {
        vec![rect]
    } else {
        positive(vec![fraction_rect(rect, 0.0, 0.0, t, 1.0)])
    }
}

fn right_strip(rect: Rect, t: f32) -> Vec<Rect> {
    if t >= 1.0 {
        vec![rect]
    } else {
        positive(vec![fraction_rect(rect, 1.0 - t, 0.0, 1.0, 1.0)])
    }
}

fn bottom_strip(rect: Rect, t: f32) -> Vec<Rect> {
    if t >= 1.0 {
        vec![rect]
    } else {
        positive(vec![fraction_rect(rect, 0.0, 1.0 - t, 1.0, 1.0)])
    }
}

fn vertical_strip(rect: Rect, strip: usize, count: usize) -> Rect {
    fraction_rect(
        rect,
        strip as f32 / count as f32,
        0.0,
        (strip + 1) as f32 / count as f32,
        1.0,
    )
}

const COMB_STRIPS: usize = 10;

/// Texture movement of one Comb strip at linear time `t`. Even strips enter
/// from the left and odd strips from the right; the clip selects its band.
pub(crate) fn comb_strip_offset(rect: Rect, strip: usize, t: f32) -> Vec2 {
    let remaining = rect.width() / COMB_STRIPS as f32 * (1.0 - smooth(t));
    vec2(
        if strip.is_multiple_of(2) {
            -remaining
        } else {
            remaining
        },
        0.0,
    )
}

/// Vertical strips, each revealed within itself. `alternate` makes odd strips
/// grow from the right instead of the left (Comb); Blinds all grow from left.
fn comb_strips(rect: Rect, count: usize, t: f32, alternate: bool) -> Vec<Rect> {
    if t <= 0.0 {
        return Vec::new();
    }
    if t >= 1.0 {
        return vec![rect];
    }
    (0..count)
        .filter_map(|strip| {
            let whole = vertical_strip(rect, strip, count);
            let width = whole.width() * t;
            let left = if alternate && strip % 2 == 1 {
                whole.right() - width
            } else {
                whole.left()
            };
            let clip =
                Rect::from_min_max(pos2(left, whole.top()), pos2(left + width, whole.bottom()));
            clip.is_positive().then_some(clip)
        })
        .collect()
}

/// A fixed integer hash gives each of the 40 bars a stable threshold in (0, 1).
/// No runtime randomness or platform-dependent floating-point random source is
/// involved. Thresholds are compared with the already-smoothed transition time.
fn random_bar_threshold(strip: usize) -> f32 {
    let mut value = (strip as u32).wrapping_add(0x9e37_79b9);
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^= value >> 16;
    ((value & 0x00ff_ffff) as f32 + 0.5) / 16_777_216.0
}

fn checkerboard(rect: Rect, t: f32) -> Vec<Rect> {
    if t <= 0.0 {
        return Vec::new();
    }
    if t >= 1.0 {
        return vec![rect];
    }
    let mut clips = Vec::new();
    for row in 0..6 {
        for column in 0..10 {
            let even = (row + column) % 2 == 0;
            // Even fields occupy the first half; odd fields join in the second.
            if even || t > 0.5 {
                clips.push(fraction_rect(
                    rect,
                    column as f32 / 10.0,
                    row as f32 / 6.0,
                    (column + 1) as f32 / 10.0,
                    (row + 1) as f32 / 6.0,
                ));
            }
        }
    }
    clips
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Transition; 18] = [
        Transition::None,
        Transition::Cut,
        Transition::Fade,
        Transition::ThroughBlack,
        Transition::Push,
        Transition::PushUp,
        Transition::Cover,
        Transition::Uncover,
        Transition::Wipe,
        Transition::Split,
        Transition::Box,
        Transition::Blinds,
        Transition::RandomBars,
        Transition::Checkerboard,
        Transition::Comb,
        Transition::Dissolve,
        Transition::Clock,
        Transition::Shape,
    ];

    fn rect() -> Rect {
        Rect::from_min_max(pos2(100.0, 50.0), pos2(500.0, 350.0))
    }

    fn assert_rect(actual: Rect, expected: Rect) {
        assert_eq!(actual.min, expected.min);
        assert_eq!(actual.max, expected.max);
    }

    fn area(rects: &[Rect]) -> f32 {
        rects.iter().map(|rect| rect.width() * rect.height()).sum()
    }

    #[test]
    fn hidden_slides_are_omitted_and_to_uses_document_numbers() {
        let mut show = Show::new([0, 2, 4]);
        assert_eq!(show.slides(), &[0, 2, 4]);
        assert_eq!(show.current(), Some(0));

        assert!(show.step(Step::To(1)));
        assert_eq!(show.position(), 0);
        assert_eq!(show.current(), Some(0));

        assert!(show.step(Step::To(2)));
        assert_eq!(show.position(), 1);
        assert_eq!(show.current(), Some(2));

        assert!(show.step(Step::To(4)));
        assert_eq!(show.position(), 2);
        assert_eq!(show.current(), Some(4));
    }

    #[test]
    fn back_at_start_stays() {
        let mut show = Show::new([0, 2]);
        let before = show.clone();
        assert!(show.step(Step::Back));
        assert_eq!(show, before);
        assert_eq!(show.position(), 0);
        assert_eq!(show.current(), Some(0));

        show.step(Step::Black);
        let covered = show.clone();
        assert!(show.step(Step::Back));
        assert_eq!(show, covered);
    }

    #[test]
    fn next_reaches_end_then_closes() {
        let mut show = Show::new([0, 1, 2]);
        assert!(show.step(Step::Next));
        assert!(show.step(Step::Next));
        assert_eq!(show.current(), Some(2));
        assert!(!show.is_end());

        assert!(show.step(Step::Next));
        assert!(show.is_end());
        assert_eq!(show.position(), 3);
        assert_eq!(show.current(), None);
        assert_eq!(show.screen(), Screen::Black);

        let end = show.clone();
        assert!(!show.step(Step::Next));
        assert_eq!(show, end);
    }

    #[test]
    fn three_document_slides_with_middle_hidden_reach_end_in_two_steps() {
        // F5 starts on document slide 0; document slide 1 is hidden.
        let mut show = Show::new([0, 2]);
        assert_eq!(show.current(), Some(0));
        assert!(show.step(Step::Next));
        assert_eq!(show.current(), Some(2));
        assert!(!show.is_end());
        assert!(show.step(Step::Next));
        assert!(show.is_end());
        assert_eq!(show.screen(), Screen::Black);
        assert!(!show.step(Step::Next));
    }

    #[test]
    fn invalid_to_is_a_complete_no_op() {
        let mut show = Show::new([0, 2]);
        assert!(show.step(Step::Black));
        let before = show.clone();
        for number in [1, 3, 99, usize::MAX] {
            assert!(show.step(Step::To(number)));
            assert_eq!(show, before);
        }
    }

    #[test]
    fn valid_to_can_leave_the_end_screen() {
        let mut show = Show::new([0, 2]);
        show.step(Step::Last);
        show.step(Step::Next);
        assert!(show.is_end());
        assert!(show.step(Step::To(0)));
        assert!(!show.is_end());
        assert_eq!(show.current(), Some(0));
        assert_eq!(show.screen(), Screen::Slide);
    }

    #[test]
    fn black_and_white_toggle_back_to_the_slide() {
        let mut show = Show::new([0]);
        assert!(show.step(Step::Black));
        assert_eq!(show.screen(), Screen::Black);
        assert!(show.step(Step::Black));
        assert_eq!(show.screen(), Screen::Slide);

        assert!(show.step(Step::White));
        assert_eq!(show.screen(), Screen::White);
        assert!(show.step(Step::White));
        assert_eq!(show.screen(), Screen::Slide);

        assert!(show.step(Step::White));
        assert!(show.step(Step::Black));
        assert_eq!(show.screen(), Screen::Black);
    }

    #[test]
    fn navigation_dismisses_a_color_overlay() {
        let mut show = Show::new([0, 1]);
        show.step(Step::Black);
        show.step(Step::Next);
        assert_eq!(show.screen(), Screen::Slide);
        assert_eq!(show.current(), Some(1));
        show.step(Step::White);
        show.step(Step::Back);
        assert_eq!(show.screen(), Screen::Slide);
        assert_eq!(show.current(), Some(0));
    }

    #[test]
    fn first_last_and_back_from_end() {
        let mut show = Show::new([0, 2, 4]);
        assert!(show.step(Step::Last));
        assert_eq!(show.current(), Some(4));
        assert!(!show.is_end());
        assert!(show.step(Step::Next));
        assert!(show.is_end());
        assert!(show.step(Step::Back));
        assert_eq!(show.current(), Some(4));
        assert!(show.step(Step::First));
        assert_eq!(show.current(), Some(0));
    }

    #[test]
    fn end_closes_immediately_without_changing_state() {
        let mut show = Show::new([0, 1]);
        let before = show.clone();
        assert!(!show.step(Step::End));
        assert_eq!(show, before);
    }

    #[test]
    fn end_screen_stays_black_when_color_keys_are_pressed() {
        let mut show = Show::new([0]);
        show.step(Step::Next);
        let before = show.clone();
        assert!(show.step(Step::White));
        assert_eq!(show, before);
        assert!(show.step(Step::Black));
        assert_eq!(show, before);
    }

    #[test]
    fn empty_show_is_at_end_and_only_end_or_next_close_it() {
        let mut show = Show::new([]);
        assert!(show.is_end());
        assert_eq!(show.current(), None);
        assert_eq!(show.screen(), Screen::Black);
        for step in [Step::Back, Step::First, Step::Last, Step::To(0)] {
            assert!(show.step(step));
            assert!(show.is_end());
        }
        assert!(!show.step(Step::Next));
        assert!(!show.step(Step::End));
    }

    #[test]
    fn starting_at_uses_a_visible_document_slide() {
        let show = Show::starting_at([0, 2, 4], 2);
        assert_eq!(show.current(), Some(2));
        assert_eq!(show.position(), 1);
        let hidden = Show::starting_at([0, 2, 4], 1);
        assert_eq!(hidden.current(), Some(0));
    }

    #[test]
    fn pointer_is_independent_pure_state() {
        let mut show = Show::new([0]);
        assert_eq!(show.pointer(), Pointer::Auto);
        show.set_pointer(Pointer::Laser);
        assert_eq!(show.pointer(), Pointer::Laser);
        show.step(Step::Next);
        assert_eq!(show.pointer(), Pointer::Laser);
        show.set_pointer(Pointer::Hidden);
        assert_eq!(show.pointer(), Pointer::Hidden);
    }

    #[test]
    fn automatic_advance_waits_for_its_delay() {
        let manual = SlideTiming::manual();
        assert!(!manual.is_due(Duration::from_secs(100)));
        let automatic = SlideTiming::automatic(Duration::from_secs(3));
        assert!(!automatic.is_due(Duration::from_secs(2)));
        assert!(automatic.is_due(Duration::from_secs(3)));
        assert!(automatic.is_due(Duration::from_secs(4)));
        assert!(SlideTiming::automatic(Duration::ZERO).is_due(Duration::ZERO));
        assert_eq!(SlideTiming::default(), manual);
    }

    #[test]
    fn idle_deadlines_cover_advance_pointer_and_presenter_clock() {
        let automatic = SlideTiming::automatic(Duration::from_secs(3));
        assert_eq!(
            automatic.advance_repaint_delay(Duration::from_secs(1)),
            Some(Duration::from_secs(2))
        );
        assert_eq!(
            automatic.advance_repaint_delay(Duration::from_secs(3)),
            None
        );
        assert_eq!(
            automatic.advance_repaint_delay(Duration::from_secs(4)),
            None
        );
        assert_eq!(
            SlideTiming::manual().advance_repaint_delay(Duration::ZERO),
            None
        );

        assert_eq!(
            Pointer::Auto.hide_repaint_delay(Duration::from_millis(1250)),
            Some(Duration::from_millis(1750))
        );
        assert_eq!(Pointer::Auto.hide_repaint_delay(POINTER_IDLE_DELAY), None);
        assert_eq!(Pointer::Hidden.hide_repaint_delay(Duration::ZERO), None);
        assert_eq!(Pointer::Laser.hide_repaint_delay(Duration::ZERO), None);

        assert_eq!(
            presenter_clock_repaint_delay(Duration::ZERO),
            Duration::from_secs(1)
        );
        assert_eq!(
            presenter_clock_repaint_delay(Duration::from_millis(1250)),
            Duration::from_millis(750)
        );
        assert_eq!(
            presenter_clock_repaint_delay(Duration::from_secs(2)),
            Duration::from_secs(1)
        );
    }

    #[test]
    fn smoothing_is_deterministic_and_clamped() {
        assert_eq!(smooth(0.0), 0.0);
        assert_eq!(smooth(0.5), 0.5);
        assert_eq!(smooth(1.0), 1.0);
        assert_eq!(smooth(0.25), 0.15625);
        assert_eq!(smooth(-1.0), 0.0);
        assert_eq!(smooth(2.0), 1.0);
        assert_eq!(smooth(f32::NAN), 0.0);
    }

    #[test]
    fn every_transition_has_exact_endpoint_visibility() {
        for transition in ALL {
            let start = visible_rects(rect(), transition, 0.0);
            if matches!(transition, Transition::None | Transition::Cut) {
                assert_eq!(start, vec![rect()], "{transition:?} at t=0");
            } else {
                assert!(start.is_empty(), "{transition:?} at t=0: {start:?}");
            }
            assert_eq!(
                visible_rects(rect(), transition, 1.0),
                vec![rect()],
                "{transition:?} at t=1"
            );

            let end = geometry(rect(), transition, 1.0);
            assert_eq!(end.new.offset, vec2(0.0, 0.0), "{transition:?}");
            assert_eq!(end.new.opacity, 1.0, "{transition:?}");
            assert_eq!(end.new.clips, vec![rect()], "{transition:?}");
        }
    }

    #[test]
    fn endpoint_geometry_also_handles_empty_rectangles() {
        let empty = Rect::from_min_max(pos2(4.0, 8.0), pos2(4.0, 8.0));
        for transition in ALL {
            assert!(visible_rects(empty, transition, 0.5).is_empty());
            assert!(visible_rects(empty, transition, 1.0).is_empty());
        }
    }

    #[test]
    fn none_and_cut_show_the_new_image_immediately() {
        for transition in [Transition::None, Transition::Cut] {
            for t in [0.0, 0.25, 1.0] {
                let geometry = geometry(rect(), transition, t);
                assert_eq!(geometry.new.clips, vec![rect()]);
                assert_eq!(geometry.new.opacity, 1.0);
                assert!(geometry.old.clips.is_empty());
                assert_eq!(geometry.old.opacity, 0.0);
            }
        }
    }

    #[test]
    fn fade_uses_new_image_opacity() {
        let t = smooth(0.25);
        let geometry = geometry(rect(), Transition::Fade, 0.25);
        assert_eq!(geometry.old.opacity, 1.0);
        assert_eq!(geometry.new.opacity, t);
        assert_eq!(geometry.new.offset, vec2(0.0, 0.0));
        assert_eq!(visible_rects(rect(), Transition::Fade, 0.25), vec![rect()]);
        assert!(!Transition::Fade.is_fade_fallback());
    }

    #[test]
    fn dissolve_clock_and_shape_are_fade_fallbacks() {
        for transition in [Transition::Dissolve, Transition::Clock, Transition::Shape] {
            assert!(transition.is_fade_fallback());
            for t in [0.0, 0.2, 0.5, 0.8, 1.0] {
                assert_eq!(
                    geometry(rect(), transition, t),
                    geometry(rect(), Transition::Fade, t)
                );
            }
        }
    }

    #[test]
    fn through_black_crossfades_around_a_black_midpoint() {
        let start = geometry(rect(), Transition::ThroughBlack, 0.0);
        assert_eq!(start.old.opacity, 1.0);
        assert_eq!(start.new.opacity, 0.0);
        assert!(start.new.clips.is_empty());

        let middle = geometry(rect(), Transition::ThroughBlack, 0.5);
        assert_eq!(middle.old.opacity, 0.0);
        assert_eq!(middle.new.opacity, 0.0);
        assert!(middle.old.clips.is_empty());
        assert!(middle.new.clips.is_empty());
        assert!(visible_rects(rect(), Transition::ThroughBlack, 0.5).is_empty());

        let t = smooth(0.75);
        let end = geometry(rect(), Transition::ThroughBlack, 0.75);
        assert_eq!(end.old.opacity, 0.0);
        assert_eq!(end.new.opacity, 2.0 * t - 1.0);
        assert_eq!(
            visible_rects(rect(), Transition::ThroughBlack, 0.75),
            vec![rect()]
        );
    }

    #[test]
    fn push_moves_both_images_and_reveals_from_the_right() {
        let geometry = geometry(rect(), Transition::Push, 0.5);
        assert_eq!(geometry.old.offset, vec2(-200.0, 0.0));
        assert_eq!(geometry.new.offset, vec2(200.0, 0.0));
        assert!(!geometry.old_on_top);
        assert_rect(
            visible_rects(rect(), Transition::Push, 0.5)[0],
            Rect::from_min_max(pos2(300.0, 50.0), pos2(500.0, 350.0)),
        );
    }

    #[test]
    fn push_up_moves_both_images_upward_and_reveals_from_the_bottom() {
        let geometry = geometry(rect(), Transition::PushUp, 0.5);
        assert_eq!(geometry.old.offset, vec2(0.0, -150.0));
        assert_eq!(geometry.new.offset, vec2(0.0, 150.0));
        assert!(!geometry.old_on_top);
        assert_rect(
            visible_rects(rect(), Transition::PushUp, 0.5)[0],
            Rect::from_min_max(pos2(100.0, 200.0), pos2(500.0, 350.0)),
        );

        // Also check a non-symmetric instant without smoothing hiding a sign error.
        let quarter = geometry_at(rect(), Transition::PushUp, 0.25);
        assert_eq!(quarter.old.offset, vec2(0.0, -75.0));
        assert_eq!(quarter.new.offset, vec2(0.0, 225.0));
        assert_rect(
            quarter.new.clips[0],
            Rect::from_min_max(pos2(100.0, 275.0), pos2(500.0, 350.0)),
        );
    }

    #[test]
    fn cover_moves_only_the_new_image() {
        let geometry = geometry(rect(), Transition::Cover, 0.5);
        assert_eq!(geometry.old.offset, vec2(0.0, 0.0));
        assert_eq!(geometry.new.offset, vec2(200.0, 0.0));
        assert_eq!(geometry.old.clips, vec![rect()]);
        assert_eq!(area(&geometry.new.clips), 400.0 * 300.0 * 0.5);
    }

    #[test]
    fn uncover_moves_old_image_above_a_resting_new_image() {
        let geometry = geometry(rect(), Transition::Uncover, 0.5);
        assert!(geometry.old_on_top);
        assert_eq!(geometry.old.offset, vec2(-200.0, 0.0));
        assert_eq!(geometry.new.offset, vec2(0.0, 0.0));
        assert_rect(
            geometry.new.clips[0],
            Rect::from_min_max(pos2(300.0, 50.0), pos2(500.0, 350.0)),
        );
    }

    #[test]
    fn wipe_clips_the_new_image_from_the_left() {
        let geometry = geometry(rect(), Transition::Wipe, 0.5);
        assert_eq!(geometry.new.offset, vec2(0.0, 0.0));
        assert_rect(
            geometry.new.clips[0],
            Rect::from_min_max(pos2(100.0, 50.0), pos2(300.0, 350.0)),
        );
    }

    #[test]
    fn split_grows_from_the_horizontal_center() {
        let geometry = geometry(rect(), Transition::Split, 0.5);
        assert_rect(
            geometry.new.clips[0],
            Rect::from_min_max(pos2(200.0, 50.0), pos2(400.0, 350.0)),
        );
    }

    #[test]
    fn box_grows_from_the_center_on_both_axes() {
        let geometry = geometry(rect(), Transition::Box, 0.5);
        assert_rect(
            geometry.new.clips[0],
            Rect::from_min_max(pos2(200.0, 125.0), pos2(400.0, 275.0)),
        );
    }

    #[test]
    fn blinds_has_eight_independently_opening_strips() {
        let clips = visible_rects(rect(), Transition::Blinds, 0.5);
        assert_eq!(clips.len(), 8);
        for (index, clip) in clips.iter().enumerate() {
            let whole = vertical_strip(rect(), index, 8);
            assert_eq!(clip.height(), rect().height());
            assert_eq!(clip.width(), whole.width() * 0.5);
            assert_eq!(clip.left(), whole.left());
        }
        assert_eq!(area(&clips), area(&[rect()]) * 0.5);
    }

    #[test]
    fn random_bars_are_fixed_binary_and_deterministic() {
        for strip in 0..40 {
            let threshold = random_bar_threshold(strip);
            assert!(threshold > 0.0 && threshold < 1.0);
            assert!(
                geometry_at(rect(), Transition::RandomBars, threshold)
                    .new
                    .clips
                    .contains(&vertical_strip(rect(), strip, 40))
            );
            assert!(
                !geometry_at(rect(), Transition::RandomBars, threshold - f32::EPSILON)
                    .new
                    .clips
                    .contains(&vertical_strip(rect(), strip, 40))
            );
        }
        let first = visible_rects(rect(), Transition::RandomBars, 0.37);
        let second = visible_rects(rect(), Transition::RandomBars, 0.37);
        assert_eq!(first, second);
        assert!(first.len() < 40);
        for clip in first {
            assert_eq!(clip.height(), rect().height());
            assert_eq!(clip.width(), rect().width() / 40.0);
        }
    }

    #[test]
    fn checkerboard_has_ten_by_six_fields_in_two_phases() {
        let first = geometry_at(rect(), Transition::Checkerboard, 0.25);
        assert_eq!(first.new.clips.len(), 30);
        let mut even_fields = Vec::new();
        for row in 0..6 {
            for column in 0..10 {
                if (row + column) % 2 == 0 {
                    even_fields.push(fraction_rect(
                        rect(),
                        column as f32 / 10.0,
                        row as f32 / 6.0,
                        (column + 1) as f32 / 10.0,
                        (row + 1) as f32 / 6.0,
                    ));
                }
            }
        }
        assert_eq!(first.new.clips, even_fields);
        for clip in &first.new.clips {
            assert_eq!(clip.width(), rect().width() / 10.0);
            assert_eq!(clip.height(), rect().height() / 6.0);
        }
        let second = geometry_at(rect(), Transition::Checkerboard, 0.75);
        assert_eq!(second.new.clips.len(), 60);
        assert_eq!(area(&second.new.clips), area(&[rect()]));
    }

    #[test]
    fn comb_has_ten_strips_alternating_direction() {
        let clips = visible_rects(rect(), Transition::Comb, 0.5);
        assert_eq!(clips.len(), 10);
        for (index, clip) in clips.iter().enumerate() {
            let whole = vertical_strip(rect(), index, 10);
            assert_eq!(clip.width(), whole.width() * 0.5);
            if index % 2 == 0 {
                assert_eq!(clip.left(), whole.left());
            } else {
                assert_eq!(clip.right(), whole.right());
            }
        }
    }

    #[test]
    fn comb_texture_offsets_alternate_and_finish_at_zero() {
        for (t, distance) in [(0.0, 40.0), (0.5, 20.0), (1.0, 0.0)] {
            for strip in 0..COMB_STRIPS {
                let offset = comb_strip_offset(rect(), strip, t);
                let expected = if strip % 2 == 0 { -distance } else { distance };
                assert_eq!(offset, vec2(expected, 0.0), "strip {strip} at {t}");
            }
        }
    }

    #[test]
    fn all_intermediate_clips_are_positive_and_inside_the_slide() {
        for transition in ALL {
            for t in [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 1.0] {
                let clips = visible_rects(rect(), transition, t);
                for clip in clips {
                    assert!(clip.is_positive(), "{transition:?} at {t}");
                    assert!(clip.min.x >= rect().left());
                    assert!(clip.min.y >= rect().top());
                    assert!(clip.max.x <= rect().right());
                    assert!(clip.max.y <= rect().bottom());
                }
            }
        }
    }

    #[test]
    fn out_of_range_times_have_endpoint_geometry() {
        for transition in ALL {
            assert_eq!(
                visible_rects(rect(), transition, -10.0),
                visible_rects(rect(), transition, 0.0)
            );
            assert_eq!(
                visible_rects(rect(), transition, 10.0),
                visible_rects(rect(), transition, 1.0)
            );
        }
    }

    #[test]
    fn layer_clips_helper_discards_empty_and_outside_rectangles() {
        let clips = layer_clips(
            vec![
                rect(),
                Rect::from_min_max(pos2(-100.0, -100.0), pos2(-50.0, -50.0)),
                Rect::from_min_max(pos2(200.0, 200.0), pos2(200.0, 300.0)),
            ],
            rect(),
        );
        assert_eq!(clips, vec![rect()]);
    }
}
