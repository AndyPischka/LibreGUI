// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The seam between the editor and the program it is. The editor knows pages,
//! files and the ribbon; a [`Module`] adds what only Writer or Impress has.
//!
//! The hooks that take the whole editor do so because they use the editor's
//! state and their own together.

use std::sync::LazyLock;

use common::programs::Program;
use common::settings::Settings;
use common::sidebar::Deck;
use eframe::egui::{self, Key, Modifiers, Ui};
use protocol::{Area, DocKind, Edit, Reply};

use crate::commands::{COMMANDS, Command, Gui, Shortcut};
use crate::dialogs::{Dialog, Kind};
use crate::ribbon::{Group, Ribbon, Tab};
use crate::state::{Effect, Formatting, SlideInfo};
use crate::{Cmd, Editor, Texts};

/// What a program is, for the parts that only need data: ribbon, panels and
/// the table of commands.
#[derive(Clone, Copy)]
pub struct Profile {
    pub program: Program,
    pub kind: DocKind,
    pub commands: &'static [Command],
    pub only: Option<&'static [&'static str]>,
    pub hidden: &'static [&'static str],
    pub missing: &'static [&'static str],
    pub keys_attribute: Option<&'static str>,
    pub blocked: &'static [(Modifiers, Key)],
    pub save_copy: &'static str,
    pub object_text: bool,
    pub tabs: fn(&Formatting) -> Vec<Tab>,
    pub groups: fn(Tab) -> &'static [Group],
    pub properties: fn(&Formatting) -> &'static [Group],
}

impl Profile {
    /// The editor's commands and the program's own.
    pub fn all(self) -> impl Iterator<Item = &'static Command> {
        COMMANDS.iter().chain(self.commands)
    }

    /// The command `id`, whether or not it fits.
    pub fn command(self, id: &str) -> &'static Command {
        self.all()
            .find(|command| command.id == id)
            .unwrap_or_else(|| panic!("unknown command {id}"))
    }

    /// The command `id`, if it fits the program.
    pub fn find(self, id: &str) -> Option<&'static Command> {
        self.all()
            .find(|command| command.id == id && command.fits(self))
    }
}

/// A view of the whole document with a zoom of its own, such as the slide
/// sorter.
pub trait Overview {
    fn zoom(&self) -> f32;
    fn set_zoom(&mut self, zoom: f32);
}

/// What a sidebar deck of a module draws with.
pub struct DeckParts<'a> {
    pub texts: &'a Texts,
    pub format: &'a Formatting,
    pub ribbon: &'a mut Ribbon,
    pub tips: &'a mut crate::keytips::Tips,
    pub helper_missing: bool,
    pub out: &'a mut Vec<Cmd>,
}

