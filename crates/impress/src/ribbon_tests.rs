// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! What the editor's ribbon and status bar do with Impress's commands.

use common::i18n::Texts;
use editor::module::{Module, Profile};
use editor::panels;
use editor::ribbon::{
    LAYOUT_PREVIEWS, LAYOUTS, SHAPE_GROUPS, SHAPES, Tab, commands_on, enabled, transition_selected,
};
use editor::state::{Formatting, SlideInfo};
use eframe::egui::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::{ImpressModule, texts};

const IMPRESS: Profile = ImpressModule::PROFILE;

fn possible(format: &Formatting, helper_missing: bool, id: &str) -> bool {
    let info = SlideInfo::default();
    let command = IMPRESS.command(id);
    enabled(
        IMPRESS,
        &texts("en"),
        format,
        &info,
        helper_missing,
        command,
    )
}

#[test]
fn every_ribbon_command_resolves() {
    let tabs = [
        Tab::SlideHome,
        Tab::SlideInsert,
        Tab::SlideDesign,
        Tab::Transitions,
        Tab::Animations,
        Tab::SlideShow,
        Tab::SlideReview,
        Tab::SlideView,
        Tab::Table,
        Tab::ShapeFormat,
        Tab::PictureFormat,
        Tab::SlideMaster,
    ];
    for tab in tabs {
        let ids = commands_on(IMPRESS, tab);
        for id in ids {
            IMPRESS.command(id);
        }
    }
}

#[test]
fn layout_and_shape_catalogs_resolve_every_command() {
    assert_eq!(LAYOUTS.len(), LAYOUT_PREVIEWS.len());
    for preview in LAYOUT_PREVIEWS {
        assert!(IMPRESS.command(preview.id).fits(IMPRESS));
        assert!(IMPRESS.command(preview.insert_id).fits(IMPRESS));
    }
    assert_eq!(SHAPES.len(), 69);
    let mut next = 0;
    for &(_, start, end) in SHAPE_GROUPS {
        assert_eq!(start, next, "gap or overlap in the shape catalog");
        assert!(start < end && end <= SHAPES.len());
        for id in &SHAPES[start..end] {
            assert!(IMPRESS.command(id).fits(IMPRESS));
        }
        next = end;
    }
    assert_eq!(next, SHAPES.len());
}

#[test]
fn transition_selection_includes_direction() {
    let info = SlideInfo {
        transition_type: 36,
        transition_subtype: 99,
        transition_direction: false,
        ..SlideInfo::default()
    };
    assert!(transition_selected(
        IMPRESS.command("transition-uncover"),
        Some(&info)
    ));
    assert!(!transition_selected(
        IMPRESS.command("transition-cover"),
        Some(&info)
    ));
    assert!(!transition_selected(
        IMPRESS.command("transition-uncover"),
        None
    ));
}

#[test]
fn helper_state_and_text_wrapping_drive_enablement() {
    let format = Formatting::default();
    assert!(!possible(&format, true, "transition-fade"));
    assert!(!possible(&format, true, "transition-all"));
    assert!(!possible(&format, true, "slide-footer"));
    for id in ["show-start", "show-here", "show-presenter", "view-notes"] {
        assert!(!possible(&format, true, id), "{id}");
        assert!(possible(&format, false, id), "{id}");
    }
    assert!(possible(&format, true, "slide-new"));
    assert!(possible(&format, true, "bold"));

    let mut format = Formatting {
        object: Some(protocol::Object {
            area: protocol::Area {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
            angle: 0,
            kind: 33,
        }),
        ..Formatting::default()
    };
    format
        .states
        .insert("DefaultBullet".into(), "disabled".into());
    assert!(possible(&format, false, "bullets"));
}

#[test]
fn missing_helper_disables_only_helper_dependent_slide_status_buttons() {
    let texts: Texts = texts("en");
    let format = Formatting::default();
    let mut zoom = 1.0;
    let mut out = Vec::new();
    let labels = ["show-start", "view-sorter", "view-normal", "view-notes"].map(|id| texts.get(id));
    let mut harness = Harness::builder()
        .with_context_setup(common::icons::install)
        .build_ui(|ui| {
            let part = Some((0, 1));
            panels::status(
                ui, &texts, &format, part, IMPRESS, true, &mut zoom, &mut out,
            );
        });
    harness.step();

    for (label, disabled) in labels.into_iter().zip([true, false, false, true]) {
        let node = harness
            .query_all_by(|node| {
                node.role() == Role::Button && node.label().as_deref() == Some(&label)
            })
            .last()
            .unwrap_or_else(|| panic!("missing status button {label}"));
        assert_eq!(
            node.accesskit_node().is_disabled(),
            disabled,
            "unexpected enabled state for {label}"
        );
    }
    drop(harness);
    assert!(
        out.is_empty(),
        "merely painting status must not run commands"
    );
}
