// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Comments as balloons beside the pages, and the tracked changes.

use std::collections::HashMap;

use eframe::egui::{
    self, Color32, Key, Modifiers, Pos2, Rect, RichText, Stroke, TextEdit, Ui, pos2, vec2,
};
use protocol::Area;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::commands::Cmd;
use common::i18n::Texts;
use common::theme;

/// Of an open and of a resolved comment.
pub const BALLOON_FILLS: [Color32; 2] = [Color32::from_rgb(255, 248, 220), Color32::from_gray(238)];

/// Width of the balloons and the space before them, in points.
pub const WIDTH: f32 = 250.0;
const GAP: f32 = 10.0;

/// One comment, as LibreOfficeKit reports it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Comment {
    pub id: u32,
    /// 0 for the first comment of a thread.
    pub parent_id: u32,
    pub author: String,
    #[serde(alias = "text")]
    html: String,
    resolved: String,
    date_time: String,
    /// "x, y, width, height" in twips.
    #[serde(alias = "rectangle")]
    anchor_pos: String,
    /// The slide this comment belongs to; empty in a text document.
    #[serde(default, deserialize_with = "part_hash")]
    pub parthash: String,
}

impl Comment {
    pub fn text(&self) -> String {
        plain(&self.html)
    }

    pub fn is_resolved(&self) -> bool {
        self.resolved == "true"
    }
}

/// LibreOffice writes a part hash as a number; accept text from older versions too.
fn part_hash<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(match Value::deserialize(deserializer)? {
        Value::String(text) => text,
        Value::Number(number) => number.to_string(),
        _ => String::new(),
    })
}

/// One tracked change.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Change {
    author: String,
    #[serde(rename = "type")]
    kind: String,
    date_time: String,
    text_range: String,
}

impl Change {
    pub fn areas(&self) -> impl Iterator<Item = Area> + '_ {
        self.text_range.split(';').filter_map(area)
    }

    /// Who did what and when.
    pub fn hint(&self, texts: &Texts) -> String {
        let what = match self.kind.as_str() {
            "Insert" => "change-inserted",
            "Delete" => "change-deleted",
            _ => "change-formatted",
        };
        format!(
            "{}: {}\n{}",
            self.author,
            texts.get(what),
            date(texts, &self.date_time)
        )
    }
}

#[derive(Deserialize)]
struct Changes {
    redlines: Vec<Change>,
}

/// What is being written into a balloon.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    /// A new comment at this place.
    New(Area),
    Reply(u32),
    Edit(u32),
}

struct Writing {
    target: Target,
    text: String,
    focus: bool,
}

/// A reply that LibreOffice has yet to create; it then gets the text.
struct Pending {
    parent: u32,
    text: String,
    known: Vec<u32>,
}

#[derive(Default)]
pub struct Review {
    pub comments: Vec<Comment>,
    pub changes: Vec<Change>,
    writing: Option<Writing>,
    pending: Option<Pending>,
    /// Balloon heights of the last frame, by comment; 0 for the new one.
    heights: HashMap<u32, f32>,
    /// How far down the balloons reached, in points below the first page.
    pub bottom: f32,
}

impl Review {
    /// Returns the command that completes a reply, if one is due.
    pub fn set_comments(&mut self, json: &str) -> Option<Cmd> {
        match serde_json::from_str::<Value>(json) {
            Ok(value) => {
                let entries: Vec<&Value> = match &value["comments"] {
                    Value::Array(list) => list.iter().collect(),
                    Value::Object(map) => map.values().collect(),
                    _ => Vec::new(),
                };
                self.comments = entries
                    .into_iter()
                    .filter_map(|entry| serde_json::from_value(entry.clone()).ok())
                    .collect();
            }
            Err(e) => eprintln!("comments: {e}"),
        }
        let pending = self.pending.as_ref()?;
        let new = self
            .comments
            .iter()
            .find(|c| c.parent_id == pending.parent && !pending.known.contains(&c.id))?
            .id;
        let pending = self.pending.take()?;
        Some(with_text(".uno:EditAnnotation", new, pending.text))
    }

    pub fn set_changes(&mut self, json: &str) {
        match serde_json::from_str::<Changes>(json) {
            Ok(list) => self.changes = list.redlines,
            Err(e) => eprintln!("changes: {e}"),
        }
    }

    /// Opens a balloon for a new comment at `cursor`.
    pub fn start_comment(&mut self, cursor: Area) {
        self.writing = Some(Writing {
            target: Target::New(cursor),
            text: String::new(),
            focus: true,
        });
    }

