// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pure geometry and transform commands for objects on slides.

use eframe::egui::{Pos2, emath::Rot2};
use protocol::Area;

use crate::commands::Cmd;

/// What the pointer has hold of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Grip {
    Move,
    /// One of the eight handles, in the order of `view::handles`.
    Size(usize),
    Turn,
}

/// Turns `p` around `center`; LibreOffice counts counterclockwise.
pub fn turned(p: Pos2, center: Pos2, angle: i32) -> Pos2 {
    let radians = -(angle as f32 / 100.0).to_radians();
    center + Rot2::from_angle(radians) * (p - center)
}

/// Where an object goes when dragged by `by`; `straight` keeps to one axis.
pub fn moved(area: Area, by: (i32, i32), straight: bool) -> Area {
    let (dx, dy) = match (straight, by.0.abs() >= by.1.abs()) {
        (false, _) => by,
        (true, true) => (by.0, 0),
        (true, false) => (0, by.1),
    };
    Area {
        x: area.x + dx,
        y: area.y + dy,
        ..area
    }
}

/// The new frame when handle `index` is dragged by `(dx, dy)`.
///
/// Handles are ordered top left, top centre, top right; left centre, right
/// centre; bottom left, bottom centre, bottom right. `keep` preserves the
/// aspect ratio at corner handles and `centred` keeps the frame centre fixed.
pub fn resized(area: Area, index: usize, (dx, dy): (i32, i32), keep: bool, centred: bool) -> Area {
    const LEAST: i32 = 60; // about 1 mm
    // -1 moves the left or top edge, 1 the right or bottom one.
    const SIDES: [(i32, i32); 8] = [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ];
    assert!(index < SIDES.len(), "handle index {index} out of range");
    let (across, down) = SIDES[index];
    let twice = if centred { 2 } else { 1 };
    let mut width = (area.width + across * dx * twice).max(LEAST);
    let mut height = (area.height + down * dy * twice).max(LEAST);
    if keep && across != 0 && down != 0 {
        let scale = (width as f64 / f64::from(area.width.max(1)))
            .max(height as f64 / f64::from(area.height.max(1)));
        width = ((f64::from(area.width) * scale) as i32).max(LEAST);
        height = ((f64::from(area.height) * scale) as i32).max(LEAST);
    }
    let place = |start: i32, old: i32, new: i32, side: i32| match side {
        _ if centred => start + (old - new) / 2,
        -1 => start + old - new,
        _ => start,
    };
    Area {
        x: place(area.x, area.width, width, across),
        y: place(area.y, area.height, height, down),
        width,
        height,
    }
}

/// Counterclockwise in 1/100 degree, 0 straight up.
pub fn angle(c: Pos2, p: Pos2, step: bool) -> i32 {
    let v = p - c;
    let degrees = (-v.x).atan2(-v.y).to_degrees().rem_euclid(360.0);
    let degrees = if step {
        (degrees / 15.0).round() * 15.0
    } else {
        degrees
    };
    ((degrees * 100.0).round() as i32).rem_euclid(36_000)
}

/// A transform command that changes only the object's position.
pub fn position(area: Area) -> Cmd {
    Cmd::with(
        ".uno:TransformDialog",
        &[
            ("TransformPosX", "long", area.x.into()),
            ("TransformPosY", "long", area.y.into()),
        ],
    )
}

/// A transform command that sets the object's complete frame.
pub fn frame(area: Area) -> Cmd {
    Cmd::with(
        ".uno:TransformDialog",
        &[
            ("TransformPosX", "long", area.x.into()),
            ("TransformPosY", "long", area.y.into()),
            ("TransformWidth", "long", area.width.into()),
            ("TransformHeight", "long", area.height.into()),
        ],
    )
}

/// The plan's name for [`frame`].
pub fn place(area: Area) -> Cmd {
    frame(area)
}

/// A transform command that rotates an object around its frame centre.
pub fn rotation(area: Area, angle: i32) -> Cmd {
    Cmd::with(
        ".uno:TransformDialog",
        &[
            ("TransformRotationAngle", "long", angle.into()),
            (
                "TransformRotationX",
                "long",
                (area.x + area.width / 2).into(),
            ),
            (
                "TransformRotationY",
                "long",
                (area.y + area.height / 2).into(),
            ),
        ],
    )
}

#[cfg(test)]
mod tests {
    use eframe::egui::pos2;
    use serde_json::{Value, json};

    use super::*;

    const fn area() -> Area {
        Area {
            x: 100,
            y: 200,
            width: 400,
            height: 300,
        }
    }

    fn assert_pos(actual: Pos2, expected: Pos2) {
        const EPSILON: f32 = 0.001;
        assert!(
            (actual.x - expected.x).abs() <= EPSILON && (actual.y - expected.y).abs() <= EPSILON,
            "expected {expected:?}, got {actual:?}"
        );
    }

    fn assert_transform(command: Cmd, expected: Value) {
        match command {
            Cmd::With { name, arguments } => {
                assert_eq!(name, ".uno:TransformDialog");
                let actual: Value = serde_json::from_str(&arguments).unwrap();
                assert_eq!(actual, expected);
            }
            other => panic!("expected a transform command, got {other:?}"),
        }
    }

