// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! User interface texts. Each language is one Fluent file in `locales/`.
//!
//! To add a language, add its file and a line in `LANGUAGES`. The tests require
//! every language to define the same messages.

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

pub const LANGUAGES: &[(&str, &str)] = &[
    // The first one is used when the system language is not available.
    ("en", include_str!("../locales/en.ftl")),
    ("de", include_str!("../locales/de.ftl")),
];

pub struct Texts {
    bundle: FluentBundle<FluentResource>,
    /// Lengths in centimetres rather than inches.
    metric: bool,
    /// Decimal comma.
    comma: bool,
    /// What was asked for, such as "de-AT".
    locale: String,
    tag: &'static str,
}

impl Texts {
    /// The language of the system, or the one named in `LIBREGUI_LANG`.
    pub fn from_system() -> Self {
        let locale = std::env::var("LIBREGUI_LANG")
            .ok()
            .or_else(sys_locale::get_locale)
            .unwrap_or_default();
        Self::new(&locale)
    }

    /// `locale` is a tag such as "de" or "de-AT".
    pub fn new(locale: &str) -> Self {
        let wanted = locale.split(['-', '_']).next().unwrap_or_default();
        let (tag, source) = LANGUAGES
            .iter()
            .find(|(tag, _)| tag.eq_ignore_ascii_case(wanted))
            .unwrap_or(&LANGUAGES[0]);
        let language: LanguageIdentifier = tag.parse().expect("valid tag in LANGUAGES");
        let mut bundle = FluentBundle::new(vec![language]);
        // No invisible direction marks around inserted values.
        bundle.set_use_isolating(false);
        let resource =
            FluentResource::try_new((*source).to_owned()).unwrap_or_else(|(partial, _)| partial);
        bundle.add_resource_overriding(resource);
        // The United States measure in inches.
        let inches = locale.split(['-', '_', '.']).nth(1) == Some("US");
        Self {
            bundle,
            metric: !inches,
            comma: *tag == "de",
            locale: locale.to_owned(),
            tag,
        }
    }

    /// Adds the messages of another program part: tag and Fluent file of each
    /// language.
    pub fn extend(&mut self, languages: &[(&str, &str)]) {
        if let Some((_, source)) = languages.iter().find(|(tag, _)| *tag == self.tag) {
            let resource = FluentResource::try_new((*source).to_owned())
                .unwrap_or_else(|(partial, _)| partial);
            self.bundle.add_resource_overriding(resource);
        }
    }

    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// The texts of the language `code` for the region of `locale`, whose
    /// units of length stay; `locale`'s own language if `code` is empty.
    pub fn in_language(code: &str, locale: &str) -> Self {
        if code.is_empty() {
            return Self::new(locale);
        }
        let region = locale.split(['-', '_', '.']).nth(1);
        match region {
            Some(region) => Self::new(&format!("{code}-{region}")),
            None => Self::new(code),
        }
    }

    pub fn metric(&self) -> bool {
        self.metric
    }

    pub fn decimal_comma(&self) -> bool {
        self.comma
    }

    /// An attribute of a message, such as its keys.
    pub fn attribute(&self, key: &str, name: &str) -> Option<String> {
        let attribute = self.bundle.get_message(key)?.get_attribute(name)?;
        let mut errors = Vec::new();
        let value = self
            .bundle
            .format_pattern(attribute.value(), None, &mut errors);
        Some(value.into_owned())
    }

    pub fn get(&self, key: &str) -> String {
        self.format(key, None)
    }

    /// Inserts several values for their placeholders.
    pub fn with_all(&self, key: &str, values: &[(&str, &str)]) -> String {
        let mut arguments = FluentArgs::new();
        for &(name, value) in values {
            // As a number, so that the language can choose its plural.
            match value.parse::<i64>() {
                Ok(number) => arguments.set(name.to_owned(), number),
                Err(_) => arguments.set(name.to_owned(), value.to_owned()),
            }
        }
        self.format(key, Some(&arguments))
    }

    /// Inserts `value` for the placeholder `name`.
    pub fn with(&self, key: &str, name: &str, value: &str) -> String {
        self.with_all(key, &[(name, value)])
    }