    /// Abandons a draft when its slide is no longer current.
    pub fn cancel_writing(&mut self) {
        self.writing = None;
        self.pending = None;
    }

    pub fn is_shown(&self) -> bool {
        !self.comments.is_empty() || self.writing.is_some()
    }

    /// Whether the cursor stands in or beside a change.
    pub fn at_change(&self, cursor: Area) -> bool {
        let y = cursor.y + cursor.height / 2;
        self.changes.iter().flat_map(Change::areas).any(|a| {
            (a.x..=a.x + a.width).contains(&cursor.x) && (a.y..a.y + a.height).contains(&y)
        })
    }

    /// Draws the balloons from `left` on, `origin` being the document's corner
    /// on screen. Returns where they are.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        writer: bool,
        origin: Pos2,
        points_per_twip: f32,
        left: f32,
        out: &mut Vec<Cmd>,
    ) -> Vec<Rect> {
        let on_screen = |a: Area| origin + vec2(a.x as f32, a.y as f32) * points_per_twip;
        // Threads and the comment being written, from the top.
        let mut places: Vec<(Option<usize>, Area)> = self
            .comments
            .iter()
            .enumerate()
            .filter(|(_, c)| c.parent_id == 0)
            .filter_map(|(i, c)| Some((Some(i), area(&c.anchor_pos)?)))
            .collect();
        if let Some(Writing {
            target: Target::New(cursor),
            ..
        }) = self.writing
        {
            places.push((None, cursor));
        }
        places.sort_by_key(|(_, a)| (a.y, a.x));

        let mut used = Vec::new();
        let mut free = f32::NEG_INFINITY;
        for (index, anchor) in places {
            let id = index.map_or(0, |i| self.comments[i].id);
            let height_of_line = anchor.height as f32 * points_per_twip;
            let anchor = on_screen(anchor);
            let top = (anchor.y - 8.0).max(free);
            // Unknown heights count as tall until measured.
            let height = self.heights.get(&id).copied().unwrap_or(200.0);
            let rect = Rect::from_min_size(pos2(left + GAP, top), vec2(WIDTH - GAP, height));
            let line = Stroke::new(1.0, Color32::from_rgb(200, 150, 0));
            // LibreOffice leads from the text to the edge of the page.
            let start = pos2(left, anchor.y + height_of_line);
            ui.painter()
                .line_segment([start, pos2(rect.left(), top + 14.0)], line);
            let builder = egui::UiBuilder::new()
                .id_salt(("comment", id))
                .max_rect(rect.with_max_y(top + 4000.0));
            let response = ui.scope_builder(builder, |ui| {
                self.balloon(ui, texts, writer, index, out);
            });
            let drawn = response.response.rect;
            if self.heights.insert(id, drawn.height()) != Some(drawn.height()) {
                ui.ctx().request_repaint();
            }
            free = drawn.bottom() + 8.0;
            used.push(drawn);
        }
        self.bottom = if used.is_empty() {
            0.0
        } else {
            free - origin.y
        };
        used
    }

    /// The thread starting at `index`, or the new comment.
    fn balloon(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        writer: bool,
        index: Option<usize>,
        out: &mut Vec<Cmd>,
    ) {
        let first = index.map(|i| self.comments[i].clone());
        let resolved = first.as_ref().is_some_and(Comment::is_resolved);
        let fill = BALLOON_FILLS[usize::from(resolved)];
        egui::Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0, Color32::from_rgb(200, 150, 0)))
            .corner_radius(6.0)
            .inner_margin(8.0)
            .show(ui, |ui| {
                // The balloon stays light in the dark style, like the page.
                *ui.visuals_mut() = theme::visuals(false);
                ui.visuals_mut().override_text_color = Some(Color32::from_gray(30));
                ui.set_width(ui.available_width());
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                let Some(first) = first else {
                    ui.strong(texts.get("comment"));
                    self.field(ui, texts, out);
                    return;
                };
                let replies: Vec<Comment> = self
                    .comments
                    .iter()
                    .filter(|c| c.parent_id == first.id)
                    .cloned()
                    .collect();
                for (number, comment) in std::iter::once(&first).chain(&replies).enumerate() {
                    if number > 0 {
                        ui.separator();
                    }
                    ui.horizontal(|ui| {
                        ui.strong(&comment.author);
                        ui.label(RichText::new(date(texts, &comment.date_time)).small());
                    });
                    let editing = self
                        .writing
                        .as_ref()
                        .is_some_and(|w| w.target == Target::Edit(comment.id));
                    if editing {
                        self.field(ui, texts, out);
                        continue;
                    }
                    ui.label(comment.text());
                    if resolved {
                        continue;
                    }
                    if writer {
                        ui.horizontal(|ui| {
                            if ui.small_button(texts.get("comment-edit")).clicked() {
                                self.write(Target::Edit(comment.id), comment.text());
                            }
                            // The first one goes with its thread, below.
                            if number > 0 && ui.small_button(texts.get("comment-delete")).clicked()
                            {
                                out.push(with_id(".uno:DeleteComment", comment.id));
                            }
                        });
                    }
                }
                if writer
                    && self
                        .writing
                        .as_ref()
                        .is_some_and(|w| w.target == Target::Reply(first.id))
                {
                    ui.separator();
                    self.field(ui, texts, out);
                }
                if writer {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if resolved {
                            ui.label(texts.get("comment-resolved"));
                            if ui.small_button(texts.get("comment-reopen")).clicked() {
                                out.push(with_id(".uno:ResolveCommentThread", first.id));
                            }
                        } else {
                            if ui.small_button(texts.get("comment-reply")).clicked() {
                                self.write(Target::Reply(first.id), String::new());
                            }
                            if ui.small_button(texts.get("comment-resolve")).clicked() {
                                out.push(with_id(".uno:ResolveCommentThread", first.id));
                            }
                        }
                        if ui.small_button(texts.get("comment-delete")).clicked() {
                            out.push(with_id(".uno:DeleteCommentThread", first.id));
                        }
                    });
                }
            });
    }

    fn write(&mut self, target: Target, text: String) {
        self.writing = Some(Writing {
            target,
            text,
            focus: true,
        });
    }

    /// The text field with its buttons. Enter sends, Shift+Enter breaks lines.
    fn field(&mut self, ui: &mut Ui, texts: &Texts, out: &mut Vec<Cmd>) {
        let Some(writing) = &mut self.writing else {
            return;
        };
        let id = egui::Id::unique("comment-text");
        let typing = ui.memory(|m| m.has_focus(id));
        let mut send = typing && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let mut cancel = typing && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let field = TextEdit::multiline(&mut writing.text)
            .id(id)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .return_key(egui::KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .hint_text(texts.get("comment-hint"));
        let response = ui.add(field);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::TextInput, true, texts.get("comment-text"))
        });
        if std::mem::take(&mut writing.focus) {
            response.request_focus();
            response.scroll_to_me(None);
        }
        ui.horizontal(|ui| {
            send |= ui.small_button(texts.get("comment-send")).clicked();
            cancel |= ui.small_button(texts.get("cancel")).clicked();
        });
        if cancel {
            self.writing = None;
            return;
        }
        if !send || writing.text.trim().is_empty() {
            return;
        }
        let text = writing.text.trim().to_owned();
        match writing.target {
            Target::New(_) => {
                let value = [("Text", "string", Value::from(text))];
                out.push(Cmd::with(".uno:InsertAnnotation", &value));
            }
            Target::Edit(id) => out.push(with_text(".uno:EditAnnotation", id, text)),
            Target::Reply(parent) => {
                out.push(with_text(".uno:ReplyComment", parent, text.clone()));
                let known = self.comments.iter().map(|c| c.id).collect();
                self.pending = Some(Pending {
                    parent,
                    text,
                    known,
                });
            }
        }
        self.writing = None;
    }
}

