// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The Navigator deck: the things in the document by kind, in collapsible
//! sections with their counts. A click jumps to the thing and selects it.
//! The helper lists what the document holds; the search field filters the
//! answer here, without a round trip.

use std::collections::HashSet;
use std::time::Duration;

use eframe::egui::{self, Sense, Ui, WidgetInfo, vec2};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::i18n::Texts;

/// Seconds between one look at the document and the next.
const REFRESH: f64 = 1.0;

/// One listed thing; a slide carries its named objects in `children`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Entry {
    name: String,
    /// The outline level of a heading, counted from 1; 0 for everything else.
    level: u32,
    children: Vec<Entry>,
}

/// One kind of thing, such as the headings of a Writer document.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Group {
    kind: String,
    entries: Vec<Entry>,
}

/// What the helper sends back; `what` echoes the question.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
struct Answer {
    what: String,
    groups: Vec<Group>,
    error: Option<String>,
}

/// The Navigator deck, connected to the editor by the caller.
#[derive(Default)]
pub struct NavigatorDeck {
    /// The last complete list, by kind.
    groups: Vec<Group>,
    /// Whether the list question is still unanswered.
    waiting: bool,
    /// When to look at the document again.
    due: f64,
    /// What is typed in the search field.
    query: String,
    /// The sections the user has folded; an absent key means open.
    closed: HashSet<String>,
    /// The last error the helper reported.
    error: Option<String>,
}

impl NavigatorDeck {
    /// The list question, about once a second and never while one is
    /// unanswered.
    pub fn refresh(&mut self, ctx: &egui::Context) -> Vec<String> {
        let now = ctx.input(|input| input.time);
        ctx.request_repaint_after(Duration::from_secs_f64(REFRESH));
        if self.waiting || now < self.due {
            return Vec::new();
        }
        self.due = now + REFRESH;
        self.waiting = true;
        vec![json!({"Op": "navigator", "What": "list"}).to_string()]
    }

    /// The helper's answer to one of our requests.
    pub fn receive(&mut self, ctx: &egui::Context, answer: &Value) {
        if answer.get("Op").and_then(Value::as_str) != Some("navigator") {
            return;
        }
        let parsed: Answer = serde_json::from_value(answer.clone()).unwrap_or_default();
        if parsed.what == "list" {
            self.waiting = false;
            self.error = parsed.error;
            if self.error.is_none() {
                self.groups = parsed.groups;
            }
        } else if parsed.error.is_some() {
            self.error = parsed.error;
        }
        ctx.request_repaint();
    }

    /// Draws the deck; returns the requests that clicks produced.
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts) -> Vec<String> {
        let mut requests = Vec::new();
        let hint = texts.get("navigator-search");
        let field = egui::TextEdit::singleline(&mut self.query)
            .hint_text(hint.clone())
            .desired_width(f32::INFINITY);
        let response = ui.add(field);
        // A hint text is not an accessible name.
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_label(hint));
        if let Some(error) = self.error.clone() {
            ui.weak(error);
        }
        if self.groups.is_empty() && self.waiting {
            ui.spinner();
        }
        let query = self.query.trim().to_lowercase();
        let mut view = View {
            texts,
            closed: &mut self.closed,
            requests: &mut requests,
            query: &query,
        };
        let mut shown = false;
        for group in &self.groups {
            shown |= view.section(ui, group);
        }
        if !shown && !self.waiting && self.error.is_none() {
            let key = if query.is_empty() {
                "navigator-empty"
            } else {
                "navigator-no-match"
            };
            ui.label(texts.get(key));
        }
        requests
    }
}

/// Where an entry stands, for the jump request.
#[derive(Clone, Copy)]
struct Place<'a> {
    kind: &'a str,
    /// The place in the full list of its kind, which is what the helper
    /// counts; the search field must not change it.
    index: usize,
    entry: &'a Entry,
    /// Indentation beyond the outline level.
    depth: u32,
    /// The slide above, for one of its objects.
    slide: Option<(usize, &'a str)>,
}

/// Draws the list; holds what the rows change.
struct View<'a> {
    texts: &'a Texts,
    closed: &'a mut HashSet<String>,
    requests: &'a mut Vec<String>,
    query: &'a str,
}

