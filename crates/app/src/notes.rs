// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Speaker-notes draft state and its bottom panel.
//!
//! The parent owns engine communication. Slide changes and flushes carry the
//! slide part with the text so a late reply cannot save a draft to the wrong
//! slide. No engine commands are constructed here.

use std::time::Duration;

use eframe::egui::{self, TextEdit, Ui};

use crate::i18n::Texts;

/// Initial outer height of the notes panel, in points.
pub(crate) const DEFAULT_HEIGHT: f32 = 90.0;
/// Delay after the last text change before an editing draft is flushed.
pub(crate) const DEBOUNCE_SECONDS: f64 = 1.0;

/// Text that the parent must send for one slide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NotesFlush {
    pub(crate) part: u32,
    pub(crate) text: String,
}

/// The result of offering a slide or its engine text to the notes state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SlideUpdate {
    /// The offered slide or text was applied.
    Applied,
    /// An active or unflushed local edit was preserved; the offer was ignored.
    Deferred,
    /// The old slide must be flushed before the offer can be retried.
    Flush(NotesFlush),
}

/// UI notifications for the parent. Engine command generation stays outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotesEvent {
    /// The user changed the draft. The debounce deadline has already been set.
    TextChanged,
    /// The draft is due now, either after the debounce or on focus loss.
    Flush(NotesFlush),
}

/// The notes draft for the current slide.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Notes {
    /// Zero-based slide part to which `draft` belongs.
    part: u32,
    draft: String,
    /// Whether the text field currently owns keyboard focus.
    editing: bool,
    /// Whether the draft differs from the last text supplied or flushed.
    dirty: bool,
    /// Debounce deadline on the same seconds clock as `egui::InputState::time`.
    deadline: Option<f64>,
}