fn with_id(name: &'static str, id: u32) -> Cmd {
    Cmd::with(name, &[("Id", "string", id.to_string().into())])
}

fn with_text(name: &'static str, id: u32, text: String) -> Cmd {
    let values = [
        ("Id", "string", id.to_string().into()),
        ("Text", "string", text.into()),
    ];
    Cmd::with(name, &values)
}

#[derive(Deserialize)]
struct Menu {
    menu: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    text: String,
    #[serde(default)]
    command: String,
}

/// The spelling entries of LibreOffice's context menu, with our labels.
pub fn spelling(texts: &Texts, json: &str) -> Vec<(String, Cmd)> {
    const SUGGEST: &str = ".uno:SpellCheckApplySuggestion?ApplyRule:string=";
    let Ok(menu) = serde_json::from_str::<Menu>(json) else {
        return Vec::new();
    };
    let string = |name, key, value: &str| Cmd::with(name, &[(key, "string", value.into())]);
    let mut entries = Vec::new();
    for item in menu.menu {
        let (label, cmd) = if let Some(word) = item.command.strip_prefix(SUGGEST) {
            let cmd = string(".uno:SpellCheckApplySuggestion", "ApplyRule", word);
            (item.text, cmd)
        } else if item.command.starts_with(".uno:SpellCheckIgnoreAll?") {
            let cmd = string(".uno:SpellCheckIgnoreAll", "Type", "Spelling");
            (texts.get("spell-ignore-all"), cmd)
        } else if item.command.starts_with(".uno:SpellCheckIgnore?") {
            let cmd = string(".uno:SpellCheckIgnore", "Type", "Spelling");
            (texts.get("spell-ignore"), cmd)
        } else if item.command.starts_with(".uno:AddToWordbook?") {
            let cmd = string(".uno:AddToWordbook", "Wordbook", "standard.dic");
            (texts.get("spell-add"), cmd)
        } else {
            continue;
        };
        entries.push((label, cmd));
    }
    entries
}

