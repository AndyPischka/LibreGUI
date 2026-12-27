// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Word's window "Find and Replace" with its three tabs, "Go To" among them.
//! It is not modal: the document can be worked in while it is open.

use eframe::egui::{self, Align2, Key, Ui, vec2};

use crate::commands::Cmd;
use crate::dialogs::{default_button, field, tabs};
use crate::i18n::Texts;

/// What `.uno:ExecuteSearch` can do.
#[derive(Debug, Clone, Copy)]
pub enum Search {
    Next,
    Previous,
    Replace,
    ReplaceAll,
}

/// The words looked for and how.
#[derive(Debug, Default, Clone)]
pub struct Query {
    pub text: String,
    pub replacement: String,
    pub match_case: bool,
    pub whole_word: bool,
    /// Word's "use wildcards": * and ?.
    pub wildcards: bool,
}

impl Query {
    pub fn command(&self, search: Search) -> Cmd {
        // SvxSearchCmd and TransliterationModules of LibreOffice.
        let (command, backward) = match search {
            Search::Next => (0, false),
            Search::Previous => (0, true),
            Search::Replace => (2, false),
            Search::ReplaceAll => (3, false),
        };
        let ignore_case = if self.match_case { 0 } else { 256 };
        // SearchAlgorithms2: ABSOLUTE or WILDCARD.
        let algorithm = if self.wildcards { 4 } else { 1 };
        Cmd::with(
            ".uno:ExecuteSearch",
            &[
                (
                    "SearchItem.SearchString",
                    "string",
                    self.text.as_str().into(),
                ),
                (
                    "SearchItem.ReplaceString",
                    "string",
                    self.replacement.as_str().into(),
                ),
                ("SearchItem.Command", "long", command.into()),
                ("SearchItem.Backward", "boolean", backward.into()),
                ("SearchItem.TransliterateFlags", "long", ignore_case.into()),
                ("SearchItem.WordOnly", "boolean", self.whole_word.into()),
                ("SearchItem.AlgorithmType2", "short", algorithm.into()),
            ],
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// The first tab, "Find", is only reached from the others.
    Replace = 1,
    GoTo = 2,
}

/// What "Go To" can go to: the helper's names and ours.
const PLACES: [(&str, &str); 8] = [
    ("page", "goto-page"),
    ("line", "goto-line"),
    ("heading", "goto-heading"),
    ("comment", "goto-comment"),
    ("footnote", "footnote"),
    ("endnote", "endnote"),
    ("table", "table"),
    ("graphic", "goto-picture"),
];

pub struct Find {
    pub page: usize,
    pub query: Query,
    /// What the last search did not find.
    pub not_found: Option<String>,
    /// Put the keyboard into the first field.
    pub focus: bool,
    more: bool,
    place: usize,
    number: String,
}

/// "+4" and "-2" count from here, "3" is the third.
fn target(number: &str) -> Option<(i32, bool)> {
    let number = number.trim().replace('−', "-");
    let relative = number.starts_with(['+', '-']);
    let value = number.strip_prefix('+').unwrap_or(&number).parse().ok()?;
    Some((value, relative))
}

impl Find {
    pub fn new(page: Page, query: Query) -> Self {
        Self {
            page: page as usize,
            query,
            not_found: None,
            focus: true,
            more: false,
            place: 0,
            number: String::new(),
        }
    }

    pub fn show_page(&mut self, page: Page) {
        self.page = page as usize;
        self.focus = true;
    }

    /// `false` once closed. `typing` is whether the keyboard is not the
    /// document's.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        texts: &Texts,
        typing: bool,
        out: &mut Vec<Cmd>,
    ) -> bool {
        let mut open = true;
        let mut close = false;
        let top = ctx.content_rect().center_top() + vec2(0.0, 150.0);
        egui::Window::new(texts.get("find-title"))
            .id(egui::Id::unique("find"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_TOP)
            .default_pos(top)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                let before = self.page;
                tabs(
                    ui,
                    texts,
                    &["find-tab", "replace-tab", "goto-tab"],
                    &mut self.page,
                );
                let fresh = std::mem::take(&mut self.focus) || before != self.page;
                close = match self.page {
                    2 => self.go_to(ui, texts, fresh, out),
                    page => self.search(ui, texts, page == 1, fresh, out),
                };
            });
        open && !close && !(typing && ctx.input(|i| i.key_pressed(Key::Escape)))
    }