    #[test]
    fn turning_uses_counterclockwise_libreoffice_angles_on_screen() {
        let center = pos2(10.0, 20.0);
        assert_pos(turned(pos2(10.0, 10.0), center, 9_000), pos2(0.0, 20.0));
        assert_pos(turned(pos2(0.0, 20.0), center, 9_000), pos2(10.0, 30.0));
        assert_pos(turned(pos2(10.0, 30.0), center, 9_000), pos2(20.0, 20.0));
        assert_pos(turned(pos2(20.0, 20.0), center, 9_000), pos2(10.0, 10.0));
    }

    #[test]
    fn turning_handles_arbitrary_negative_and_full_angles() {
        let center = pos2(10.0, 20.0);
        let right = pos2(20.0, 20.0);
        assert_pos(turned(right, center, 0), right);
        assert_pos(turned(right, center, 36_000), right);
        assert_pos(
            turned(right, center, 3_000),
            pos2(10.0 + 10.0 * 30.0_f32.to_radians().cos(), 15.0),
        );
        assert_pos(turned(right, center, -9_000), pos2(10.0, 30.0));
        assert_pos(turned(center, center, 12_345), center);
    }

    #[test]
    fn turning_an_angle_and_its_inverse_restores_the_point() {
        let center = pos2(-5.0, 8.0);
        let point = pos2(17.0, -11.0);
        let turned_once = turned(point, center, 4_500);
        assert_pos(turned(turned_once, center, -4_500), point);
    }

    #[test]
    fn moving_changes_only_position() {
        let original = area();
        assert_eq!(
            moved(original, (100, 0), false),
            Area {
                x: 200,
                y: 200,
                width: 400,
                height: 300,
            }
        );
        assert_eq!(
            moved(original, (-30, 50), false),
            Area {
                x: 70,
                y: 250,
                ..original
            }
        );
    }

    #[test]
    fn straight_moving_selects_the_dominant_axis() {
        let original = area();
        assert_eq!(
            moved(original, (100, 40), true),
            Area {
                x: 200,
                y: 200,
                ..original
            }
        );
        assert_eq!(
            moved(original, (40, 100), true),
            Area {
                x: 100,
                y: 300,
                ..original
            }
        );
        // A tie stays horizontal, as in the plan.
        assert_eq!(
            moved(original, (-100, 100), true),
            Area {
                x: 0,
                y: 200,
                ..original
            }
        );
        assert_eq!(moved(original, (0, 0), true), original);
    }

    #[test]
    fn resizing_uses_the_plan_handle_order() {
        let original = area();
        let expected = [
            Area {
                x: 140,
                y: 220,
                width: 360,
                height: 280,
            },
            Area {
                x: 100,
                y: 220,
                width: 400,
                height: 280,
            },
            Area {
                x: 100,
                y: 220,
                width: 440,
                height: 280,
            },
            Area {
                x: 140,
                y: 200,
                width: 360,
                height: 300,
            },
            Area {
                x: 100,
                y: 200,
                width: 440,
                height: 300,
            },
            Area {
                x: 140,
                y: 200,
                width: 360,
                height: 320,
            },
            Area {
                x: 100,
                y: 200,
                width: 400,
                height: 320,
            },
            Area {
                x: 100,
                y: 200,
                width: 440,
                height: 320,
            },
        ];
        for (index, expected) in expected.into_iter().enumerate() {
            assert_eq!(
                resized(original, index, (40, 20), false, false),
                expected,
                "handle {index}"
            );
        }
    }

    #[test]
    fn bottom_right_resize_matches_the_plan_example() {
        assert_eq!(
            resized(area(), 7, (100, 50), false, false),
            Area {
                x: 100,
                y: 200,
                width: 500,
                height: 350,
            }
        );
    }

    #[test]
    fn top_left_resize_keeps_the_opposite_corner_fixed() {
        let original = area();
        let resized = resized(original, 0, (100, 50), false, false);
        assert_eq!(
            resized,
            Area {
                x: 200,
                y: 250,
                width: 300,
                height: 250,
            }
        );
        assert_eq!(resized.x + resized.width, original.x + original.width);
        assert_eq!(resized.y + resized.height, original.y + original.height);
    }

    #[test]
    fn resizing_enforces_the_minimum_at_either_end() {
        let original = Area {
            x: 10,
            y: 20,
            width: 100,
            height: 80,
        };
        assert_eq!(
            resized(original, 7, (-200, -200), false, false),
            Area {
                width: 60,
                height: 60,
                ..original
            }
        );
        let top_left = resized(original, 0, (200, 200), false, false);
        assert_eq!(top_left.width, 60);
        assert_eq!(top_left.height, 60);
        assert_eq!(top_left.x + top_left.width, original.x + original.width);
        assert_eq!(top_left.y + top_left.height, original.y + original.height);
    }

