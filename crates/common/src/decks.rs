// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What the sidebars of Writer, Impress and Calc have alike: Styles,
//! Navigator, Gallery, the decks of installed extensions, and the Extension
//! Manager.

use eframe::egui::{self, Ui};
use serde_json::Value;

use crate::deck_gallery::GalleryDeck;
use crate::deck_navigator::NavigatorDeck;
use crate::deck_styles::StylesDeck;
use crate::extension_manager::ExtensionManager;
use crate::extension_panels::ExtensionPanels;
use crate::i18n::Texts;
use crate::sidebar::Deck;

/// What the windows above the document ask for.
#[derive(Default)]
pub struct Windows {
    /// Requests for the helper.
    pub requests: Vec<String>,
    /// The engine is to be started again, to load changed extensions.
    pub restart: bool,
}

#[derive(Default)]
pub struct Decks {
    extensions: ExtensionPanels,
    styles: StylesDeck,
    navigator: NavigatorDeck,
    gallery: GalleryDeck,
    manager: ExtensionManager,
}

impl Decks {
    /// The entries of the strip, without the program's own.
    pub fn list(&self, texts: &Texts) -> Vec<Deck> {
        let deck = |id: &str, icon, key| Deck {
            id: id.to_owned(),
            icon,
            name: texts.get(key),
            picture: None,
        };
        let mut decks = vec![
            deck("styles", "table-styles-menu", "sidebar-styles"),
            deck("navigator", "navigation", "sidebar-navigator"),
            deck("gallery", "picture", "gallery-deck"),
        ];
        for extension in &self.extensions.decks {
            decks.push(Deck {
                id: ExtensionPanels::id(extension),
                icon: "shape-puzzle",
                name: extension.title.clone(),
                picture: self.extensions.picture(&extension.icon),
            });
        }
        decks
    }

    /// The requests that are due while the deck `open` is shown. Ids of the
    /// program's own decks are ignored.
    pub fn refresh(&mut self, ctx: &egui::Context, open: Option<&str>) -> Vec<String> {
        let mut requests = Vec::from_iter(self.extensions.ask_decks());
        match open {
            Some("styles") => requests.extend(self.styles.refresh(ctx)),
            Some("navigator") => requests.extend(self.navigator.refresh(ctx)),
            Some("gallery") => requests.extend(self.gallery.refresh(ctx)),
            Some(open) => requests.extend(self.extensions.refresh(ctx, open)),
            None => {}
        }
        requests
    }

    /// Draws one of the decks of [`Self::list`].
    pub fn show(&mut self, ui: &mut Ui, texts: &Texts, id: &str) -> Vec<String> {
        match id {
            "styles" => self.styles.show(ui, texts),
            "navigator" => self.navigator.show(ui, texts),
            "gallery" => self.gallery.show(ui, texts),
            _ => self.extensions.show(ui, texts, id),
        }
    }

    /// The helper's answer to one of our requests.
    pub fn receive(&mut self, ctx: &egui::Context, json: &str) {
        let answer: Value = serde_json::from_str(json).unwrap_or_default();
        match answer["Op"].as_str() {
            Some("styles") => self.styles.receive(ctx, &answer),
            Some("navigator") => self.navigator.receive(ctx, &answer),
            Some("gallery") => self.gallery.receive(ctx, &answer),
            Some("extensions") => self.manager.receive(ctx, &answer),
            _ => self.extensions.receive(ctx, json),
        }
    }

    pub fn open_manager(&mut self) {
        self.manager.open = true;
    }

    /// The Extension Manager, while open.
    pub fn windows(&mut self, ctx: &egui::Context, texts: &Texts) -> Windows {
        let mut requests = self.manager.refresh(ctx);
        let outcome = self.manager.show(ctx, texts);
        requests.extend(outcome.requests);
        Windows {
            requests,
            restart: outcome.restart,
        }
    }

    /// Whether a window of ours has the keyboard.
    pub fn busy(&self) -> bool {
        self.manager.open
    }

    /// The pictures the Gallery deck shows.
    pub fn gallery_titles(&self) -> Vec<String> {
        self.gallery.titles().map(str::to_owned).collect()
    }
}