/// "x, y, width, height".
fn area(text: &str) -> Option<Area> {
    let mut numbers = text.split(',').map(|n| n.trim().parse::<i32>());
    let mut next = || numbers.next()?.ok();
    Some(Area {
        x: next()?,
        y: next()?,
        width: next()?,
        height: next()?,
    })
}

/// The text of a comment's HTML.
fn plain(html: &str) -> String {
    let html = html.replace("</div>", "\n").replace("</p>", "\n");
    let mut text = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => text.push(c),
            _ => {}
        }
    }
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .trim_end()
        .to_owned()
}

/// "2026-12-27T17:34:00" as the language writes it.
fn date(texts: &Texts, iso: &str) -> String {
    let parts: Vec<&str> = iso.split(['-', 'T', ':', ',']).collect();
    let [year, month, day, hour, minute, ..] = parts[..] else {
        return iso.to_owned();
    };
    let time = format!("{hour}:{minute}");
    let values = [
        ("year", year),
        ("month", month),
        ("day", day),
        ("time", &time),
    ];
    texts.with_all("date-time", &values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_changes_are_read() {
        let mut review = Review::default();
        let done = review.set_comments(
            r#"{ "comments": [ { "id": 1, "parentId": 0, "author": "A",
                "html": "<div>eins &amp; &lt;zwei&gt;<\/div><div>drei<\/div>",
                "resolved": "true", "anchorPos": "2024, 2363, 1, 269" } ]}"#,
        );
        assert!(done.is_none());
        assert_eq!(review.comments[0].text(), "eins & <zwei>\ndrei");
        assert!(review.comments[0].is_resolved());

        review.set_comments(
            r#"{"comments":{"comment66":{"id":66,"author":"B","dateTime":"2026-12-27T17:34:00","text":"Folienkommentar","parthash":4,"rectangle":"10, 20, 30, 40"}}}"#,
        );
        assert_eq!(review.comments.len(), 1);
        assert_eq!(review.comments[0].text(), "Folienkommentar");
        assert_eq!(review.comments[0].parthash, "4");
        assert_eq!(review.comments[0].anchor_pos, "10, 20, 30, 40");

        review.set_changes(
            r#"{ "redlines": [ { "index": 1, "author": "A", "type": "Insert",
                "textRange": "1701, 3381, 2194, 268" } ]}"#,
        );
        let at = |x, y| Area {
            x,
            y,
            width: 1,
            height: 268,
        };
        assert!(review.at_change(at(2000, 3381)));
        assert!(!review.at_change(at(2000, 3000)));
    }

    #[test]
    fn a_reply_gets_its_text_once_it_exists() {
        let mut review = Review {
            pending: Some(Pending {
                parent: 1,
                text: "Ja".into(),
                known: vec![1],
            }),
            ..Review::default()
        };
        assert!(review.set_comments(r#"{"comments":[{"id":1}]}"#).is_none());
        let done = review.set_comments(r#"{"comments":[{"id":1},{"id":7,"parentId":1}]}"#);
        let Some(Cmd::With { name, arguments }) = done else {
            panic!("no command");
        };
        assert_eq!(name, ".uno:EditAnnotation");
        assert!(arguments.contains(r#""value":"7""#), "{arguments}");
        assert!(review.pending.is_none());
    }

    /// Contrast of two colours as WCAG counts it.
    fn contrast(a: Color32, b: Color32) -> f64 {
        let luminance = |color: Color32| {
            let channel = |value: u8| {
                let value = f64::from(value) / 255.0;
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
        };
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn comment_balloons_have_enough_contrast() {
        let v = common::theme::visuals(false);
        for background in BALLOON_FILLS {
            for (name, text) in [
                ("faint text", v.weak_text_color()),
                ("button", v.widgets.inactive.fg_stroke.color),
            ] {
                let ratio = contrast(text, background);
                assert!(ratio >= 4.5, "{name}: {ratio:.2}");
            }
        }
    }
}