    /// An unknown key is shown as it is, so that the mistake is visible.
    fn format(&self, key: &str, arguments: Option<&FluentArgs>) -> String {
        let message = self.bundle.get_message(key);
        let Some(pattern) = message.and_then(|m| m.value()) else {
            return key.to_owned();
        };
        let mut errors = Vec::new();
        self.bundle
            .format_pattern(pattern, arguments, &mut errors)
            .into_owned()
    }
}

/// The tests every crate with texts runs on its own files.
pub mod check {
    use std::collections::BTreeSet;

    use fluent_bundle::FluentResource;

    /// Keys with the placeholders each one uses.
    fn messages(source: &str) -> BTreeSet<(&str, Vec<&str>)> {
        assert!(FluentResource::try_new(source.to_owned()).is_ok());
        source
            .lines()
            .filter(|line| !line.starts_with(['#', ' ']))
            .filter_map(|line| line.split_once(" = "))
            .map(|(key, text)| {
                let placeholders = text.split("{ $").skip(1);
                let mut names: Vec<_> = placeholders.filter_map(|p| p.split(' ').next()).collect();
                names.sort();
                (key, names)
            })
            .collect()
    }

    fn attributes(source: &str) -> BTreeSet<(String, String)> {
        let mut message = String::new();
        let mut result = BTreeSet::new();
        for line in source.lines() {
            if !line.starts_with(['#', ' ']) {
                if let Some((key, _)) = line.split_once(" = ") {
                    message = key.to_owned();
                }
            } else if let Some(attribute) = line.trim_start().strip_prefix('.')
                && let Some((name, _)) = attribute.split_once(" = ")
            {
                result.insert((message.clone(), name.to_owned()));
            }
        }
        result
    }

    /// Two languages define the same messages, placeholders and attributes.
    pub fn same_messages(reference: &str, other: &str) {
        assert_eq!(messages(other), messages(reference));
        assert_eq!(attributes(other), attributes(reference));
    }

    /// A missing glyph ends the program.
    pub fn drawable(languages: &[(&str, &str)]) {
        let ctx = eframe::egui::Context::default();
        ctx.begin_pass(Default::default());
        let font = eframe::egui::FontId::proportional(14.0);
        for (locale, source) in languages {
            for c in source.chars().filter(|c| !c.is_control()) {
                let drawn = ctx.fonts_mut(|fonts| fonts.has_glyph(&font, c));
                assert!(drawn, "{locale}: {c} (U+{:04X})", c as u32);
            }
        }
        // Nothing draws the font atlas here.
        ctx.end_pass().textures_delta.clear();
    }

    /// Every message the sources ask for by name is among `messages_source`.
    pub fn all_used(sources: &[&str], messages_source: &str) {
        let known: BTreeSet<_> = messages(messages_source)
            .into_iter()
            .map(|(key, _)| key)
            .collect();
        let code = sources.concat();
        let mut used = 0;
        for call in ["get", "with", "with_all"] {
            for rest in code.split(&format!("texts.{call}(\"")).skip(1) {
                let key = rest.split('"').next().unwrap();
                assert!(known.contains(key), "unknown message {key}");
                used += 1;
            }
        }
        assert!(used > 0);
    }

    /// `files` are the message files a program loads in one language.
    pub fn defined_once(files: &[&str]) {
        let mut seen = BTreeSet::new();
        for file in files {
            for (key, _) in messages(file) {
                assert!(seen.insert(key), "message {key} is defined twice");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_languages_define_the_same_messages() {
        check::same_messages(LANGUAGES[0].1, LANGUAGES[1].1);
    }

    #[test]
    fn every_character_can_be_drawn() {
        check::drawable(LANGUAGES);
    }

    #[test]
    fn every_key_in_the_code_exists() {
        check::all_used(
            &[
                include_str!("forms.rs"),
                include_str!("widgets.rs"),
                include_str!("keys.rs"),
                include_str!("decks.rs"),
                include_str!("deck_styles.rs"),
                include_str!("deck_navigator.rs"),
                include_str!("deck_gallery.rs"),
                include_str!("extension_manager.rs"),
                include_str!("extension_panels.rs"),
                include_str!("sidebar.rs"),
                include_str!("icons.rs"),
                include_str!("palette.rs"),
            ],
            LANGUAGES[0].1,
        );
    }
}