/// Writer or Impress, as far as the editor does not do it for both.
pub trait Module: Default + Sized + 'static {
    const PROGRAM: Program;
    const KIND: DocKind;
    /// Commands of this program, besides the shared ones.
    const COMMANDS: &'static [Command];
    /// The only shared commands that fit here; `None` if all but
    /// [`Module::HIDDEN`] do.
    const ONLY: Option<&'static [&'static str]> = None;
    /// Ids of shared commands that do not fit here.
    const HIDDEN: &'static [&'static str] = &[];
    /// Messages on top of the editor's.
    const LANGUAGES: &'static [(&'static str, &'static str)] = &[];
    /// Features of Office that are not here, see `commands::missing`.
    const MISSING: &'static [&'static str];
    /// The message attribute that overrides `.keys` in this program.
    const KEYS_ATTRIBUTE: Option<&'static str> = None;
    /// Keys that must not fall through to LibreOffice.
    const BLOCKED: &'static [(Modifiers, Key)] = &[];
    /// The command that saves a copy in Microsoft's format.
    const SAVE_COPY: &'static str;
    /// The formats a document is saved in, the usual one first.
    const FORMATS: &'static [&'static str];
    /// Text is edited inside objects on a page that is shown whole, as on a
    /// slide.
    const OBJECT_TEXT: bool = false;
    /// Fonts the computer lacks are reported after opening.
    const INSPECTS_FONTS: bool = false;

    const PROFILE: Profile = Profile {
        program: Self::PROGRAM,
        kind: Self::KIND,
        commands: Self::COMMANDS,
        only: Self::ONLY,
        hidden: Self::HIDDEN,
        missing: Self::MISSING,
        keys_attribute: Self::KEYS_ATTRIBUTE,
        blocked: Self::BLOCKED,
        save_copy: Self::SAVE_COPY,
        object_text: Self::OBJECT_TEXT,
        tabs: Self::tabs,
        groups: Self::groups,
        properties: Self::properties,
    };

    /// The tabs of the ribbon, those of the context included.
    fn tabs(format: &Formatting) -> Vec<Tab>;
    fn groups(tab: Tab) -> &'static [Group];
    /// What the sidebar shows as properties of the selection.
    fn properties(format: &Formatting) -> &'static [Group];
    /// The format of a document that has none yet.
    fn usual_format(settings: &Settings) -> &str;

    // The module's own state. The bodies are empty, so that a program names
    // only what it needs.

    /// Takes over what the settings keep for it.
    fn configure(&mut self, _settings: &Settings) {}
    /// A new document is about to load.
    fn reset(&mut self) {}
    /// For the message of a test that waits in vain.
    fn describe(&self) -> String {
        String::new()
    }
    /// Whether the page is painted, so that its tiles complete the view.
    fn paints_page(&self) -> bool {
        true
    }
    /// Whether the page is being edited, not an overview or a special view.
    fn normal_view(&self) -> bool {
        true
    }
    fn has_dialog(&self) -> bool {
        false
    }
    /// Something of the module's takes the keyboard from the document.
    fn is_busy(&self) -> bool {
        false
    }
    /// Properties of the current slide, for the ribbon.
    fn ribbon_info(&self) -> &SlideInfo {
        static NONE: LazyLock<SlideInfo> = LazyLock::new(SlideInfo::default);
        &NONE
    }
    fn decks(&self, _texts: &Texts) -> Vec<Deck> {
        Vec::new()
    }
    /// The overview being shown, whose zoom the zoom controls change.
    fn overview(&mut self) -> Option<&mut dyn Overview> {
        None
    }
    /// The current part and their number, for the status bar.
    fn part_count(&self) -> Option<(u32, usize)> {
        None
    }
    /// Effects to mark on the page, for the sidebar deck `deck`.
    fn effects(&self, _deck: Option<&str>) -> &[Effect] {
        &[]
    }
    fn document_clicked(&mut self) {}
    /// What the ribbon shows of the module's state.
    fn fill_format(&self, _format: &mut Formatting) {}
    /// Draws a deck of its own; `None` if `id` is not one.
    fn deck(&mut self, _parts: DeckParts, _ui: &mut Ui, _id: &str) -> Option<Vec<String>> {
        None
    }
    /// Requests of its decks before they are drawn.
    fn refresh_decks(&mut self, _ctx: &egui::Context, _open: Option<&str>) -> Vec<String> {
        Vec::new()
    }
    /// Where F6 puts the keyboard in the sidebar.
    fn deck_focus(&mut self, _close: Option<egui::Id>, _deck: Option<&str>) {}
    fn table_dialog() -> Dialog {
        Dialog::table()
    }

    // Hooks with the whole editor.

    /// Writes drafts before an action that could lose them.
    fn flush(_editor: &mut Editor<Self>) {}
    fn before_save(_editor: &mut Editor<Self>) {}
    /// Runs every frame, after the replies.
    fn before_frame(_editor: &mut Editor<Self>) {}
    /// Takes keys of its own, before the document gets them.
    fn keys(_editor: &mut Editor<Self>, _ctx: &egui::Context) {}
    /// Takes the key that opens a context menu; `true` if the document's menu
    /// is to open.
    fn menu_key(_editor: &mut Editor<Self>, _ctx: &egui::Context) -> bool {
        false
    }
    /// Moves between its own panes; `false` to leave F6 to the editor.
    fn switch_pane(_editor: &mut Editor<Self>, _ctx: &egui::Context) -> bool {
        false
    }
    fn skips_shortcut(_editor: &Editor<Self>, _shortcut: Shortcut) -> bool {
        false
    }
    /// Sees every edit first and gives back what is to be sent.
    fn edit(_editor: &mut Editor<Self>, edit: Edit) -> Edit {
        edit
    }
    /// The content, or an object, has changed.
    fn changed(_editor: &mut Editor<Self>) {}
    /// Sees every reply first; gives back what the editor is to handle.
    fn reply(_editor: &mut Editor<Self>, reply: Reply) -> Option<Reply> {
        Some(reply)
    }
    fn opened(_editor: &mut Editor<Self>, _part: u32) {}
    fn resized(_editor: &mut Editor<Self>) {}
    fn comments_read(_editor: &mut Editor<Self>) {}
    fn draw_page_shown(_editor: &mut Editor<Self>) {}
    /// `true` if the restart of a lost engine has to wait.
    fn defer_restart(_editor: &mut Editor<Self>) -> bool {
        false
    }
    fn command_with(editor: &mut Editor<Self>, name: &str, arguments: String) {
        editor.send_command(name.to_owned(), arguments);
    }
    /// `None` if the command is not to run; `Some(true)` if it runs on the
    /// selected object's text, which is left again afterwards.
    fn before_command(_editor: &mut Editor<Self>, _command: &'static Command) -> Option<bool> {
        Some(false)
    }
    fn after_command(_editor: &mut Editor<Self>, _command: &'static Command) {}
    /// Handles what of [`Gui`] is its own; `false` to leave it to the editor.
    fn gui(_editor: &mut Editor<Self>, _gui: Gui) -> bool {
        false
    }
    fn link(editor: &mut Editor<Self>) {
        editor.ask_formatting(Kind::Link);
    }
    /// Where a new comment is anchored.
    fn comment_anchor(editor: &Editor<Self>) -> Option<Area> {
        editor.view.cursor
    }
    /// Completes what was drawn on the page.
    fn drawn(_editor: &mut Editor<Self>) {}
    /// Shows its own dialog; `true` if it has one open.
    fn dialogs(_editor: &mut Editor<Self>, _ctx: &egui::Context) -> bool {
        false
    }
    /// Panels above the status bar.
    fn upper_panels(_editor: &mut Editor<Self>, _ui: &mut Ui) {}
    /// Panels on the right, next to the sidebar.
    fn right_panels(_editor: &mut Editor<Self>, _ui: &mut Ui) {}
    /// Panels on the left of the page.
    fn left_panels(_editor: &mut Editor<Self>, _ui: &mut Ui, _out: &mut Vec<Cmd>) {}
    /// Draws the middle instead of the page; `true` if it did.
    fn center(_editor: &mut Editor<Self>, _ui: &mut Ui, _size: (i32, i32)) -> bool {
        false
    }
    fn viewports(_editor: &mut Editor<Self>, _ui: &mut Ui) {}
}

/// Modules with nothing of their own, for the tests of the editor itself.
#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    macro_rules! stub {
        ($name:ident, $program:ident, $kind:ident, $save_copy:literal, $object_text:literal) => {
            #[derive(Default)]
            pub(crate) struct $name;

            impl Module for $name {
                const PROGRAM: Program = Program::$program;
                const KIND: DocKind = DocKind::$kind;
                const COMMANDS: &'static [Command] = &[];
                const MISSING: &'static [&'static str] = &[];
                const SAVE_COPY: &'static str = $save_copy;
                const FORMATS: &'static [&'static str] = &["odt", "odp"];
                const OBJECT_TEXT: bool = $object_text;

                fn tabs(_format: &Formatting) -> Vec<Tab> {
                    vec![Tab::Home]
                }

                fn groups(_tab: Tab) -> &'static [Group] {
                    &[]
                }

                fn properties(_format: &Formatting) -> &'static [Group] {
                    &[]
                }

                fn usual_format(_settings: &Settings) -> &str {
                    Self::FORMATS[0]
                }
            }
        };
    }

    stub!(Text, Writer, Text, "save-docx", false);
    stub!(Slides, Impress, Slides, "save-pptx", true);
}