    #[test]
    fn corner_resize_can_keep_the_aspect_ratio() {
        let original = Area {
            height: 200,
            ..area()
        };
        assert_eq!(
            resized(original, 7, (100, -50), true, false),
            Area {
                x: 100,
                y: 200,
                width: 500,
                height: 250,
            }
        );
        let top_left = resized(original, 0, (100, 50), true, false);
        assert_eq!((top_left.width, top_left.height), (300, 150));
        assert_eq!(top_left.x + top_left.width, original.x + original.width);
        assert_eq!(top_left.y + top_left.height, original.y + original.height);
    }

    #[test]
    fn aspect_ratio_lock_does_not_change_edge_handle_behavior() {
        let original = Area {
            height: 200,
            ..area()
        };
        assert_eq!(
            resized(original, 4, (100, 40), true, false),
            Area {
                width: 500,
                height: 200,
                ..original
            }
        );
    }

    #[test]
    fn minimum_size_is_applied_before_aspect_ratio_scaling() {
        let original = Area {
            x: 10,
            y: 20,
            width: 100,
            height: 80,
        };
        assert_eq!(
            resized(original, 7, (-1_000, -1_000), true, false),
            Area {
                x: 10,
                y: 20,
                width: 75,
                height: 60,
            }
        );
    }

    #[test]
    fn centred_resizing_keeps_the_centre_for_every_handle() {
        let original = area();
        let center = (
            original.x + original.width / 2,
            original.y + original.height / 2,
        );
        for index in 0..8 {
            let resized = resized(original, index, (20, 10), false, true);
            assert_eq!(
                (
                    resized.x + resized.width / 2,
                    resized.y + resized.height / 2
                ),
                center,
                "handle {index}"
            );
        }
    }

    #[test]
    fn centred_corner_resize_can_also_keep_the_aspect_ratio() {
        let original = Area {
            height: 200,
            ..area()
        };
        assert_eq!(
            resized(original, 7, (100, 0), true, true),
            Area {
                x: 0,
                y: 150,
                width: 600,
                height: 300,
            }
        );
    }

    #[test]
    #[should_panic(expected = "handle index 8 out of range")]
    fn resizing_rejects_an_unknown_handle() {
        resized(area(), 8, (1, 1), false, false);
    }

    #[test]
    fn pointer_angles_match_all_cardinal_directions() {
        let center = pos2(10.0, 20.0);
        for (pointer, expected) in [
            (pos2(10.0, 10.0), 0),
            (pos2(0.0, 20.0), 9_000),
            (pos2(10.0, 30.0), 18_000),
            (pos2(20.0, 20.0), 27_000),
        ] {
            assert_eq!(angle(center, pointer, false), expected);
        }
    }

    #[test]
    fn pointer_angles_cover_the_diagonals() {
        let center = pos2(0.0, 0.0);
        for (pointer, expected) in [
            (pos2(-1.0, -1.0), 4_500),
            (pos2(-1.0, 1.0), 13_500),
            (pos2(1.0, 1.0), 22_500),
            (pos2(1.0, -1.0), 31_500),
        ] {
            assert_eq!(angle(center, pointer, false), expected);
        }
    }

    #[test]
    fn pointer_angles_round_to_hundredths_of_a_degree() {
        let center = pos2(10.0, 20.0);
        let up = pos2(10.0, -80.0);
        let pointer = turned(up, center, 3_000);
        assert!((angle(center, pointer, false) - 3_000).abs() <= 1);
    }

    #[test]
    fn stepped_pointer_angles_snap_to_fifteen_degrees_and_wrap() {
        let center = pos2(10.0, 20.0);
        let up = pos2(10.0, -80.0);
        for (degrees, expected) in [
            (7, 0),
            (8, 1_500),
            (22, 1_500),
            (23, 3_000),
            (28, 3_000),
            (352, 34_500),
            (353, 0),
        ] {
            let pointer = turned(up, center, degrees * 100);
            assert_eq!(angle(center, pointer, true), expected, "{degrees}°");
        }
    }

    #[test]
    fn position_command_contains_only_x_and_y() {
        assert_transform(
            position(area()),
            json!({
                "TransformPosX": {"type": "long", "value": 100},
                "TransformPosY": {"type": "long", "value": 200}
            }),
        );
    }

    #[test]
    fn frame_command_contains_the_complete_frame() {
        let expected = json!({
            "TransformPosX": {"type": "long", "value": 100},
            "TransformPosY": {"type": "long", "value": 200},
            "TransformWidth": {"type": "long", "value": 400},
            "TransformHeight": {"type": "long", "value": 300}
        });
        assert_transform(frame(area()), expected.clone());
        assert_transform(place(area()), expected);
    }

    #[test]
    fn rotation_command_uses_the_frame_centre() {
        let original = Area {
            width: 401,
            height: 201,
            ..area()
        };
        assert_transform(
            rotation(original, 4_500),
            json!({
                "TransformRotationAngle": {"type": "long", "value": 4500},
                "TransformRotationX": {"type": "long", "value": 300},
                "TransformRotationY": {"type": "long", "value": 300}
            }),
        );
    }
}