impl Notes {
    #[cfg(test)]
    pub(crate) fn part(&self) -> u32 {
        self.part
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> &str {
        &self.draft
    }

    #[cfg(test)]
    pub(crate) fn is_editing(&self) -> bool {
        self.editing
    }

    #[cfg(test)]
    pub(crate) fn is_dirty(&self) -> bool {
        self.dirty
    }

    #[cfg(test)]
    pub(crate) fn deadline(&self) -> Option<f64> {
        self.deadline
    }

    /// Records field focus. Focus loss does not itself discard the dirty state;
    /// the caller can still obtain an immediate flush with [`Self::flush`].
    pub(crate) fn set_editing(&mut self, editing: bool) {
        self.editing = editing;
    }

    /// Starts an explicit slide change, clearing the old draft only when it is
    /// clean. A dirty old slide is returned for an immediate flush and the
    /// state is left untouched so the caller can clear it and retry.
    ///
    /// Repeating the current part is a no-op. A clean but focused field may be
    /// retargeted here; late engine text is separately protected by
    /// [`Self::update_slide`].
    pub(crate) fn begin_slide(&mut self, part: u32) -> Option<NotesFlush> {
        if part == self.part {
            return None;
        }
        if let Some(flush) = self.flush() {
            return Some(flush);
        }
        self.part = part;
        self.draft.clear();
        self.editing = false;
        self.deadline = None;
        None
    }

    /// Applies text reported for a slide without overwriting local work.
    ///
    /// Text for the current part is deferred while the field is active or its
    /// draft is unflushed. A different part first requires any dirty old draft
    /// to be flushed. Use [`Self::begin_slide`] for an explicit slide change;
    /// otherwise clear the flush and retry only after editing has ended.
    pub(crate) fn update_slide(&mut self, part: u32, text: &str) -> SlideUpdate {
        if part == self.part {
            if self.editing || self.dirty {
                return SlideUpdate::Deferred;
            }
            self.draft.clear();
            self.draft.push_str(text);
            return SlideUpdate::Applied;
        }
        if self.dirty {
            return SlideUpdate::Flush(self.flush().expect("dirty notes have a flush"));
        }
        if self.editing {
            return SlideUpdate::Deferred;
        }
        self.part = part;
        self.draft.clear();
        self.draft.push_str(text);
        self.deadline = None;
        SlideUpdate::Applied
    }

    /// Marks the current draft changed and restarts the one-second debounce.
    pub(crate) fn mark_changed(&mut self, now: f64) {
        self.dirty = true;
        self.deadline = Some(now + DEBOUNCE_SECONDS);
    }

    /// Returns the current dirty draft for an immediate flush, regardless of
    /// its debounce deadline. Empty text is included so deletions are saved.
    pub(crate) fn flush(&self) -> Option<NotesFlush> {
        self.dirty.then(|| NotesFlush {
            part: self.part,
            text: self.draft.clone(),
        })
    }

    /// Returns the dirty draft once its debounce deadline has arrived.
    /// Calling this does not clear it; use [`Self::clear_after_flush`] after
    /// handing the returned value to the parent.
    pub(crate) fn due_flush(&self, now: f64) -> Option<NotesFlush> {
        if self.deadline.is_some_and(|deadline| now >= deadline) {
            self.flush()
        } else {
            None
        }
    }

    /// Clears only the flush bookkeeping. The draft and focus state remain,
    /// which is important when a debounce flush happens during continued typing.
    pub(crate) fn clear_after_flush(&mut self) {
        self.dirty = false;
        self.deadline = None;
    }
}

/// The stable text-field ID used by pane traversal.
pub(crate) fn focus_id() -> egui::Id {
    egui::Id::unique("notes-text")
}

/// Shows the resizable notes panel and emits change/flush notifications.
///
/// Focus loss flushes immediately. Otherwise a dirty draft is flushed when its
/// deadline arrives, and a repaint is requested for that deadline. Hiding the
/// panel is a parent responsibility: it should end editing and flush first.
pub(crate) fn show(
    ui: &mut Ui,
    notes: &mut Notes,
    texts: &Texts,
    mut on_event: impl FnMut(NotesEvent),
) {
    let now = ui.input(|input| input.time);
    egui::Panel::bottom("notes")
        .default_size(DEFAULT_HEIGHT)
        .resizable(true)
        .show(ui, |ui| {
            let id = focus_id();
            let response = ui.add(
                TextEdit::multiline(&mut notes.draft)
                    .id(id)
                    .hint_text(texts.get("notes-hint"))
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::TextInput, true, texts.get("view-notes"))
            });

            // Memory focus, unlike Response::has_focus, remains true while the
            // whole window is inactive and therefore still protects the draft.
            let focused = ui.memory(|memory| memory.has_focus(id));
            notes.set_editing(focused);
            if response.changed() {
                notes.mark_changed(now);
                on_event(NotesEvent::TextChanged);
            }
            if response.lost_focus() {
                notes.set_editing(false);
                if let Some(flush) = notes.flush() {
                    on_event(NotesEvent::Flush(flush));
                    notes.clear_after_flush();
                }
            }
            if let Some(flush) = notes.due_flush(now) {
                on_event(NotesEvent::Flush(flush));
                notes.clear_after_flush();
            }
            if let Some(deadline) = notes.deadline {
                let wait = (deadline - now).max(0.0);
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(wait));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notes(part: u32, text: &str) -> Notes {
        let mut notes = Notes::default();
        assert_eq!(notes.begin_slide(part), None);
        assert_eq!(notes.update_slide(part, text), SlideUpdate::Applied);
        notes
    }

    fn change(notes: &mut Notes, text: &str, now: f64) {
        notes.draft.clear();
        notes.draft.push_str(text);
        notes.mark_changed(now);
    }

    #[test]
    fn debounce_restarts_and_flushes_only_when_due() {
        let mut notes = notes(2, "engine");
        notes.set_editing(true);
        change(&mut notes, "first", 10.0);
        assert_eq!(notes.deadline(), Some(11.0));
        assert_eq!(notes.due_flush(10.999), None);

        change(&mut notes, "second", 10.25);
        assert_eq!(notes.deadline(), Some(11.25));
        assert_eq!(notes.due_flush(11.0), None);
        assert_eq!(
            notes.due_flush(11.25),
            Some(NotesFlush {
                part: 2,
                text: "second".to_owned(),
            })
        );

        // Observing a due flush is not acknowledgement of it.
        assert!(notes.is_dirty());
        assert_eq!(notes.deadline(), Some(11.25));
        notes.clear_after_flush();
        assert!(!notes.is_dirty());
        assert_eq!(notes.deadline(), None);
        assert_eq!(notes.due_flush(20.0), None);
        assert_eq!(notes.text(), "second");
        assert!(notes.is_editing());
    }

    #[test]
    fn immediate_flush_includes_empty_deletions() {
        let mut notes = notes(4, "delete me");
        notes.set_editing(true);
        change(&mut notes, "", 50.0);
        notes.set_editing(false);

        assert_eq!(
            notes.flush(),
            Some(NotesFlush {
                part: 4,
                text: String::new(),
            })
        );
        assert_eq!(notes.due_flush(50.5), None);
        notes.clear_after_flush();
        assert_eq!(notes.flush(), None);
    }

    #[test]
    fn slide_change_flushes_old_part_before_retargeting() {
        let mut notes = notes(0, "one");
        notes.set_editing(true);
        change(&mut notes, "one edited", 1.0);

        assert_eq!(
            notes.begin_slide(1),
            Some(NotesFlush {
                part: 0,
                text: "one edited".to_owned(),
            })
        );
        assert_eq!(notes.part(), 0);
        assert_eq!(notes.text(), "one edited");

        notes.clear_after_flush();
        assert_eq!(notes.begin_slide(1), None);
        assert_eq!(notes.part(), 1);
        assert_eq!(notes.text(), "");
        assert!(!notes.is_editing());
        assert_eq!(notes.update_slide(1, "two"), SlideUpdate::Applied);

        assert_eq!(notes.begin_slide(0), None);
        assert_eq!(notes.update_slide(0, "one edited"), SlideUpdate::Applied);
        assert_eq!(notes.part(), 0);
        assert_eq!(notes.text(), "one edited");
    }

    #[test]
    fn repeated_begin_for_current_part_preserves_active_draft() {
        let mut notes = notes(3, "engine");
        notes.set_editing(true);
        change(&mut notes, "local", 2.0);

        assert_eq!(notes.begin_slide(3), None);
        assert_eq!(notes.part(), 3);
        assert_eq!(notes.text(), "local");
        assert!(notes.is_dirty());
        assert!(notes.is_editing());
        assert_eq!(notes.deadline(), Some(3.0));
    }

    #[test]
    fn late_slide_info_never_overwrites_an_active_edit() {
        let mut notes = notes(7, "engine");
        notes.set_editing(true);
        change(&mut notes, "local", 4.0);

        assert_eq!(
            notes.update_slide(7, "late engine text"),
            SlideUpdate::Deferred
        );
        assert_eq!(notes.text(), "local");
        assert!(notes.is_dirty());
        assert_eq!(notes.deadline(), Some(5.0));

        // Even a debounce flush does not make a still-focused field eligible
        // for replacement by a late engine reply.
        notes.clear_after_flush();
        assert_eq!(
            notes.update_slide(7, "late engine text"),
            SlideUpdate::Deferred
        );
        assert_eq!(notes.text(), "local");
        assert!(!notes.is_dirty());

        notes.set_editing(false);
        assert_eq!(notes.update_slide(7, "engine"), SlideUpdate::Applied);
        assert_eq!(notes.text(), "engine");
    }

    #[test]
    fn unflushed_draft_is_protected_after_focus_loss() {
        let mut notes = notes(5, "engine");
        notes.set_editing(true);
        change(&mut notes, "not sent yet", 8.0);
        notes.set_editing(false);

        assert_eq!(notes.update_slide(5, "stale reply"), SlideUpdate::Deferred);
        assert_eq!(notes.text(), "not sent yet");
        assert_eq!(
            notes.update_slide(6, "other slide"),
            SlideUpdate::Flush(NotesFlush {
                part: 5,
                text: "not sent yet".to_owned(),
            })
        );
        assert_eq!(notes.part(), 5);
    }

    #[test]
    fn clean_slide_info_can_retarget_but_not_an_active_edit() {
        let mut notes = notes(0, "zero");
        assert_eq!(notes.update_slide(1, "one"), SlideUpdate::Applied);
        assert_eq!(notes.part(), 1);
        assert_eq!(notes.text(), "one");

        notes.set_editing(true);
        assert_eq!(notes.update_slide(2, "two"), SlideUpdate::Deferred);
        assert_eq!(notes.part(), 1);
        assert_eq!(notes.text(), "one");
    }
}
