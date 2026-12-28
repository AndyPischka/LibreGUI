// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Mouse state for inserting slide shapes and text boxes.

use eframe::egui::Pos2;
use protocol::{Area, Edit, MouseKind};

use crate::input::{COMMAND, SHIFT};
use crate::tiles::TWIPS_PER_POINT;

/// How far the pointer must move before a click becomes a drag, in points.
const DRAG_THRESHOLD: f32 = 4.0;

/// Work the parent must do after the view has handled a drawing gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// Run the catalog command with this exact id. If `area` is present, follow
    /// the insert with `.uno:TransformDialog` for that frame; otherwise the
    /// insert keeps LibreOffice's centered default size and position.
    InsertShape {
        command: &'static str,
        area: Option<Area>,
    },
}

/// Pointer input for one frame. `inside` only gates the initial press; an
/// active drag continues outside the view until its release.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pointer {
    pub position: Pos2,
    pub origin: Pos2,
    pub zoom: f32,
    pub pressed: bool,
    pub down: bool,
    pub inside: bool,
    pub shift: bool,
    pub command: bool,
}

/// The active insertion gesture, if any.
#[derive(Debug, Default)]
pub(crate) struct Drawing {
    state: State,
    actions: Vec<Action>,
}

#[derive(Debug, Default)]
enum State {
    #[default]
    Idle,
    Shape(Shape),
    Text(Option<TextDrag>),
}

#[derive(Debug)]
struct Shape {
    command: &'static str,
    start: Pos2,
    area: Option<Area>,
    down: bool,
    dragged: bool,
}

#[derive(Debug)]
struct TextDrag {
    last: Pos2,
    at: (i32, i32),
}

impl Drawing {
    /// Arms shape insertion without sending its UNO command yet.
    pub(crate) fn begin(&mut self, command: &'static str) {
        self.state = State::Shape(Shape {
            command,
            start: Pos2::ZERO,
            area: None,
            down: false,
            dragged: false,
        });
    }

    /// Arms the mouse passthrough used after the parent sends `.uno:Text`.
    pub(crate) fn begin_text(&mut self) {
        self.state = State::Text(None);
    }

    /// Cancels the active gesture without completing it.
    pub(crate) fn cancel(&mut self) -> bool {
        let active = self.active();
        self.state = State::Idle;
        active
    }

    /// Cancels with Escape. LibreOffice already received `.uno:Text` and any
    /// text mouse events, so it also needs the key; shape insertion has not
    /// sent UNO yet and needs no document edit.
    pub(crate) fn escape(&mut self) -> Option<Edit> {
        let edit = match &self.state {
            State::Text(_) => Some(Edit::Key {
                character: 0,
                code: 1281,
            }),
            _ => None,
        };
        self.cancel();
        edit
    }

    pub(crate) fn active(&self) -> bool {
        !matches!(self.state, State::Idle)
    }

    pub(crate) fn shape_active(&self) -> bool {
        matches!(self.state, State::Shape(_))
    }

    /// The dragged frame to paint, in twips. Armed clicks and text passthrough
    /// have no preview.
    pub(crate) fn preview(&self) -> Option<Area> {
        match &self.state {
            State::Shape(shape) => shape.area,
            _ => None,
        }
    }

    /// Takes completed shape insertions, leaving the queue empty.
    pub(crate) fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    /// Handles one frame of pointer input. Text passthrough returns the
    /// `Edit::Mouse` to forward; shape completion is queued as an [`Action`].
    pub(crate) fn pointer(&mut self, pointer: Pointer) -> Option<Edit> {
        let (edit, finished) = match &mut self.state {
            State::Idle => (None, false),
            State::Shape(shape) => {
                let finished = shape.pointer(pointer, &mut self.actions);
                (None, finished)
            }
            State::Text(drag) => text_pointer(drag, pointer),
        };
        if finished {
            self.state = State::Idle;
        }
        edit
    }
}

impl Shape {
    /// Returns `true` when this pointer frame completes the gesture.
    fn pointer(&mut self, pointer: Pointer, actions: &mut Vec<Action>) -> bool {
        if pointer.pressed && pointer.inside {
            self.start = pointer.position;
            self.area = None;
            self.down = true;
            self.dragged = false;
        }
        if !self.down {
            return false;
        }

        self.update(pointer);
        if pointer.down {
            return false;
        }

        self.down = false;
        let area = if self.dragged { self.area } else { None };
        actions.push(Action::InsertShape {
            command: self.command,
            area,
        });
        true
    }