    /// The tabs "Find" and "Replace". Returns whether to close.
    fn search(
        &mut self,
        ui: &mut Ui,
        texts: &Texts,
        replace: bool,
        fresh: bool,
        out: &mut Vec<Cmd>,
    ) -> bool {
        let mut search = None;
        let mut close = false;
        let mut enter = false;
        let mut first = None;
        egui::Grid::new("find-fields")
            .num_columns(2)
            .show(ui, |ui| {
                let label = ui.label(texts.get("find-what"));
                let typed = field(ui, &mut self.query.text, 340.0, fresh).labelled_by(label.id);
                if typed.changed() {
                    self.not_found = None;
                }
                enter |= typed.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                first = Some(typed);
                ui.end_row();
                if replace {
                    let label = ui.label(texts.get("replace-with"));
                    let typed =
                        field(ui, &mut self.query.replacement, 340.0, false).labelled_by(label.id);
                    enter |= typed.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    ui.end_row();
                }
            });
        if self.more {
            ui.checkbox(&mut self.query.match_case, texts.get("match-case"));
            ui.checkbox(&mut self.query.whole_word, texts.get("whole-word"));
            ui.checkbox(&mut self.query.wildcards, texts.get("wildcards"));
        }
        if let Some(text) = &self.not_found {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                texts.with("not-found", "text", text),
            );
        }
        ui.add_space(6.0);
        let mut pressed = false;
        ui.horizontal(|ui| {
            let less = if self.more { "less" } else { "more" };
            if ui.button(texts.get(less)).clicked() {
                self.more = !self.more;
            }
            if replace {
                if ui.button(texts.get("replace-one")).clicked() {
                    search = Some(Search::Replace);
                }
                if ui.button(texts.get("replace-all")).clicked() {
                    search = Some(Search::ReplaceAll);
                }
            }
            let next = default_button(ui, texts.get("find-next"));
            if ui.add(next).clicked() {
                search = Some(Search::Next);
            }
            if ui.button(texts.get("cancel")).clicked() {
                close = true;
            }
            pressed = search.is_some();
        });
        if enter {
            search = Some(Search::Next);
        }
        if let Some(search) = search
            && !self.query.text.is_empty()
        {
            self.not_found = None;
            out.push(self.query.command(search));
        }
        // The keyboard stays here, so that Enter goes on.
        if (enter || pressed)
            && let Some(first) = first
        {
            first.request_focus();
        }
        close
    }

    fn go_to(&mut self, ui: &mut Ui, texts: &Texts, fresh: bool, out: &mut Vec<Cmd>) -> bool {
        let mut step = None;
        let mut close = false;
        let mut enter = false;
        let mut entry = None;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(150.0);
                ui.label(texts.get("goto-what"));
                for (i, (_, name)) in PLACES.iter().enumerate() {
                    ui.selectable_value(&mut self.place, i, texts.get(name));
                }
            });
            ui.vertical(|ui| {
                let label = ui.label(texts.get("goto-number"));
                let typed = field(ui, &mut self.number, 280.0, fresh).labelled_by(label.id);
                enter = typed.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                entry = Some(typed);
                ui.set_width(290.0);
                ui.label(texts.get("goto-hint"));
            });
        });
        ui.add_space(6.0);
        let given = target(&self.number);
        ui.horizontal(|ui| {
            if ui.button(texts.get("goto-back")).clicked() {
                step = Some((-1, true));
            }
            let next = if given.is_some() {
                "goto-go"
            } else {
                "goto-next"
            };
            let next = default_button(ui, texts.get(next));
            if ui.add(next).clicked() || enter {
                step = Some(given.unwrap_or((1, true)));
            }
            if ui.button(texts.get("close-notice")).clicked() {
                close = true;
            }
        });
        if let Some((number, relative)) = step {
            out.push(Cmd::with(
                "libregui:goto",
                &[
                    ("What", "string", PLACES[self.place].0.into()),
                    ("Number", "long", number.into()),
                    ("Relative", "boolean", relative.into()),
                ],
            ));
            if let Some(entry) = entry {
                entry.request_focus();
            }
        }
        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_counts_from_here() {
        assert_eq!(target("3"), Some((3, false)));
        assert_eq!(target(" +4 "), Some((4, true)));
        assert_eq!(target("-2"), Some((-2, true)));
        assert_eq!(target("−2"), Some((-2, true)));
        assert_eq!(target("x"), None);
        assert_eq!(target(""), None);
    }
}