impl View<'_> {
    /// One collapsible section with its count; returns whether it shows
    /// anything.
    fn section(&mut self, ui: &mut Ui, group: &Group) -> bool {
        let title = self.texts.get(&format!("navigator-kind-{}", group.kind));
        // The places in the full list matter for jumping, not the filtered
        // ones.
        let shown: Vec<(usize, &Entry)> = group
            .entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| visible(self.query, entry))
            .collect();
        if shown.is_empty() {
            return false;
        }
        let count = shown.len();
        let open = !self.closed.contains(&group.kind);
        self.header(ui, &group.kind, &format!("{title} ({count})"), open);
        if open {
            for (index, entry) in shown {
                let place = Place {
                    kind: &group.kind,
                    index,
                    entry,
                    depth: 0,
                    slide: None,
                };
                if group.kind == "slides" {
                    self.slide(ui, &title, place);
                } else {
                    self.row(ui, &title, place);
                }
            }
        }
        true
    }

    /// The title row of a section; arrow and title fold it.
    fn header(&mut self, ui: &mut Ui, key: &str, title: &str, open: bool) {
        ui.horizontal(|ui| {
            let size = vec2(ui.spacing().indent, ui.spacing().interact_size.y);
            let (_, arrow) = ui.allocate_exact_size(size, Sense::click());
            egui::collapsing_header::paint_default_icon(ui, f32::from(u8::from(open)), &arrow);
            let name = egui::RichText::new(title).strong();
            let pressed = ui.add(egui::Button::new(name).frame(false));
            if arrow.clicked() || pressed.clicked() {
                toggle(self.closed, key, open);
            }
        });
    }

    /// A slide with its named objects under it; the name jumps, the arrow
    /// folds.
    fn slide(&mut self, ui: &mut Ui, title: &str, place: Place) {
        let entry = place.entry;
        if entry.children.is_empty() {
            self.row(ui, title, place);
            return;
        }
        let key = format!("{}/{}", place.kind, place.index);
        let open = !self.closed.contains(&key);
        let name = display_name(self.texts, title, entry, place.index);
        ui.horizontal(|ui| {
            let size = vec2(ui.spacing().indent, ui.spacing().interact_size.y);
            let (_, arrow) = ui.allocate_exact_size(size, Sense::click());
            egui::collapsing_header::paint_default_icon(ui, f32::from(u8::from(open)), &arrow);
            let fold = self.texts.with("navigator-fold", "name", &name);
            arrow.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, fold.clone()));
            let pressed = ui.add(egui::Button::new(name).frame(false));
            if arrow.clicked() {
                toggle(self.closed, &key, open);
            }
            if pressed.clicked() {
                self.requests
                    .push(jump_to(place.kind, place.index, &entry.name));
            }
        });
        if !open {
            return;
        }
        // A slide whose own name matches shows all of its objects.
        let own = self.query.is_empty() || entry.name.to_lowercase().contains(self.query);
        for (number, child) in entry.children.iter().enumerate() {
            if own || visible(self.query, child) {
                let below = Place {
                    kind: place.kind,
                    index: number,
                    entry: child,
                    depth: 1,
                    slide: Some((place.index, &entry.name)),
                };
                self.row(ui, title, below);
            }
        }
    }

    /// One clickable entry.
    fn row(&mut self, ui: &mut Ui, title: &str, place: Place) {
        let name = display_name(self.texts, title, place.entry, place.index);
        let level = place.depth + place.entry.level.saturating_sub(1);
        ui.horizontal(|ui| {
            ui.add_space(ui.spacing().indent * level as f32);
            let response = ui.selectable_label(false, name);
            if response.clicked() {
                let request = match place.slide {
                    Some((slide, slide_name)) => {
                        jump_to_child(slide, slide_name, place.index, &place.entry.name)
                    }
                    None => jump_to(place.kind, place.index, &place.entry.name),
                };
                self.requests.push(request);
            }
        });
    }
}

/// Whether an entry stays under the search text: its own name or one of its
/// children's matches, without regard to case.
fn visible(query: &str, entry: &Entry) -> bool {
    query.is_empty()
        || entry.name.to_lowercase().contains(query)
        || entry.children.iter().any(|child| visible(query, child))
}

/// The name of an entry, or a counted kind name when it has none.
fn display_name(texts: &Texts, title: &str, entry: &Entry, index: usize) -> String {
    if !entry.name.is_empty() {
        return entry.name.clone();
    }
    let number = (index + 1).to_string();
    texts.with_all(
        "navigator-unnamed",
        &[("kind", title), ("number", number.as_str())],
    )
}

/// Folds or unfolds a section.
fn toggle(closed: &mut HashSet<String>, key: &str, open: bool) {
    if open {
        closed.insert(key.to_owned());
    } else {
        closed.remove(key);
    }
}

/// The request that jumps to the entry at `index` of `kind`.
fn jump_to(kind: &str, index: usize, name: &str) -> String {
    json!({
        "Op": "navigator",
        "What": "jump",
        "Group": kind,
        "Index": index,
        "Name": name,
    })
    .to_string()
}

