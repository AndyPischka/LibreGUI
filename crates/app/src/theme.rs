// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! egui's colours, with those replaced whose contrast is below WCAG AA
//! (4.5:1 for text).

use eframe::egui::{self, Color32, Theme, Visuals};

pub fn visuals(dark: bool) -> Visuals {
    let mut visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    // egui's faint text is 60 % of the normal one, about 3:1.
    visuals.weak_text_color = Some(Color32::from_gray(if dark { 150 } else { 95 }));
    if dark {
        visuals.error_fg_color = Color32::from_rgb(255, 90, 90);
    } else {
        visuals.warn_fg_color = Color32::from_rgb(150, 70, 0);
        visuals.error_fg_color = Color32::from_rgb(180, 0, 0);
    }
    visuals
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    ctx.set_visuals_of(Theme::Light, visuals(false));
    ctx.set_visuals_of(Theme::Dark, visuals(true));
    // As Word: light unless chosen otherwise.
    ctx.set_theme(if dark { Theme::Dark } else { Theme::Light });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ribbon::{ACCENT, ACCENT_ON_DARK};

    fn luminance(color: Color32) -> f64 {
        let channel = |value: u8| {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn readable(name: &str, text: Color32, background: Color32) {
        let ratio = contrast(text, background);
        assert!(ratio >= 4.5, "{name}: {ratio:.2}");
    }

    #[test]
    fn text_has_enough_contrast() {
        for dark in [false, true] {
            let v = visuals(dark);
            let accent = if dark { ACCENT_ON_DARK } else { ACCENT };
            for background in [v.panel_fill, v.window_fill, v.extreme_bg_color] {
                readable("text", v.text_color(), background);
                readable("faint text", v.weak_text_color(), background);
                readable("accent", accent, background);
                readable("warning", v.warn_fg_color, background);
                readable("error", v.error_fg_color, background);
            }
            for (name, widget) in [
                ("button", v.widgets.inactive),
                ("hovered button", v.widgets.hovered),
                ("pressed button", v.widgets.active),
            ] {
                readable(name, widget.fg_stroke.color, widget.weak_bg_fill);
            }
            readable("selection", v.selection.stroke.color, v.selection.bg_fill);
        }
    }

    #[test]
    fn comment_balloons_have_enough_contrast() {
        let v = visuals(false);
        for background in crate::review::BALLOON_FILLS {
            readable("faint text", v.weak_text_color(), background);
            readable("button", v.widgets.inactive.fg_stroke.color, background);
        }
    }
}
