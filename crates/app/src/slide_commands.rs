// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Commands that only make sense in a presentation.

use crate::commands::{Command, Gui as G, Run, commands};
use Run::{Gui as Own, Uno, UnoWith};

pub static SLIDE_COMMANDS: &[Command] = commands! {
    "tab-file" "" {
        "quit", Own(G::Quit);
        "help", Own(G::Help);
        "repeat-find", Own(G::RepeatFind);
    }
    "tab-home" "group-clipboard" {
        "paste-contents", Own(G::PasteContents);
    }
    "tab-home" "group-slides" {
        "slide-new", Uno(".uno:InsertPage");
        "slide-duplicate", Uno(".uno:DuplicatePage");
        "slide-delete", Own(G::DeleteSlide);
        "slide-hide", Own(G::HideSlide);
        "slide-up", Uno(".uno:MovePageUp");
        "slide-down", Uno(".uno:MovePageDown");
        "slide-first", Uno(".uno:MovePageFirst");
        "slide-last", Uno(".uno:MovePageLast");
        "slide-reset", Own(G::SlideReset);
        "layout-title", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":0}}"#);
        "layout-content", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":1}}"#);
        "layout-two", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":3}}"#);
        "layout-title-only", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":19}}"#);
        "layout-blank", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":20}}"#);
        "layout-center", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":32}}"#);
        "layout-one-two", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":12}}"#);
        "layout-two-one", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":15}}"#);
        "layout-over", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":14}}"#);
        "layout-four", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":18}}"#);
        "layout-six", UnoWith(".uno:AssignLayout", r#"{"WhatLayout":{"type":"long","value":34}}"#);
        "slide-new-layout-title", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":0},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-content", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":1},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-two", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":3},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-title-only", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":19},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-blank", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":20},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-center", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":32},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-one-two", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":12},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-two-one", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":15},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-over", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":14},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-four", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":18},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
        "slide-new-layout-six", UnoWith(".uno:InsertPage", r#"{"PageName":{"type":"string","value":""},"WhatLayout":{"type":"long","value":34},"IsPageBack":{"type":"boolean","value":true},"IsPageObj":{"type":"boolean","value":true}}"#);
    }
    "tab-home" "group-font" {
        "slide-shadow", Uno(".uno:Shadowed");
        "slide-clear-format", Uno(".uno:SetDefault");
    }
    "tab-home" "group-paragraph" {
        "text-top", Uno(".uno:CellVertTop");
        "text-middle", Uno(".uno:CellVertCenter");
        "text-bottom", Uno(".uno:CellVertBottom");
        "level-up", Uno(".uno:OutlineLeft");
        "level-down", Uno(".uno:OutlineRight");
        "lines-one", Uno(".uno:SpacePara1");
        "lines-half", Uno(".uno:SpacePara15");
        "lines-two", Uno(".uno:SpacePara2");
    }
    "tab-home" "group-arrange" {
        "object-duplicate", Own(G::DuplicateObject);
        "object-edit-text", Own(G::ObjectEditText);
        "object-group", Uno(".uno:FormatGroup");
        "object-ungroup", UnoWith("libregui:ungroup", "{}");
        "object-regroup", UnoWith("libregui:regroup", "{}");
        "selection-pane", Own(G::SelectionPane);
        "object-front", Uno(".uno:BringToFront");
        "object-back", Uno(".uno:SendToBack");
        "object-forward", Uno(".uno:Forward");
        "object-backward", Uno(".uno:Backward");
        "rotate-left", Own(G::RotateLeft);
        "rotate-right", Own(G::RotateRight);
        "flip-horizontal", Uno(".uno:FlipHorizontal");
        "flip-vertical", Uno(".uno:FlipVertical");
        "align-object-left", Uno(".uno:ObjectAlignLeft");
        "align-object-center", Uno(".uno:AlignCenter");
        "align-object-right", Uno(".uno:ObjectAlignRight");
        "align-object-top", Uno(".uno:AlignUp");
        "align-object-middle", Uno(".uno:AlignMiddle");
        "align-object-bottom", Uno(".uno:AlignDown");
        "spread-across", Uno(".uno:DistributeHorzDistance");
        "spread-down", Uno(".uno:DistributeVertDistance");
    }
    "tab-insert" "group-illustrations" {
        "chart", Uno(".uno:InsertObjectChart");
        "shape-round-rectangle", Uno(".uno:BasicShapes.round-rectangle");
        "shape-quadrat", Uno(".uno:BasicShapes.quadrat");
        "shape-round-quadrat", Uno(".uno:BasicShapes.round-quadrat");
        "shape-circle", Uno(".uno:BasicShapes.circle");
        "shape-isosceles-triangle", Uno(".uno:BasicShapes.isosceles-triangle");
        "shape-right-triangle", Uno(".uno:BasicShapes.right-triangle");
        "shape-trapezoid", Uno(".uno:BasicShapes.trapezoid");
        "shape-diamond", Uno(".uno:BasicShapes.diamond");
        "shape-parallelogram", Uno(".uno:BasicShapes.parallelogram");
        "shape-pentagon", Uno(".uno:BasicShapes.pentagon");
        "shape-hexagon", Uno(".uno:BasicShapes.hexagon");
        "shape-octagon", Uno(".uno:BasicShapes.octagon");
        "shape-cross", Uno(".uno:BasicShapes.cross");
        "shape-ring", Uno(".uno:BasicShapes.ring");
        "shape-block-arc", Uno(".uno:BasicShapes.block-arc");
        "shape-circle-pie", Uno(".uno:BasicShapes.circle-pie");
        "shape-can", Uno(".uno:BasicShapes.can");
        "shape-cube", Uno(".uno:BasicShapes.cube");
        "shape-paper", Uno(".uno:BasicShapes.paper");
        "shape-frame", Uno(".uno:BasicShapes.frame");
        "shape-right-arrow", Uno(".uno:ArrowShapes.right-arrow");
        "shape-left-arrow", Uno(".uno:ArrowShapes.left-arrow");
        "shape-up-arrow", Uno(".uno:ArrowShapes.up-arrow");
        "shape-down-arrow", Uno(".uno:ArrowShapes.down-arrow");
        "shape-left-right-arrow", Uno(".uno:ArrowShapes.left-right-arrow");
        "shape-up-down-arrow", Uno(".uno:ArrowShapes.up-down-arrow");
        "shape-quad-arrow", Uno(".uno:ArrowShapes.quad-arrow");
        "shape-chevron", Uno(".uno:ArrowShapes.chevron");
        "shape-pentagon-right", Uno(".uno:ArrowShapes.pentagon-right");
        "shape-striped-right-arrow", Uno(".uno:ArrowShapes.striped-right-arrow");
        "shape-notched-right-arrow", Uno(".uno:ArrowShapes.notched-right-arrow");
        "shape-circular-arrow", Uno(".uno:ArrowShapes.circular-arrow");
        "shape-smiley", Uno(".uno:SymbolShapes.smiley");
        "shape-sun", Uno(".uno:SymbolShapes.sun");
        "shape-moon", Uno(".uno:SymbolShapes.moon");
        "shape-lightning", Uno(".uno:SymbolShapes.lightning");
        "shape-heart", Uno(".uno:SymbolShapes.heart");
        "shape-flower", Uno(".uno:SymbolShapes.flower");
        "shape-cloud", Uno(".uno:SymbolShapes.cloud");
        "shape-forbidden", Uno(".uno:SymbolShapes.forbidden");
        "shape-puzzle", Uno(".uno:SymbolShapes.puzzle");
        "shape-left-bracket", Uno(".uno:SymbolShapes.left-bracket");
        "shape-right-bracket", Uno(".uno:SymbolShapes.right-bracket");
        "shape-left-brace", Uno(".uno:SymbolShapes.left-brace");
        "shape-right-brace", Uno(".uno:SymbolShapes.right-brace");
        "shape-flowchart-process", Uno(".uno:FlowChartShapes.flowchart-process");
        "shape-flowchart-decision", Uno(".uno:FlowChartShapes.flowchart-decision");
        "shape-flowchart-data", Uno(".uno:FlowChartShapes.flowchart-data");
        "shape-flowchart-document", Uno(".uno:FlowChartShapes.flowchart-document");
        "shape-flowchart-terminator", Uno(".uno:FlowChartShapes.flowchart-terminator");
        "shape-flowchart-preparation", Uno(".uno:FlowChartShapes.flowchart-preparation");
        "shape-flowchart-manual-input", Uno(".uno:FlowChartShapes.flowchart-manual-input");
        "shape-flowchart-connector", Uno(".uno:FlowChartShapes.flowchart-connector");
        "shape-star4", Uno(".uno:StarShapes.star4");
        "shape-star5", Uno(".uno:StarShapes.star5");
        "shape-star6", Uno(".uno:StarShapes.star6");
        "shape-star8", Uno(".uno:StarShapes.star8");
        "shape-star12", Uno(".uno:StarShapes.star12");
        "shape-star24", Uno(".uno:StarShapes.star24");
        "shape-bang", Uno(".uno:StarShapes.bang");
        "shape-vertical-scroll", Uno(".uno:StarShapes.vertical-scroll");
        "shape-horizontal-scroll", Uno(".uno:StarShapes.horizontal-scroll");
        "shape-signet", Uno(".uno:StarShapes.signet");
        "shape-rectangular-callout", Uno(".uno:CalloutShapes.rectangular-callout");
        "shape-round-rectangular-callout", Uno(".uno:CalloutShapes.round-rectangular-callout");
        "shape-round-callout", Uno(".uno:CalloutShapes.round-callout");
        "shape-cloud-callout", Uno(".uno:CalloutShapes.cloud-callout");
    }
    "tab-shape-format" "group-merge" {
        "shapes-merge", Uno(".uno:Merge");
    }
    "tab-shape-format" "group-shape-styles" {
        "object-shadow", Uno(".uno:FillShadow");
        "line-quarter", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":9}}"#);
        "line-half", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":18}}"#);
        "line-three-quarter", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":26}}"#);
        "line-one", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":35}}"#);
        "line-one-half", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":53}}"#);
        "line-two-quarter", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":79}}"#);
        "line-three", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":106}}"#);
        "line-four-half", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":159}}"#);
        "line-six", UnoWith(".uno:LineWidth", r#"{"LineWidth":{"type":"long","value":212}}"#);
        "transparency-0", UnoWith(".uno:FillTransparence", r#"{"FillTransparence":{"type":"long","value":0}}"#);
        "transparency-15", UnoWith(".uno:FillTransparence", r#"{"FillTransparence":{"type":"long","value":15}}"#);
        "transparency-30", UnoWith(".uno:FillTransparence", r#"{"FillTransparence":{"type":"long","value":30}}"#);
        "transparency-50", UnoWith(".uno:FillTransparence", r#"{"FillTransparence":{"type":"long","value":50}}"#);
        "transparency-65", UnoWith(".uno:FillTransparence", r#"{"FillTransparence":{"type":"long","value":65}}"#);
        "transparency-80", UnoWith(".uno:FillTransparence", r#"{"FillTransparence":{"type":"long","value":80}}"#);
        "transparency-95", UnoWith(".uno:FillTransparence", r#"{"FillTransparence":{"type":"long","value":95}}"#);
    }
    "tab-slide-design" "group-customize" {
        "slide-size-standard", UnoWith(".uno:AttributePageSize", r#"{"AttributePageSize.Width":{"type":"long","value":25400},"AttributePageSize.Height":{"type":"long","value":19050}}"#);
        "slide-size-wide", UnoWith(".uno:AttributePageSize", r#"{"AttributePageSize.Width":{"type":"long","value":33867},"AttributePageSize.Height":{"type":"long","value":19050}}"#);
        "slide-size-custom", Own(G::SlideSizeCustom);
        "slide-background-all", Own(G::SlideBackgroundAll);
    }
    "tab-insert" "group-text" {
        "slide-footer", Own(G::SlideFooter);
    }
    "tab-insert" "group-symbols" {
        "formula", Own(G::Formula);
    }
    "tab-shape-format" "group-size" {
        "object-size", Own(G::ObjectSize);
    }
    "tab-view" "group-zoom" {
        "fit-slide", Own(G::OnePage);
    }
    "tab-view" "group-views" {
        "view-notes", Own(G::ViewNotes);
        "view-notes-page", Own(G::ViewNotesPage);
        "grid-visible", Uno(".uno:GridVisible");
        "guides-visible", Uno(".uno:HelplinesVisible");
        "view-normal", Own(G::ViewNormal);
        "view-outline", Own(G::ViewOutline);
        "view-sorter", Own(G::ViewSorter);
        "view-master", Own(G::ViewMaster);
    }
    "tab-slide-master" "group-master" {
        "master-close", Own(G::MasterClose);
    }
    "tab-slide-show" "group-show" {
        "show-start", Own(G::ShowStart);
        "show-here", Own(G::ShowHere);
        "show-presenter", Own(G::ShowPresenter);
    }
    "tab-transitions" "group-transition" {
        "transition-none", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":0},"TransitionSubtype":{"type":"long","value":0},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-fade", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":37},"TransitionSubtype":{"type":"long","value":101},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":0.7}}"#);
        "transition-black", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":37},"TransitionSubtype":{"type":"long","value":104},"TransitionDirection":{"type":"boolean","value":true},"TransitionFadeColor":{"type":"long","value":0},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-push", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":35},"TransitionSubtype":{"type":"long","value":99},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.0}}"#);
        "transition-push-up", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":35},"TransitionSubtype":{"type":"long","value":100},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.0}}"#);
        "transition-wipe", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":1},"TransitionSubtype":{"type":"long","value":1},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.0}}"#);
        "transition-cut", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":1},"TransitionSubtype":{"type":"long","value":104},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":0.1}}"#);
        "transition-split", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":4},"TransitionSubtype":{"type":"long","value":13},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-uncover", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":36},"TransitionSubtype":{"type":"long","value":99},"TransitionDirection":{"type":"boolean","value":false},"TransitionDuration":{"type":"float","value":1.0}}"#);
        "transition-cover", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":36},"TransitionSubtype":{"type":"long","value":99},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.0}}"#);
        "transition-dissolve", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":40},"TransitionSubtype":{"type":"long","value":0},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-checkerboard", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":39},"TransitionSubtype":{"type":"long","value":108},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-random-bars", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":38},"TransitionSubtype":{"type":"long","value":13},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-blinds", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":41},"TransitionSubtype":{"type":"long","value":13},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-clock", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":23},"TransitionSubtype":{"type":"long","value":107},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-shape", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":17},"TransitionSubtype":{"type":"long","value":27},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-box", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":12},"TransitionSubtype":{"type":"long","value":25},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
        "transition-comb", UnoWith("libregui:set-slide", r#"{"TransitionType":{"type":"long","value":35},"TransitionSubtype":{"type":"long","value":110},"TransitionDirection":{"type":"boolean","value":true},"TransitionDuration":{"type":"float","value":1.2}}"#);
    }
    "tab-transitions" "group-timing" {
        "transition-timing", Own(G::TransitionTiming);
        "transition-all", Own(G::TransitionAll);
    }
    "tab-animations" "group-animation" {
        "animation-appear", UnoWith("libregui:animate", r#"{"Effect":{"type":"string","value":"appear"},"Duration":{"type":"float","value":0.5}}"#);
        "animation-fade", UnoWith("libregui:animate", r#"{"Effect":{"type":"string","value":"fade"},"Duration":{"type":"float","value":0.5}}"#);
        "animation-wipe", UnoWith("libregui:animate", r#"{"Effect":{"type":"string","value":"wipe"},"Duration":{"type":"float","value":0.5}}"#);
        "animation-none", Own(G::AnimationNone);
        "animation-timing", Own(G::AnimationTiming);
        "animation-pane", Own(G::AnimationPane);
        "animation-earlier", Own(G::AnimationEarlier);
        "animation-later", Own(G::AnimationLater);
        "animation-copy", UnoWith("libregui:copyanimation", "{}");
        "animation-paste", UnoWith("libregui:pasteanimation", "{}");
    }
};