/// The request that jumps to an object under a slide.
fn jump_to_child(slide: usize, slide_name: &str, child: usize, name: &str) -> String {
    json!({
        "Op": "navigator",
        "What": "jump",
        "Group": "slides",
        "Index": slide,
        "Slide": slide_name,
        "Child": child,
        "Name": name,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, level: u32, children: &[&str]) -> Entry {
        let mut entry = Entry {
            name: name.to_owned(),
            level,
            ..Entry::default()
        };
        for child in children {
            entry.children.push(Entry {
                name: (*child).to_owned(),
                ..Entry::default()
            });
        }
        entry
    }

    #[test]
    fn search_filters_by_the_lowercased_name() {
        let heading = entry("Introduction", 1, &[]);
        assert!(visible("", &heading));
        assert!(visible("intro", &heading));
        assert!(visible("introduction", &heading));
        assert!(!visible("summary", &heading));
    }

    #[test]
    fn a_slide_stays_while_one_of_its_objects_matches() {
        let slide = entry("Slide 1", 0, &["Title", "Chart"]);
        assert!(visible("chart", &slide));
        assert!(!visible("picture", &slide));
        let bare = entry("Slide 2", 0, &[]);
        assert!(!visible("chart", &bare));
    }

    #[test]
    fn jump_requests_name_the_place_in_the_full_list() {
        let request: Value = serde_json::from_str(&jump_to("headings", 3, "Intro")).unwrap();
        assert_eq!(request["Op"], "navigator");
        assert_eq!(request["What"], "jump");
        assert_eq!(request["Group"], "headings");
        assert_eq!(request["Index"], 3);
        assert_eq!(request["Name"], "Intro");
        let child: Value = serde_json::from_str(&jump_to_child(2, "Slide 3", 1, "Title")).unwrap();
        assert_eq!(child["Group"], "slides");
        assert_eq!(child["Index"], 2);
        assert_eq!(child["Slide"], "Slide 3");
        assert_eq!(child["Child"], 1);
        assert_eq!(child["Name"], "Title");
    }

    #[test]
    fn answers_are_read_with_their_pascal_case_keys() {
        let json = json!({
            "Op": "navigator",
            "What": "list",
            "Groups": [
                {"Kind": "headings", "Entries": [
                    {"Name": "Intro", "Level": 1},
                    {"Name": "Detail", "Level": 2},
                ]},
                {"Kind": "slides", "Entries": [
                    {"Name": "Slide 1", "Children": [{"Name": "Title"}]},
                ]},
            ],
        });
        let answer: Answer = serde_json::from_value(json).unwrap();
        assert_eq!(answer.what, "list");
        assert_eq!(answer.groups.len(), 2);
        assert_eq!(answer.groups[0].entries[1].level, 2);
        assert_eq!(answer.groups[1].entries[0].children[0].name, "Title");
    }

    #[test]
    fn receive_takes_a_list_answer_and_ignores_other_ops() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = NavigatorDeck {
            waiting: true,
            ..NavigatorDeck::default()
        };
        deck.receive(&ctx, &json!({"Op": "decks"}));
        assert!(deck.waiting);
        let answer = json!({
            "Op": "navigator",
            "What": "list",
            "Groups": [{"Kind": "tables", "Entries": [{"Name": "Table1"}]}],
        });
        deck.receive(&ctx, &answer);
        assert!(!deck.waiting);
        assert_eq!(deck.groups.len(), 1);
        assert_eq!(deck.groups[0].entries[0].name, "Table1");
        // A jump answer does not answer the list question.
        deck.waiting = true;
        deck.receive(&ctx, &json!({"Op": "navigator", "What": "jump"}));
        assert!(deck.waiting);
        ctx.end_pass().textures_delta.clear();
    }

    #[test]
    fn refresh_asks_once_a_second_and_never_while_unanswered() {
        let ctx = egui::Context::default();
        ctx.begin_pass(Default::default());
        let mut deck = NavigatorDeck::default();
        let asked = deck.refresh(&ctx);
        assert_eq!(asked.len(), 1);
        let request: Value = serde_json::from_str(&asked[0]).unwrap();
        assert_eq!(request["Op"], "navigator");
        assert_eq!(request["What"], "list");
        // The same question is not sent again while it is unanswered.
        assert!(deck.refresh(&ctx).is_empty());
        deck.receive(
            &ctx,
            &json!({"Op": "navigator", "What": "list", "Groups": []}),
        );
        // The next look is due only after a second has passed.
        assert!(deck.refresh(&ctx).is_empty());
        ctx.end_pass().textures_delta.clear();
    }
}