    fn update(&mut self, pointer: Pointer) {
        if self.start.distance(pointer.position) > DRAG_THRESHOLD {
            self.dragged = true;
        }
        if self.dragged {
            self.area = Some(rectangle(
                twips(pointer.origin, self.start, pointer.zoom),
                twips(pointer.origin, pointer.position, pointer.zoom),
                pointer.shift,
            ));
        }
    }
}

fn text_pointer(drag: &mut Option<TextDrag>, pointer: Pointer) -> (Option<Edit>, bool) {
    let at = twips(pointer.origin, pointer.position, pointer.zoom);
    let modifiers = modifiers(pointer);
    let event = |kind| Edit::Mouse {
        kind,
        x: at.0,
        y: at.1,
        clicks: 1,
        modifiers,
    };

    if pointer.pressed && pointer.inside {
        *drag = Some(TextDrag {
            last: pointer.position,
            at,
        });
        return (Some(event(MouseKind::Down)), false);
    }
    let Some(current) = drag else {
        return (None, false);
    };
    if pointer.down {
        if current.last != pointer.position {
            current.last = pointer.position;
            if current.at != at {
                current.at = at;
                return (Some(event(MouseKind::Move)), false);
            }
        }
        return (None, false);
    }
    (Some(event(MouseKind::Up)), true)
}

fn modifiers(pointer: Pointer) -> i32 {
    (if pointer.shift { SHIFT } else { 0 }) | (if pointer.command { COMMAND } else { 0 })
}

/// Converts screen points to document twips using the view's origin and zoom.
pub(crate) fn twips(origin: Pos2, position: Pos2, zoom: f32) -> (i32, i32) {
    let twips = (position - origin) * (TWIPS_PER_POINT / zoom);
    (twips.x.round() as i32, twips.y.round() as i32)
}

/// A normalized frame between two twip positions. Shift uses the larger
/// delta for both axes and preserves the drag direction on each axis.
fn rectangle(start: (i32, i32), end: (i32, i32), square: bool) -> Area {
    let (mut dx, mut dy) = (end.0.saturating_sub(start.0), end.1.saturating_sub(start.1));
    if square {
        let side = dx.saturating_abs().max(dy.saturating_abs());
        dx = if dx < 0 { -side } else { side };
        dy = if dy < 0 { -side } else { side };
    }
    Area {
        x: if dx < 0 {
            start.0.saturating_add(dx)
        } else {
            start.0
        },
        y: if dy < 0 {
            start.1.saturating_add(dy)
        } else {
            start.1
        },
        width: dx.saturating_abs(),
        height: dy.saturating_abs(),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;

    use super::*;

    fn pointer(position: Pos2) -> Pointer {
        Pointer {
            position,
            origin: Pos2::ZERO,
            zoom: 1.0,
            pressed: false,
            down: true,
            inside: true,
            shift: false,
            command: false,
        }
    }

    fn press(drawing: &mut Drawing, position: Pos2) -> Option<Edit> {
        drawing.pointer(Pointer {
            pressed: true,
            ..pointer(position)
        })
    }

    fn release(drawing: &mut Drawing, position: Pos2) -> Option<Edit> {
        drawing.pointer(Pointer {
            down: false,
            ..pointer(position)
        })
    }

    #[test]
    fn shape_click_returns_the_exact_id_without_an_area() {
        let mut drawing = Drawing::default();
        drawing.begin("shape-rectangle");
        assert_eq!(press(&mut drawing, pos2(10.0, 20.0)), None);
        assert!(drawing.active());
        assert_eq!(release(&mut drawing, pos2(10.0, 20.0)), None);

        assert!(!drawing.active());
        assert_eq!(
            drawing.take_actions(),
            vec![Action::InsertShape {
                command: "shape-rectangle",
                area: None,
            }]
        );
        assert!(drawing.take_actions().is_empty());
    }

    #[test]
    fn shape_drag_returns_a_normalized_twip_area() {
        let mut drawing = Drawing::default();
        drawing.begin("shape-ellipse");
        let origin = pos2(100.0, 50.0);
        let start = pos2(130.0, 80.0);
        let end = pos2(110.0, 120.0);
        drawing.pointer(Pointer {
            position: start,
            origin,
            zoom: 2.0,
            pressed: true,
            down: true,
            inside: true,
            shift: false,
            command: false,
        });
        drawing.pointer(Pointer {
            position: end,
            origin,
            zoom: 2.0,
            pressed: false,
            down: true,
            inside: true,
            shift: false,
            command: false,
        });
        assert!(drawing.preview().is_some());
        drawing.pointer(Pointer {
            position: end,
            origin,
            zoom: 2.0,
            pressed: false,
            down: false,
            inside: true,
            shift: false,
            command: false,
        });
        assert_eq!(
            drawing.take_actions(),
            vec![Action::InsertShape {
                command: "shape-ellipse",
                area: Some(Area {
                    x: 75,
                    y: 225,
                    width: 150,
                    height: 300,
                }),
            }]
        );
    }

    #[test]
    fn shift_makes_width_and_height_equal_in_either_direction() {
        let start = (1_500, 1_500);
        assert_eq!(
            rectangle(start, (1_950, 2_700), true),
            Area {
                x: 1_500,
                y: 1_500,
                width: 1_200,
                height: 1_200,
            }
        );
        assert_eq!(
            rectangle(start, (1_950, 300), true),
            Area {
                x: 1_500,
                y: 300,
                width: 1_200,
                height: 1_200,
            }
        );
        assert_eq!(
            rectangle(start, (300, 1_950), true),
            Area {
                x: 300,
                y: 1_500,
                width: 1_200,
                height: 1_200,
            }
        );
    }

    #[test]
    fn escape_cancels_without_completing_a_shape() {
        let mut drawing = Drawing::default();
        drawing.begin("shape-diamond");
        press(&mut drawing, pos2(10.0, 10.0));
        drawing.pointer(pointer(pos2(30.0, 40.0)));
        assert!(drawing.preview().is_some());

        assert_eq!(drawing.escape(), None);
        assert!(!drawing.active());
        assert_eq!(drawing.preview(), None);
        assert!(drawing.take_actions().is_empty());
        assert!(!drawing.cancel());
        assert_eq!(release(&mut drawing, pos2(30.0, 40.0)), None);
        assert!(drawing.take_actions().is_empty());
    }

    #[test]
    fn text_box_forwards_down_move_and_up_then_ends() {
        let mut drawing = Drawing::default();
        drawing.begin_text();
        assert_eq!(
            press(&mut drawing, pos2(15.0, 30.0)),
            Some(Edit::Mouse {
                kind: MouseKind::Down,
                x: 225,
                y: 450,
                clicks: 1,
                modifiers: 0,
            })
        );
        assert_eq!(
            drawing.pointer(Pointer {
                shift: true,
                command: true,
                ..pointer(pos2(30.0, 45.0))
            }),
            Some(Edit::Mouse {
                kind: MouseKind::Move,
                x: 450,
                y: 675,
                clicks: 1,
                modifiers: SHIFT | COMMAND,
            })
        );
        assert_eq!(
            release(&mut drawing, pos2(30.0, 45.0)),
            Some(Edit::Mouse {
                kind: MouseKind::Up,
                x: 450,
                y: 675,
                clicks: 1,
                modifiers: 0,
            })
        );
        assert!(!drawing.active());
        assert_eq!(drawing.pointer(pointer(pos2(60.0, 75.0))), None);
    }

    #[test]
    fn escape_cancels_text_passthrough_before_or_during_a_drag() {
        let escape = Some(Edit::Key {
            character: 0,
            code: 1281,
        });
        let mut drawing = Drawing::default();
        drawing.begin_text();
        assert_eq!(drawing.escape(), escape);
        assert_eq!(press(&mut drawing, pos2(15.0, 30.0)), None);

        drawing.begin_text();
        assert!(press(&mut drawing, pos2(15.0, 30.0)).is_some());
        assert_eq!(drawing.escape(), escape);
        assert_eq!(drawing.pointer(pointer(pos2(30.0, 45.0))), None);
        assert_eq!(release(&mut drawing, pos2(30.0, 45.0)), None);
    }

    #[test]
    fn screen_conversion_uses_origin_zoom_and_rounding() {
        let origin = pos2(100.0, 200.0);
        assert_eq!(twips(origin, pos2(103.0, 207.0), 2.0), (23, 53));
        assert_eq!(twips(origin, pos2(97.0, 193.0), 2.0), (-23, -53));
        assert_eq!(twips(origin, origin, 0.25), (0, 0));
    }
}
